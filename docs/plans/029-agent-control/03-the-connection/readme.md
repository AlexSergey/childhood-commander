# 029/03 — The connection

**Status:** 🔨 in progress, waiting for the user's look · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** app,
control, core, engine, ui, scripts, docs

An agent reaches the running app: a Unix domain socket of the user's own, made only while the user has turned it on in
the Help menu for this launch, and a small program in the app's bundle that an agent starts and that relays its lines
to that socket. First the socket and its listener, tested on a temporary folder; then the switch in the Help menu and
the commands behind it; last the bridge and how it is shipped. The design: [`../00-design.md`](../00-design.md),
"Turned on by the user, local only, a mark while connected", "The connection", "Limits"; decisions 6 and 9; agent's
calls 6, 7, 13 to 16, 35 and 38.

**Depends on:** 02 (`Session`, `serve`, the protocol's lines), and through it 01 (`AgentPlace`, the engine's session,
`CommandError::{ControlOff, ControlUnavailable, NoAgent, AgentConnected}`).

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The socket](./01-the-socket.md) | ✔️ done | 01/01, 01/03, 02/01 |
| 02 | [The switch](./02-the-switch.md) | ✔️ done | 03/01, 01/01, 01/02, 02/01, 02/03 |
| 03 | [The bridge](./03-the-bridge.md) | ✔️ done | 03/01, 03/02, 01/03 |

Strictly in this order, one commit each.

## What holds in every step

- **Never the real places.** No test binds in the real temporary folder's `childhood-commander`, reads the real data
  folder or starts the app (ruling C1): every socket of a test lies in a `FixtureTree` of its own. No test opens a
  port.
- **No network.** Only `std::os::unix::net`; no port, no loopback address, no crate of the network: `deny.toml`'s bans
  stay as they are, and `clippy.toml` refuses `std::net`'s listener, stream and datagram socket from 03/01 on.
- **Off unless the user says so.** Nothing listens at a start; nothing of the switch is stored.
- **One removal.** The socket is the only file this plan removes, in one function of
  `app/tauri/src/control/socket.rs`, its row of `DELETION_POINT_ALLOWLIST` 1: only a socket, of this user, at our own
  place.
- **No sleeps.** A test waits on a stream's read with a timeout of `GUARD`, on an event or on a thread's end, never on
  the clock.

## Conclusions

Built in three commits (`b537b4c7`, `9679e16d`, `89588789`) and three fix rounds (`7caa7a89`, `992f4cc7`,
`aa623e05`).

- **The socket** is a Unix domain socket, `0600` in a `0700` folder of the user's temporary folder; no port
  (`clippy.toml` bans `std::net`'s sockets, proved by a refused build). Its tests bind only in fixture trees.
- **The switch** is the Help menu's item for one launch, never stored; Disconnect ends a session at once and the quit
  turns the switch off. A run of 16 `accept` errors ends the listening (agent's call 63).
- **The bridge** is a binary of the standard library alone, built by `scripts/build-bridge.ts` and shipped in the
  bundle by `npm run build`; whether Tauri places and signs it in `Contents/MacOS` is seen in 06/03.
- Fixed by review: `stop` joins within 2 s and acts only on its own socket (device and inode); the bridge connects only
  through a folder its parent vouches for. The final fix wave gave the app the same rule (`vouched_by_parent`, agent's
  call 71: with `TMPDIR=/tmp` the switch is refused) and shut the agent's stream when a listening ends by itself.
- Lives with: macOS's cleaning of the temporary folder may remove a long-unused socket
  ([`known-issues`](../../../known-issues/app-agent-socket-removed-by-the-temp-cleaning.md)).
