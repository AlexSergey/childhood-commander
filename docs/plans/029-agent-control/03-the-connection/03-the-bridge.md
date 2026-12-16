# 029/03/03 — The bridge

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** control, app, scripts, docs

An agent starts its tools as a program that speaks MCP on its standard input and output. `commander-control-bridge`
is that program: it connects to the app's socket and copies the bytes both ways until either side ends, nothing more.
With nothing listening it says in one line where to turn it on. It is built before the app's bundle and shipped in it,
beside the app's binary. The design: [`../00-design.md`](../00-design.md), "Turned on by the user, local only, a mark
while connected" (the bridge), "The connection" (the bridge, shipped, an agent's configuration), "Risks" (the bundle,
the temporary folder); decision 6; agent's calls 15 and 16.

**After this step** `npm run build` ships the bridge in `Contents/MacOS`; an agent configured with it reaches a window
whose user has let it in.

## Consumes

- 03/01: `commander_control::place::{SOCKET_FOLDER, RELEASE_SOCKET, DEVELOPMENT_SOCKET}`.
- 03/02: the socket served while the Help menu's switch is on (the bridge's tests do not need it: they bind their own
  listener).
- 01/03: `crates/control/Cargo.toml` with `commander-testing` as its dev dependency; the commit scope `control`
  (gap 11).

## Files

