//! The listener's and the switch's tests: each binds only in a `FixtureTree` of its own, under a folder `c` so the path
//! stays short; the switch's engine is composed for a dry run over the same tree.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use commander_control::another_agent;
use commander_core::{AgentPlace, Event, KeyCommand, MenuBar, MenuItem, PanelId};
use commander_engine::Engine;
use commander_store::DataFolder;
use commander_testing::{FixtureTree, Node};
use serde_json::Value;

use crate::compose::{Mode, Paths, compose, test_host};
use crate::control::place::SocketPlace;
use crate::control::socket::SocketError;
use crate::control::{AgentControl, AgentSwitch, Deaf, Serve, serve_on};
use crate::mode::Build;
use crate::test_support::GUARD;

fn tree() -> FixtureTree {
    FixtureTree::build(&[]).unwrap()
}

fn folder(tree: &FixtureTree) -> PathBuf {
    tree.root().join("c")
}

/// The place of a development build in `c`, its folder made.
fn place(tree: &FixtureTree) -> SocketPlace {
    SocketPlace::of(&folder(tree), Build::Debug).unwrap()
}

fn socket(tree: &FixtureTree) -> PathBuf {
    folder(tree).join("dev.sock")
}

/// The error of a start that must be refused.
fn refused(started: Result<AgentControl, SocketError>) -> SocketError {
    started.err().unwrap()
}

/// A start's `deaf` that tells nothing.
fn untold() -> Deaf {
    Box::new(|| {})
}

/// A `deaf` that tells `told` when the listening ends by itself.
fn telling(told: Sender<()>) -> Deaf {
    Box::new(move || {
        let _ = told.send(());
    })
}

/// `count` errors of `accept`, as a process out of descriptors gets them.
fn accept_errors(count: usize) -> impl Iterator<Item = std::io::Result<UnixStream>> {
    std::iter::repeat_with(|| Err(std::io::Error::from_raw_os_error(24))).take(count)
}

/// A serve that tells the name of its thread, then writes back each line it reads until its stream ends.
fn echo(started: Sender<Option<String>>) -> Serve {
    let started = Mutex::new(started);
    Arc::new(move |stream: UnixStream| {
        let _ = started.lock().unwrap().send(thread::current().name().map(str::to_owned));
        echo_lines(stream);
    })
}

fn echo_lines(stream: UnixStream) {
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap_or(0) > 0 {
        let _ = writer.write_all(line.as_bytes());
        line.clear();
    }
}

fn connect(socket: &Path) -> UnixStream {
    let stream = UnixStream::connect(socket).unwrap();
    stream.set_read_timeout(Some(GUARD)).unwrap();
    stream
}

/// Writes `line` and its `\n` (a refused write is not told), then reads one line back.
fn ask(stream: &mut UnixStream, line: &str) -> Vec<u8> {
    let _ = stream.write_all(format!("{line}\n").as_bytes());
    let mut answer = Vec::new();
    BufReader::new(stream.try_clone().unwrap()).read_until(b'\n', &mut answer).unwrap();
    answer
}

fn read_to_end(stream: &mut UnixStream) -> Vec<u8> {
    let mut all = Vec::new();
    stream.read_to_end(&mut all).unwrap();
    all
}

/// The stream reads its end with nothing before it.
fn assert_ends(stream: &mut UnixStream) {
    assert_eq!(read_to_end(stream), Vec::<u8>::new());
}

/// Connects until a connection is served: the thread of the last session empties its slot only after its `serve`
/// returns, so a connection just before is refused as a second agent. Bounded by `GUARD`.
fn served(socket: &Path) -> UnixStream {
    let deadline = Instant::now() + GUARD;
    loop {
        let mut stream = connect(socket);
        let answer = ask(&mut stream, "ping");
        if answer == b"ping\n" {
            return stream;
        }
        assert_eq!(answer, another_agent());
        assert!(Instant::now() < deadline, "no connection was served in time");
        thread::yield_now();
    }
}

/// A tree with a home folder for the switch's engine.
fn home_tree() -> FixtureTree {
    FixtureTree::build(&[Node::Folder("home")]).unwrap()
}

