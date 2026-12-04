# Architecture

The crates, the layers and the data. The architecture follows the reference project's (the user's decision of
2026-12-04): a core with no IO, everything outside it behind ports, adapters injected by a thin shell, a typed IPC to
the interface. Plan [001](../plans/001-repository-setup/readme.md) built the skeleton; the base architecture plan
designs the rest and updates this page.

## Layers

```
app/ui (React)  ──typed IPC (generated types)──▶  app/tauri: commands, the composition root
      ▲                                                  │
      └───────────── events (one channel) ───────────────┤
                                                         ▼
                                           commander-engine: one operation at a time,
                                           the operations' queue, settings in memory
                                                         │
                    ┌────────────────────────────────────┼──────────────────────────────┐
                    ▼                                    ▼                              ▼
          ports of the core (traits)            modules/* (one crate per        commander-store: the app's
          in commander-core                     feature)                        own files (settings, history)
                    │
                    ▼
          OS adapters: commander-macos (the only unsafe code), commander-system
```

- **The engine depends on the core alone**: everything it needs from outside is a port (a trait) in `commander-core`,
  implemented in another crate and injected by the app.
- **Events, not polling**: the engine streams typed events to the UI through one channel.
- **No async runtime in the core**: `std::thread` and `std::sync::mpsc`; Tauri's runtime stays in the shell.
- Only the crates marked "built" exist today; the others keep their row so the dependency guard and the plans agree on
  where code goes.

## Crates

| Crate                   | Folder           | Status  | Responsibility                                                             | May depend on |
| ----------------------- | ---------------- | ------- | -------------------------------------------------------------------------- | ------------- |
| `commander-core`        | `crates/core`    | built   | domain types (`AppInfo`, `Entry`, the panel's order), ports, events; no IO | —             |
| `commander-macos`       | `crates/macos`   | planned | the only crate with `unsafe` (in `mod ffi`): the macOS calls               | core          |
| `commander-system`      | `crates/system`  | planned | the safe adapters of the system: folders, volumes, the clock, commands     | core, macos   |
| `commander-store`       | `crates/store`   | planned | the only crate that touches the app's data folder: settings, history       | core          |
| `commander-engine`      | `crates/engine`  | planned | one operation at a time, the event bus, settings in memory                 | core          |
| `commander-module-<id>` | `modules/<id>`   | planned | one feature; never knows another module                                    | core          |
| `commander-testing`     | `crates/testing` | built   | fixture trees in temporary folders and their reports (dev only)            | core          |
| `commander-e2e`         | `crates/e2e`     | built   | end-to-end and golden tests of the core (tests only)                       | anything      |
| `commander-app`         | `app/tauri`      | built   | the composition root: adapters, commands, the event channel                | anything      |

The "May depend on" column lists normal dependencies; `commander-testing` is allowed as a dev-dependency of any crate,
and a module never depends on another module. The column is the constant `TABLE` (and `MODULE_ALLOWED`) of
[`scripts/check-crate-deps.ts`](../../scripts/check-crate-deps.ts), which reads `cargo metadata` and fails on any edge
outside it and on a crate that is not in it (`npm run check:crate-deps`, in the pre-push hook and CI). The guard also
fails on a crate root without `#![forbid(unsafe_code)]` (every crate but `commander-macos`), on a module that reaches
`std::process` or `std::env` or has a build script, and on code of `crates/` or `modules/` that starts a program by
its bare name.

Rules of the layout:

- The core crates know nothing about Tauri; the shell knows nothing about the core's internals.
- Only one place deletes a file: the single deletion point of the file operations, enforced by Clippy's
  `disallowed-methods` (`clippy.toml`; [`../restrictions/deletion-safety.md`](../restrictions/deletion-safety.md)).
  Until that plan, no code may delete.
- The home folder is looked up once, in the app's setup (`clippy.toml`); everything else gets its roots injected, so a
  test never reaches the real home.

## IPC

- Every command is a `#[tauri::command]` in `app/tauri/src/` and is listed in `app/tauri/build.rs` (`COMMANDS`) and
  granted in `app/tauri/capabilities/default.json`; nothing else is granted: no network, no shell, no file system.
- The types the IPC carries are generated from the core's Rust types with `ts-rs` into
  `app/ui/src/ipc/bindings.generated.ts` by `app/tauri/tests/bindings.rs` (`UPDATE_BINDINGS=1` rewrites it).
- Today: one command, `app_info`, returning `AppInfo`.

## UI

- `app/ui/src/ipc/` is the only module that calls the Tauri API (ESLint `no-restricted-imports`); it spells every
  command's Rust name once (`COMMANDS`) and types every call; `ipc/mock.ts` replaces the core in unit tests,
  `e2e/core-mock.ts` in the browser.
- Components are small and presentational; the core does the work, the UI renders it.
- The window's Content Security Policy (`app/tauri/tauri.conf.json`) allows no remote origin; `vite preview` serves
  the built page with the same policy, so a breach fails the e2e tests.
