# 021/06/02 — End to end

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** e2e, ui, docs

The flows no earlier step played, keyboard first, and the screens not yet taken. The plan's first acceptance line ("a
key, its menu item, its button and its line in the palette run the same action, and the menu shows the key the keymap
binds") is proved once in the core (the release build's modules composed, no UI) and once in the UI (the mocked core);
the bar's setting after `hello`, an activation under a question and the Mac preset are added to 02/04's
`menu.spec.ts` (F9 is 02/04's, F10 02/05's `quit.spec.ts`); the commands' settings section, a user command's output and
the function-key notice get their screenshots. Tests and fixtures only: no production code changes, unless a test finds
a defect, which is then fixed in this commit and named in the plan's conclusions. The design:
[`../00-design.md`](../00-design.md), "Testing", "Implementation" ("End to end"); the acceptance of
[`../readme.md`](../readme.md).

## Consumes

- 01/06: `KeymapEdit`, `Engine::edit_keymap`, `update_setting` of `hotkeys.preset` → `KeymapChanged`.
- 02/02: the snapshot's `menu`, `crates/e2e/tests/menu.rs` and its helpers (the release build's modules composed, the
  goldens `menu-bar-classic.json`, `menu-bar-mac.json`).
- 02/03–02/05: `set_menu`, `popup_menu`, `menu-activated`, `useNativeMenu` (`m:` and `p:` ids), `runCommand`, F9's
  popup of the whole bar, `ask_quit`, the quit question.
- 03/01: `Engine::context_menu`.
- 04/03, 04/05: a user command's run and its output view (`core.program.output.title`), `edit_user_commands`.
- 01/05: the function-key notice (`core.keys.function-keys.title`, `.text`) as a module view.
- 05/01–05/04: `ButtonBarView`, `edit_user_commands`' `save-button`, `Engine::find_commands`, the button bar and the
  palette on screen.
- The e2e as built: `app/ui/e2e/{open-browse.ts, core-mock.ts, fixtures/*.ts, screens.spec.ts}`, the specs of plans
  01–05 (`keys.spec.ts`, `menu.spec.ts` (02/04: F9, an activation of a popup item), `quit.spec.ts` (02/05: F10),
  `context-menu.spec.ts`, `user-commands.spec.ts`, `button-bar.spec.ts`, `palette.spec.ts`).

## Files

- `crates/e2e/tests/menu.rs` — the tests below.
- `app/ui/e2e/fixtures/menus.ts` (new) — the classic and the Mac `MenuBar` (File with New folder and its chord), the
  `keymap-changed` event of the Mac preset, the user command's output view, the function-key notice view.
- `app/ui/e2e/menu.spec.ts` (02/04's) — the flows below; `app/ui/e2e/one-keymap.spec.ts` (new).
- `app/ui/e2e/screens.spec.ts` — three screens;
  `app/ui/e2e/screenshots/screens.spec.ts/modern/{settings-commands,program-output,function-keys-notice}-{chromium,
  webkit}.png` (new, looked at before the commit).

## Produces

No interface. The flows, each a test:

- **One keymap, in the core** (`menu.rs`): the release build's modules composed with the classic preset; a button of
  `file-operations.make-folder` saved; then the chord bound to `RunAction { make-folder }` in the snapshot's keymap,
  File's item of the same command, the button's `runs` and the palette's line for "New folder" carry the same command,
  and the item's and the line's chord are the keymap's first chord (F7). With the Mac preset the same holds with ⇧⌘N.
- **One keymap, in the UI** (`one-keymap.spec.ts`): F7, File › New folder (`menu-activated` of the item's id read from
  `set_menu`), the button and the palette's line each send the same `run_action` (`file-operations.make-folder`,
  `left`), once each.
- **The menus in the UI** (`menu.spec.ts`, added to 02/04's F9 flows): the bar is set after `hello` with the keymap's
  chords; a `menu-activated` while a question is shown runs nothing; choosing the Mac preset on the settings screen
  sends `update_setting` `hotkeys.preset` `mac`, the pushed `keymap-changed` resets the bar (`set_menu` again, New
  folder with ⇧⌘N) and F7 then sends nothing.

## Tests

- `crates/e2e/tests/menu.rs`, `mod negative`: `a_freed_chord_leaves_the_menu_item_and_the_palette_line_without_it`
  (F7 unbound: File › New folder and its palette line have `chord: None`),
  `an_entry_action_is_greyed_alike_in_the_menu_the_button_and_the_palette` (an empty folder, a button of
  `file-operations.rename`: its File item, the button and its palette line all disabled); `mod positive`:
  `a_key_its_menu_item_its_button_and_its_palette_line_run_the_same_command`,
  `the_mac_preset_moves_the_key_in_the_menu_and_the_palette_alike`.
- `app/ui/e2e/one-keymap.spec.ts`, `describe('negative cases')`: `a greyed button and a greyed palette line send
  nothing`; `describe('positive cases')`: `F7, the menu item, the button and the palette line send the same
  run_action`.
- `app/ui/e2e/menu.spec.ts`, added to its blocks: `describe('negative cases')`: `a menu activation while a question is
  shown runs nothing`; `describe('positive cases')`: `the bar is set after hello with the keymap's chords`, `the Mac
  preset moves New folder's key in the menu and F7 sends nothing`.
- `app/ui/e2e/screens.spec.ts`: `the commands' settings section looks the same` (one command, one button),
  `a user command's output looks the same`, `the function-key notice looks the same`.

## Checks

- `npm run test:e2e:core`
- `npm run test:e2e:update --workspace app/ui` for the three new screenshots only (look at both images of each),
  then `npm run test:e2e:ui` (every other screenshot unchanged)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`

## Docs

`docs/testing.md`, "Where things live": `crates/e2e/tests/menu.rs` (the bar's goldens and the one-keymap check),
`app/ui/e2e/menu.spec.ts`, `one-keymap.spec.ts`.

## Commit

`test(e2e): one keymap across the menu, the buttons and the palette`

## Pre-flight

- The writer's `menus.spec.ts` would have repeated 02/04's F9 and 02/05's F10 flows next to 02/04's `menu.spec.ts`:
  its remaining flows go into `menu.spec.ts`, and F9 and F10 are not played twice.
- `crates/e2e/tests/menu.rs` registers `CommandsModule` since 04/04, so a button and a user command can be saved in
  the core's one-keymap test.
