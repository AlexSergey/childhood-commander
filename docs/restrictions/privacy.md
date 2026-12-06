# Privacy

A file manager sees every folder the user opens. These rules keep what it sees on the Mac.

## The network only for what the user set up

- **Rule:** the app never goes to the network on its own: no telemetry, no analytics, no crash upload, no update
  check, no remote configuration, fonts or images. It connects only to a place the user set up and opened — a server
  zone such as FTP (idea [Connecting places](../ideas/connections.md)) — only while the user works with it, never in
  the background.
- **Why:** the user's decision of 2026-12-04: "the app does not go to the network by itself, only if the user set it
  up". A file manager sees every folder the user opens; nothing of it leaves the Mac unless the user sends it to a
  place of the user's own.
- **Enforced by:** until the first plan with a server zone, nothing connects at all: no HTTP, TLS, websocket or socket
  crate in the macOS dependency tree (`deny.toml` `[bans]`, by name). That plan replaces the bans with a narrower
  guard: the network crates allowed only in the crate of the remote sources, which connects only to a connection the
  user saved. The window's capability (`app/tauri/capabilities/default.json`) grants only the app's own commands and one permission of Tauri's own,
  `core:window:allow-start-dragging`, for the drag region — no network, no shell, no file system plugin — and the Content Security Policy in `app/tauri/tauri.conf.json` allows no
  remote origin (`default-src 'self'`, `connect-src` only the IPC): the web view itself never connects, whatever the
  core does. The webview's own network is held by the CSP alone: no Rust check can see it.

## No telemetry

- **Rule:** the app counts nothing about its use and keeps no record of what the user opened, beyond what a feature
  the user sees needs (such as the folders shown in the panels when the app is next opened).
- **Why:** paths alone reveal a lot about a person; carried over from the reference project's setup (plan 001), to be
  confirmed by the user.
- **Enforced by:** review; the network rule above leaves nowhere to send it.

## Local data only

- **Rule:** the app's own data (settings, panel state) is stored only in its own folder under
  `~/Library/Application Support/`. Logs never contain file contents.
- **Why:** the user's data stays on the user's Mac, in one place the user can find and remove.
- **Enforced by:** review today; the planned `commander-store` crate is to be the only one that touches the app's data
  folder.
