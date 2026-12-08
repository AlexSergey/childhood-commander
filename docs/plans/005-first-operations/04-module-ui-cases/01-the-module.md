# 005/04/01 — The module `file-operations`

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** modules, core, engine, testing,
docs

`commander-module-file-operations` (`modules/file-operations`): eight actions, each turning the target into one
`Operation` and requesting it — never asking, never reading a file. The items are the selection, else the cursor's
entry (the parent row is never one); a copy and a move go `Into` the other panel's folder, a copy under a new name and
a rename `As` the entry's own name in its own folder, a new folder and a new file start with the core's "New folder"
or "New file" made free in the folder (never empty); the executor asks every question. `Target` gains the other
panel's folder so the module can propose it without IO, and `ModuleContext` the user's locale, in which the start
name is worded. The
crate is built and tested here and registered in step 04 with its case file. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The module `file-operations`"); decisions 1, 4 and 5;
agent's calls 1, 2, 9, 10 and 18 of the design; agent's calls 1, 2 and 10 of [the plan](./readme.md); review focus 7 of
[the global plan](../readme.md).

## Consumes

Plan 01: `Operation::{MakeFolder, MakeFile, Copy, Move, Delete}`, `Destination::{Into, As}`, `CopyOptions::default()`,
`DeleteMode`, `ActionDescriptor { id, applies, default_keys: Vec<KeyChord> }`, `check_listed` (with `As`: one item, a
plain name). Plan 002/006: `ModuleDescriptor::new`, `Locales`, `Module`, `ModuleContext`, `Outcomes::request`,
`Applies`, `KeyChord`, `Modifier`, `Target`, `EntryRef`, `ModuleHarness` (`new`, `cursor`, `select`, `run`,
`run_unchecked`, `check_outcomes`), `check_module`, `check_outcome_texts`, `FakeFolderSource`, `Node`, `FolderSource`,
`ListingSink`, `SourceError`, `ModuleError::Source`, `Locale`, `core_dictionary`, `DictionaryError`. Plan 006:
`NameSet`, `free_name`.

## Files

- `modules/file-operations/Cargo.toml` (new) — `commander-module-file-operations`, the description "New folder, new
  file, copy, move, rename and delete: each action requests one operation; the executor asks and acts.",
  `[lints] workspace = true`, the workspace's `edition`, `rust-version`, `license`, `publish`; `commander-core`;
  `[dev-dependencies]` `commander-testing`. The workspace's `members = ["app/tauri", "crates/*", "modules/*"]` takes
  it as it is.
- `modules/file-operations/src/lib.rs` (new) — `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`,
  `FileOperationsModule`, `impl Module`.
