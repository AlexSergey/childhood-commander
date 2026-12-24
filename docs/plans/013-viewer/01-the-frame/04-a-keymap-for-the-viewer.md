# 013/01/04 — A keymap for the viewer

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, modules, control,
sandbox, e2e, app, ui, docs

A second key context: while the viewer is open its own chords count, and no key reaches a panel. F3 and `⌘Y` open it.
Both contexts are in the key editor, and a chord is taken only within its own. The design:
[`../00-design.md`](../00-design.md), "Commands", "The keys", "The agent"; agent's calls 1 and 15.

**After this step** F3 and `⌘Y` open the viewer and Escape closes it, but it is not drawn: 01/05 follows at once.

## Consumes

- 01/03, both parts: `ViewerRequest::{Open, Close, SetMode, Reload}`, `ViewerView`, `Snapshot.viewer`,
  `Event::ViewerChanged`, `CommandError::UnknownViewer`, `ipc.viewer`; the first word said under the lock.
- As built: `KeyContext`, `Keymap`, `Preset::bindings`, `KeyChange`, `merge_keymap`, `chord_taken`, `Keys`,
  `CoreCommand`, `Described`, `KeyRow.context`, `presets.rs::{Row, row, table, preset}`, `core_call`, `plays`,
  `NOT_EXPOSED`, `End`, `useKeymap`, `useWindowKeys`' rule on a file command's key.

## Files

- `crates/core/src/{keymap,keymaps,commands,command,event,texts,lib}.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/{keys,registry,palette,menus,engine}.rs`, `crates/engine/tests/it/{keymap,support/mod}.rs`.
- `modules/hotkeys/src/presets.rs`.
- `crates/control/src/player/{calls,end}.rs`, `player/calls/tests.rs`; `crates/control/src/tools/{acts,reads}.rs` where
  a `Described` or a `CoreCommand` is built or matched.
- `crates/testing/src/harness.rs`, `crates/sandbox/src/case_checks.rs`,
  `crates/e2e/tests/it/{menu,agent/reads,sandboxes/run}.rs` (whatever names `KeyContext` or lists commands).
- `app/tauri/tests/bindings.rs` (`ViewerAct`), `app/tauri/src/{commands,compose/tests}.rs`, the bindings.
- `app/ui/src/logic/{use-keymap,use-key-editor}.ts`, new `logic/{use-viewer-keys,viewer-command}.ts`,
  `logic/{index,models}.ts`, `state/reduce.ts`, `test/fixtures.ts`, `themes/modern/key-editor.tsx` and its css,
  `test/plain-kit/index.tsx`, `app/screen.tsx`, their tests; `src/locales/en.json`; `e2e/fixtures/{keys,menus}.ts`,
  `e2e/keys.spec.ts`.
- Goldens: `fixtures/golden/menu-bar-{classic,mac}.json`, `fixtures/sandboxes/golden/*` that hold a menu or
  `keymap-changed`.

## Produces

```rust
// crates/core/src/keymaps.rs
pub enum KeyContext { Panels, /** The viewer, while it is open. */ Viewer }     // "panels", "viewer"
impl KeyContext { pub const ALL: [Self; 2]; }

// crates/core/src/keymap.rs
pub enum KeyCommand { /* … */
    /// Opens the entry under the cursor in the viewer.
    View,                              // { "kind": "view" }
    /// An act of the open viewer.
    Viewer { act: ViewerAct },         // { "kind": "viewer", "act": "close" }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ViewerAct { Close, Rendered, Text, Hex, Info, Reload }
/// The viewer's keys where no module gives a keymap: Escape closes it.
pub fn default_viewer_keymap() -> Vec<KeyBinding>;

// crates/core/src/commands.rs
pub struct CoreCommand { /* … */ pub at: KeyContext }        // `Panels` on every row of today
pub struct Described   { /* … */ pub at: KeyContext }        // an action's: `Panels`

// command.rs: Snapshot { …, pub viewer_keymap: Vec<KeyBinding>, pub file_command_kinds: Vec<String> }
// event.rs:   Event::KeymapChanged { keymap, viewer_keymap, actions, menu }
```

| Command               | Id                | `applies`  | Menu        | Context menu | Classic              | Mac            |
| --------------------- | ----------------- | ---------- | ----------- | ------------ | -------------------- | -------------- |
| `View`                | `view`            | `Entry`    | File (0, 1) | `Entry`      | `F3`, `⌘Y`           | `⌘Y`           |
| `Viewer { Close }`    | `viewer-close`    | `Anywhere` | —           | —            | `Escape`, `F3`, `⌘Y` | `Escape`, `⌘Y` |
| `Viewer { Rendered }` | `viewer-rendered` | `Anywhere` | —           | —            | `1`                  | `1`            |
| `Viewer { Text }`     | `viewer-text`     | `Anywhere` | —           | —            | `2`                  | `2`            |
| `Viewer { Hex }`      | `viewer-hex`      | `Anywhere` | —           | —            | `3`                  | `3`            |
| `Viewer { Info }`     | `viewer-info`     | `Anywhere` | —           | —            | `4`                  | `4`            |
| `Viewer { Reload }`   | `viewer-reload`   | `Anywhere` | —           | —            | `⌘R`                 | `⌘R`           |

