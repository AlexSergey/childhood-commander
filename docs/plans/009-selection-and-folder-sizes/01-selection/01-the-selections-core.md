# 009/01/01 — The selection's core

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, e2e, app, ui

Everything of the selection the core declares, before the engine applies it: the requests `select` takes
(`SelectRequest`), the selection commands a key runs (`SelectHow`), which folders a sizing takes (`SizeScope`), every
new `KeyCommand` of the global plan (declared here, run by the step that builds its command), the fifteen core commands
with their texts, menu places and context places, the two settings of Space, and the mask rule of the "Folders too"
box (`NamePattern::selects_with`). Nothing runs them yet: a key bound to one of the new commands, its menu item and
its palette line do nothing in the UI until their step (the keymap's `commandFor` runs nothing for a kind it does not
handle). Because `KeyCommand` is sent in the snapshot, the bindings are regenerated in this step. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core": `selection.rs`, `keymap.rs`, `name_pattern.rs`,
"The core's commands", "Settings", "Dictionary keys"); decisions 1, 2, 14; agent's calls 1, 15, 20.

## Consumes

Plan 021: `CoreCommand`, `core_commands()` (`crates/core/src/commands.rs`), `MenuPlace::new`, `MenuId`,
`ContextPlace`, `Applies` (`Anywhere`, `Entry`, `Selection`), the `catalog!` of `crates/core/src/texts.rs`,
`core_settings()` (`crates/core/src/settings/core_settings.rs`), `CoreSection::Panels`, `SettingDescriptor::new`,
`in_section`, `SettingKind::Toggle`, `SettingValue::Toggle`. Plan 026: `NamePattern` (`parse`, `matches`, `selects`),
`MaskMode`. Plan 002: `KeyCommand` (`crates/core/src/keymap.rs`), `CursorMove`, `EntryId`, `EntryKind`.

## Files

- `crates/core/src/selection.rs` (new) — `SelectRequest`, `SelectHow`, `impl From<SelectHow> for SelectRequest`,
  `SizeScope` and their tests.
- `crates/core/src/keymap.rs` — the eight new `KeyCommand` variants (below), after `SelectByMask`; the test
  `every_command_round_trips_through_json` lists them; the wire tests below.
- `crates/core/src/commands.rs` — the fifteen `CoreCommand`s after `unselect-by-mask`, in the order of the table
  below; the tests (`the_core_commands_are_the_thirty_five_in_order`, the places).
- `crates/core/src/settings/mod.rs` — `SPACE_ADVANCES_SETTING`, `SPACE_SIZES_FOLDER_SETTING`.
- `crates/core/src/settings/core_settings.rs` — the two toggles after the divider, in `CoreSection::Panels`, shown;
  the doc comment of `core_settings`; the tests.
- `crates/core/src/settings/schema.rs` — its tests that index the views (`views[7]` is now `views[9]`: two core
  settings more) and list the sections (`["general", "panels", "confirmations", "module.alpha", "module.beta"]`).
- `crates/core/src/name_pattern.rs` — `NamePattern::selects_with` and its tests.
- `crates/core/src/texts.rs` — thirty catalog constants (the fifteen names and descriptions), each with its doc line.
- `crates/core/locales/en.json` — their English and the four setting texts, in key order.
- `crates/core/src/lib.rs` — `mod selection;`, `pub use selection::{SelectHow, SelectRequest, SizeScope};`, the two
  setting constants in the `pub use settings::{…}` list.
