# Architecture

The crates, the layers and the data, as built by plan [002](../plans/002-base-architecture/readme.md) on the
skeleton of plan [001](../plans/001-repository-setup/readme.md): a core with no IO, everything outside it behind
ports, adapters injected by a thin shell, a typed IPC to an interface that only draws. The design and its decisions:
[`../plans/002-base-architecture/00-design.md`](../plans/002-base-architecture/00-design.md). Plan
[003](../plans/003-base-ui/readme.md) added the volumes and their space, the row window, going up and the modern
kit's window and settings screen ([`../plans/003-base-ui/00-design.md`](../plans/003-base-ui/00-design.md)). Plan
[004](../plans/004-sandbox/readme.md) added the reach of the file operations, the dry run and the sandboxes
("Development builds and sandboxes").

## Layers

```
app/ui (React): ipc → state → logic → kit ← themes/<name>; app/ composes them
      │  ▲
      │  └──────── events (one channel, one `Event` union) ─────────┐
      ▼  typed commands (generated types), `Result<_, Refusal>`     │
app/tauri (commander-app): eighteen one-line commands, the composition root, the event forwarder
      │
      ▼
commander-engine: the module registry, the event bus, the zones and the panels' model, settings in memory,
                  the merged dictionary, one operation at a time
      │  ports (traits of commander-core), injected as `Ports`
      ├────────────────────┬──────────────────┬─────────────────────┬──────────────────────┐
      ▼                    ▼                  ▼                     ▼                      ▼
  Zones, FolderSource    Clock              SettingsStore         Operations             modules/*
  commander-system       commander-system   commander-store       GuardedOperations      one crate each,
  (the startup disk,     (SystemClock)      (settings.json in     (the reach) in front   behind `Module`
  the volumes,                              the data folder)      of a stand-in that
  local folders)                                                  refuses every
                                                                  operation (below)
```

- **The engine depends on the core alone**: everything it needs from outside is a port (a trait) in `commander-core`,
  implemented in another crate and injected by the app: `Engine::new(registry, Ports { zones, clock, operations,
  settings }, EngineConfig { home })`. Tests inject the fakes of `commander-testing`.
- **Events, not polling**: the engine streams typed events to the UI through one channel; a command returns at once.
- **No async runtime in the core**: `std::thread` and `std::sync::mpsc`; Tauri's runtime stays in the shell.
- **The app composes from injected paths**: `compose(Paths { data_folder, home, volumes, startup_root }, Host {
  probe, clock }, Mode)`. The binary builds the real places once in its setup (`Places::macos`); the shell's tests
  pass fixture folders and a fake clock only, so no test reaches the real home or the real data folder.
- **No file operations yet**: `commander-operations` has no executor yet. In every composition the stand-in
  `NoOperations` (`app/tauri/src/adapters.rs`) sits behind `GuardedOperations`, so every operation is checked by the
  reach and then answered `Unavailable`; a dry run is answered by the guard itself
  ([`../hacks/README.md`](../hacks/README.md), "No file operations until plan 005").

## Crates

How to add a module (a feature crate): [`modules.md`](./modules.md).

