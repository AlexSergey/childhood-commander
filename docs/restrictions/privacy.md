# Privacy

A file manager sees every folder the user opens. These rules keep what it sees on the Mac.

## No network

- **Rule:** the app makes no network requests: no telemetry, no analytics, no crash upload, no update check.
- **Why:** carried over from the reference project's setup (plan 001), to be confirmed by the user. **Open question:**
  a file manager may one day want remote connections (a server, a share over the network). The user named FTP as a
  future zone (2026-12-04, plan [002](../plans/002-base-architecture/00-design.md), "Zones"), so this rule will
  change by a decision of its own, with its own plan and its own limits — likely: a connection only to a server the
  user set up, never in the background, still no telemetry; until then, nothing connects.
- **Enforced by:** no HTTP, TLS, websocket or socket crate in the macOS dependency tree (`deny.toml` `[bans]`, by
  name); the window's capability (`app/tauri/capabilities/default.json`) grants only the app's own commands — no
  network, no shell, no file system plugin; the Content Security Policy in `app/tauri/tauri.conf.json` allows no remote
  origin (`default-src 'self'`, `connect-src` only the IPC) and no form target (plan 001). The webview's own network is
  held by the CSP alone: no Rust check can see it.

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
