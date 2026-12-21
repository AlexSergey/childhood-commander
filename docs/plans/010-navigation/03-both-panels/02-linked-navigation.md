# 010/03/02 — Linked navigation

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control,
sandbox, e2e, app, ui

"Link the panels" (`⌃⌘L`, a check in the Go menu) makes the other panel follow: opening a folder, the parent or the
root of the zone in one panel does the same in the other when it has a folder of that name. When it has not, the link
turns itself off and the notice says why. The window marks both panels while linked, in words; the agent reads it. The
design: [`../../00-design.md`](../../00-design.md), "Behaviour" (Linked navigation), "Commands" (`toggle-linked`),
"Events and the snapshot" (`Snapshot.linked`, `LinkedChanged`), "The engine" (Linked, `Arrival::Linked`), "The agent"
(`read_window`'s `linked`); agent's call 16.

**After this step** the panels can be linked from the keys, the Go menu, the palette, the sandbox and the agent, and
the link shows on screen and in `read_window`.

## Consumes

- 01/01: `Panel.all` (every listed row, whatever the filter shows).
- 02/01: `Arrival` and its matches, `history::arrived`, `End::Arrived`, `Player`'s `loading` panels after a call.
- 02/02: `Engine::open_place` (`Root`). 03/01: `core_commands()`'s order up to `mirror-panel`, the presets' rows.
- As built: `Engine::{open_entry, open_parent}`, `menu_bar_of`'s `checked` (`crates/engine/src/menus.rs`),
  `snapshot_of`, `Player::{open, open_parent}`, `WindowRead` (`crates/control/src/words.rs`), `tools/reads.rs`
  `window`, `event_line_in` (`crates/e2e/tests/it/lines/mod.rs`), `reduce` (`app/ui/src/state/reduce.ts`),
  `usePanel`, the modern kit's `Panel`.

## Files

- `crates/core/src/keymap.rs`, `crates/core/src/commands.rs`, `crates/core/src/event.rs`, `crates/core/src/command.rs`
  (`Snapshot`), `crates/core/src/texts.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/navigation.rs` (`linked`), `crates/engine/src/navigation/both.rs`, `crates/engine/src/listing.rs`,
  `crates/engine/src/panels.rs` (`folder_named`), `crates/engine/src/navigation/history.rs` (`Linked` is history),
  `crates/engine/src/navigation/places.rs`, `crates/engine/src/menus.rs`, `crates/engine/src/engine.rs`;
  `crates/engine/tests/it/both_panels.rs`.
- `modules/hotkeys/src/presets.rs`; `crates/control/src/player.rs`, `player/calls.rs`, `calls/tests.rs`,
  `crates/control/src/words.rs`, `crates/control/src/tools/reads.rs`; `crates/e2e/tests/it/lines/mod.rs`,
  `crates/e2e/tests/it/agent/reads.rs`.
- `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/default.json`, `app/tauri/src/menu/tests.rs`.
- `app/ui/src/ipc/bindings.generated.ts` (regenerated), `commands.ts`, `index.ts`, `index.test.ts`,
  `app/ui/src/state/reduce.ts`, `reduce.test.ts`, `app/ui/src/logic/models.ts` (`PanelModel.linked`),
  `use-panel.ts`, `use-panel.test.tsx`, `use-keymap.ts`, `use-keymap.test.tsx`, `app/ui/src/themes/modern/panel.tsx`,
  `panel.test.tsx`, `modern.css` (the mark), `app/ui/src/locales/en.json`; the snapshot fixtures
  `app/ui/src/test/fixtures.ts`, `app/ui/e2e/fixtures/demo.ts`, `app/ui/e2e/fixtures/browse.ts` (`linked: false`);
  `app/ui/e2e/sandbox-cases.ts`.
- `fixtures/sandboxes/navigation.toml`; the goldens as 02/01 regenerates them.

## Produces

```rust
// crates/core/src/keymap.rs, KeyCommand ("toggle-linked"), after `MirrorPanel`
    /// Links the panels, or unlinks them: a folder, the parent or the root opened in one opens in the other too.
    ToggleLinked,

// crates/core/src/command.rs, Snapshot gains (after `breakdown`)
    /// Whether the panels are linked.
    pub linked: bool,

// crates/core/src/event.rs, Event gains — {"type":"linked-changed","linked":false,"reason":{…}}
    /// The panels were linked or unlinked; `reason` is `core.linked.off` when the link turned itself off.
    #[serde(rename_all = "camelCase")]
    LinkedChanged { /// Linked now.
        linked: bool, /// Why it turned off by itself.
        reason: Option<Text> },

// crates/engine/src/listing.rs, Arrival gains
    /// The other panel follows a linked open: as `Opened` everywhere (history, the user's asker).
    Linked,

// crates/engine/src/navigation.rs, NavigationState gains
/// Off at every start, never kept.
pub(crate) linked: bool,

// crates/engine/src/panels.rs
/// The folder `name` among every listed row (`all`, the parent row never), in this panel's zone.
pub(crate) fn folder_named(&self, name: &OsStr) -> Option<Location>;

// crates/engine/src/navigation/both.rs
pub(crate) fn toggle_linked(inner: &Arc<Inner>) -> Result<(), CommandError>;
/// Under the lock, after `panel` began a linked move: the other panel's listing to start, or the link turned off.
pub(crate) fn follow(state: &mut State, panel: PanelId, step: Follow) -> Option<(Location, Arrival)>;
pub(crate) enum Follow { Into(OsString), Up, Root }

// crates/engine/src/engine.rs
impl Engine {
    /// Turns the link over: `LinkedChanged { linked, reason: None }`, then `MenuChanged` (the check).
    pub fn toggle_linked(&self) -> Result<(), CommandError>;
}

// crates/control/src/words.rs, WindowRead gains (after `agent`)
pub(crate) linked: bool,
```

**Following** (only while `linked`, only when `panel`'s own listing was started; the other is `panel.other()`):

| In `panel` | The other panel | With no such folder |
| --- | --- | --- |
| `open_entry` of a folder named `n` (not `..`) | `folder_named(n)`, `Arrival::Linked` | the link turns off |
| `open_parent` that moved (`..` too) | `parent_of_heading()`, `Arrival::Up { left }` | at its root: it stays, the link stays |
| `open_place(Root)` | the root of its own zone, `Arrival::Linked` | — |

- The name is compared exactly (`OsStr` equality); the other's rows are its listing whatever its filter shows.
- While the other panel goes to another folder (an open pending that is not a Back or Forward), its rows are not of
  that folder: it follows into `heading_to().path.join(n)` as `Linked`, and a listing of it that fails `NotFound` or
  `NotAFolder` turns the link off as above (`LinkedChanged` in place of `OpenFailed`); a Back or Forward pending there
  is replaced and `n` is looked up in the rows shown (fix round 1, the controller's ruling).
- Turning off: `linked = false`, `LinkedChanged { linked: false, reason: Some(core.linked.off with name =
  TextArg::Text(n lossy)) }`, `MenuChanged`; `panel`'s own open goes on.
- Nothing else follows: back, forward, the other places, a zone's tab, the path bar, swap, mirror, open in the other.
- `panel`'s listing starts first, then the other's, each by `start_listing`; `follow` decides under the lock that
  started `panel`'s.
- `menu_bar_of`'s `checked`: `KeyCommand::ToggleLinked => Some(state.navigation.linked)`; its doc counts five checks.
- `snapshot_of`: `linked: state.navigation.linked`. `history::arrived` and `remember_folder` take `Linked` as `Opened`.
- `core_commands()`: `toggle-linked` after `mirror-panel`, `Applies::Anywhere`, Go 5, 1, no context menu. Keys, both
  presets, after `MirrorPanel`: `("l", CONTROL_COMMAND)`; `EXPECTED` gains `("⌃⌘L", Some("Ctrl+Cmd+L"))`.
- **IPC**: `toggle_linked()` after `mirror_panel`; `COMMANDS.toggleLinked: 'toggle_linked'`; `toggleLinked()`;
  `use-keymap.ts`: `'toggle-linked'` → `toggleLinked()`; `effective` → `null`.
- **UI state**: `reduce` `'linked-changed'` → `snapshot.linked = action.linked`, and `notice = action.reason` when it
  has one. `PanelModel.linked: boolean` (both panels, from `snapshot.linked`); the modern kit's `Panel` carries
  `data-linked` and, while linked, a mark in the path bar's row with the text `ui.panel.linked` (words, not a colour
  alone).
- **The agent**: `CoreCall::ToggleLinked` → `toggle_linked()`, `End::Nothing`. `Player::open` and `open_parent` (the
  `open`, `parent` steps and the `open`, `open_parent` tools), and `OpenPlace(Root)`: when `peek().linked` was true
  before the call, they end by `End::Arrived` of the panels `Loading` after it, so both listings are told, the left
  first. `read_window` gains `linked` (`snapshot.linked`).
- **The sandbox's lines**: `linked-changed linked=<true|false> reason=<text_line, or none>`.

| Key | English |
| --- | --- |
| `core.command.toggle-linked.name` / `.description` | Link the panels / Opening a folder, the parent or the root in one panel opens the same in the other. |
| `core.linked.off` (`LINKED_OFF`, `{name}`) | The panels are no longer linked: the other has no folder “{name}”. |
| `ui.panel.linked` | Linked |

## Tests

`crates/core/src/event.rs`, positive: `linked_changed_is_tagged` (`{"type":"linked-changed","linked":false,
"reason":null}`).

`crates/engine/tests/it/both_panels.rs`, negative: `linked_turns_off_when_the_other_has_no_such_folder`
(`LinkedChanged` with `core.linked.off` and the name, `MenuChanged` unchecked, the other panel unchanged),
`linked_is_off_at_the_start`, `a_folder_the_others_filter_hides_is_still_followed` (01/02's quick filter on the
other), `back_does_not_follow`. Positive: `linked_walks_in_up_and_to_the_root`, `toggle_linked_checks_the_menu`,
`the_other_lands_on_the_folder_it_left_when_going_up`.

`crates/e2e/tests/it/agent/reads.rs`, positive: `the_link_is_read_by_the_agent`.
`app/ui/src/state/reduce.test.ts`: negative `linked-changed without a reason keeps the notice`; positive
`linked-changed sets the link and says its reason`. `app/ui/src/themes/modern/panel.test.tsx`: negative `an unlinked
panel has no mark`; positive `a linked panel says so in words`. `use-keymap.test.tsx` (`sends toggle_linked for ⌃⌘L`),
commands' tests, presets' tables, `calls/tests.rs`, `index.test.ts`: as 02/01.

`fixtures/sandboxes/navigation.toml`, negative: "the link turns off when the other panel has no such folder" (left has
`a`, right does not; `command` `toggle-linked`, open `a`). Positive: "linked panels walk in, up and to the root" (both
panels start in `home`, which holds `w/x`; `key` `l` with `control` and `command`; open `w`, open `x`, `parent`,
`key` `\` with `command`: each step lists both panels, the left one's lines first).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-module-hotkeys -p commander-control -p
  commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`; `UPDATE_GOLDEN=1 npm run test:e2e:core`, then
  `npm run test:e2e:core`; the diff holds only the command, its key, `linked` in the recorded snapshots and the cases
- `npx vitest run app/ui/src/state/reduce.test.ts app/ui/src/themes/modern/panel.test.tsx
  app/ui/src/logic/use-keymap.test.tsx app/ui/src/ipc/index.test.ts`, `npm run lint:ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run knip`

## Docs

`docs/architecture/README.md` (ruling C9): "The panels" — linked navigation (what follows, what does not, off at every
start and never kept, turned off by itself with its notice); "Events and commands" — `toggle_linked`,
`LinkedChanged`, `Snapshot.linked`; the agent's `read_window` — `linked`.

## Commit

`feat(engine): linked navigation of both panels`

## Pre-flight

- The `linked-changed` line is this step's (`crates/e2e/tests/it/lines/mod.rs`), so no golden records the event's
  `Debug` form.
- A followed open clears the other panel's quick text when its folder changes (01/02's `filters::arrived`, ruling C8);
  the folder is looked for in `all`, whatever the other's filter shows.
- Every `Snapshot` literal of the Rust tests and of the UI's fixtures gains `linked: false`.