| Crate                   | Folder              | Status        | Responsibility and API                                                                                                                                                                                                                                                                                                                                                                                                    | May depend on |
| ----------------------- | ------------------- | ------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------- |
| `commander-core`        | `crates/core`       | built         | types, ports and contracts, no IO: ids, `Text` and the core's text catalog, `Locale`, `Dictionary`, zones, `FolderSource`, `PanelView`, `Module`, `Operation`, settings, `Event`, `Refusal`, the sandbox marker                                                                                                                                                                                                           | —             |
| `commander-macos`       | `crates/macos`      | planned       | the only crate with `unsafe` (in `mod ffi`): the macOS calls                                                                                                                                                                                                                                                                                                                                                              | core          |
| `commander-operations`  | `crates/operations` | built in part | how far the operations may reach: `SandboxRoot`, `Reach` (strictly inside a sandbox's `home`), `Admitted`, the dry run (`DryRun`, its JSON-lines log), the `Trash` port with `SandboxTrash` and `RefusingTrash` (the real Trash comes with plan 005), `GuardedOperations` (the operations port that puts every path through the reach before the executor); the executor and the single deletion point come with plan 005 | core, macos   |
| `commander-system`      | `crates/system`     | built         | the safe adapters of the system: `LocalZones` (with `VolumeProbe`, `SystemProbe`, the `notify` watcher), `LocalFolderSource`, `SystemClock`                                                                                                                                                                                                                                                                               | core, macos   |
| `commander-store`       | `crates/store`      | built         | the only crate that touches the app's data folder: `DataFolder`, `FileSettingsStore`                                                                                                                                                                                                                                                                                                                                      | core          |
| `commander-engine`      | `crates/engine`     | built         | `Engine` (one method per command, `subscribe`, `shutdown`), `Registry`, `EventBus`, `Ports`                                                                                                                                                                                                                                                                                                                               | core          |
| `commander-module-<id>` | `modules/<id>`      | built         | one feature behind `Module`; never knows another module (`demo`: development only)                                                                                                                                                                                                                                                                                                                                        | core          |
| `commander-testing`     | `crates/testing`    | built         | fixture trees, `TreeSnapshot`, the fakes of every port, `ModuleHarness` and `check_module` (dev only)                                                                                                                                                                                                                                                                                                                     | core          |
| `commander-sandbox`     | `crates/sandbox`    | built         | development only: the case files, their checks and the generator; a dev-dependency of `commander-e2e` alone                                                                                                                                                                                                                                                                                                               | core          |
| `commander-e2e`         | `crates/e2e`        | built         | end-to-end and golden tests of the core (tests only)                                                                                                                                                                                                                                                                                                                                                                      | anything      |
| `commander-app`         | `app/tauri`         | built         | the composition root: `compose` (`Paths`, `Host`, `Mode`, `Composition`), the modes, the adapters, the modules, the commands, the event forwarder                                                                                                                                                                                                                                                                         | anything      |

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

## The core's model

### Zones

A zone is a place the user's files live in, shown as a tab at the top of each panel: the startup disk first, then the
mounted volumes, later phones and servers. The `Zones` port lists them (`ZoneInfo`), gives the `FolderSource` of each
and calls a watcher when the list may have changed; the engine numbers them (`ZoneId`, for the session) and sends
`ZonesChanged` with a `ZoneView` per zone (its kind, its name, its free and total space when it can say). Opening a
zone is a command (`open_zone { panel, zone }`), never a path from the UI. A zone that disappears moves the panels
that show it to the startup disk's home, with the core's text saying why. Today `LocalZones`
(`commander-system`) reports the startup disk and every mounted volume (a folder of `/Volumes` on another device than
`/Volumes` itself), each with its free and total space read through a `VolumeProbe` (`statfs` in the app); after each
listing the engine reads the list again and sends `ZonesChanged`, and the panels on a zone whose space changed, only
when a zone's view differs. The volumes come and go from the system's file events on the volumes folder: `LocalZones`
watches it (FSEvents through `notify`, not recursive) and calls the engine's watcher on any event, never by polling; a
watcher that cannot start leaves the zones listed without live updates. Phones and servers are plans of their own.

### The panels

The engine owns everything a command acts on: for each panel (`PanelId`: left, right) its zone, its folder, its
listing, the sort, the selection and the cursor; and which panel is active. A listing is read on a worker thread
through the zone's `FolderSource` (cancellable; a source may be slow or disappear) and sent as `PanelChanged` with
the panel's `PanelView`. Entries carry listing-scoped `EntryId`s, the UI's only handle: commands take ids, never
paths. The UI keeps only what changes nothing for a command (the scroll offset, the focus ring).

A `PanelView` does not carry the whole listing: it carries a window of at most 256 rows (`RowWindow`: the index of
the first row and the rows), the total, the cursor's entry and index (`CursorAt`) and the count of the selection. The
panel keeps the window (64 rows at the start); a cursor move shifts it so the cursor stays inside, and `show_rows`
sets it, clamped to `1..=MAX_WINDOW` (256, `commander-engine`). The modern kit asks for the rows it draws and 8 rows of
overscan each side; `PageUp` and `PageDown` move by the window's size less one row, so a page is about 16 rows longer
than the screen. A new listing keeps the window's size and starts it at the first row, then shifts it only as far as
the cursor needs: a cursor that lands far down ends on the window's last row. `show_rows` never moves the cursor. 100 000 entries cost one listing, not 100 000 rows per event: a `PanelChanged` of 64 rows is about 8.7 kB of
JSON whatever the folder's size.

An open that fails leaves the panel in its folder: while the new folder is read the panel keeps its old rows and
shows `Loading`, a failed read takes it back to them unchanged and sends `OpenFailed` with the source's text. Only a
panel with no listing to go back to (the first listing, a zone that is gone) shows `Failed`.

A folder below its zone's root lists the parent row `..` (`EntryKind::Parent`) first, counted in the total; the panel
builds it, so no source ever returns it. It cannot be selected and is never part of a `Target`, and the status count
leaves it out. Opening it, `Backspace` or `⌘↑` is `open_parent`, a click on a folder of the path is `open_ancestor`;
both put the cursor on the folder that was left.

### Modules and operations

A module (`Module`: a `ModuleDescriptor` and `run`) reads through the ports of its `ModuleContext` and returns
outcomes: a typed view (`ModuleView`: text, list, progress), an operation as data (`Operation`) or a
navigation. The engine checks every outcome before it reaches the UI or the operations port:

- **Texts**: a module shows and fails only with keys of its own namespace (`<id>.*`), never a core key. A failing port
  is passed through as `ModuleError::Source(SourceError)`, and the engine words it with its `core.source.*` texts.
  The engine and the harness share one check, `crates/core/src/module_texts.rs` (`is_own_text`, `foreign_texts`,
  `is_inside`, and `module_may_ask` for a question).
- **Navigation** stays inside the root of the panel's zone.
- **Operations**: one at a time, cancellable, each ending in a defined state (`OperationFinished`). An operation acts
  on the panel's selection when it is not empty, otherwise exactly on the cursor's entry; it is checked again against
  the panel's current listing when it starts (`check_listed`, `crates/core/src/listed.rs`, which the module harness
  applies too), and anything the panel does not list now is refused `not-listed`. The harness also refuses to run an
  action whose `Applies` the cursor and selection given do not meet, as the engine does. A run refused by the guard
  (`GuardedOperations`) ends `Refused` with the reach's reason, and a dry run's report carries `dryRun`. A run gets
  the port `questions`: `GuardedOperations` passes it to the executor and its dry run never asks. A Cancel answer to
  its question cancels the run (its token cancelled before the run wakes); cancelling the run (`cancel_operation`, its
  zone gone, shutdown) closes its question and wakes it.