`core_commands()` lists `view` right after `open`, and the acts at the end, after `quit`.

| Key (`core.command.<id>`) | `.name`          | `.description`                                                        |
| ------------------------- | ---------------- | --------------------------------------------------------------------- |
| `view`                    | View             | Shows the file under the cursor over the panels, without changing it. |
| `viewer-close`            | Close the Viewer | Goes back to the panels.                                              |
| `viewer-rendered`         | Show Rendered    | Shows the file as it is meant to look.                                |
| `viewer-text`             | Show as Text     | Shows the file as text.                                               |
| `viewer-hex`              | Show as Hex      | Shows the bytes of the file.                                          |
| `viewer-info`             | Show the Info    | Shows what the system knows of the file.                              |
| `viewer-reload`           | Read Again       | Reads the file from the disk again.                                   |

`ui.keys.context.panels` "Panels" and `ui.keys.context.viewer` "Viewer" (`app/ui/src/locales/en.json`): the headings of
the two groups of the key editor.

### The engine's keys

- `Keys` keeps a `MergedKeymap` per context. The context is a parameter of `stored_changes`, `base_bindings`,
  `merged_with` and `merged_keymap`; nothing names `KeyContext::Panels` where both are meant. `menus.rs`, `buttons.rs`
  and `palette.rs` read the panels' alone; the modules' default keys go to `Panels` alone.
- **A command is known only in its own context.** `Registry::knows(command, context)`: a stored change that binds `View`
  in the viewer, or `viewer-close` in the panels, is dropped as an unknown command is; `edit` refuses it as it refuses
  an unknown one.
- `chord_taken` is asked with the bindings of the edit's own context, so `F3` may open in one and close in the other.
- `KeyEditorView.rows`: the rows of `Panels`, then those of `Viewer`; `dropped` holds both. `Reset` brings both back.
- The function-key notice looks at the panels' keymap alone.
- `refresh_keys` queues one `KeymapChanged` with both keymaps. The palette lists the commands of `Panels` alone.
- `presets.rs`: `Row` gains `context`; `preset(id, keys)` makes one `Keymap` per context. The tests that no preset binds
  a chord twice, nor a reserved one, run within each context.

### The keys in the window

`runCommand`'s `commandFor` is over every `kind`: `view` sends `viewer({ kind: 'open', panel: active })` on the entry
under the cursor (none: nothing); `viewer` goes to `viewerCommand`.

```ts
// app/ui/src/logic/viewer-command.ts — pure
/** The request an act of the viewer makes, or `null` when it does nothing on what is shown. */
export const viewerCommand: (act: ViewerAct, view: ViewerView) => ViewerRequest | null;
// app/ui/src/logic/use-viewer-keys.ts
/** The viewer's keys on the window while it is open and not `paused`. */
export const useViewerKeys: (options: { readonly paused: boolean }) => void;
```

- `rendered` is the first of `modes` that is before `text` in the order of the enum; none: `null`. `text`, `hex` and
  `info` are `null` when the file has no such mode or shows it already.
- **No key reaches a panel**: `useKeymap`'s listener returns while `snapshot.viewer` is not null, as for the breakdown.
- **No key reaches the native bar by accident**: while the viewer is open, a chord bound in the panels' keymap is always
  taken (`preventDefault`), bound in the viewer's or not; only `quit` goes through. Left alone, the bar's key equivalent
  would run `⌘⌫` or `F8` on the entries it covers. A chord bound in both (`⌘Y`) runs the viewer's. Quit is taken too,
  and asked by the hook. In a text field the chords of text editing (select all, copy, cut, paste, undo, redo, ⌘ and
  the arrows) stay the field's.
- **A key taken stays taken** until it is released, whatever modifiers go meanwhile (`logic/use-taken-keys.ts`):
  held, it does nothing on the panels once it has closed the viewer.
- **A choice made in the bar with the mouse** closes the viewer first and then runs, as with the breakdown (`runWith`);
  a file command (one that starts or asks for an operation) only closes it and runs nothing. The core says which:
  `KeyCommand::works_on_files`, exhaustive (actions, user commands, Save Selection; not eject), sent as
  `Snapshot.file_command_kinds`.
