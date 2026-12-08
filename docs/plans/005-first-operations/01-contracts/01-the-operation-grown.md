# 005/01/01 — The operation grown

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** core, operations, engine, testing,
app

The operation as data learns what plan 005's actions need: a new empty file, a destination that is either a folder
(`Into`) or one item under a new name (`As`, which makes rename and copy under a new name), the copy's options (the mask
and the verify) and its kind, moved from the dry run into the core so the engine and the report can name it. The mask
is the core's one `NamePattern`. `check_listed`, the dry run's would-be acts, the guard and the engine's touched
folders follow, so a request of each new shape passes or is refused exactly as the design says. No IPC type changes:
`Operation` is never sent. Nothing calls the new shapes but tests; the module of plan 04 is their first user.

The design: [`../00-design.md`](../00-design.md), "Implementation" ("The operation", the `operation.rs`,
`name_pattern.rs`, `destination.rs` (its type) and `listed.rs` tests, "Dictionary keys" for the pattern's problems);
agent's call 17; [this plan's](./readme.md) calls 1–4.

## Consumes

Plan 002: `Operation`, `Location`, `check_listed`, `Target`, `EntryKind`. Plan 004: `would_be_acts`, `WouldBe`,
`DryRunRecord`, `ActRecord`, `GuardedOperations`, `each_path`. Plan 006: `TextKey`, `core_text`, the catalog macro.

## Files

- `crates/core/src/operation.rs` — `Operation` grown, `Operation::kind`, `OperationKind` (moved here), `CopyOptions`.
- `crates/core/src/destination.rs` (new) — `Destination` and its three functions (the answered destination comes with
  01/04).
- `crates/core/src/name_pattern.rs` (new) — `NamePattern`, `PatternProblem`.
- `crates/core/src/listed.rs` — the new shapes; `is_plain_name` over `&OsStr`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the three pattern problems.
- `crates/core/src/lib.rs` — `mod destination; mod name_pattern;`, exports `CopyOptions`, `Destination`,
  `NamePattern`, `OperationKind`, `PatternProblem`.
- `crates/operations/src/dry_run.rs` (+ `dry_run/tests.rs`) — `OperationKind` and `operation_kind` removed (the core's
  are used), `would_be_acts` learns `MakeFile` and `As`.
- `crates/operations/src/guarded.rs` (+ `guarded/tests.rs`) — `operation.kind()`; `each_path` treats `Rename` and
  `CopyAs` as it treats `Copy` and `Move`.
- `crates/operations/src/lib.rs` — `OperationKind` no longer exported from here.
- `crates/engine/src/operations.rs` — `touched_folders` learns `MakeFile` and `Destination`; the tests build the new
  shapes.
- `crates/testing/src/harness.rs`, `crates/testing/src/recording_operations.rs`, `crates/engine/tests/support/mod.rs`,
  `crates/core/src/view.rs`, `app/tauri/src/adapters.rs`, `app/tauri/src/compose/tests.rs` — compile with the new
  shapes (`to: Destination::Into(..)`, `options: CopyOptions::default()`).

## Produces