- `crates/engine/src/settings.rs` — the tests that list the sections: `the_view_lists_general_panels_and_confirmations`
  (was `the_view_lists_general_and_confirmations_and_not_the_empty_panels`, now `["general", "panels",
  "confirmations"]`) and `a_module_setting_brings_its_section_after_the_core` (`["general", "panels",
  "confirmations", "module.demo"]`, the module's section at index 3).
- `crates/engine/tests/context_menu.rs` — `helpers::background()` gains `None` and the three selection commands.
- `crates/e2e/tests/menu.rs` — `name_of` names the new context commands; `the_context_menu_of_an_entry`,
  `the_context_menu_of_the_selection`, `the_context_menu_of_the_background` list them.
- `fixtures/golden/menu-bar-classic.json`, `fixtures/golden/menu-bar-mac.json` — rewritten: the Selection and View
  menus gain their items (no chord yet: no preset binds them).
- `app/tauri/tests/bindings.rs` — `listed::<SelectHow>` and `listed::<SizeScope>` after `listed::<MaskMode>` (both
  imported); `app/ui/src/ipc/bindings.generated.ts` — regenerated, never edited.
- `app/ui/e2e/sandbox-cases.ts` — `effective`: the eight new kinds join the cases that return `null` (a key the UI
  replays without a core step), so the switch stays exhaustive; their own steps map them later (01/04 `select`, 02/04
  the sizes, 03/02 and 03/03 compare and lists, 04/02 the breakdown).

## Produces

```rust
// crates/core/src/selection.rs (new)
//! The selection's requests: what `select` does to a panel's selection, and which folders a sizing takes.

/// What `select` does to a panel's selection; the parent row is never selected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SelectRequest {
    /// Selects the entry, or unselects it (a click, later).
    Toggle { entry: EntryId },
    /// Space: `Toggle`, then, as the settings say, sizes the entry when it is a folder of unknown size
    /// (`core.panels.space-sizes-folder`) and moves the cursor to the next row (`core.panels.space-advances`).
    ToggleByKey { entry: EntryId },
    /// Shift with an arrow: the cursor moves as `to` says; the rows it leaves, from where it was up to the row it lands
    /// on (that one excluded), take the state the first of them did not have. A cursor that cannot move toggles its
    /// own row.
    Sweep { to: CursorMove },
    /// Selects every entry.
    All,
    /// Unselects every entry.
    None,
    /// Selects what is not selected and unselects what is.
    Invert,
    /// Adds every file with the extension of the cursor's file (case ignored); nothing for a folder or no extension.
    SameExtension,
    /// Selects again the names kept before the panel's last operation, those still listed, when the panel shows the
    /// folder they were kept in.
    Restore,
}

/// The selection commands a key can run: `SelectRequest` without an entry, the same tags on the wire, so the UI
/// sends `how` as the request.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SelectHow { Sweep { to: CursorMove }, All, None, Invert, SameExtension, Restore }
// each variant and field with its doc line, as `SelectRequest`'s

impl From<SelectHow> for SelectRequest {
    /// Tag for tag: `Sweep { to }` → `Sweep { to }`, `All` → `All`, …
    fn from(how: SelectHow) -> Self;
}

/// Which folders `size_folders` sizes: the selected ones (the cursor's when nothing is selected), or every folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SizeScope { Selection, All }

// crates/core/src/keymap.rs, after `SelectByMask`, each with its doc line as the design gives it
pub enum KeyCommand { /* … */
    Select { how: SelectHow },          // {"kind":"select","how":{"kind":"all"}}
    SizeFolders { which: SizeScope },   // {"kind":"size-folders","which":"selection"}
    CancelSizing,                       // {"kind":"cancel-sizing"}
    CountEntries,                       // {"kind":"count-entries"}
    ShowBreakdown,                      // {"kind":"show-breakdown"}
    ComparePanels,                      // {"kind":"compare-panels"}
    SaveSelection,                      // {"kind":"save-selection"}
    LoadSelection,                      // {"kind":"load-selection"}
}

// crates/core/src/name_pattern.rs
impl NamePattern {
    /// `selects` when `folders` is off; with `folders` a folder is taken as `matches` takes it (by any include mask,
    /// not only a `…/` one, and no exclusion refusing it; an exclusion alone takes every folder it does not exclude);
    /// the parent row never.
    pub fn selects_with(&self, name: &str, kind: EntryKind, folders: bool) -> bool;
}

// crates/core/src/settings/mod.rs
/// Space moves the cursor to the next row after it toggles (a toggle, on by default).
pub const SPACE_ADVANCES_SETTING: &str = "core.panels.space-advances";
/// Space on a folder of unknown size also sizes it (a toggle, on by default).
pub const SPACE_SIZES_FOLDER_SETTING: &str = "core.panels.space-sizes-folder";
```

- On the wire: `{"kind":"toggle","entry":4}`, `{"kind":"toggle-by-key","entry":4}`,
  `{"kind":"sweep","to":{"kind":"next"}}`, `{"kind":"all"}`, `{"kind":"none"}`, `{"kind":"invert"}`,
  `{"kind":"same-extension"}`, `{"kind":"restore"}`; `SelectHow` has the same tags; `SizeScope` is `"selection"` or
  `"all"`. No code names the variant `None` through a glob import (it would shadow `Option::None`).
- `selects_with(name, kind, false)` is `selects(name, kind)`; `selects_with(name, EntryKind::Folder, true)` is
  `matches(name, EntryKind::Folder)`; `File` and `Link` as `selects`; `Parent` false. No second copy of the glob.
- **The core's commands** (`core_commands()`, after `unselect-by-mask`, in this order); names and descriptions
  `texts::COMMAND_<ID>_NAME` / `_DESCRIPTION` (the id upper-cased, `-` as `_`):

  | Id                       | Command                                                  | Applies   | Menu (group, order) | Context          |
  | ------------------------ | -------------------------------------------------------- | --------- | ------------------- | ---------------- |
  | `select-moving-previous` | `Select { how: Sweep { to: CursorMove::Previous } }`     | Anywhere  | —                   | —                |
  | `select-moving-next`     | `Select { how: Sweep { to: CursorMove::Next } }`         | Anywhere  | —                   | —                |
  | `select-all`             | `Select { how: All }`                                    | Anywhere  | Selection 2, 0      | Background       |
  | `unselect-all`           | `Select { how: None }`                                   | Anywhere  | Selection 2, 1      | Background       |
  | `invert-selection`       | `Select { how: Invert }`                                 | Anywhere  | Selection 2, 2      | Background       |
  | `select-same-extension`  | `Select { how: SameExtension }`                          | Entry     | Selection 2, 3      | —                |
  | `restore-selection`      | `Select { how: Restore }`                                | Anywhere  | Selection 2, 4      | —                |
  | `compare-panels`         | `ComparePanels`                                          | Anywhere  | Selection 3, 0      | —                |
  | `save-selection`         | `SaveSelection`                                          | Selection | Selection 4, 0      | —                |
  | `load-selection`         | `LoadSelection`                                          | Entry     | Selection 4, 1      | —                |
  | `size-selected-folders`  | `SizeFolders { which: SizeScope::Selection }`            | Selection | View 1, 0           | —                |
  | `size-all-folders`       | `SizeFolders { which: SizeScope::All }`                  | Anywhere  | View 1, 1           | —                |
  | `count-entries`          | `CountEntries`                                           | Selection | View 1, 2           | Entry, Selection |
  | `show-breakdown`         | `ShowBreakdown`                                          | Entry     | View 1, 3           | Entry            |
  | `cancel-sizing`          | `CancelSizing`                                           | Anywhere  | —                   | —                |

- **Catalog and English** (`texts.rs`, `en.json`):

  | Key                                                  | English |
  | ---------------------------------------------------- | ------- |
  | `core.command.select-moving-previous.name` / `.description` | `Select and move up` / `Selects or unselects the entry under the cursor and moves the cursor up.` |
  | `core.command.select-moving-next.name` / `.description` | `Select and move down` / `Selects or unselects the entry under the cursor and moves the cursor down.` |
  | `core.command.select-all.name` / `.description`      | `Select all` / `Selects every entry of the panel.` |
  | `core.command.unselect-all.name` / `.description`    | `Unselect all` / `Unselects every entry of the panel.` |
  | `core.command.invert-selection.name` / `.description` | `Invert the selection` / `Selects what is not selected and unselects what is.` |
  | `core.command.select-same-extension.name` / `.description` | `Select the same extension` / `Selects every file with the extension of the file under the cursor.` |
  | `core.command.restore-selection.name` / `.description` | `Restore the selection` / `Selects again what was selected before the last operation in this folder.` |
  | `core.command.compare-panels.name` / `.description`  | `Compare the panels…` / `Selects in each panel the entries the other panel lacks or holds otherwise.` |
  | `core.command.save-selection.name` / `.description`  | `Save the selection…` / `Writes the names or the paths of the selected entries to a text file.` |
  | `core.command.load-selection.name` / `.description`  | `Load the selection` / `Selects the entries named in the text file under the cursor.` |
  | `core.command.size-selected-folders.name` / `.description` | `Compute the selected folders' sizes` / `Computes how much the selected folders hold, or the folder under the cursor.` |
  | `core.command.size-all-folders.name` / `.description` | `Compute every folder's size` / `Computes how much each folder of the panel holds.` |
  | `core.command.count-entries.name` / `.description`   | `Count the selection` / `Counts the files, folders and links the selection holds and their size.` |
  | `core.command.show-breakdown.name` / `.description`  | `Where the space goes` / `Lists what the folder under the cursor holds, the largest first.` |
  | `core.command.cancel-sizing.name` / `.description`   | `Stop computing sizes` / `Stops computing the sizes of the panel's folders.` |
  | `core.panels.space-advances.label` / `.description`  | `Space moves to the next entry` / `After Space selects or unselects an entry, the cursor moves on.` |
  | `core.panels.space-sizes-folder.label` / `.description` | `Space computes a folder's size` / `Space on a folder also counts how much it holds.` |

  The setting texts are not catalog constants: the catalog's check reads them from `core_settings()`.
- **Settings**: `core_settings()` is theme, locale, divider, `core.panels.space-advances`,
  `core.panels.space-sizes-folder` (both `SettingKind::Toggle`, `SettingValue::Toggle(true)`,
  `in_section(CoreSection::Panels)`, shown), then the four confirmations. The Panels section is listed from now on:
  the settings view's sections are `general`, `panels`, `confirmations`, then the modules'.
- **Context menus** after this step: Background — `make-folder`, `make-file`, separator, `select-by-mask add`,
  `select-by-mask remove`, separator, `select-all`, `unselect-all`, `invert-selection`; Entry — as today, then a
  separator, `count-entries`, `show-breakdown`; Selection — as today, then a separator, `count-entries` (the menu order
  puts View after File and Selection).

## Tests

- `crates/core/src/selection.rs`, negative: `a_request_without_its_entry_does_not_deserialize`
  (`{"kind":"toggle"}` → error), `an_unknown_kind_does_not_deserialize` (`{"kind":"select-everything"}` → error).
  Positive: `the_requests_are_tagged_on_the_wire` (every request's JSON as listed above),
  `select_how_has_the_requests_tags` (each `SelectHow` serializes as `SelectRequest::from` of it does),
  `size_scope_is_kebab_case_on_the_wire` (`"selection"`, `"all"`, both ways).
- `crates/core/src/keymap.rs`, positive: `every_command_round_trips_through_json` (with the eight new commands),
  `the_selection_commands_are_tagged_on_the_wire` (`Select { how: All }` → `{"kind":"select","how":{"kind":"all"}}`,
  `SizeFolders { which: All }` → `{"kind":"size-folders","which":"all"}`, `CancelSizing` → `{"kind":"cancel-sizing"}`).
  The default keymap is unchanged (17 bindings).
- `crates/core/src/commands.rs`, negative: `no_core_command_id_is_repeated`, `no_core_command_is_repeated` (kept,
  over thirty-five). Positive: `the_core_commands_are_the_thirty_five_in_order` (was `…_twenty_…`; the fifteen ids
  after `unselect-by-mask`), `the_core_commands_have_the_designs_places` (the Selection and View places, the context
  places of the table, `select-moving-previous` and `cancel-sizing` with no menu place),
  `each_core_command_has_its_name_and_description_keys` (kept: covers the thirty new keys).
- `crates/core/src/settings/core_settings.rs`, positive: `the_core_declares_its_settings_in_order` (with the two),
  `the_space_settings_are_shown_toggles_in_panels_on_by_default`.
- `crates/core/src/name_pattern.rs`, negative: `with_folders_the_parent_row_is_never_selected` (`*` and `*/` on `..`
  with `folders`), `with_folders_an_exclusion_still_refuses_a_folder` (`*|tmp` with `folders` on the folder `tmp` →
  false), `without_folders_a_file_mask_takes_no_folder` (`*.txt` on the folder `old.txt`, `folders` off → false).
  Positive: `with_folders_a_file_mask_takes_a_folder` (`*.txt` on the folder `old.txt`, `folders` on → true; the file
  `a.txt` → true), `with_folders_an_exclusion_alone_takes_every_other_folder` (`|tmp` → the folder `docs` true, `tmp`
  false).
- `crates/core/src/texts.rs` (kept): every key the core emits is in English, English holds no other.
- `crates/engine/src/settings.rs` and `crates/core/src/settings/schema.rs`: the tests named in "Files".
- `crates/engine/tests/context_menu.rs`: the background menu's tests pass with the new `background()`.
- `crates/e2e/tests/menu.rs`, positive: the three context-menu tests with the lists above; `the_classic_bar_is_the_golden`,
  `the_mac_bar_is_the_golden` on the rewritten goldens.
- `app/tauri/tests/bindings.rs`: `no_listed_type_names_an_unlisted_one`, `the_generated_bindings_are_up_to_date`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read (`KeyCommand` gains eight
  kinds, `SelectHow` and `SizeScope` are new), then `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (fails only on the two `menu-bar-*.json`), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff
  read (the Selection menu's groups 2–4 and the View menu's group 1, no chord; no sandbox golden changed), then
  `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run lint:ts`, `npm run lint:code`, `npx vitest run src/logic src/ipc` (in `app/ui`)

## Docs

`docs/architecture/README.md`, "The keymap": a key may run twenty-four kinds of command (`KeyCommand`, was sixteen);
the core's commands gain the fifteen of the selection and the sizes (named, placed in the Selection and View menus and
the context menus; each runs from the step that builds it). Nothing else: 01/02 documents the selection, 05/03 checks
every doc (ruling C7).

## Commit

`feat(core): the selection's requests, commands and settings`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- This step creates every type a later step sends and the controller's ruling C11 keeps it so: `SelectRequest`,
  `SelectHow`, `SizeScope` (listed in `tests/bindings.rs` here; 02/04 regenerates nothing for it) and the eight
  `KeyCommand` kinds. `Tally` is not made here (02/02 makes it with the walk).
- The Docs line above was added by the cross-check (ruling C7: "sixteen kinds" would be wrong after this commit).
- The menu goldens show no chord for the new items until 01/04 binds them; ⌘A, ⌘=, ⌘- and ⇧⌘I appear in 01/04
  (ruling C10), ⌥⇧Enter in 02/04.