An operation or a module asks the user through the port `Questions` (`crates/core/src/questions.rs`) and waits for a
`Reply` or an `Unanswered`. Every question is built by the core (`delete_question`, `transfer_question`,
`conflict_question`, `error_question`, `protected_question`, `form_question`), checked by `Question::new`, and its
answer checked by `Question::check`; the answers given "for all" in a run live in `RunPolicies`.

A module asks with `cx.ask(question)` and its action's thread waits for the answer; the UI's thread and the engine's
lock never wait. The engine accepts from a module only a form whose texts are the module's own (the core's Cancel
aside), as it checks the module's outcomes (`module_may_ask`); any other question is refused and the action fails
with `core.module.failed`, and the module harness reports it as a contract problem (`AsksForbidden`). A question
cancelled or ended by shutdown cancels the action.

### Texts

The core never produces prose: it emits `Text { key, args }` with typed args (count, size, date, path, text). The
core's own keys are a typed catalog (`CoreKey`, declared once by the `catalog!` macro in `crates/core/src/texts.rs`):
only a catalog key can be emitted, and the catalog and `crates/core/locales/en.json` are checked against each other.

## Events and commands

- **Commands**: eighteen, each a `#[tauri::command]` in `app/tauri/src/commands.rs` that is one line into the engine:
  `app_info`, `subscribe`, `hello`, `get_dictionary`, `get_settings`, `update_setting`, `open_zone`, `open_entry`,
  `open_parent`, `open_ancestor`, `move_cursor`, `show_rows`, `toggle_select`, `activate_panel`, `run_action`,
  `close_view`, `cancel_operation`, `answer_question` (`id`, `answer`, `forAll`, `values`). Each returns
  `Result<_, Refusal>` (`app_info` and `subscribe` cannot be refused). `app_info` answers
  `AppInfo { name, version, build }`, the build being Tauri state the setup manages.
