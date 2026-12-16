# 029/03/01 — The socket

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** app, control, scripts, docs

The app can listen for one agent on a Unix domain socket of the standard library: `0600`, in a folder of its own of
mode `0700` in the user's own temporary folder of macOS, never the network. A stale socket of an earlier launch is
replaced, a live one of another copy of the app is left alone, and anything that is not a socket is never removed. A
second agent gets its one line and is closed. The design: [`../00-design.md`](../00-design.md), "Turned on by the user,
local only, a mark while connected", "The connection" (the place, `AgentControl`), "Limits", "Guards"; agent's calls 6,
13, 14 and 35.

**After this step** the app has the listener and its tests; nothing starts it yet (the Help menu's switch is 03/02).

## Consumes

- 01/01: `commander_core::CommandError::ControlUnavailable { detail: String }` (`control-unavailable`, its
  `core.error.control-unavailable` text "An agent cannot be let in: {detail}").
- 01/03: the crate `commander-control` (`crates/control`), its row of the crate guard and the rule that only
  `commander-app` and `commander-e2e` depend on it.
- 02/01: `commander_control::another_agent() -> Vec<u8>`: the JSON-RPC error line a second connection gets,
  `{"jsonrpc":"2.0","id":null,"error":{"code":-32001,"message":"Another agent is connected to this window."}}` and
  `\n`, exported by 02/01 (`lib.rs` re-exports it).
- As built: `commander_macos::effective_uid() -> u32`; `crate::mode::Build` (`Debug`, `Release`);
  `crate::test_support::GUARD`; `commander_testing::{FixtureTree, Node}`.

## Files

- `app/tauri/src/control.rs` (new): `AgentControl`, `Serve`, the threads.
- `app/tauri/src/control/place.rs` (new): `SocketPlace`.
- `app/tauri/src/control/socket.rs` (new): `prepare`, `bind`, `remove`, `SocketError`; the one removal.
- `app/tauri/src/control/tests.rs` (new).
- `app/tauri/src/lib.rs`: `mod control;` (see Pre-flight on the lint until 03/02).
- `app/tauri/Cargo.toml`: `commander-control = { path = "../../crates/control" }`.
- `crates/control/src/place.rs` (new) and its `pub mod place;` in `crates/control/src/lib.rs`: the names both the app
  and the bridge (03/03) use.
- `clippy.toml`: `disallowed-types`.
- `scripts/check-crate-deps.ts` (`DELETION_POINT_ALLOWLIST`), `scripts/check-crate-deps.test.ts`.
- Docs, below.

## Produces

```rust
// crates/control/src/place.rs
//! Where the app's socket lies: the same names for the app and the bridge.
/// The socket's folder, in the user's own temporary folder of macOS (`std::env::temp_dir()`).
pub const SOCKET_FOLDER: &str = "childhood-commander";
/// The socket of a release build.
pub const RELEASE_SOCKET: &str = "release.sock";
/// The socket of a development build.
pub const DEVELOPMENT_SOCKET: &str = "dev.sock";
/// The longest path of a socket, in bytes: `sun_path` holds 104 with its closing zero.
pub const SOCKET_PATH_LIMIT: usize = 103;

// app/tauri/src/control/socket.rs
/// Why the socket cannot be offered. Told to the user as `CommandError::ControlUnavailable { detail }`.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SocketError {
    #[error("the socket's path is {bytes} bytes long; at most 103 fit")]
    TooLong { bytes: usize },
    #[error("{} is a link", path.display())]
    Link { path: PathBuf },
    #[error("{} is not a folder", path.display())]
    NotAFolder { path: PathBuf },
    #[error("{} belongs to another user", path.display())]
    NotOurs { path: PathBuf },
    #[error("{} may be opened by others (mode {mode:o}, not 700)", path.display())]
    NotPrivate { path: PathBuf, mode: u32 },
    #[error("{} is not a socket and is left as it is", path.display())]
    NotASocket { path: PathBuf },
    #[error("another copy of the app lets an agent in")]
    AnotherApp,
    #[error("{0}")]
    Io(#[from] std::io::Error),
}
impl SocketError {
    /// `CommandError::ControlUnavailable { detail: self.to_string() }`.
    pub(crate) fn command_error(&self) -> CommandError;
}

/// Looks at what is at `path` without following it: nothing → `Ok`; a socket of this user that refuses a connection
/// (`ECONNREFUSED`) is stale and removed; one that accepts → `AnotherApp`; a socket of another user → `NotOurs`;
/// anything else → `NotASocket`, never removed; any other error of the look or the connection → `Io`.
pub(crate) fn prepare(path: &Path) -> Result<(), SocketError>;
/// `UnixListener::bind(path)`, then the socket set to `0600`.
pub(crate) fn bind(path: &Path) -> Result<UnixListener, SocketError>;
/// Removes what is at `path` only when it is a socket of this user, looked at without following it; anything else
/// stays. The one `#[expect(clippy::disallowed_methods, reason = "…")]` of the file, on `std::fs::remove_file`.
pub(crate) fn remove(path: &Path) -> Result<(), SocketError>;

// app/tauri/src/control/place.rs
/// The socket's place, checked: a folder of this user of mode `0700` that is not a link, and a path that fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SocketPlace { folder: PathBuf, socket: PathBuf }
impl SocketPlace {
    /// `folder` (`<temp>/childhood-commander` in the app) and the build's socket (`RELEASE_SOCKET` or
    /// `DEVELOPMENT_SOCKET`). In this order: the path over `SOCKET_PATH_LIMIT` bytes → `TooLong`, nothing made; a
    /// missing folder made with mode `0700` (`DirBuilder::mode`, not recursive: its parent must exist); then, looked
    /// at without following it, a link → `Link`, not a folder → `NotAFolder`, an owner but `effective_uid()` →
    /// `NotOurs`, a mode but `0o700` (of `0o777`) → `NotPrivate`.
    pub(crate) fn of(folder: &Path, build: Build) -> Result<SocketPlace, SocketError>;
    pub(crate) fn socket(&self) -> &Path;
}

// app/tauri/src/control.rs
/// Serves one accepted connection until it ends; it runs on the thread `commander-agent`.
pub(crate) type Serve = Arc<dyn Fn(UnixStream) + Send + Sync>;

/// The listener while it runs: the place, the flag, the open connection and the accepting thread.
pub(crate) struct AgentControl { /* place: SocketPlace, stopping: Arc<AtomicBool>,
                                    open: Arc<Mutex<Option<UnixStream>>>, accepting: JoinHandle<()> */ }
impl AgentControl {
    /// `prepare`, `bind`, then the thread `commander-control` accepts. A connection while none is open: a clone of it
    /// kept in `open`, `serve` run on a new thread `commander-agent`, `open` emptied when `serve` returns. A
    /// connection while one is open: `another_agent()` written to it, then shut both ways and dropped. An error of
    /// `accept` ends nothing: the next one is taken. A thread that cannot start: the listener closed, the socket
    /// removed, `Io`.
    pub(crate) fn start(place: SocketPlace, serve: Serve) -> Result<AgentControl, SocketError>;
    /// Shuts the open connection both ways (its session's next read ends); `false` when none is open.
    pub(crate) fn disconnect(&self) -> bool;
    /// The flag set, the open connection shut both ways, one connection of its own made to wake `accept`, the thread
    /// `commander-control` joined, the socket removed (`remove`). The thread `commander-agent` is not joined: it ends
    /// by its shut stream, and a wait of its session by the engine's `AgentDisconnected` (03/02 sends it).
    pub(crate) fn stop(self);
}
```

- **The order of a start**: `SocketPlace::of` → `prepare` → `bind` → the thread. Between the look and the bind
  another program may put something at the path: `bind` then fails with `EADDRINUSE` (`Io`), and nothing is removed.
- **The second connection's line** is written with a write timeout of 1 s, so an agent that reads nothing never holds
  the accepting thread; a write that fails is not told.
- **`clippy.toml`** gains, beside `disallowed-methods`:

  ```toml
  # No port, not even the loopback one: the app's only listener is a Unix domain socket (docs/restrictions/privacy.md).
  disallowed-types = [
    { path = "std::net::TcpListener", reason = "no port, not even the loopback one (docs/restrictions/privacy.md)" },
    { path = "std::net::TcpStream", reason = "no port, not even the loopback one (docs/restrictions/privacy.md)" },
    { path = "std::net::UdpSocket", reason = "no port, not even the loopback one (docs/restrictions/privacy.md)" },
  ]
  ```

- **`DELETION_POINT_ALLOWLIST`** gains `['app/tauri/src/control/socket.rs', 1]`, in its sorted place.

## Tests

`app/tauri/src/control/tests.rs`, each in a `FixtureTree` of its own whose folder for the socket is a short name
(`c`), so the path stays under the limit. Negative:

- `no_socket_exists_while_control_is_off` (nothing at the place before `start`, nor after `stop`)
- `a_second_connection_gets_its_error_and_is_closed` (the first held open by a `serve` that reads to its end; the
  second reads exactly `another_agent()`, then the end of its stream; the first is still served)
- `a_path_that_is_not_a_socket_is_never_removed` (a file and a folder at `dev.sock`: `NotASocket`, each left with its
  contents)
- `a_socket_of_a_live_app_is_left_alone` (a `UnixListener` of the test at the path: `AnotherApp`, the test's listener
  still accepts)
- `a_folder_not_0700_is_refused` (`0755`: `NotPrivate`, its mode unchanged)
- `a_folder_that_is_a_link_is_refused` (a link to a `0700` folder: `Link`)
- `a_path_over_103_bytes_is_refused` (`TooLong`, no folder made)
- `stop_leaves_a_file_put_at_the_path_alone` (the socket replaced by a file before `stop`: the file stays)

Positive:

- `a_stale_socket_is_replaced` (a listener bound and dropped leaves a socket that refuses: `start` binds anew)
- `the_socket_is_0600_in_a_0700_folder` (a missing folder made `0700`; the socket `0600`, a socket by its file type)
- `a_connection_is_served_on_its_own_thread` (`serve` reads a line and writes it back; its thread is named
  `commander-agent`)
- `disconnect_shuts_the_open_connection` (the client reads the end of its stream; `disconnect` with none open is
  `false`)
- `a_new_connection_is_served_after_the_last_one_ended`
- `stop_removes_the_socket_and_ends_the_listener`

`scripts/check-crate-deps.test.ts`, `describe('findDeletionPointViolations')`, negative: `refuses a second expect in
the socket of the agent control`; positive: `allows the one removal of the agent control's socket`.

## Checks

- `cargo nextest run -p commander-app control`, `cargo nextest run -p commander-control`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`, `npm run test:scripts`, `npm run check:deny`, `npm run check:machete`
- **The ban proved**: a line `let _ = std::net::TcpListener::bind("127.0.0.1:0");` added for a moment to
  `app/tauri/src/control.rs`, `cargo clippy -p commander-app --locked -- -D warnings` refuses it with
  `clippy::disallowed_types`, the line removed; the refusal's text goes into the step's notes.
- Nothing was made in the real temporary folder by the tests: `ls "$(getconf DARWIN_USER_TEMP_DIR)childhood-commander"`
  answers "No such file or directory" when no copy of the app has ever let an agent in.

## Docs

- `docs/restrictions/deletion-safety.md`, "One single deletion point": the socket's removal
  (`app/tauri/src/control/socket.rs`, one call), as the settings file's and the atomic write's: only a socket of this
  user at our own place.
- `docs/restrictions/privacy.md`, "The network only for what the user set up", "Enforced by": `clippy.toml`'s
  `disallowed-types` refuses `std::net`'s listener, stream and datagram socket in every crate of the workspace.
- `docs/architecture/README.md`: the threads `commander-control` (accepts) and `commander-agent` (one session), where
  the shell's threads are listed; the socket's place in the user's temporary folder (not the data folder: the
  104 bytes of a socket's path).
- `docs/testing.md`, "Where things live": the connection's tests (`app/tauri/src/control/tests.rs`) bind only in a
  `FixtureTree`.

## Commit

`feat(app): the socket an agent connects to, off until the user turns it on`

## Pre-flight

- **Nothing calls `AgentControl` outside its tests until 03/02.** So that the step passes `-D warnings` without dead
  code, `lib.rs` declares the module with `#[cfg_attr(not(test), expect(dead_code, reason = "the Help menu's switch
  of 03/02 starts it"))] mod control;`; 03/02 removes the attribute (gap 5). Ruling C10 allows it only because no
  smaller live use exists: the first caller of `start` is the command `set_agent_control`, which is the IPC change
  of 03/02 (bindings, the UI's `ipc`, the keymap, the menu's goldens); managing a switch at `setup` and stopping it
  at the quit would leave `start`, `prepare`, `bind` and `SocketPlace::of` dead all the same.
- The uid of the owner is compared with `commander_macos::effective_uid()`: no new dependency (gap 4).
- `prepare` connects to a socket it finds to tell a live one from a stale one. A live socket of another copy of the
  app sees one connection that opens and closes at once; that copy's session begins and ends (gap 20).
- The accepting thread holds no lock while it runs `serve`; `open` is locked only to set, take or shut the stream.
- `stop` must not wait for `commander-agent`: a session may be inside a wait of up to 60 s, and the quit has 5 s
  (`QUIT`) for everything (gap 7).
- **Both threads catch a panic** (the rule for every worker of the app): the body of `commander-control` and of each
  `commander-agent` runs inside `catch_unwind(AssertUnwindSafe(..))`. A panic in `serve` ends that connection only:
  the session is dropped while unwinding (`agent_disconnected`), `open` is emptied after the catch, the listener goes
  on. A panic of the accepting loop ends it; `stop` still removes the socket. Test, negative:
  `a_panic_in_a_session_ends_only_that_connection` (a `serve` that panics: the next connection is served).
- **No other user's socket, ever** (cross-check, safety): `SocketPlace::of` refuses a folder that is not ours or not
  `0700`, and `prepare` connects to a socket it finds only when its owner is `effective_uid()`; one of another user
  is `NotOurs`, never connected to, never removed. Another user's files cannot be made in a test without the
  administrator: the owner's checks are proved by their branch of a pure function, `owner_check(uid, ours)`, tested
  both ways in `control/tests.rs` (`a_folder_of_another_user_is_refused`, `a_socket_of_another_user_is_not_touched`).
- Between `bind` and the socket's `0600` the socket has the mode the umask gives; its folder is `0700`, so no other
  user can reach it in that moment.

## Notes from the implementation

- **The ban proved**: `let _ = std::net::TcpListener::bind("127.0.0.1:0");` put for a moment in
  `AgentControl::stop`; `cargo clippy -p commander-app --locked -- -D warnings` refused it:
  `error: use of a disallowed type 'std::net::TcpListener'` at `app/tauri/src/control.rs`, with
  `note: no port, not even the loopback one (docs/restrictions/privacy.md)` and
  `note: '-D clippy::disallowed-types' implied by '-D warnings'`. The line was taken out.
- The pure check of an owner is `owner_check(path, uid, ours) -> Result<(), SocketError>`: it takes the path too, so
  its refusal is the `NotOurs { path }` that `SocketPlace::of`, `prepare` and `remove` return. `remove` returns
  `NotASocket` or `NotOurs` for what it leaves; `stop` tells nothing of it.
- `SocketPlace::folder()` reads the folder (the place's test checks it).
- `stop` joins the accepting thread only when its own waking connection is taken: when something else was put at the
  path (`stop_leaves_a_file_put_at_the_path_alone`), the socket cannot be reached by its path any more, so the thread
  stays in its `accept` until the process ends, holding the unreachable listener; nothing at the path is removed.
- **Fix round 1 of the review**: `start` keeps the bound socket's device and inode (`Bound`); `stop` wakes the accept
  and removes the socket only while the path still holds it (`holds`, `remove_bound`), so a socket of another copy
  put there since is never connected to nor removed (`stop_leaves_a_socket_of_another_listener_alone`); its join is
  bounded: the thread's last act is a word on a channel, `stop` waits for it `STOP_WAIT` (2 s) once woken, else only
  looks, and leaves the thread when none came. 16 errors of `accept` in a row (`ACCEPT_ERRORS`) end the listening
  (the controller's ruling: no spin, no sleep) and tell `start`'s `deaf`, whose command calls
  `set_agent_listening(false)`; a panic of the loop tells it too, `stop` never. `turn_on` takes `deaf` and starts
  anew over a listener that ended by itself (`AgentControl::listening`). The loop is `accept` over any iterator of
  connections, so its tests feed it errors (`a_run_of_accept_errors_ends_the_listening_and_tells_it`,
  `accept_errors_below_the_limit_end_nothing`, `a_stopped_listening_tells_nothing`). `prepare`'s and `remove`'s docs
  name their assumptions: a full queue also refuses (ours takes each connection at once), and the look-then-remove
  gap is this user's alone, a link put there removed itself.
- `admit` looks at the flag under the lock of `open`, so `stop` either shuts a connection admitted at the same moment
  or that connection is never served.
- A test that needs the slot of the last session emptied (`served`) connects again until a connection is echoed,
  within `GUARD`: the session's thread empties the slot only after its `serve` returns, which no event tells.
- **The final fix wave**: `SocketPlace::of` also looks at the folder's parent (following it): a parent the group or
  others may write, or a folder whose owner is not its parent's, is `SocketError::SharedParent { path: parent }`,
  "<parent> may be changed by others", and nothing is made; the rule is `commander_control::place::vouched_by_parent`,
  moved from the bridge (03/03) with its tests, so both sides use the one rule. With `TMPDIR=/tmp` the switch is refused
  with that line and stays off. Test, negative: `a_folder_in_a_parent_others_may_write_is_refused_and_not_made`. A
  listening that ends by itself (the errors, a panic) now shuts the agent's open stream before it tells `deaf`
  (`a_listening_ended_by_errors_shuts_the_open_connection_before_it_tells`). When macOS's cleaning of the temporary
  folder removes the socket while on, `stop` cannot wake its thread, which stays until the quit: a known issue ([the
  known issue](../../../known-issues/app-agent-socket-removed-by-the-temp-cleaning.md)).