- `modules/file-operations/src/actions.rs` (new) — the eight descriptors and `operation_of`.
- `modules/file-operations/locales/en.json` (new) — the sixteen texts.
- `crates/core/src/name_question.rs` — `start_name` (plan's call 10); `crates/core/src/texts.rs`,
  `crates/core/locales/en.json` — `core.name.new-folder` "New folder", `core.name.new-file` "New file";
  `crates/core/src/lib.rs` — exports `start_name`.
- `crates/core/src/module.rs` — `ModuleContext.locale: &'a Locale` and `ModuleContext::new(.., locale)`; its two test
  calls; `crates/engine/src/actions.rs` passes the engine's locale; `crates/testing/src/harness.rs` passes English.
- `crates/core/src/target.rs` — `Target.other_folder` (plan's call 1); every `Target { … }` literal
  (`crates/core/src/{module.rs, target.rs, listed.rs}`, `crates/testing/src/harness.rs`,
  `crates/engine/src/panels.rs`) gains it.
- `crates/engine/src/panels.rs` — `Panel::target(&self, panel, other_folder: &Location)`; its callers in
  `crates/engine/src/{actions.rs, operations.rs}` pass the other panel's location.
- `crates/core/src/listed.rs` — `check_listed`'s doc comment: the other folder may also be read from
  `target.other_folder`; the signature stays (`other_folder` is passed by both callers).
- `crates/testing/src/harness.rs` — `ModuleHarness::other_folder(path)`; `check_outcomes` checks against
  `target.other_folder`; the doc comment's "the harness has one panel" sentence follows.
- `Cargo.lock` — the new crate.
- `docs/architecture/modules.md`, `docs/architecture/README.md` — below.

## Produces

```rust
// crates/core/src/target.rs
pub struct Target {
    pub panel: PanelId, pub folder: Location,
    /// The other panel's folder: where a copy or a move is proposed to go.
    pub other_folder: Location,
    pub cursor: Option<EntryRef>, pub selected: Vec<EntryRef>,
}

// crates/testing/src/harness.rs
impl ModuleHarness<'_> {
    /// The other panel shows `path` (zone 1); the harness's own folder until set.
    #[must_use] pub fn other_folder(self, path: &Path) -> Self;
}
```

```rust
// crates/core/src/name_question.rs
/// `core.name.new-folder` (`Folder`) or `core.name.new-file` (any other kind) in `locale`, English when the locale
/// has no core dictionary; the name itself when `taken` does not hold it, else `free_name(name, kind, taken)`, else
/// the name (the executor's field then says it is taken).
pub fn start_name(kind: EntryKind, locale: &Locale, taken: &NameSet) -> Result<String, DictionaryError>;

// crates/core/src/module.rs
pub struct ModuleContext<'a> { /* … as today, then: */ pub locale: &'a Locale }

// modules/file-operations/src/lib.rs
/// New folder, new file, copy, move, rename and delete; each action requests one operation.
#[derive(Debug)]
pub struct FileOperationsModule { descriptor: ModuleDescriptor }
impl FileOperationsModule {
    /// The id `file-operations`, the eight actions with their default keys, no settings, its texts.
    pub fn new() -> Result<Self, DescriptorError>;
}
impl Module for FileOperationsModule {
    fn descriptor(&self) -> &ModuleDescriptor;
    /// Requests `operation_of(action, target)`; an action it does not know fails `ERROR_INTERNAL`; nothing to act on
    /// (no item) requests nothing.
    fn run(&self, action: &ActionId, target: &Target, cx: &ModuleContext<'_>, out: &mut dyn Outcomes)
        -> Result<(), ModuleError>;
}

// modules/file-operations/src/actions.rs
pub(crate) const ACTIONS: [(&str, Applies, &[(&str, &[Modifier])]); 8] = [
    ("copy",        Applies::Selection, &[("F5", &[])]),
    ("copy-as",     Applies::Entry,     &[("F5", &[Modifier::Shift])]),
    ("move",        Applies::Selection, &[("F6", &[])]),
    ("rename",      Applies::Entry,     &[("F6", &[Modifier::Shift])]),
    ("make-folder", Applies::Anywhere,  &[("F7", &[])]),
    ("make-file",   Applies::Anywhere,  &[("F4", &[Modifier::Shift])]),
    ("trash",       Applies::Selection, &[("F8", &[]), ("Delete", &[])]),
    ("delete",      Applies::Selection, &[("F8", &[Modifier::Shift]), ("Delete", &[Modifier::Shift])]),
];
/// The operation an action asks for: `None` when the target holds nothing to act on. `start` is the new item's
/// start name, read by `run` only for `make-folder` and `make-file` (the folder listed through `cx.folders`).
pub(crate) fn operation_of(name: &str, target: &Target, start: Option<String>) -> Option<Operation>;
```

`operation_of`, with `items` = the selection's locations when it is not empty, else the cursor's alone:

| Action        | Operation                                                                                          |
| ------------- | -------------------------------------------------------------------------------------------------- |
| `copy`        | `Copy { items, to: Into(target.other_folder), options: CopyOptions::default() }`                   |
| `copy-as`     | `Copy { items: [cursor], to: As { folder: target.folder, name: cursor's file name }, options }`    |
| `move`        | `Move { items, to: Into(target.other_folder), options }`                                          |
| `rename`      | `Move { items: [cursor], to: As { folder: target.folder, name: cursor's file name }, options }`    |
| `make-folder` | `MakeFolder { parent: target.folder, name: start_name(Folder, cx.locale, &taken)? }`              |
| `make-file`   | `MakeFile { parent: target.folder, name: start_name(File, cx.locale, &taken)? }`                  |
| `trash`       | `Delete { items, mode: DeleteMode::Trash }`                                                        |
| `delete`      | `Delete { items, mode: DeleteMode::Permanent }`                                                    |

The `As` name is `cursor.location.path.file_name()` (the exact `OsStr`, never `EntryRef.name`). `taken` is the
`NameSet` of the names `cx.folders.list(&target.folder.path, cx.cancel, sink)` gives (lossy, as `free_name` takes
them); a listing that fails ends the action `ModuleError::Source(error)`, a `DictionaryError` `ModuleError::Failed`
with the core's `MODULE_FAILED`. The module's texts
(`locales/en.json`): `file-operations.action.<name>.name` and `.description` for the eight, e.g. `copy` "Copy" / "Copy
the selection, or the item under the cursor, to the other panel's folder.", `copy-as` "Copy as" / "Copy the item
under the cursor in its own folder under a new name.", `move` "Move", `rename` "Rename", `make-folder` "New folder",
`make-file` "New file", `trash` "Move to Trash", `delete` "Delete permanently" (its description says it cannot be
undone); no other text.

## Tests

`modules/file-operations/src/lib.rs`, `mod tests`, on `ModuleHarness` over a `FakeFolderSource` rooted at
`/fixture` (`home/` with `a.txt`, `b.txt`, `photos/`; `other/` empty), the other folder `/fixture/other`:

- Negative:
  - `an_empty_folder_offers_no_copy` (the harness on `other/`, no cursor: `run("copy")` is
    `HarnessError::NotApplicable`).
  - `the_parent_row_is_never_an_item` (the engine's target never carries the parent row: a `Target` with the cursor
    `None` and nothing selected — what the engine builds on `..` — requests nothing for `trash`, and `copy` does not
    apply).
  - `copy_as_needs_the_cursor` (`run("copy-as")` with only a selection and no cursor: `NotApplicable`).
  - `an_unknown_action_fails_internal` (`run_unchecked` of an id the descriptor lacks fails `ERROR_INTERNAL`).
  - `the_module_never_asks` (every action's `HarnessRun.questions` is empty).
  - `a_folder_that_cannot_be_listed_requests_no_new_folder` (`FakeFolderSource` failing the folder: `make-folder`
    fails with its `SourceError`, nothing requested).
- Positive:
  - `copy_names_the_selection_into_the_other_folder` (`a.txt`, `b.txt` selected: `Copy { [home/a.txt,
    home/b.txt], Into(/fixture/other), default }`).
  - `copy_without_a_selection_names_the_cursor` (cursor on `photos`: `[home/photos]`).
  - `rename_is_a_move_as_in_its_own_folder` (cursor on `a.txt`: `Move { [home/a.txt], As { home, "a.txt" } }`).
  - `copy_as_is_a_copy_as_in_its_own_folder`.
  - `make_folder_and_make_file_start_with_the_cores_names` (`MakeFolder { name: "New folder" }`, `MakeFile { name:
    "New file" }` in English).
  - `a_new_folder_proposes_a_free_start_name` (the listing holds `New folder` and `new folder 2`: `New folder 3`).
  - `the_trash_and_the_permanent_delete_have_their_keys` (the descriptor: `trash` on `F8` and `Delete`, `delete` on
    `Shift+F8` and `Shift+Delete`, `copy` on `F5`, …, `make-file` on `Shift+F4`).
  - `every_action_requests_what_check_listed_accepts` (each of the eight on a cursor and a selection: `run` passes
    the harness's contract check, which calls `check_listed` with `target.other_folder`).
  - `the_module_keeps_the_contract` (`check_module` is empty: every text present, none unused).
- `crates/core/src/target.rs`: the existing tests build `Target` with `other_folder`.
- `crates/core/src/name_question.rs`: negative `a_taken_start_name_is_numbered` (`New folder` taken → `New folder 2`),
  `an_unknown_locale_falls_back_to_english`; positive `the_start_names_are_the_cores_words` (`Folder` → `New folder`,
  `File` → `New file`).
- `crates/testing/src/harness.rs`: negative `a_copy_to_a_folder_not_shown_is_unlisted` (a module copying to
  `/elsewhere`: `RequestsUnlisted`); positive `the_other_folder_is_shown` (a copy into the harness's
  `other_folder`: no problem).
- `crates/engine/src/operations.rs` (existing tests): a requesting test module that copies into
  `target.other_folder` is accepted (`a_copy_to_the_other_panel_lists_both_panels_again` builds its operation from
  it).

## Checks

- `cargo nextest run -p commander-module-file-operations -p commander-core -p commander-testing -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps` (a module on the core alone, its third-party list empty), `npm run check:machete`

## Docs

- `docs/architecture/modules.md`: "The contract in short" — `default_keys` (several keys per action, the registry
  refusing a key bound twice); a module that requests an operation (`Outcomes::request`, data only, the executor asks
  every question), with `file-operations` as the example; `Target.other_folder`; `ModuleContext.locale`.
- `docs/architecture/README.md`, "Crates": the row `commander-module-file-operations` ("built; registered by plan
  005's case step"); "The core's model / Modules and operations": `Target.other_folder`.

## Commit

`feat(modules): the file-operations module — eight actions, each one operation`
