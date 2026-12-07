# 004/03 — Sandbox mode of the app

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** app, core, operations, ui, scripts,
docs

The app's three ways of reaching the disk, chosen once at the start: a release build on the real disk, a development
build in a dry run (checked, logged, nothing done) and a development build inside a sandbox named by
`COMMANDER_SANDBOX`. The composition becomes the app's public API (`compose`, `Paths`, `Host`, `Mode`, `Composition`,
`module_ids`) so the sandboxes' runner of plan 04 drives the same code the app runs; a debug build under the release
identifier refuses to start; the build's mode reaches the UI through `AppInfo.build`, and every kit draws the banner
"Sandbox · <path>" or "Development build · nothing is written outside a sandbox";
`npm run dev:sandbox -- <feature|path>` starts the app inside a sandbox. The design:
[`../00-design.md`](../00-design.md), "Sandbox mode of the app", "Implementation" ("The app", "The build in the IPC",
"Scripts", "The banner", "Repository"); agent's calls 9, 11, 13, 14, 15 and 20 of the design; review focus 1, 3, 6 and 7
of [`../readme.md`](../readme.md).

Depends on plan 01 (`SandboxMarker`, the case files `panels` and `demo`, `npm run sandbox`) and plan 02
(`SandboxRoot`, `SandboxError`, `Reach`, `DryRun` with its `log_stopped`, `RunId`, `JsonlRunLog`, `GuardedOperations`,
`OperationError::Refused`, `OperationReport.dry_run` and the refusal texts).

## Steps

| #   | Step                                                                                 | Status      | Consumes                |
| --- | ------------------------------------------------------------------------------------ | ----------- | ----------------------- |
| 01  | [The modes, the public composition and the setup](./01-modes-and-the-composition.md) | ✔️ done     | plan 01/01, plan 02     |
| 02  | [The build's mode in the IPC](./02-the-build-in-the-ipc.md)                          | ✔️ done     | 03/01                   |
| 03  | [The banner](./03-the-banner.md)                                                     | ✔️ done     | 03/02                   |
| 04  | [`npm run dev:sandbox` and the look at the app](./04-dev-sandbox.md)                 | ✅ approved | 03/01–03/03, plan 01/03 |

In this order: each step reads what the one before produced. Step 02 is the plan's one IPC change; it does the whole
change in its commit.

## Agent's calls (to check)

1. **The choice becomes a composition in `compose.rs`, not in `setup`**: `compose_choice(choice, places, host)` maps
   a `Choice` to its `Paths` and `Mode` and composes it, so "a refused sandbox never falls back to the dry run" and
   "a debug build cannot compose the release mode" are unit tests; `setup` only checks the identity, reads the
   variable and manages what `compose_choice` returns (03/01).
2. **`Composition.build` arrives with `BuildMode`, in step 02**, not in step 01 as the design's listing of `compose.rs`
   suggests: `BuildMode` is the core's IPC type and comes with the IPC change; step 01's `Composition` holds
   `engine` and `operations` only.
3. **The development data folder of a dry run is Tauri's `app_data_dir()`**, which is already the development
   identifier's (`io.github.alexsergey.childhood-commander.dev`) under `npm run dev`; the identity check makes sure no
   debug build reaches the release identifier's folder.
4. **The dry run's log folder is passed in as `Places.dev_runs: Option<PathBuf>`**: `setup` gives
   `<repository>/NO_COMMIT/dev-runs` from `CARGO_MANIFEST_DIR` in a debug build and `None` in a release build, so
   the path of the build machine is never compiled into a release binary and the tests give a temporary folder.
5. **The docs a step makes true are written in that step** (ruling R6): the architecture's "Development builds and
   sandboxes" (owned by 03/01, grown by 03/02–03/04), the rule "A development build writes only inside a sandbox" of
   `restrictions/deletion-safety.md`, the dry run's log in `restrictions/privacy.md`, and the hack's **What** and
   **Where** with the architecture's "No file operations yet" (03/01, ruling R3); plan 04's last step only checks
   and completes.
6. **The banner is a grid row of its own** (`banner`, `auto`) between the title strip and the panels, drawn only when
   the banner is not null, so no existing screenshot changes (03/03).
7. **`dev-sandbox.ts` runs `npm run dev` with the variable set**, not `tauri dev` itself, so the development config
   is named in one place (`package.json`'s `dev`); `resolveSandbox` takes the whole argument list (two arguments are
   refused by the pure part) and a probe `{ isFile, isFolder }`, and a relative path is resolved against the
   repository's root, where npm runs every script (03/04).
8. **The checkpoint may run without the user**, as plans 003 and 008 did when the user asked for it: the agent starts
   the app in a sandbox and in the dry run, writes what it saw into the step's notes and lists the user's look as
   pending in the global plan's conclusions (03/04).

## Conclusions

Not built yet.

## Conclusions

Built in 4 steps, 5 commits (step 01 with its review's fix), on `feat/004-sandbox`. The checkpoint of step 04 ran
without the window: its look at the app is pending ([the global plan](../readme.md), "Conclusions").

- **Built**: the three modes chosen once in the setup (`app/tauri/src/mode.rs`): a release build on the real disk, a
  development build in a dry run, a development build inside the sandbox named by `COMMANDER_SANDBOX`; the public
  composition (`compose`, `Paths`, `Host`, `Mode`, `Composition`, `module_ids`) with `compose_choice`, so a refused
  sandbox never falls back to the dry run and a debug build cannot compose the release mode; the identity check (a
  debug build under the released app's identifier refuses to start); `AppInfo.build` (`BuildMode`) through the IPC;
  the banner "Sandbox · <path>" or "Development build · nothing is written outside a sandbox", worded in `logic/`
  (`useBuildBanner`) and drawn by every kit as a grid row of its own, with four new screenshots
  (`banner-dry-run`, `banner-sandbox`, in WebKit and Chromium) and no existing one changed;
  `npm run dev:sandbox -- <feature|path>` (`scripts/dev-sandbox.ts`).
- **Decided**: `open_data_folder` went (unused once `compose_choice` opens the data folder), and a dry run without
  its log has one wording (step 01's notes); the dry run's log folder is the canonical repository's
  `NO_COMMIT/dev-runs`, as plan 02's log asks.
- **Parked**: the banner reads the caption's size and line height but not its weight and tracking; the test of
  `dev-sandbox.ts` asserts the kind of a refusal, not its text; that a sandbox's panels browse the rest of the disk
  read only follows from the composition, with no test of its own (step 01's notes).
- **Left for later**: nothing deferred.