- **`Refusal { code, text, fields }`**: every `CommandError` becomes one shape at the edge, a kebab-case code for
  tests and logic (`CommandError::CODES`) and the core's text to show; the UI shows the text, never an error's
  message. `fields` holds the problem under each refused field of a question, empty but for `invalid-fields`.
- **Events**: one `Event` enum (`#[serde(tag = "type")]`, a discriminated union in TypeScript) through the one channel
  `subscribe` opens: `PanelChanged`, `ActivePanelChanged`, `ZonesChanged`, `ModuleShows`, `ViewClosed`,
  `ActionFailed`, `OperationProgress`, `OperationFinished`, `SettingChanged`, `LocaleChanged`, `ThemeChanged`,
  `OpenFailed` (an open that failed while the panel kept its folder), `QuestionAsked` and `QuestionClosed`.
- **Questions**: the engine keeps one queue per window (`crates/engine/src/questions.rs`): one question shown, the
  others waiting in the order asked. The shown one is published with `QuestionAsked` and is in the snapshot
  (`Snapshot.question`); an answer the question refuses leaves it shown (`bad-answer`, or `invalid-fields` with its
  `fields`), an accepted one or Cancel closes it (`QuestionClosed`) and shows the next; an answer to a question that
  is not shown (one still waiting, one already answered) is refused `unknown-question`, so nothing is done twice.
  Every asker is woken: on its answer, on Cancel (its run cancelled too), on its operation cancelled or its zone gone
  (its questions purged and closed) and on shutdown, which empties the queue and sends no `QuestionClosed`.
- **The keymap** is the core's (`KeyBinding`s in the snapshot); the UI resolves a key to a `KeyCommand` and sends its
  command. One command never reaches the core: `OpenSettings` (`⌘,`) opens the settings screen, which is the UI's own
  state.
- Every command is listed in `app/tauri/build.rs` (`COMMANDS`) and granted in `app/tauri/capabilities/default.json`;
  the one other permission is Tauri's own `core:window:allow-start-dragging`, for the window's drag region; nothing
  else is granted: no network, no shell, no file system. `app/tauri/tests/config.rs` fails when the handler,
  the manifest, the capability and the UI's `COMMANDS` differ, and when a command's parameters (in camelCase) and
  the arguments the UI's `ipc/index.ts` sends differ.
- The types the IPC carries are generated from the core's Rust types with `ts-rs` into
  `app/ui/src/ipc/bindings.generated.ts` by `app/tauri/tests/bindings.rs` (`UPDATE_BINDINGS=1` rewrites it). The
  file lists every IPC type of the core, and a test refuses a listed type that names an unlisted one.

## Dictionaries

- **One `locales/<locale>.json` per crate with texts**, embedded with `include_str!`: `crates/core/locales/en.json`
  (the core's catalog) and `modules/<id>/locales/en.json` (each module's own namespace).
- **The merged dictionary**: `get_dictionary(locale)` returns the core's texts and every module's for the locale,
  each key missing in it filled from English. A translation holds only known keys, with English's placeholders
  (`check_translation`).
- **The UI's own texts** live in `app/ui/src/locales/en.json`; their keys are a TypeScript type (`UiKey`), so a
  missing key is a compile error. The UI's `t()` resolves both kinds: `{name}` placeholders, plural forms by
  `Intl.PluralRules`, sizes and dates formatted by `Intl` in the locale. No i18n library.
- **The locale** follows the system's languages (sent by `hello`) when a dictionary exists for one, English
  otherwise; the setting `core.ui.locale` overrides it.

## The app's data folder and settings

- The app's own files live in `~/Library/Application Support/io.github.alexsergey.childhood-commander/`, opened once
  as a `DataFolder`: an absolute path, never a symbolic link, created with mode `0700`. Only `commander-store` touches
  it.