/// The engine of a dry run over `tree`, held in an `Arc` so that a serve may own it, and its events.
fn engine(tree: &FixtureTree) -> (Arc<Engine>, Receiver<Event>) {
    let root = fs::canonicalize(tree.root()).unwrap();
    let paths = Paths {
        data_folder: DataFolder::open(root.join("data")).unwrap(),
        home: root.join("home"),
        applications: root.join("Applications"),
    };
    let engine = compose(paths, test_host(&root), Mode::DryRun { log: None }).unwrap().engine;
    let events = engine.subscribe();
    (Arc::new(engine), events)
}

/// The switch over the tree's folder `c`, off, for a session on the real disk (a dry run's place).
fn switch(tree: &FixtureTree) -> AgentSwitch {
    AgentSwitch::new(folder(tree), AgentPlace::RealDisk)
}

/// The serve of the app: each connection served by a session of `engine` in the switch's place.
fn serving(engine: &Arc<Engine>, place: AgentPlace) -> Serve {
    let engine = Arc::clone(engine);
    Arc::new(move |stream| serve_on(&engine, place, stream))
}

/// The check of "Let an agent control this window" in `menu`.
fn agent_check(menu: &MenuBar) -> Option<bool> {
    menu.menus.iter().flat_map(|menu| &menu.items).find_map(|item| match item {
        MenuItem::Command { command: KeyCommand::ToggleAgentControl, checked, .. } => *checked,
        _ => None,
    })
}

/// The first event `wanted` accepts; fails the test after `GUARD`.
fn next_event(events: &Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event {
    let deadline = Instant::now() + GUARD;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let event = events.recv_timeout(left).unwrap();
        if wanted(&event) {
            return event;
        }
    }
}

/// The barrier: the right panel is made active, and of the events `unwanted` accepts and that change, the change comes
/// first, so none of the unwanted was sent before it.
fn assert_none_before_the_barrier(engine: &Engine, events: &Receiver<Event>, unwanted: impl Fn(&Event) -> bool) {
    engine.activate_panel(PanelId::Right).unwrap();
    let next = next_event(events, |event| {
        unwanted(event) || matches!(event, Event::ActivePanelChanged { panel: PanelId::Right })
    });
    assert!(matches!(next, Event::ActivePanelChanged { .. }), "{next:?}");
}

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;

/// Connects until a session answers `initialize`, a connection just after the last session refused as a second
/// agent; the stream and the answer. Bounded by `GUARD`.
fn initialized(socket: &Path) -> (UnixStream, Value) {
    let deadline = Instant::now() + GUARD;
    loop {
        let mut stream = connect(socket);
        let answer = ask(&mut stream, INITIALIZE);
        if answer != another_agent() {
            return (stream, serde_json::from_slice(&answer).unwrap());
        }
        assert!(Instant::now() < deadline, "no session answered in time");
        thread::yield_now();
    }
}

/// The session the engine tells connected.
fn connected(events: &Receiver<Event>) -> (commander_core::AgentSessionId, AgentPlace) {
    match next_event(events, |event| matches!(event, Event::AgentConnected { .. })) {
        Event::AgentConnected { agent } => (agent.session, agent.place),
        _ => unreachable!(),
    }
}

/// Waits for the end of `session`.
fn disconnected(events: &Receiver<Event>, session: commander_core::AgentSessionId) {
    next_event(events, |event| matches!(event, Event::AgentDisconnected { session: ended } if *ended == session));
}

mod negative {
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::os::unix::net::UnixListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::channel;

    use commander_macos::effective_uid;

    use std::os::unix::fs::FileTypeExt;

    use super::*;
    use crate::control::socket::owner_check;
    use crate::control::{ACCEPT_ERRORS, listen};

    #[test]
    fn no_socket_exists_while_control_is_off() {
        let tree = tree();
        let place = place(&tree);
        assert!(fs::symlink_metadata(socket(&tree)).is_err());

        let (started, _seen) = channel();
        let control = AgentControl::start(place, echo(started), untold()).unwrap();
        assert!(fs::symlink_metadata(socket(&tree)).is_ok());
        control.stop();

        assert!(fs::symlink_metadata(socket(&tree)).is_err());
    }

