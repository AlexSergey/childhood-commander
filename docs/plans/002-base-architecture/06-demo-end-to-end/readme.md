# 002/06 — Demo module, end to end

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** testing, modules, system, app,
ui, e2e

The whole path on a made-up module: key press → UI → command → engine → module → events → UI, drawn by the modern
kit — in the app, in the UI's e2e on a mocked core, and in the core's e2e without a window. On the way: the module
harness, `commander-module-demo`, the first system adapters, and the shell's composition root and commands. The
design: [`../00-design.md`](../00-design.md), "The module kit", "Zones", "Ports", "Events and commands"; the
acceptance of plan 002.

Depends on plans 01–05.

## Steps

| #   | Step                                                                   | Status      | Consumes            |
| --- | ---------------------------------------------------------------------- | ----------- | ------------------- |
| 01  | [The module harness](./01-module-harness.md)                           | ✔️ done | 01, 02/01, 04/01    |
| 02  | [The demo module](./02-demo-module.md)                                 | ✔️ done | 06/01               |
| 03  | [The system adapters](./03-system-adapters.md)                         | ✔️ done | 01                  |
| 04  | [The composition root and the event channel](./04-composition-root.md) | ✔️ done | 02–04, 06/02, 06/03 |
| 05  | [The commands](./05-commands.md)                                       | ✔️ done | 06/04, 05/01        |
| 06  | [The UI end to end](./06-ui-end-to-end.md)                             | ✔️ done | 06/05, 05           |
| 07  | [The core end to end](./07-core-end-to-end.md)                         | ✔️ done | 06/02–06/04         |

## Agent's calls (to check)

1. **`commander-system` is created now, small**: `SystemClock`, a read-only `LocalFolderSource` (names, kinds, sizes;
   links listed, never followed) and `StartupDiskZones` (the startup disk only, its name from the `/Volumes` entry
   that links to `/`, no free space). Plan 003 adds the mounted volumes, the free space and the system's volume
   events. The acceptance needs a real folder in the app, and the system's adapters belong in this crate.
2. **`commander-macos` is not created**: nothing in plan 002 needs `unsafe`. The free space (`statfs`) and the volume
   events come with plan 003, which creates it if a call needs it.
3. **`commander-operations` is not created**: the demo requests nothing, and the single deletion point is plan 005's.
   The app wires `NoOperations`, an adapter in `app/tauri` that answers `OperationError::Unavailable`, recorded in
   [`../../../hacks/README.md`](../../../hacks/README.md) until plan 005. The crate guard still gets the crate's row
   (plan 07).
4. **The demo action is `demo.peek` on F2**: on a folder under the cursor it shows a `List` of the folder's entries,
   each item `demo.peek.item` with the name (and the size of a file); on a file it shows a `Text`
   (`demo.peek.not-a-folder`). It requests nothing.
5. **The demo module is registered in debug builds only** (`#[cfg(debug_assertions)]`) but linked into every build,
   since Cargo has no build-profile dependencies; recorded in the hacks.
6. **One `#[tauri::command]` per engine command**, all `async` (off the main thread), each one line into the engine;
   a test reads `generate_handler!`, `build.rs`'s `COMMANDS`, the capability and the UI's `COMMANDS` and refuses any
   difference.
7. **One event thread for the whole app** (`commander-events`): a new `subscribe` replaces the channel (a reloaded
   page), a refused send drops it.
8. **A development build reads the real home folder**, read only: plan 002 writes nothing to the user's files, and
   the sandbox of plan 004 comes before the first plan that writes.
9. **The core e2e's golden file is a plain-text event log** (`fixtures/golden/demo-peek.txt`), one line per event in
   a stable form (entries by name, recorded only after both start listings are ready: pre-flight ruling F3), so a diff
   reads like the flow it proves.
10. **Screenshots live in `e2e/screenshots/<spec>/<theme>/`**, not the design's `e2e/screenshots/<theme>/`: the
    existing `snapshotPathTemplate` puts the spec first (pre-flight ruling F15f); the smoke spec, which draws no theme
    of its own, keeps its images directly in `e2e/screenshots/smoke.spec.ts/`. As built:
    `e2e/screenshots/demo.spec.ts/modern/`; to be recorded in the conclusions.

## Conclusions

Built 2026-12-04: the demo module runs from a key press to a view drawn by the modern kit, through the engine, in the
app and in both e2e suites.

**Built**

- The module harness; the demo module (`demo.peek` on F2); `commander-system` (`SystemClock`, `LocalFolderSource`,
  `StartupDiskZones`); the composition root with injected `Paths` and the event channel; the 14 commands; the UI e2e on
  a mocked core (24 Playwright tests, screenshots of the modern theme) and the core e2e against golden files (7 tests).

**Decided**

- `ModuleError::Source`: a module passes a port failure through and the engine words it with `core.source.*`, so no raw
  error code reaches the user.
- The harness applies the engine's rules: texts, navigation, and since the final review the operations' `check_listed`
  and the action's `Applies`.
- The system paths are injected (`Paths`), so no test reads the real home, `/Volumes` or the data folder. The operations
  port is a stand-in (`NoOperations`) that refuses everything until plan 005 ([hacks](../../../hacks/README.md)).

**Left for later**

- A name that is not valid UTF-8 gets a lossy name and a wrong path ([known
  issue](../../../known-issues/system-non-utf8-names.md), plan 005).
- A test tying the UI's argument names to the Rust parameters
  ([deferred](../../../deferred/ipc-argument-names-test.md)).