- `event.repeat` runs none of these acts again. Keys of an input method composing are its own.
- `paused` (a question, the settings, the palette, an outcome's dialog) stops the viewer's keys as it stops the panels'.
- `use-key-editor.ts` binds and frees in `row.context`, not in `'panels'`; `idOf` stays the command, which is in one
  context. `KeyRowModel` gains `context: KeyContext`; the editor draws a heading before the first row of each.

### The agent

`core_call`: `View` is `CoreCall::View`, `Viewer { act }` is `CoreCall::Viewer(act)`; so `plays` is true for all seven
and none is in `NOT_EXPOSED`. `CoreCall::View` sends `Open` and waits for the new `End::Viewed`: the snapshot has no
viewer, or one whose body is not `Opening`; it is looked at after the call and after each `ViewerChanged`, as the worker
may be done before the wait begins (01/03 sets `Opening` before it returns). `CoreCall::Viewer` reads the open viewer of
`engine.peek()`; with none open it is refused by `UnknownViewer`, and an act that does nothing (`rendered` without such
a mode, the mode shown already) is `Played::Done`. `Reload` and a change of mode end at `End::Viewed`, `Close` at
`End::Nothing`. **`list_commands` lists the exposed commands of both contexts**, or an agent could run what it
cannot find; their `applies` is `Anywhere`. What `read_window` says of the viewer is 09/01's.

## Tests

`crates/core/src/keymaps.rs`: negative `a_viewer_change_in_the_panels_context_is_left_out`; positive
`a_preset_has_bindings_per_context`. `keymap.rs`: `every_command_round_trips_through_json` gains the seven;
`the_default_viewer_keymap_closes_with_escape`. `commands.rs`: negative `no_command_of_the_viewer_is_in_a_menu`;
positive `the_core_commands_are_in_order` (the seven), `view_is_after_open_in_the_file_menu`,
`only_the_viewers_acts_are_of_its_context`.

`crates/engine/tests/it/keymap.rs`. `mod negative`: `a_viewer_command_bound_in_the_panels_is_refused`,
`a_panel_command_bound_in_the_viewer_is_refused`, `a_stored_change_in_the_wrong_context_is_dropped`,
`a_chord_taken_in_the_viewer_is_refused_there`, `the_palette_lists_no_act_of_the_viewer`. `mod positive`:
`a_chord_of_the_panels_is_free_in_the_viewer`, `a_change_of_one_context_leaves_the_other`,
`both_contexts_are_in_the_key_editor`, `reset_brings_both_contexts_back`, `without_a_preset_escape_closes_the_viewer`,
`both_keymaps_come_in_one_event`.

`modules/hotkeys/src/presets.rs`: `no_preset_binds_a_chord_twice_in_a_context`, `the_viewers_keys_are_the_table`,
`every_act_of_the_viewer_has_a_key_in_both_presets`.

`crates/control/src/player/calls/tests.rs`: negative `an_act_without_a_viewer_is_refused`,
`rendered_without_such_a_mode_does_nothing`; positive `view_waits_until_the_file_is_looked_at`,
`close_closes_the_viewer`. `crates/e2e/tests/it/agent/reads.rs`: `the_viewers_commands_are_listed`.

UI. `use-viewer-keys.test.tsx`, negative: `a paused viewer takes no key`,
`a panel's chord does nothing and is prevented`, `a file command's chord never reaches the native menu`,
`quit goes through`, `a repeated key runs once`; positive: `Escape closes the viewer`,
`⌘Y runs the viewer's command, not the panel's`. `use-keymap.test.tsx`: negative
`no key reaches a panel while the viewer is open`; positive `view opens the entry under the cursor`,
`a menu's choice closes the viewer first`. `viewer-command.test.ts`: one case per act, those that give `null` first.
`use-key-editor.test.tsx`: `a chord is added in the row's own context`. `reduce.test.ts`: `both keymaps are kept`.
`e2e/keys.spec.ts`: `the viewer's keys are a group of their own` (and its screenshot).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-module-hotkeys -p commander-control --locked`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then
  `cargo nextest run -p commander-app --locked`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the changes read (a new item in File, more bindings, nothing else), then
  without
- `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo fmt --all --check`
- `npm run test:ui`; `npm run test:e2e:ui`; `npm run lint:ts`; `npm run lint:code`; `npm run knip`

## Docs

- `docs/architecture/README.md`: the two contexts, whose keys count when, what goes through to the native bar; `at`.
- The page of the keys, where the presets' table is written (`grep -rn "⌃⌘" docs --include='*.md'`): the seven rows.

## Pre-flight

- `End::Viewed` and the listing of the viewer's commands are made here once; 02/04, 06/03 and 09/01 use them.
- No key that acts on files reaches a panel or the native bar while the viewer is open: tested in
  `use-viewer-keys.test.tsx`, and by F8 in 01/05's Playwright.
- `NOT_EXPOSED` stays at 15: all seven commands play.
- The viewer opens and is not drawn until 01/05: accepted between two commits of one branch.

## Commit

`feat(core): the viewer has a keymap of its own`