    #[test]
    fn a_second_connection_gets_its_error_and_is_closed() {
        let tree = tree();
        let (started, seen) = channel();
        let _control = AgentControl::start(place(&tree), echo(started), untold()).unwrap();
        let mut first = connect(&socket(&tree));
        seen.recv_timeout(GUARD).unwrap();

        let mut second = connect(&socket(&tree));

        assert_eq!(read_to_end(&mut second), another_agent());
        assert_eq!(ask(&mut first, "still here"), b"still here\n");
    }

    #[test]
    fn a_path_that_is_not_a_socket_is_never_removed() {
        let with_file = tree();
        let place_of_file = place(&with_file);
        fs::write(socket(&with_file), b"kept").unwrap();
        let with_folder = tree();
        let place_of_folder = place(&with_folder);
        fs::create_dir(socket(&with_folder)).unwrap();
        fs::write(socket(&with_folder).join("inside"), b"kept").unwrap();

        let (started, _seen) = channel();
        let of_file = refused(AgentControl::start(place_of_file, echo(started.clone()), untold()));
        let of_folder = refused(AgentControl::start(place_of_folder, echo(started), untold()));

        assert!(matches!(of_file, SocketError::NotASocket { path } if path == socket(&with_file)));
        assert!(matches!(of_folder, SocketError::NotASocket { path } if path == socket(&with_folder)));
        assert_eq!(fs::read(socket(&with_file)).unwrap(), b"kept");
        assert_eq!(fs::read(socket(&with_folder).join("inside")).unwrap(), b"kept");
    }

    #[test]
    fn a_socket_of_a_live_app_is_left_alone() {
        let tree = tree();
        let place = place(&tree);
        let live = UnixListener::bind(socket(&tree)).unwrap();

        let (started, _seen) = channel();
        let error = refused(AgentControl::start(place, echo(started), untold()));

        assert!(matches!(error, SocketError::AnotherApp));
        let _client = UnixStream::connect(socket(&tree)).unwrap();
        assert!(live.accept().is_ok());
    }

    #[test]
    fn a_folder_not_0700_is_refused() {
        let tree = tree();
        fs::create_dir(folder(&tree)).unwrap();
        fs::set_permissions(folder(&tree), fs::Permissions::from_mode(0o755)).unwrap();

        let error = SocketPlace::of(&folder(&tree), Build::Debug).unwrap_err();

        assert!(matches!(error, SocketError::NotPrivate { path, mode: 0o755 } if path == folder(&tree)));
        assert_eq!(fs::metadata(folder(&tree)).unwrap().permissions().mode() & 0o777, 0o755);
    }

