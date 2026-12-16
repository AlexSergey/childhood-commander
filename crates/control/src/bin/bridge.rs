//! `commander-control-bridge [--development] [--socket <path>]`: relays an agent's standard input and output to the
//! socket of a running Childhood Commander that lets an agent in.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;

use commander_control::place::{DEVELOPMENT_SOCKET, RELEASE_SOCKET, SOCKET_FOLDER, vouched_by_parent};

const USAGE: &str = "usage: commander-control-bridge [--development] [--socket <path>]";
const CHUNK: usize = 64 * 1024;

/// Where to connect, from the arguments.
#[derive(Debug, PartialEq, Eq)]
enum Target {
    Release,
    Development,
    Socket(PathBuf),
}

/// `[]` is `Release`; `["--development"]` is `Development`; `["--socket", path]` is `Socket(path)`; anything else is
/// refused with the usage line.
fn target_of(mut args: impl Iterator<Item = OsString>) -> Result<Target, &'static str> {
    let target = match args.next() {
        None => return Ok(Target::Release),
        Some(word) if word == "--development" => Target::Development,
        Some(word) if word == "--socket" => Target::Socket(PathBuf::from(args.next().ok_or(USAGE)?)),
        Some(_) => return Err(USAGE),
    };
    match args.next() {
        None => Ok(target),
        Some(_) => Err(USAGE),
    }
}

/// The socket's path: the user's temporary folder with the app's folder and the build's socket.
fn socket_of(target: Target) -> PathBuf {
    let in_temporary = |name: &str| std::env::temp_dir().join(SOCKET_FOLDER).join(name);
    match target {
        Target::Release => in_temporary(RELEASE_SOCKET),
        Target::Development => in_temporary(DEVELOPMENT_SOCKET),
        Target::Socket(path) => path,
    }
}

/// The line that says where to turn the interface on.
fn not_listening(socket: &Path) -> String {
    format!(
        "Childhood Commander does not let an agent in now. Turn it on in its Help menu: Let an agent control this \
         window. Looked at {}.",
        socket.display()
    )
}

/// The socket's folder, looked at without following it, must be a folder (not a link) of mode `0700` that
/// `vouched_by_parent`: else the line names it and nothing is connected. The owner matters, not only the mode: the
/// owner of a folder can change its mode, so a `0700` folder of another user could be opened between this look and
/// the connection. A path that is not absolute, or whose folder is not there, is refused too. An existing folder is
/// looked up twice, here and by the connection; that is safe because only its owner (this user) or the administrator
/// can rename it, change its mode or put a socket in it, and a sticky `/tmp` does not let another user rename it.
fn private_folder(socket: &Path) -> Result<(), String> {
    let folder = socket.parent().unwrap_or_else(|| Path::new("."));
    let refused = || format!("Childhood Commander's socket is not in a private folder of yours: {}.", folder.display());
    if !socket.is_absolute() {
        return Err(format!("Childhood Commander's socket is not an absolute path: {}.", socket.display()));
    }
    let found = match fs::symlink_metadata(folder) {
        Ok(found) => found,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(not_listening(socket)),
        Err(_) => return Err(refused()),
    };
    let parent = folder.parent().and_then(|parent| fs::metadata(parent).ok());
    match parent {
        Some(parent)
            if found.is_dir()
                && found.permissions().mode() & 0o777 == 0o700
                && vouched_by_parent(found.uid(), parent.uid(), parent.permissions().mode()) =>
        {
            Ok(())
        }
        _ => Err(refused()),
    }
}

/// Copies `from` to `to` in chunks of at most 64 KiB, each written and flushed at once, until `from` ends.
fn relay(mut from: impl Read, mut to: impl Write) -> io::Result<()> {
    let mut chunk = vec![0_u8; CHUNK];
    loop {
        let read = match from.read(&mut chunk) {
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        to.write_all(&chunk[..read])?;
        to.flush()?;
    }
}

fn say(line: &str) {
    let _ = writeln!(io::stderr(), "{line}");
}

fn main() -> ExitCode {
    let target = match target_of(std::env::args_os().skip(1)) {
        Ok(target) => target,
        Err(usage) => {
            say(usage);
            return ExitCode::from(64);
        }
    };
    let path = socket_of(target);
    if let Err(line) = private_folder(&path) {
        say(&line);
        return ExitCode::from(2);
    }
    let Ok(stream) = UnixStream::connect(&path) else {
        say(&not_listening(&path));
        return ExitCode::from(2);
    };
    let Ok(writing) = stream.try_clone() else {
        say("The connection to Childhood Commander cannot be shared.");
        return ExitCode::from(2);
    };
    // Detached: the bridge ends with the socket's side, whatever the standard input is doing.
    let started = thread::Builder::new().spawn(move || {
        let _ = relay(io::stdin().lock(), &writing);
        let _ = writing.shutdown(Shutdown::Write);
    });
    if started.is_err() {
        say("The bridge cannot start its thread.");
        return ExitCode::from(2);
    }
    match relay(&stream, io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            say(&format!("The connection to Childhood Commander broke: {error}."));
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> impl Iterator<Item = OsString> {
        words.iter().map(OsString::from).collect::<Vec<_>>().into_iter()
    }

    mod negative {
        use super::*;

        #[test]
        fn an_unknown_argument_is_refused() {
            assert!(target_of(args(&["--production"])).is_err());
        }

        #[test]
        fn socket_without_a_path_is_refused() {
            assert!(target_of(args(&["--socket"])).is_err());
        }

        #[test]
        fn two_targets_are_refused() {
            assert!(target_of(args(&["--development", "--socket", "/x"])).is_err());
            assert!(target_of(args(&["--development", "--development"])).is_err());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn no_argument_is_the_release_socket() {
            assert_eq!(target_of(args(&[])), Ok(Target::Release));
            assert_eq!(socket_of(Target::Release), std::env::temp_dir().join(SOCKET_FOLDER).join(RELEASE_SOCKET));
        }

        #[test]
        fn development_is_the_development_socket() {
            assert_eq!(target_of(args(&["--development"])), Ok(Target::Development));
            assert_eq!(
                socket_of(Target::Development),
                std::env::temp_dir().join(SOCKET_FOLDER).join(DEVELOPMENT_SOCKET)
            );
        }

        #[test]
        fn socket_names_its_path() {
            assert_eq!(target_of(args(&["--socket", "/a/b.sock"])), Ok(Target::Socket(PathBuf::from("/a/b.sock"))));
            assert_eq!(socket_of(Target::Socket(PathBuf::from("/a/b.sock"))), PathBuf::from("/a/b.sock"));
        }

        /// A writer that records each write and each flush in order.
        #[derive(Default)]
        struct Log(Vec<String>);

        impl Write for Log {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.0.push(format!("write {}", bytes.len()));
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                self.0.push("flush".to_owned());
                Ok(())
            }
        }

        #[test]
        fn relay_flushes_each_chunk_as_it_comes() {
            let mut log = Log::default();
            let input = vec![b'a'; 64 * 1024 + 1];

            relay(input.as_slice(), &mut log).expect("relays");

            assert_eq!(log.0, ["write 65536", "flush", "write 1", "flush"]);
        }
    }
}
