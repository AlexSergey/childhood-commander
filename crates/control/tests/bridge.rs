//! The built bridge against listeners of its own, in temporary folders: no real socket of the app is touched.

// The workspace's lint allows `expect` in test code only; this attribute makes the file test code.
#![cfg(test)]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use commander_control::another_agent;
use commander_control::place::{DEVELOPMENT_SOCKET, SOCKET_FOLDER};
use commander_testing::FixtureTree;

const GUARD: Duration = Duration::from_secs(10);

/// A folder of mode `mode` in `root` holding a listener at `name`.
fn listen(root: &Path, folder: &str, mode: u32, name: &str) -> (PathBuf, UnixListener) {
    let folder = root.join(folder);
    fs::create_dir_all(&folder).expect("the folder is made");
    fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).expect("the mode is set");
    let socket = folder.join(name);
    let listener = UnixListener::bind(&socket).expect("the listener binds");
    (socket, listener)
}

fn tree() -> FixtureTree {
    FixtureTree::build(&[]).expect("a fixture tree")
}

/// A running bridge, killed when the test ends however it ends.
struct Bridge(Child);

impl Drop for Bridge {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(command: &mut Command) -> Bridge {
    let child =
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("the bridge starts");
    Bridge(child)
}

fn bridge(arguments: &[&std::ffi::OsStr]) -> Bridge {
    start(Command::new(env!("CARGO_BIN_EXE_commander-control-bridge")).args(arguments))
}

/// The next connection of `listener`, within the guard; the stream's reads are bounded by it too.
fn accepted(listener: &UnixListener) -> UnixStream {
    let waiting = listener.try_clone().expect("the listener is shared");
    let (told, heard) = mpsc::channel();
    thread::spawn(move || {
        let _ = told.send(waiting.accept().map(|(stream, _)| stream));
    });
    let stream = heard.recv_timeout(GUARD).expect("a connection within the guard").expect("accepts");
    stream.set_read_timeout(Some(GUARD)).expect("the read is bounded");
    stream
}

/// The lines of `from`, each sent as it is read.
fn lines_of(from: impl Read + Send + 'static) -> mpsc::Receiver<String> {
    let (told, heard) = mpsc::channel();
    thread::spawn(move || {
        let mut from = BufReader::new(from);
        loop {
            let mut line = String::new();
            if from.read_line(&mut line).unwrap_or(0) == 0 || told.send(line).is_err() {
                return;
            }
        }
    });
    heard
}

/// The bridge's end with what it wrote; it is killed, and the test fails, when it does not end within the guard.
fn ended(mut running: Bridge) -> (ExitStatus, String, String) {
    let mut stdout = running.0.stdout.take().expect("piped");
    let mut stderr = running.0.stderr.take().expect("piped");
    let out = thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let err = thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let pid = running.0.id();
    let (cancel, watching) = mpsc::channel::<()>();
    let watchdog = thread::spawn(move || {
        let late = watching.recv_timeout(GUARD) == Err(mpsc::RecvTimeoutError::Timeout);
        if late {
            let _ = Command::new("/bin/kill").args(["-9", &pid.to_string()]).status();
        }
        late
    });
    let status = running.0.wait().expect("waits");
    let _ = cancel.send(());
    assert!(!watchdog.join().unwrap_or(true), "the bridge did not end within the guard");
    (status, out.join().unwrap_or_default(), err.join().unwrap_or_default())
}

mod negative {
    use super::*;

    #[test]
    fn the_bridge_says_where_to_turn_control_on_when_it_is_off() {
        let tree = tree();
        let folder = tree.root().join("quiet");
        fs::create_dir(&folder).expect("made");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).expect("mode");
        let socket = folder.join("none.sock");

        let (status, _, line) = ended(bridge(&["--socket".as_ref(), socket.as_os_str()]));

        assert_eq!(status.code(), Some(2));
        assert_eq!(line.lines().count(), 1);
        assert!(line.contains("Let an agent control this window"), "{line}");
        assert!(line.contains(&socket.display().to_string()), "{line}");
    }

    #[test]
    fn the_bridge_says_so_when_the_folder_is_missing_and_never_connects() {
        let tree = tree();
        let socket = tree.root().join("missing").join("a.sock");

        let (status, _, line) = ended(bridge(&["--socket".as_ref(), socket.as_os_str()]));

        assert_eq!(status.code(), Some(2));
        assert_eq!(line.lines().count(), 1);
        assert!(line.contains("Let an agent control this window"), "{line}");
        assert!(line.contains(&socket.display().to_string()), "{line}");
    }

    #[test]
    fn a_relative_socket_path_is_refused_whatever_the_current_folder_holds() {
        let tree = tree();
        let (_, listener) = listen(tree.root(), ".", 0o700, "a.sock");
        listener.set_nonblocking(true).expect("non-blocking");

        let (status, _, line) = ended(start(
            Command::new(env!("CARGO_BIN_EXE_commander-control-bridge"))
                .args(["--socket", "a.sock"])
                .current_dir(tree.root()),
        ));

        assert_eq!(status.code(), Some(2));
        assert!(line.contains("a.sock"), "{line}");
        assert_eq!(listener.accept().expect_err("no connection").kind(), std::io::ErrorKind::WouldBlock);
    }

    #[test]
    fn the_bridge_says_so_for_a_stale_socket() {
        let tree = tree();
        let (socket, listener) = listen(tree.root(), "stale", 0o700, "a.sock");
        drop(listener);

        let (status, _, line) = ended(bridge(&["--socket".as_ref(), socket.as_os_str()]));

        assert_eq!(status.code(), Some(2));
        assert!(line.contains("Let an agent control this window"), "{line}");
    }