    #[test]
    fn a_folder_that_is_a_link_is_refused() {
        let tree = tree();
        let real = tree.root().join("real");
        fs::create_dir(&real).unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o700)).unwrap();
        symlink(&real, folder(&tree)).unwrap();

        let error = SocketPlace::of(&folder(&tree), Build::Debug).unwrap_err();

        assert!(matches!(error, SocketError::Link { path } if path == folder(&tree)));
    }

    #[test]
    fn a_path_over_103_bytes_is_refused() {
        let tree = tree();
        let long = tree.root().join("f".repeat(103));

        let error = SocketPlace::of(&long, Build::Release).unwrap_err();

        let bytes = long.join("release.sock").as_os_str().len();
        assert!(matches!(error, SocketError::TooLong { bytes: told } if told == bytes));
        assert!(fs::symlink_metadata(&long).is_err());
    }

    #[test]
    fn stop_leaves_a_socket_of_another_listener_alone() {
        let tree = tree();
        let (started, _seen) = channel();
        let control = AgentControl::start(place(&tree), echo(started), untold()).unwrap();
        tree.rename("c/dev.sock", "c/moved.sock").unwrap();
        let other = UnixListener::bind(socket(&tree)).unwrap();
        other.set_nonblocking(true).unwrap();

        control.stop();

        assert!(fs::symlink_metadata(socket(&tree)).unwrap().file_type().is_socket());
        assert_eq!(other.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
    }

    #[test]
    fn a_run_of_accept_errors_ends_the_listening_and_tells_it() {
        let (told, heard) = channel();
        let (started, seen) = channel();
        let (_client, server) = UnixStream::pair().unwrap();
        let mut incoming = accept_errors(ACCEPT_ERRORS).chain(std::iter::once(Ok(server)));
        let (stopping, open) = (AtomicBool::new(false), Arc::new(Mutex::new(None)));

        listen(incoming.by_ref(), &stopping, &open, &echo(started), telling(told));

        heard.try_recv().unwrap();
        assert!(seen.try_recv().is_err());
        assert!(incoming.next().is_some());
    }

    #[test]
    fn a_listening_ended_by_errors_shuts_the_open_connection_before_it_tells() {
        let (told, heard) = channel();
        let (started, seen) = channel();
        let (client, server) = UnixStream::pair().unwrap();
        client.set_read_timeout(Some(GUARD)).unwrap();
        let incoming = std::iter::once(Ok(server)).chain(accept_errors(ACCEPT_ERRORS));
        let (stopping, open) = (AtomicBool::new(false), Arc::new(Mutex::new(None)));
        // Told the end: the agent's stream reads its end already.
        let deaf: Deaf = Box::new(move || {
            let mut client = client;
            let mut read = Vec::new();
            let _ = told.send(client.read_to_end(&mut read).map(|_| read).map_err(|error| error.kind()));
        });

        listen(incoming, &stopping, &open, &echo(started), deaf);

        seen.recv_timeout(GUARD).unwrap();
        assert_eq!(heard.try_recv().unwrap(), Ok(Vec::new()));
    }

    #[test]
    fn a_folder_in_a_parent_others_may_write_is_refused_and_not_made() {
        let tree = tree();
        let shared = tree.root().join("p");
        fs::create_dir(&shared).unwrap();
        fs::set_permissions(&shared, fs::Permissions::from_mode(0o1777)).unwrap();
        let folder = shared.join("c");

        let error = SocketPlace::of(&folder, Build::Debug).unwrap_err();

        assert!(matches!(&error, SocketError::SharedParent { path } if *path == shared), "{error:?}");
        assert_eq!(
            error.command_error(),
            commander_core::CommandError::ControlUnavailable {
                detail: format!("{} may be changed by others", shared.display())
            }
        );
        assert!(fs::symlink_metadata(&folder).is_err());
    }

    #[test]
    fn a_stopped_listening_tells_nothing() {
        let (told, heard) = channel();
        let (started, _seen) = channel();
        let (stopping, open) = (AtomicBool::new(true), Arc::new(Mutex::new(None)));

        listen(accept_errors(ACCEPT_ERRORS), &stopping, &open, &echo(started), telling(told));

        assert!(heard.try_recv().is_err());
    }

    #[test]
    fn stop_leaves_a_file_put_at_the_path_alone() {
        let tree = tree();
        let (started, _seen) = channel();
        let control = AgentControl::start(place(&tree), echo(started), untold()).unwrap();
        fs::write(folder(&tree).join("other"), b"kept").unwrap();
        tree.rename("c/other", "c/dev.sock").unwrap();

        control.stop();

        assert_eq!(fs::read(socket(&tree)).unwrap(), b"kept");
    }

    #[test]
    fn a_panic_in_a_session_ends_only_that_connection() {
        let tree = tree();
        let panicked = Arc::new(AtomicBool::new(false));
        let once = Arc::clone(&panicked);
        let serve: Serve = Arc::new(move |stream| {
            assert!(once.swap(true, Ordering::SeqCst), "the first session panics");
            echo_lines(stream);
        });
        let _control = AgentControl::start(place(&tree), serve, untold()).unwrap();

        let mut first = connect(&socket(&tree));

        assert_ends(&mut first);
        assert!(panicked.load(Ordering::SeqCst));
        let mut next = served(&socket(&tree));
        assert_eq!(ask(&mut next, "again"), b"again\n");
    }

    #[test]
    fn a_folder_of_another_user_is_refused() {
        let ours = effective_uid();
        let folder = Path::new("/private/var/folders/c");

        let error = owner_check(folder, ours.wrapping_add(1), ours).unwrap_err();

        assert!(matches!(error, SocketError::NotOurs { path } if path == folder));
    }

    #[test]
    fn a_socket_of_another_user_is_not_touched() {
        let ours = effective_uid();
        let socket = Path::new("/private/var/folders/c/dev.sock");

        let error = owner_check(socket, ours.wrapping_add(1), ours).unwrap_err();

        assert!(matches!(error, SocketError::NotOurs { path } if path == socket));
        assert!(owner_check(socket, ours, ours).is_ok());
    }

    #[test]
    fn control_is_off_at_every_start() {
        let tree = home_tree();
        let (engine, _events) = engine(&tree);

        let _switch = switch(&tree);

        let snapshot = engine.snapshot().unwrap();
        assert_eq!(agent_check(&snapshot.menu), Some(false));
        assert_eq!(snapshot.agent, None);
        assert!(fs::symlink_metadata(socket(&tree)).is_err());
    }

    #[test]
    fn a_refused_place_leaves_the_check_off() {
        let tree = home_tree();
        let (engine, events) = engine(&tree);
        fs::create_dir(folder(&tree)).unwrap();
        fs::set_permissions(folder(&tree), fs::Permissions::from_mode(0o755)).unwrap();
        let switch = switch(&tree);

        let refused = switch.turn_on(&engine, serving(&engine, switch.place()), untold());

        assert!(matches!(refused, Err(commander_core::CommandError::ControlUnavailable { .. })), "{refused:?}");
        assert!(fs::symlink_metadata(socket(&tree)).is_err());
        assert_eq!(agent_check(&engine.snapshot().unwrap().menu), Some(false));
        assert_none_before_the_barrier(
            &engine,
            &events,
            |event| matches!(event, Event::MenuChanged { menu } if agent_check(menu) == Some(true)),
        );
    }

    #[test]
    fn disconnect_without_an_agent_is_refused() {
        let tree = home_tree();
        let (engine, _events) = engine(&tree);
        let switch = switch(&tree);

        let while_off = switch.disconnect(&engine);
        switch.turn_on(&engine, serving(&engine, switch.place()), untold()).unwrap();
        let while_on = switch.disconnect(&engine);

        assert_eq!(while_off, Err(commander_core::CommandError::NoAgent));
        assert_eq!(while_on, Err(commander_core::CommandError::NoAgent));
        switch.turn_off(&engine).unwrap();
    }

    #[test]
    fn a_session_refused_by_the_engine_closes_its_connection() {
        let tree = home_tree();
        let (engine, events) = engine(&tree);
        let control = AgentControl::start(place(&tree), serving(&engine, AgentPlace::RealDisk), untold()).unwrap();

        let mut client = connect(&socket(&tree));

        assert_ends(&mut client);
        assert_none_before_the_barrier(&engine, &events, |event| matches!(event, Event::AgentConnected { .. }));
        control.stop();
    }
}