- `settings.json` holds `{ "format": "settings", "version": 1, "values": { <key>: <value> } }` and is written
  atomically. The schema is typed in the core (`SettingKey`, `SettingKind`, `SettingValue`, `SettingDescriptor`); the
  core's settings are `core.ui.theme` (default `modern`), `core.ui.locale` (default `system`) and `core.ui.divider`
  (the place of the divider between the panels in per mille, a number from 200 to 800, default 500, hidden: not shown
  on the settings screen), and a module declares its own as `<id>.<name>`. The core also declares the confirmations a
  user may skip: `core.confirm.trash`, `core.confirm.copy`, `core.confirm.move` and `core.confirm.drop`, on by
  default, in the section `Confirmations` (after `Panels`). The questions that are always asked (the permanent delete,
  the conflict, the protected item: `ALWAYS_ASKED`) are not settings at all, so no stored value can skip them. The
  engine answers a confirmation whose setting is off itself (`EngineQuestions::ask`, after the module check, through
  the question's own `check`, so a refused field still shows it), so no executor reads a setting.
  `SettingsView.alwaysAsked` lists the three always-asked questions with their reason, built from `ALWAYS_ASKED` and
  never from the store; the settings screen shows them after the section's switches with "Always asked".
- **Sections and descriptions**: a core setting declares its section, a `CoreSection` (`General`: the theme and the
  language; `Panels`: the hidden divider; `Confirmations`: the four switches), and the schema refuses one without; a
  module's settings are listed in the module's own section (`SettingSection::Module`) and may not be placed in a core
  one. `SettingsSchema::sections` lists the sections that hold a shown setting, the core's in their order and then the
  modules', so a section with nothing shown (today `Panels`) is not listed. Every setting has a description,
  `<key>.description`; a module with a shown setting ships `<id>.module.name` and `<id>.module.description` for its
  section.
- **A setting's view carries its resolved texts**: `get_settings` returns a `SettingView` per setting with its value,
  its label, its description and its options' labels as the core's `Text`, its problem, the id of its section, and
  whether it is shown. The `SettingsView` carries the ordered sections that list a shown setting (General,
  Confirmations, then the modules) with their titles and descriptions, `readOnly`, and the file's `notice` in the
  core's words, so the UI lists and words nothing of its own. A file that may not be written (`newer-version`,
  `unreadable`) is `readOnly`, and the settings screen disables every control; a broken one stays editable, its notice
  saying the defaults are in use. The UI reads them once after `hello`; `SettingChanged` keeps its copy fresh.
- **One bad value never costs the others**: it falls back to its default and is reported (`SettingProblem`). A file
  that fails the full decode, or holds a value that was skipped, is kept aside as `settings.broken.json` before
  anything overwrites it. An older file is migrated in memory; a file from a newer version is never written.

## Development builds and sandboxes

The app is composed in one of three modes, chosen once in its setup (`app/tauri/src/mode.rs`,
`app/tauri/src/compose.rs`). The operations port of every mode is `GuardedOperations` in front of the executor (today
the stand-in `NoOperations`), so every operation passes the reach first.

| Mode    | Build                                     | Paths                                                               | Reach                                                                     |
| ------- | ----------------------------------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| release | release                                   | the data folder, the home, `/Volumes`, `/`                          | `RealDisk` (exists only in a release build)                               |
| dry run | debug, `COMMANDER_SANDBOX` unset or empty | the development identifier's data folder, the home, `/Volumes`, `/` | `DryRun`: checked and logged, nothing done                                |
| sandbox | debug, `COMMANDER_SANDBOX=<folder>`       | `<folder>/.commander-data`, `<folder>/home`, `/Volumes`, `/`        | `Sandbox`: strictly inside `<folder>/home`, never the sandbox's own files |

- **The variable is read once, by a debug build only**: `COMMANDER_SANDBOX` exists only in debug code; a release
  build ignores it whatever it holds and always runs on the real disk.
- **A refused sandbox stops the app**: a folder that `SandboxRoot::open` refuses (no marker, a damaged one, a link,
  not a folder) ends the start with the error on stderr; it never falls back to the dry run, so a mistyped path cannot
  pass for a sandbox. In a sandbox the zones stay the Mac's (`/Volumes`, `/`), so the panels may browse the rest of
  the disk, read only: every operation on a path outside the sandbox's `home` is refused by the reach, and a marker
  damaged after the start refuses every later act.
- **The identity check**: a debug build under the released app's identifier (`io.github.alexsergey.childhood-commander`)
  refuses to start (`start it with npm run dev`); the development config runs it as `<identifier>.dev`, so a
  development build never reaches the released app's data folder.