```rust
// commander-core, operation.rs — as the design spells them
pub enum Operation {
    MakeFolder { parent: Location, name: String },
    MakeFile { parent: Location, name: String },
    Copy { items: Vec<Location>, to: Destination, options: CopyOptions },
    Move { items: Vec<Location>, to: Destination, options: CopyOptions },
    Delete { items: Vec<Location>, mode: DeleteMode },
}
impl Operation {
    pub fn locations(&self) -> Vec<&Location>;   // sources, then `parent` or `to.folder()`
    pub fn kind(&self) -> OperationKind;
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CopyOptions { pub only: Option<NamePattern>, pub verify: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]   // `TS` comes with 01/03
#[serde(rename_all = "kebab-case")]
pub enum OperationKind { MakeFolder, MakeFile, Copy, Move, Rename, CopyAs, Trash, DeletePermanently }

// destination.rs
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination { Into(Location), As { folder: Location, name: OsString } }
impl Destination {
    pub fn folder(&self) -> &Location;
    /// `Into`: `folder.join(item.file_name()?)`; `As`: `folder.join(name)` (whatever the item).
    pub fn target_of(&self, item: &Path) -> Option<PathBuf>;
    /// `As` whose folder is the parent of `item` (same zone).
    pub fn is_rename_of(&self, item: &Location) -> bool;
}

// name_pattern.rs — no IO
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamePattern { include: Vec<Mask>, exclude: Vec<Mask> }   // `Mask` private: lowercased text, folders only
impl NamePattern {
    pub fn parse(text: &str) -> Result<NamePattern, PatternProblem>;
    pub fn matches(&self, name: &str, kind: EntryKind) -> bool;
    /// No exclusion and an include of `*` alone.
    pub fn is_everything(&self) -> bool;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PatternProblem { Empty, TwoBars, EmptyMask }
impl PatternProblem { pub fn text(self) -> Text; }   // core.field.problem.pattern.empty | two-bars | empty-mask
```

- **`kind()`**: `MakeFolder` → `MakeFolder`, `MakeFile` → `MakeFile`, `Copy` with `Into` → `Copy`, with `As` →
  `CopyAs`; `Move` with `As`, one item and `to.is_rename_of(item)` → `Rename`, any other `Move` → `Move`; `Delete` by
  its mode → `Trash` or `DeletePermanently`.
- **`NamePattern::parse`**: trimmed; empty → `Empty`; more than one `|` → `TwoBars`; the part before `|` and the part
  after it are split at `;`, each mask trimmed; an empty mask between two `;` or around `|` → `EmptyMask`, except an
  empty include part before `|` (`|*.tmp`), which means "everything but". A mask ending in `/` matches folders only.
  A mask with neither `*` nor `?` matches when the name contains it. Names and masks are compared after
  `to_lowercase`. `*` matches any run of characters (none included), `?` exactly one `char`. A name matches when it
  matches one include (or the include is empty) and no exclude. The matcher is iterative (two indices and a
  backtrack point), never recursive, so a long name cannot exhaust the stack.
- **`check_listed`**: `MakeFolder` and `MakeFile`: `parent` shown and `name` plain (an empty name is refused: the
  module always proposes a start name, plan 04). `Copy` and `Move`:
  sources listed (as today), `to.folder()` shown; with `As`, exactly one item and a plain `name`. `Delete` unchanged.
- **`would_be_acts`**: `MakeFolder` and `MakeFile` → `to: parent.join(name)` (an empty name, which `check_listed`
  never lets through, would give `parent/`, which the reach refuses as not plain). `Copy` and `Move` → for each item
  `from: item`, `to:
  to.target_of(item)`; the act is `operation.kind()`. `Delete` unchanged. `DryRunRecord.operation` is
  `operation.kind()`.
- **`each_path`**: a missing `to` with a `from` is `NotPlain` for `Copy`, `Move`, `Rename` and `CopyAs`.
- **`touched_folders`** (engine): `MakeFolder` and `MakeFile` → `parent`; `Copy` and `Move` → the items' parents and
  `to.folder()`; `Delete` unchanged.
- **Dictionary** (`en.json`, the catalog): `core.field.problem.pattern.empty` "Type at least one mask, such as *.txt.",
  `core.field.problem.pattern.two-bars` "Use “|” only once: the masks after it are left out.",
  `core.field.problem.pattern.empty-mask` "A mask between “;” is empty.".

## Tests