mod positive {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    use std::os::unix::net::UnixListener;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::channel;

    use commander_core::CommandError;

    use super::*;
    use crate::control::{ACCEPT_ERRORS, accept};

    #[test]
    fn accept_errors_below_the_limit_end_nothing() {
        let (started, seen) = channel();
        let (mut client, server) = UnixStream::pair().unwrap();
        let incoming =
            accept_errors(ACCEPT_ERRORS - 1).chain(std::iter::once(Ok(server))).chain(accept_errors(ACCEPT_ERRORS - 1));
        let (stopping, open) = (AtomicBool::new(false), Arc::new(Mutex::new(None)));

        let deaf = accept(incoming, &stopping, &open, &echo(started));

        assert!(!deaf);
        assert_eq!(seen.recv_timeout(GUARD).unwrap().as_deref(), Some("commander-agent"));
        client.set_read_timeout(Some(GUARD)).unwrap();
        assert_eq!(ask(&mut client, "served"), b"served\n");
    }

    #[test]
    fn a_stale_socket_is_replaced() {
        let tree = tree();
        let place = place(&tree);
        drop(UnixListener::bind(socket(&tree)).unwrap());
        assert!(fs::symlink_metadata(socket(&tree)).unwrap().file_type().is_socket());

        let (started, _seen) = channel();
        let _control = AgentControl::start(place, echo(started), untold()).unwrap();

        let mut stream = served(&socket(&tree));
        assert_eq!(ask(&mut stream, "anew"), b"anew\n");
    }