- **The dry run's log**: `NO_COMMIT/dev-runs/<run>.jsonl` at the repository's root (git-ignored), one JSON line per
  operation, the run named `run-<start>-<process>`. A log that cannot be made, or that stops being written, is told
  on stderr by the composition and the dry run goes on without it.
- **The public composition**: `compose`, `Paths`, `Host`, `Mode`, `Composition` and `module_ids` are the app crate's
  API, so the sandboxes' runner composes exactly what the app runs.
- **The build in the IPC**: `AppInfo.build` (`BuildMode`: `release`, `dry-run`, or `sandbox` with its canonical
  path) tells the UI which build answers; `compose` names it from the mode and `setup` manages it for `app_info`.
- **The command**: `npm run dev:sandbox -- <feature|path>` (`scripts/dev-sandbox.ts`) opens `sandbox/<feature>` after
  topping it up, or a folder holding the marker, and passes the canonical (`realpath`) path in `COMMANDER_SANDBOX`.
- **The banner**: a development build says on screen how it reaches the disk. `useBuildBanner` (`logic/`) words it
  from `AppInfo.build` (`ui.app.banner.dry-run`, `ui.app.banner.sandbox` with the path; nothing in a release build)
  and every kit draws the string it is given.

## UI

`app/ui/src/`, one folder per layer, the boundaries enforced by ESLint (`no-restricted-imports`, tested by
`scripts/eslint-boundaries.test.ts`; [`../quality.md`](../quality.md), "Layer 2"):

| Folder    | What                                                                                                   | Never imports                                                  |
| --------- | ------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------- |
| `ipc/`    | the only module that calls the Tauri API: `COMMANDS`, one typed function per command, `CommandRefused` | —                                                              |
| `i18n/`   | `t()`, plural forms, formats, the dictionary's context                                                 | any other layer (the generated types excepted)                 |
| `state/`  | the client's copy of the core: a store fed by the events, `send` for commands (records a refusal)      | a theme, `app/`                                                |
| `logic/`  | theme-free hooks (`usePanel`, `useKeymap`, `useQuestion`, `useSettingsModel`, …): models, callbacks    | a theme, `app/`                                                |
| `kit/`    | the contract: `ThemeKit`, the props of every component a theme draws, `KitProvider`, `useKit()`        | `ipc/`, `state/`, `app/`, `themes/`; `logic/` but as types     |
| `themes/` | one folder per kit (`modern/`): its components and tokens in layers (`tokens/primitive`, `semantic`, `motion`, `base/typography`; colours only in `primitive.css`); a theme only draws | `ipc/`, `state/`, `app/`, another theme; `logic/` but as types |
| `app/`    | the composition: picks the kit by the theme setting, lays out the screen through it                    | —                                                              |

- **`FrameProps.banner`** is the development build's banner (`null` in a release build); every kit draws it under the
  window's strip.
- Only `ipc/` talks to the Tauri API; the generated IPC types may be imported as types everywhere, never as values.
- **The notice** shows the last refusal or failure. A user's command that succeeds clears it; a row request the list
  makes as it scrolls or resizes (`show_rows`, sent with the rule `keeps`) does not, as the user did nothing the
  notice was about. A refusal of either kind is shown, but an `invalid-fields` refusal of an answer, which the
  question's dialog shows under its fields instead (the notice line would sit behind the dialog).
- **Theme loaders are injected**: `THEME_LOADERS` holds one lazy chunk per theme, and `App` takes its loaders as a
  prop, so a test adds a kit. A theme that fails to load falls back to `modern` and the screen shows a notice
  (`ui.app.theme-failed`); when no kit loads at all, the app shows only the failure.
- **The swap is proven by a test kit**: `app/ui/src/test/plain-kit/` is a kit of plain markup and another layout,
  never registered as a theme; `app/ui/src/app/kit-swap.test.tsx` mounts it and the modern kit over the same state
  and compares the commands they send.
- **The window** is one 1200 × 760 window, at least 900 × 600, with an overlay title bar (`titleBarStyle: Overlay`,
  the title hidden, the traffic lights at 16, 18): the kit draws a 40 px title strip marked `data-tauri-drag-region`,
  which drags the window, with the app's name in the middle and the settings button at the right.