    #[test]
    fn the_bridge_ends_when_the_app_closes() {
        let tree = tree();
        let (socket, listener) = listen(tree.root(), "app", 0o700, "a.sock");
        let running = bridge(&["--socket".as_ref(), socket.as_os_str()]);

        drop(accepted(&listener));
        let (status, _, _) = ended(running);

        assert_eq!(status.code(), Some(0));
    }

    #[test]
    fn a_second_agent_reads_its_error_line_and_ends() {
        let tree = tree();
        let (socket, listener) = listen(tree.root(), "app", 0o700, "a.sock");
        let running = bridge(&["--socket".as_ref(), socket.as_os_str()]);

        let mut stream = accepted(&listener);
        stream.write_all(&another_agent()).expect("writes");
        drop(stream);
        let (status, out, _) = ended(running);

        assert_eq!(status.code(), Some(0));
        assert_eq!(out.as_bytes(), another_agent().as_slice());
    }

    #[test]
    fn bad_arguments_exit_with_the_usage() {
        let (status, _, line) = ended(bridge(&["--nonsense".as_ref()]));

        assert_eq!(status.code(), Some(64));
        assert!(line.starts_with("usage: commander-control-bridge"), "{line}");
    }

    #[test]
    fn the_bridge_never_connects_through_a_folder_open_to_others() {
        let tree = tree();
        let (socket, listener) = listen(tree.root(), "open", 0o755, "a.sock");
        listener.set_nonblocking(true).expect("non-blocking");

        let (status, _, line) = ended(bridge(&["--socket".as_ref(), socket.as_os_str()]));

        assert_eq!(status.code(), Some(2));
        assert!(line.contains(&tree.root().join("open").display().to_string()), "{line}");
        assert_eq!(listener.accept().expect_err("no connection").kind(), std::io::ErrorKind::WouldBlock);
    }

    #[test]
    fn the_bridge_never_connects_through_a_private_folder_in_a_parent_others_can_write() {
        let tree = tree();
        let shared = tree.root().join("shared");
        fs::create_dir(&shared).expect("made");
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o777)).expect("mode");
        let (socket, listener) = listen(&shared, "childhood-commander", 0o700, "a.sock");
        listener.set_nonblocking(true).expect("non-blocking");

        let (status, _, line) = ended(bridge(&["--socket".as_ref(), socket.as_os_str()]));

        assert_eq!(status.code(), Some(2));
        assert!(line.contains("not in a private folder of yours"), "{line}");
        assert_eq!(listener.accept().expect_err("no connection").kind(), std::io::ErrorKind::WouldBlock);
    }

    #[test]
    fn the_bridge_never_follows_a_linked_folder() {
        let tree = tree();
        let (_, listener) = listen(tree.root(), "real", 0o700, "a.sock");
        listener.set_nonblocking(true).expect("non-blocking");
        let link = tree.root().join("link");
        symlink(tree.root().join("real"), &link).expect("link");

        let (status, _, _) = ended(bridge(&["--socket".as_ref(), link.join("a.sock").as_os_str()]));

        assert_eq!(status.code(), Some(2));
        assert_eq!(listener.accept().expect_err("no connection").kind(), std::io::ErrorKind::WouldBlock);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_bridge_relays_both_ways_line_by_line() {
        let tree = tree();
        let (socket, listener) = listen(tree.root(), "app", 0o700, "a.sock");
        let mut running = bridge(&["--socket".as_ref(), socket.as_os_str()]);
        let mut app = accepted(&listener);
        let mut stdin = running.0.stdin.take().expect("piped");
        let answers = lines_of(running.0.stdout.take().expect("piped"));
        let heard = lines_of(app.try_clone().expect("shared"));

        for line in ["first\n", "second\n"] {
            stdin.write_all(line.as_bytes()).expect("writes");
            assert_eq!(heard.recv_timeout(GUARD).expect("the app hears"), line);
            app.write_all(format!("re {line}").as_bytes()).expect("answers");
            assert_eq!(answers.recv_timeout(GUARD).expect("the agent hears"), format!("re {line}"));
        }

        drop(app);
        drop(stdin);
    }

    #[test]
    fn the_bridge_finds_the_apps_socket_in_the_temporary_folder() {
        let tree = tree();
        let (_, listener) = listen(tree.root(), SOCKET_FOLDER, 0o700, DEVELOPMENT_SOCKET);
        let mut running = start(
            Command::new(env!("CARGO_BIN_EXE_commander-control-bridge"))
                .arg("--development")
                .env("TMPDIR", tree.root()),
        );

        drop(accepted(&listener));
        let _ = running.0.stdin.take();
        let (status, _, _) = ended(running);

        assert_eq!(status.code(), Some(0));
    }

    #[test]
    fn the_end_of_the_standard_input_shuts_the_writing_half() {
        let tree = tree();
        let (socket, listener) = listen(tree.root(), "app", 0o700, "a.sock");
        let mut running = bridge(&["--socket".as_ref(), socket.as_os_str()]);
        let mut stream = accepted(&listener);
        let mut stdin = running.0.stdin.take().expect("piped");

        stdin.write_all(b"last\n").expect("writes");
        drop(stdin);
        let mut rest = Vec::new();
        stream.read_to_end(&mut rest).expect("reads to the end");
        drop(stream);

        assert_eq!(rest, b"last\n");
        let _ = ended(running);
    }
}