- core `operation.rs`, negative: `an_as_destination_takes_one_item` (a `Move` with `As` and two items in their own
  folder is `Move`, not `Rename`), `a_move_as_in_another_folder_is_a_move`; positive: `make_file_lists_its_parent`,
  `kind_names_rename_and_copy_as` (`Move` `As` in the item's folder → `Rename`, `Copy` `As` → `CopyAs`),
  `kind_names_every_shape` (the eight kinds), `a_copy_lists_its_sources_then_the_destinations_folder` (the existing
  `a_copy_lists_every_source_then_the_destination` and its move twin rewritten with `Into`),
  `an_operation_kind_serializes_kebab_case` (`"copy-as"`, `"delete-permanently"`).
- core `destination.rs`, negative: `an_item_without_a_name_has_no_target_into_a_folder` (`/`),
  `as_in_another_folder_is_not_a_rename`, `as_in_another_zone_is_not_a_rename`; positive:
  `into_keeps_the_exact_file_name` (an item named with the bytes `b"bad\xff.txt"` through `OsStr::from_bytes`: the
  target's file name has the same bytes), `as_targets_its_own_name`, `as_in_the_items_folder_is_a_rename`.
- core `name_pattern.rs`, negative: `an_empty_pattern_is_refused` (`""`, `" "` → `Empty`), `two_bars_are_refused`
  (`"*|a|b"`), `an_empty_mask_is_refused` (`"*.txt;;*.md"`, `"*.txt|"`), `an_excluded_name_does_not_match` (`"*|*.tmp"`
  refuses `a.tmp`), `a_folder_mask_skips_files` (`"build/"` refuses the file `build`),
  `a_question_mark_needs_one_character` (`"a?"` refuses `a`); positive: `star_matches_everything` (and `is_everything`),
  `masks_are_case_insensitive` (`"*.TXT"` takes `a.txt`), `a_plain_word_matches_a_part` (`"port"` takes `report.pdf`),
  `semicolons_join_masks`, `an_exclusion_alone_means_everything_but` (`"|*.tmp"` takes `a.txt`, refuses `b.tmp`),
  `a_folder_mask_takes_a_folder`, `every_problem_has_its_text`, and the proptest `star_matches_any_name` (any `String`
  of up to 300 `char`s, any kind).
- core `listed.rs`, negative: `make_file_with_a_slash_is_refused`, `make_folder_named_dot_is_refused` (`.`, `..`,
  `a/b`), `an_empty_new_item_name_is_refused` (`MakeFolder` and `MakeFile` with `""`),
  `an_as_with_two_items_is_refused`, `an_as_with_an_empty_name_is_refused`, `an_as_into_an_unshown_folder_is_refused`;
  positive: `a_new_item_with_a_plain_name_is_allowed` (`New folder`, `New file`), `an_as_with_a_non_utf8_name_is_plain`,
  `a_copy_into_the_other_folder_is_allowed`.
- operations `dry_run/tests.rs`, positive: `would_be_acts_of_each_operation` (grown: `MakeFile`, `Copy` `As`, `Move`
  `As` → `rename`), `the_record_names_each_operations_kind` (grown with `make-file`, `rename`, `copy-as`).
- operations `guarded/tests.rs`, negative: `a_rename_without_a_destination_name_is_not_plain`,
  `a_new_folder_with_an_empty_name_is_not_plain` (a `MakeFolder` with `""` built by hand, past `check_listed`: refused
  `NotPlain`, the executor never called); positive: `a_sandbox_admits_a_new_file` (`MakeFile { parent: home, name:
  "New file" }`: the executor is called).
- engine `operations.rs`, positive: `a_finished_rename_lists_its_folder_again`,
  `a_requested_operation_is_handed_to_the_port_as_built` (grown with a `Copy` carrying `CopyOptions { only: Some(..),
  verify: true }`).

## Checks

- `cargo nextest run -p commander-core -p commander-operations -p commander-engine -p commander-testing -p
  commander-app`
- `cargo check -p commander-operations --release`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md`, "Modules and operations": the operation's shapes (`MakeFile`, `Destination`,
`CopyOptions`, `OperationKind` in the core). `docs/plans/009-selection-and-folder-sizes/00-design.md` only if a name of
`NamePattern` differs from what it cites.

## Commit

`feat(core): the operation grows: a new file, a destination, the copy's options and the mask`