    #[test]
    fn the_socket_is_0600_in_a_0700_folder() {
        let tree = tree();
        assert!(fs::symlink_metadata(folder(&tree)).is_err());

        let place = place(&tree);
        let (started, _seen) = channel();
        let _control = AgentControl::start(place.clone(), echo(started), untold()).unwrap();

        assert_eq!(place.folder(), folder(&tree));
        assert_eq!(place.socket(), socket(&tree));
        let folder = fs::symlink_metadata(folder(&tree)).unwrap();
        assert!(folder.is_dir());
        assert_eq!(folder.permissions().mode() & 0o777, 0o700);
        let socket = fs::symlink_metadata(socket(&tree)).unwrap();
        assert!(socket.file_type().is_socket());
        assert_eq!(socket.permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn a_connection_is_served_on_its_own_thread() {
        let tree = tree();
        let (started, seen) = channel();
        let _control = AgentControl::start(place(&tree), echo(started), untold()).unwrap();

        let mut stream = connect(&socket(&tree));

        assert_eq!(ask(&mut stream, "hello"), b"hello\n");
        assert_eq!(seen.recv_timeout(GUARD).unwrap().as_deref(), Some("commander-agent"));
    }

    #[test]
    fn disconnect_shuts_the_open_connection() {
        let tree = tree();
        let (started, seen) = channel();
        let control = AgentControl::start(place(&tree), echo(started), untold()).unwrap();
        assert!(!control.disconnect());
        let mut stream = connect(&socket(&tree));
        seen.recv_timeout(GUARD).unwrap();

        assert!(control.disconnect());

        assert_ends(&mut stream);
    }

    #[test]
    fn a_new_connection_is_served_after_the_last_one_ended() {
        let tree = tree();
        let (started, _seen) = channel();
        let _control = AgentControl::start(place(&tree), echo(started), untold()).unwrap();
        let mut first = served(&socket(&tree));
        first.shutdown(std::net::Shutdown::Both).unwrap();
        assert_ends(&mut first);

        let mut next = served(&socket(&tree));

        assert_eq!(ask(&mut next, "next"), b"next\n");
    }

    #[test]
    fn stop_removes_the_socket_and_ends_the_listener() {
        let tree = tree();
        let (started, _seen) = channel();
        let control = AgentControl::start(place(&tree), echo(started), untold()).unwrap();
        let mut stream = served(&socket(&tree));

        control.stop();

        assert!(fs::symlink_metadata(socket(&tree)).is_err());
        assert!(UnixStream::connect(socket(&tree)).is_err());
        assert_ends(&mut stream);
    }

    #[test]
    fn a_refusal_is_told_as_control_unavailable() {
        let error = SocketError::TooLong { bytes: 120 };

        assert_eq!(
            error.command_error(),
            CommandError::ControlUnavailable {
                detail: "the socket's path is 120 bytes long; at most 103 fit".to_owned()
            }
        );
    }

    #[test]
    fn turning_control_off_removes_the_socket_and_ends_the_session() {
        let tree = home_tree();
        let (engine, events) = engine(&tree);
        let switch = switch(&tree);
        switch.turn_on(&engine, serving(&engine, switch.place()), untold()).unwrap();
        let (mut client, _answer) = initialized(&socket(&tree));
        let (session, _place) = connected(&events);

        switch.turn_off(&engine).unwrap();

        assert!(fs::symlink_metadata(socket(&tree)).is_err());
        disconnected(&events, session);
        assert_eq!(agent_check(&engine.snapshot().unwrap().menu), Some(false));
        assert_ends(&mut client);
    }

    #[test]
    fn a_connection_is_served_by_a_session() {
        let tree = home_tree();
        let (engine, events) = engine(&tree);
        let switch = switch(&tree);

        switch.turn_on(&engine, serving(&engine, switch.place()), untold()).unwrap();
        let (_client, answer) = initialized(&socket(&tree));

        assert_eq!(answer["result"]["serverInfo"]["name"], "childhood-commander");
        assert_eq!(connected(&events).1, AgentPlace::RealDisk);
        assert_eq!(agent_check(&engine.snapshot().unwrap().menu), Some(true));
        switch.turn_off(&engine).unwrap();
    }

    #[test]
    fn disconnect_ends_the_session_and_the_listener_stays() {
        let tree = home_tree();
        let (engine, events) = engine(&tree);
        let switch = switch(&tree);
        switch.turn_on(&engine, serving(&engine, switch.place()), untold()).unwrap();
        let (mut first, _answer) = initialized(&socket(&tree));
        let (session, _place) = connected(&events);

        switch.disconnect(&engine).unwrap();

        disconnected(&events, session);
        assert_ends(&mut first);
        let (_next, answer) = initialized(&socket(&tree));
        assert_eq!(answer["result"]["serverInfo"]["name"], "childhood-commander");
        let (again, _place) = connected(&events);
        assert_ne!(again, session);
        switch.turn_off(&engine).unwrap();
    }

    #[test]
    fn disconnect_ends_the_session_in_the_engine_before_the_stream_ends() {
        let tree = home_tree();
        let (engine, events) = engine(&tree);
        let switch = switch(&tree);
        let (told, heard) = channel();
        let told = Mutex::new(told);
        let seen = Arc::clone(&engine);
        // A session of its own: the engine's session read as the agent's stream ends.
        let serve: Serve = Arc::new(move |stream: UnixStream| {
            let session = seen.agent_connected(AgentPlace::RealDisk).unwrap();
            let mut writer = stream.try_clone().unwrap();
            let _ = writer.write_all(b"ping\n");
            let mut rest = Vec::new();
            let _ = BufReader::new(stream).read_to_end(&mut rest);
            let _ = told.lock().unwrap().send(seen.agent_session().unwrap());
            seen.agent_disconnected(session);
        });
        switch.turn_on(&engine, serve, untold()).unwrap();
        let mut client = connect(&socket(&tree));
        let mut greeting = Vec::new();
        BufReader::new(client.try_clone().unwrap()).read_until(b'\n', &mut greeting).unwrap();
        let (session, _place) = connected(&events);

        switch.disconnect(&engine).unwrap();

        assert_eq!(heard.recv_timeout(GUARD).unwrap(), None);
        disconnected(&events, session);
        assert_ends(&mut client);
        switch.turn_off(&engine).unwrap();
    }

    #[test]
    fn turning_control_on_twice_starts_one_listener() {
        let tree = home_tree();
        let (engine, events) = engine(&tree);
        let switch = switch(&tree);

        switch.turn_on(&engine, serving(&engine, switch.place()), untold()).unwrap();
        switch.turn_on(&engine, serving(&engine, switch.place()), untold()).unwrap();

        let (_client, answer) = initialized(&socket(&tree));
        assert_eq!(answer["result"]["serverInfo"]["name"], "childhood-commander");
        connected(&events);
        switch.turn_off(&engine).unwrap();
        assert!(fs::symlink_metadata(socket(&tree)).is_err());
    }

    #[test]
    fn the_quit_removes_the_socket() {
        let tree = home_tree();
        let (engine, events) = engine(&tree);
        let switch = switch(&tree);
        switch.turn_on(&engine, serving(&engine, switch.place()), untold()).unwrap();
        let (mut client, _answer) = initialized(&socket(&tree));
        let (session, _place) = connected(&events);

        switch.quit(&engine);

        assert!(fs::symlink_metadata(socket(&tree)).is_err());
        disconnected(&events, session);
        assert_eq!(agent_check(&engine.snapshot().unwrap().menu), Some(false));
        assert_ends(&mut client);
    }
}