- `crates/control/src/bin/bridge.rs` (new), `crates/control/Cargo.toml` (`[[bin]]`).
- `crates/control/tests/bridge.rs` (new: one file, so no `tests/it/`, as `app/tauri`'s `bindings.rs`).
- `scripts/build-bridge.ts`, `scripts/build-bridge.test.ts` (new).
- `app/tauri/tauri.bundle.conf.json` (new), `app/tauri/tests/config.rs`.
- `package.json` (`build`), `.gitignore` (`app/tauri/binaries/`).
- Docs, below.

## Produces

```toml
# crates/control/Cargo.toml
[[bin]]
name = "commander-control-bridge"
path = "src/bin/bridge.rs"
```

```rust
// crates/control/src/bin/bridge.rs
//! `commander-control-bridge [--development] [--socket <path>]`: relays an agent's standard input and output to the
//! socket of a running Childhood Commander that lets an agent in.

#![forbid(unsafe_code)]

/// Where to connect, from the arguments.
#[derive(Debug, PartialEq, Eq)]
enum Target { Release, Development, Socket(PathBuf) }

/// `[]` → `Release`; `["--development"]` → `Development`; `["--socket", path]` → `Socket(path)`; anything else
/// (an unknown word, `--socket` without a path, two of them) → `Err` with the usage line.
fn target_of(args: impl Iterator<Item = OsString>) -> Result<Target, &'static str>;

/// `Release` and `Development`: `std::env::temp_dir()` joined with `SOCKET_FOLDER` and the build's socket.
fn socket_of(target: Target) -> PathBuf;

/// The socket's folder, looked at without following it, must be a folder (not a link) of mode `0700` (of `0o777`)
/// that its parent vouches for (as built: `commander_control::place::vouched_by_parent`, the app's rule too): else the
/// line names it and nothing is connected, so the bridge never talks to another user's socket.
fn private_folder(socket: &Path) -> Result<(), String>;

/// Copies `from` to `to` in chunks of at most 64 KiB, each written and flushed at once, until `from` ends; then shuts
/// the writing half of `to` where it is a socket.
fn relay(from: impl Read, to: impl Write) -> io::Result<()>;

fn main() -> ExitCode;
```

- **`main`**: the arguments → the path → `private_folder` (refused: one line on the standard error, "Childhood
  Commander's socket is not in a private folder of yours: <folder>.", exit 2) → `UnixStream::connect`. Refused, missing
  or any error of the connection: one line on the standard error, exit 2: `Childhood Commander does not let an agent in
  now. Turn it on in its Help menu: Let an agent control this window. Looked at <path>.` (one line; gap 12). Bad
  arguments: `usage: commander-control-bridge [--development] [--socket <path>]`, exit 64. Connected: a thread relays
  the standard input to the socket, the main thread the socket to the standard output; when the socket's side ends (the
  app closed or the session ended) `main` returns exit 0 at once, whatever the other thread is doing; when the standard
  input ends, its writing half is shut, and the bridge ends when the app closes the connection. An error of a write to
  the standard output (the agent gone): exit 0. As built (the final fix wave): a relay from the socket that fails exits
  2 with "The connection to Childhood Commander broke: <error>.", and a thread that cannot start exits 2 with "The
  bridge cannot start its thread." (no panic).
- It reads no environment variable but the temporary folder's (`TMPDIR`, through `std::env::temp_dir`), writes no
  file, starts no program, opens no port.
- No line is held whole: the 1 MiB rule of a message is the app's (02/01).

```jsonc
// app/tauri/tauri.bundle.conf.json: merged over tauri.conf.json by `tauri build --config` alone
{ "bundle": { "externalBin": ["binaries/commander-control-bridge"] } }
```

```ts
// scripts/build-bridge.ts: `node scripts/build-bridge.ts`, run by `npm run build` before `tauri build`.
/** The host's triple from the output of `rustc -vV` (its `host: ` line); `null` without one. */
export const hostTriple = (rustcVersion: string): null | string;
/** `app/tauri/binaries/commander-control-bridge-<triple>` under `root`, the name Tauri's `externalBin` looks for. */
export const bridgeTarget = (root: string, triple: string): string;
```

- **Its run** (`import.meta.main`): `rustc -vV` → the triple (none: one line on stderr, exit 1);
  `cargo build --release --locked -p commander-control --bin commander-control-bridge` (its status passed on);
  `target/release/commander-control-bridge` copied to `bridgeTarget(root, triple)` (the folder made), mode `0755`.
  It writes nothing else.
- **`package.json`**: `"build": "RUSTFLAGS=\"--remap-path-prefix=$HOME=~\" node scripts/build-bridge.ts &&
  RUSTFLAGS=\"--remap-path-prefix=$HOME=~\" tauri build --config app/tauri/tauri.bundle.conf.json -- --locked"`: the
  bridge carries none of the build machine's paths either, and both builds share one `RUSTFLAGS`, so one cache.
- **`.gitignore`**: `app/tauri/binaries/` under `# Tauri`.
- **Tauri** puts the binary beside the app's in `Contents/MacOS` under the name `commander-control-bridge` and signs it
  with the app (the design's risk: seen first in 06/03's release build; if not, `bundle.macOS.files` is the way round,
  written in this step's notes).

## Tests

`crates/control/src/bin/bridge.rs`, `#[cfg(test)] mod tests`. Negative: `an_unknown_argument_is_refused`,
`socket_without_a_path_is_refused`, `two_targets_are_refused`. Positive: `no_argument_is_the_release_socket`,
`development_is_the_development_socket`, `socket_names_its_path`, `relay_flushes_each_chunk_as_it_comes`.

`crates/control/tests/bridge.rs`: the built binary (`env!("CARGO_BIN_EXE_commander-control-bridge")`) on a listener of
the test in a `FixtureTree`, its socket's folder made `0700` unless the test says otherwise; every wait for the child's
end or a line by a channel's `recv_timeout(GUARD)`, the child killed when it comes. Negative:

- `the_bridge_says_where_to_turn_control_on_when_it_is_off` (no socket: exit 2, the one line naming the path)
- `the_bridge_says_so_for_a_stale_socket` (a socket that refuses: exit 2)
- `the_bridge_ends_when_the_app_closes` (the listener accepts and drops the stream: exit 0)
- `a_second_agent_reads_its_error_line_and_ends` (the listener writes `another_agent()` and closes: the line on the
  standard output, exit 0)
- `bad_arguments_exit_with_the_usage` (exit 64)
- `the_bridge_never_connects_through_a_folder_open_to_others` (the test's listener in a folder of mode `0755`: exit 2,
  the line names the folder; then the listener, made non-blocking, has no connection waiting: `WouldBlock`)
- `the_bridge_never_follows_a_linked_folder` (the socket's folder a link to a `0700` folder holding a listener: exit
  2, no connection)

Positive:

- `the_bridge_relays_both_ways_line_by_line` (two lines written one after the other, each answered before the next)
- `the_bridge_finds_the_apps_socket_in_the_temporary_folder` (the child given `TMPDIR` of the test's folder and
  `--development`; the test listens at `<folder>/childhood-commander/dev.sock` by the constants of `place.rs`)
- `the_end_of_the_standard_input_shuts_the_writing_half` (the listener reads the end of its stream)

`scripts/build-bridge.test.ts`, `describe('build-bridge')`. Negative: `no host line is no triple`. Positive: `names
the binary with the host's triple` (`app/tauri/binaries/commander-control-bridge-aarch64-apple-darwin`), `reads the
host line among the others`.

`app/tauri/tests/config.rs`, negative: `the_base_config_ships_no_external_binary` (`tauri.conf.json` has no
`externalBin`, so `cargo build` and the tests never need the bridge); positive:
`the_bundle_overlay_ships_the_bridge` (`tauri.bundle.conf.json` names `binaries/commander-control-bridge` and nothing
else).

## Checks

- `cargo nextest run -p commander-control -p commander-app`, `node --test scripts/build-bridge.test.ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`,
  `npm run check:crate-deps` (the bin's root forbids unsafe code), `npm run check:machete`, `npm run knip`
- `npm run test:cov:rust`: the bridge's lines are counted through its tests; if `cargo llvm-cov` does not count a
  binary run by a test, `crates/control/src/bin/bridge.rs` joins the `--ignore-filename-regex` of `test:cov:rust`,
  as `app/tauri/src/main.rs`, and the step says so in its notes
- `node scripts/build-bridge.ts` once, in the worktree (its own `target/`, ruling C5): the file
  `app/tauri/binaries/commander-control-bridge-<triple>` exists, runs, and `git status` does not list it. No
  `npm run build` of the bundle here: that is 06/03's, with the user.
- `strings app/tauri/binaries/commander-control-bridge-* | grep -c "$HOME"` is 0

## Docs

- `docs/dependencies.md`: the binary `commander-control-bridge` of `commander-control` (the standard library alone),
  shipped in the bundle; `scripts/build-bridge.ts` where the repository's scripts are listed.
- `docs/testing.md`: the line of an agent's configuration: a tool server started as a program, the program
  `/Applications/Childhood Commander.app/Contents/MacOS/commander-control-bridge`, no argument; for a development
  build `<repository>/target/debug/commander-control-bridge --development`; an agent started with another `TMPDIR`
  than the app's finds no socket, and `--socket <path>` is the way round. The bridge's tests in "Where things live".
- `docs/deferred/signing-and-notarization.md`, "What doing it needs": a second binary in the bundle, signed and
  notarized with the app.
- `docs/architecture/README.md`: the bridge in the picture of the layers (agent, the bridge, the socket, the app).

## Commit

`feat(control): the bridge an agent starts, shipped in the app's bundle`

## Pre-flight

- tauri-build's build script copies an `externalBin` and fails when it is missing: that is why it is named only by
  the overlay, which only `npm run build` gives; `npm run dev`, `cargo build` and every test go without it.
- The bin uses the three names of `commander_control::place` and nothing else of the crate: at run time it is the
  standard library alone (gap 3).
- `main` returns `ExitCode`; no `unwrap`, `expect`, `panic!` or `println!`: the lines go through `writeln!` to the
  standard error, a failure of that write ignored.
- **Never another user's socket** (cross-check, safety): the app binds only in a folder of its user of mode `0700`
  that its parent vouches for (03/01), and the bridge connects only through such a folder (`private_folder`), for
  `--socket` too; both sides use the one rule, `vouched_by_parent`. An agent
  started with a `TMPDIR` that points at a shared folder (`/tmp`) finds no private folder and says so; it never
  hands its messages to a socket someone else made there.

## Notes from the implementation

- **The bridge's own read of the socket has no limit, by design.** An agent's session may sit idle for a long time; the
  limits of a session are the app's (02/01). If the app hangs without closing the connection, the bridge waits with it.
- A socket's folder that is missing, and a `--socket` path that is not absolute, are refused without connecting
  (`private_folder`); a missing folder says where to turn the interface on, as a refused connection does.
- An existing folder is looked at twice, by the check and by the connection. That is safe because the check asks the
  owner, not only the mode: the folder must have the owner of its parent and the parent must not be writable by the
  group or others (std has no uid of its own to compare). Only that owner (this user) or the administrator can then
  rename the folder, change its mode or put a socket in it, and `/tmp`, owned by the administrator and open to all,
  vouches for nothing: an agent started with `TMPDIR=/tmp` is refused. Since the final fix wave the app's side
  (03/01) applies the same rule, `commander_control::place::vouched_by_parent` (moved from the bridge with its tests),
  besides its own checks of the owner (`effective_uid()`), the mode and the link in `SocketPlace::of`: both sides use
  the one rule, and with `TMPDIR=/tmp` the switch is refused too.
- `cargo llvm-cov` counts the bridge's lines through its tests, so `test:cov:rust` needed no change. Whether Tauri
  places the binary in `Contents/MacOS` is 06/03's to see.
- `scripts/build-bridge.ts` copies from `target/release` of the repository: a `CARGO_TARGET_DIR` elsewhere is not
  followed.