- **The kit contract** (`kit/contract.ts`) holds, besides the panels and the module views, the `Frame`'s `settings` slot
  and `settingsButton` (the gear, a toggle shown pressed while the settings are open) and the `SettingsScreen`. The
  screen is a full-window section opened by the gear or `⌘,` (both do nothing while the settings are not loaded): the
  frame draws it in place of the panels, which stay mounted and laid out, `inert` and hidden, with the action bar (its
  strip stays empty), so the lists keep their scroll and no row is asked for. Its model, `useSettingsModel`
  (`logic/use-settings.ts`), is built from the core's `SettingsView` and holds only the query and the current section:
  the sections in the core's order, a row per shown setting with its description and control (a segmented choice, a
  select, a switch), the file's notice, every control disabled when the file is read-only. The search is the pure
  `logic/settings-search.ts`: a section is kept when its title or a row's label or description holds the query, case
  ignored, and the found runs are marked. `Escape` with a query clears it and focuses the search field, wherever the
  focus is on the screen; Back or `Escape` with an empty query closes it and gives the focus back to what had it (the
  body after `⌘,`, see the known issues).
- **The question**: the core's shown question (`CoreState.question`) is drawn by `ThemeKit.Question` in the frame's slot
  `FrameProps.question`, over everything, inside the kit's own `Dialog` (its `DialogProps` take `busy`, `describedBy`,
  `onKeyDown` and the `alertdialog` role; one dialog element, one focus and close logic). `useQuestion`
  (`logic/use-question.ts`) builds the model with the pure `logic/question-model.ts`: every text, letter, the size line,
  "and N more" and a text field's selection are the core's, resolved, never computed; it keeps only the values typed,
  the "for all" box, whether an answer is in flight (from the answer until its question closes, or until the core
  refuses it: the answers and fields disabled, a second answer sends nothing) and the problems the core's
  `invalid-fields` refusal put under the fields until the next answer. Cancel sends no value. The keys are the pure
  `logic/question-keys.ts`: Escape is Cancel, Enter the default (a focused button's own, a focused check box toggled), a
  letter its answer or the "for all" box, case ignored, unless the focus types in a field (an input, a select, an
  editable text), an input method composes or a modifier other than Shift is held. What was typed, a secret included, is
  dropped once its question closes or another is shown; a secret input is set as the element's property only, never as
  its `value` attribute; it stays only across a refusal of the same question, after which the focus goes to the first
  refused field, else back. On open the first field takes the focus with the core's selection, else the default answer,
  which is never the destructive one; on close it goes back. While a question is shown the keymap is paused, so no panel
  key reaches the core.
- **The virtual list**: the panel's list is a scroller with a block of `total` rows' height; it draws only the rows of
  the core's window, shifted into place. `kit/virtual-range.ts` (pure arithmetic every kit may share) turns the scroll
  offset into the range of rows to ask for, and the kit sends `show_rows` on every change of it. Beside it,
  `kit/focus-trap.ts` (`nextFocus`) cycles Tab and Shift+Tab through a dialog's enabled controls.
- **The modern kit's tokens in two layers**: `tokens/primitive.css` holds every colour value, `tokens/semantic.css` the
  tokens the components read (surfaces, text, lines, the `--list-*` group of the file list with its row lines and every
  other row's stripe, sizes) and the depth: the sheen laid over raised fills, the elevation triplets
  (`--elevation-N-surface`, `-border`, `-shadow`), the sidebar and tile surfaces, the fading separators and the glows
  (all `none` under `prefers-contrast: more`; a glow is always the only shadow of a pseudo-element faded by `opacity`),
  with `motion.css` (the durations, easings, press scale and distances, all at rest under reduced motion) and
  `base/typography.css` (the type scale: `--type-<step>-size`, `-line`, `-weight`, `-tracking`, label to title-2) beside
  them. Tests check every text pair at WCAG AA, that no component writes a colour or a raw length, and that every CSS
  file stays within the Safari 16 baseline.
- `ipc/mock.ts` replaces the core in unit tests, `e2e/core-mock.ts` in the browser. The window's Content Security
  Policy (`app/tauri/tauri.conf.json`) allows no remote origin; `vite preview` serves the built page with the same
  policy, so a breach fails the e2e tests.
