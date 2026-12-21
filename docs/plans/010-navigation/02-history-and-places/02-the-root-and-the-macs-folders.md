# 010/02/02 — The root and the Mac's folders

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, operations, modules,
control, sandbox, e2e, app, ui

Six commands open a place in the active panel: the root of its zone (`⌘\`), Home (`⇧⌘H`), Desktop (`⇧⌘D`),
Documents (`⇧⌘O`), Downloads and Applications (no key: Finder's are taken, design "The keys"). The Mac's folders are
injected, never looked up by the engine: Desktop, Documents and Downloads are the home's, Applications comes in
`EngineConfig`. A place that is missing fails as any open. The design: [`../../00-design.md`](../../00-design.md),
"Places", "Commands", "The engine" (`open_place`, `EngineConfig.applications`); decision 11 (a zone's tab is not this);
agent's call 8; rule 4.

**After this step** every place opens from the Go menu, the keys, the palette, the sandbox and the agent; each landing
is history (02/01).

## Consumes

- 02/01: `Arrival` with its history in `history::arrived`, `End::Arrived { panels }` and the `loading` panels after a
  call (`player.rs`), `navigation.toml`'s layout of cases.
- As built: `ZoneTable::{zone_at, info}`, `Panel::heading_to`, `start_listing`, `SandboxRoot`
  (`crates/operations/src/sandbox_root.rs`), `Paths` and `compose_choice` (`app/tauri/src/compose.rs`).

## Files

- `crates/core/src/place.rs` (new), `crates/core/src/lib.rs` (`mod place; pub use place::Place;`),
  `crates/core/src/keymap.rs`, `crates/core/src/commands.rs`, `crates/core/src/texts.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/navigation.rs` (`mod places;`), `crates/engine/src/navigation/places.rs` (new),
  `crates/engine/src/engine.rs` (`EngineConfig`, `Inner.applications`, `open_place`), `crates/engine/src/testing.rs`;
  `crates/engine/tests/it/places.rs` (new), `crates/engine/tests/it/main.rs`, `crates/engine/tests/it/support/mod.rs`
  (`applications()`), every other `EngineConfig {` literal: `crates/engine/tests/it/{journal,browsing}.rs`,
  `crates/e2e/tests/it/{browse,menu,menu_changes}.rs`, `crates/e2e/tests/it/support/mod.rs`.
- `crates/operations/src/sandbox_root.rs` (`applications`).
- `app/tauri/src/compose.rs` (`Paths.applications`), every `Paths {` literal: `app/tauri/src/commands.rs`,
  `app/tauri/src/control/tests.rs`, `crates/e2e/tests/it/sandboxes/run.rs`, `crates/e2e/tests/it/phones/support.rs`;
  `app/tauri/src/commands.rs` (`open_place`), `lib.rs`, `build.rs`, `capabilities/default.json`,
  `app/tauri/tests/bindings.rs` (`listed::<Place>`), `app/tauri/src/menu/tests.rs` (`EXPECTED`).
- `modules/hotkeys/src/presets.rs`; `crates/control/src/player/calls.rs`, `calls/tests.rs`.
- `app/ui/src/ipc/bindings.generated.ts` (regenerated), `commands.ts`, `index.ts`, `index.test.ts`,
  `app/ui/src/logic/use-keymap.ts`, `use-keymap.test.tsx`, `app/ui/e2e/sandbox-cases.ts`.
- `fixtures/sandboxes/navigation.toml`; the goldens as 02/01 regenerates them.

## Produces

```rust
// crates/core/src/place.rs
/// A place a command opens: the root of the panel's zone, or a standard folder of the Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Place { Root, Home, Desktop, Documents, Downloads, Applications }

// crates/core/src/keymap.rs, KeyCommand ("open-place"), after `GoForward`
    /// Lists a place in the active panel.
    OpenPlace { /// Which.
        place: Place },

// crates/engine/src/engine.rs
/// What the app looks up once: the home folder both panels start in, and the Mac's Applications folder.
pub struct EngineConfig {
    /// The user's home folder, on the startup disk; Desktop, Documents and Downloads are its folders.
    pub home: PathBuf,
    /// The Applications folder: `/Applications` on the Mac, the sandbox's own in a sandbox, a fixture in a test.
    pub applications: PathBuf,
}
impl Engine {
    /// The root of the zone `panel` is heading to, or a folder of the Mac's in the zone that holds it
    /// (`ZoneTable::zone_at`); one in no zone is `Source(NotFound)`; a missing one fails as any open (`OpenFailed`).
    /// `Arrival::Opened`, so it is history.
    pub fn open_place(&self, panel: PanelId, place: Place) -> Result<(), CommandError>;
}

// crates/engine/src/navigation/places.rs
/// The location of `place` for `panel`; `Root`: `Location { zone: heading_to().zone, path: info.root }`; Home:
/// `inner.home`; Desktop, Documents, Downloads: `inner.home.join("Desktop" | "Documents" | "Downloads")`;
/// Applications: `inner.applications`.
pub(crate) fn place_of(inner: &Inner, state: &State, panel: PanelId, place: Place) -> Result<Location, CommandError>;
pub(crate) fn open_place(inner: &Arc<Inner>, panel: PanelId, place: Place) -> Result<(), CommandError>;

// crates/operations/src/sandbox_root.rs
/// `<root>/home/Applications`, the sandbox's Applications folder (a case file makes it as `home/Applications`).
pub fn applications(&self) -> PathBuf;

// app/tauri/src/compose.rs
pub struct Paths { pub data_folder: DataFolder, pub home: PathBuf,
    /// The Applications folder the Go menu opens.
    pub applications: PathBuf }
/// The Mac's Applications folder, for the real disk and the dry run.
const MAC_APPLICATIONS: &str = "/Applications";
```

`compose_choice`: Release and DryRun → `PathBuf::from(MAC_APPLICATIONS)`; Sandbox → `root.applications()`; `compose`
passes `EngineConfig { home, applications }`. Tests: `applications()` = `root().join("Applications")` in the engine's
support, a path under the fixture tree in the others; no test lists `/Applications`.

**`core_commands()`**, after `go-forward`, all `Applies::Anywhere`, no context menu, Go group 2 in this order:

| id | Command | Place | Classic, Mac |
| --- | --- | --- | --- |
| `open-home` | `OpenPlace { place: Home }` | Go 2, 0 | `⇧⌘H` |
| `open-desktop` | `OpenPlace { place: Desktop }` | Go 2, 1 | `⇧⌘D` |
| `open-documents` | `OpenPlace { place: Documents }` | Go 2, 2 | `⇧⌘O` |
| `open-downloads` | `OpenPlace { place: Downloads }` | Go 2, 3 | — |
| `open-applications` | `OpenPlace { place: Applications }` | Go 2, 4 | — |
| `open-root` | `OpenPlace { place: Root }` | Go 2, 5 | `⌘\` (`("\\", COMMAND)`) |

Preset rows after `GoForward`: Root, Home, Desktop, Documents. `EXPECTED` gains `("⌘\\", Some("Cmd+Backslash"))`,
`("⇧⌘H", Some("Shift+Cmd+H"))`, `("⇧⌘D", Some("Shift+Cmd+D"))`, `("⇧⌘O", Some("Shift+Cmd+O"))`.

**IPC**: `open_place(panel: PanelId, place: Place)`, after `go_forward` everywhere 02/01 put those;
`COMMANDS.openPlace: 'open_place'`; `openPlace(panel, place)`; `use-keymap.ts`: `'open-place'` →
`openPlace(active, command.place)`; `effective` → `null`. **The agent**: `CoreCall::OpenPlace(Place)` →
`open_place(panel, place)`, `End::Arrived` as 02/01.

| Key | English |
| --- | --- |
| `core.command.open-home.name` / `.description` | Home / Opens your home folder. |
| `core.command.open-desktop.name` / `.description` | Desktop / Opens the Desktop folder of your home. |
| `core.command.open-documents.name` / `.description` | Documents / Opens the Documents folder of your home. |
| `core.command.open-downloads.name` / `.description` | Downloads / Opens the Downloads folder of your home. |
| `core.command.open-applications.name` / `.description` | Applications / Opens the Mac's Applications folder. |
| `core.command.open-root.name` / `.description` | The disk's root / Opens the topmost folder of the disk this panel shows. |

## Tests

`crates/core/src/place.rs`, negative: `an_unknown_place_does_not_deserialize`. Positive:
`places_are_kebab_case_on_the_wire`.

`crates/engine/tests/it/places.rs`, negative: `a_missing_place_fails_as_an_open` (no `home/Desktop`: `OpenFailed`
`not-found`, the panel stays), `a_place_in_no_zone_is_refused` (an engine whose `applications` is outside the fake
disk: `Source(NotFound)`). Positive: `each_place_opens_its_folder`, `the_root_is_the_zones_root` (from a second fake
volume's folder: its own root, not the startup disk's), `a_place_is_history` (`open_place(Home)` from `home/a`, then
`go_back` lands in `home/a`).

`crates/operations/src/sandbox_root.rs`, positive: `the_applications_folder_is_in_the_sandboxs_home`.
Commands, presets, `calls/tests.rs`, `use-keymap.test.tsx` (`sends open_place with home for ⇧⌘H`), `index.test.ts`:
as 02/01 does for its own.

`fixtures/sandboxes/navigation.toml`, negative: "a place that is missing fails as an open" (`command`
`open-desktop` without `home/Desktop`). Positive: "each place opens its folder" (dirs `home/Documents`,
`home/Downloads`, `home/Applications/Tool.app`, and `home/Desktop` made by the case's first steps, `run`
`file-operations.make-folder` answered with `Desktop`, because every case of a feature shares one tree and the negative
case needs `Desktop` absent; `command` `open-desktop`, `open-documents`, `open-downloads`, `open-applications`,
`open-home`, then `key` `\` with `command`: the sandbox's root).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-operations -p commander-module-hotkeys -p
  commander-control -p commander-app`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, then `npm run test:e2e:core`; the diff holds only the six commands, their
  keys and the new cases
- `npx vitest run app/ui/src/logic/use-keymap.test.tsx app/ui/src/ipc/index.test.ts`, `npm run lint:ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run knip`
- `grep -rn '"/Applications"' crates app/tauri/src` finds `MAC_APPLICATIONS` alone

## Docs

`docs/architecture/README.md` (ruling C9): "The panels" — the places (`Place`: the zone's root, Home, Desktop,
Documents, Downloads, Applications), injected (`EngineConfig.applications`, `SandboxRoot::applications()`), never
looked up by the engine; "Events and commands" — `open_place`.

## Commit

`feat(engine): the disk's root and the Mac's folders by one command`

## Pre-flight

- `places::place_of` is `pub(crate)`: 05/01 lists a place's location through it, under the lock. The places' own
  texts (`core.place.*`, `Place::text`, `Place::letter`) are 05/01's, the first step that shows them.
- No test lists `/Applications`: `MAC_APPLICATIONS` is read by `compose_choice` alone, for the release and the dry run.
- A place lands with `Arrival::Opened`: it is history and recent (02/03), and clears the quick text when the folder
  changes (01/02).
