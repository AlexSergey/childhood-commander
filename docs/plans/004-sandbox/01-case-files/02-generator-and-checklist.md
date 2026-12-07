# 004/01/02 — The generator and the checklist

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** sandbox

`generate` writes a case file into a folder: a fresh sandbox with its marker, its home and its Trash, or the top-up
of one it made before; it never removes, never overwrites and never writes through a link. `checklist` writes the
`EXPECTED.md` of a run by hand. The library only: the binary is step 03. The design:
[`../00-design.md`](../00-design.md), "The sandbox folder", "The generator", "Implementation" ("The generator", the
sandbox's `generate.rs` and `checklist.rs` tests); agent's calls 5 and 7 of the design; agent's calls 4 and 5 of
[the plan](./readme.md); review focus 2 (a sandbox folder that is a link, a link on a written path), 4 and 8 (the mode
set last, `EXPECTED.md` saying how to remove it) of [the global plan](../readme.md).

## Consumes

01/01: `CaseFile`, `Case`, `CaseKind`, `DirSpec`, `FileSpec`, `LinkSpec`, `Step`, `Side`, `Expected`, `age_seconds`
(`case_path.rs`),
`SandboxMarker`, `MarkerError`, `SANDBOX_MARKER`, `SANDBOX_MARKER_LIMIT`. Plan 002: `FixtureTree`, `tree_report`.

## Files

- `crates/sandbox/src/generate.rs` (new) — `generate`, `Generated`, `GenerateError`; the layout, the marker's check,
  the top-up.
- `crates/sandbox/src/careful_fs.rs` (new, crate-private) — the checked writes below; the only code of the crate that
  writes to a disk.
- `crates/sandbox/src/checklist.rs` (new) — `checklist`.
- `crates/sandbox/src/case_path.rs` — `moment` and its test.
- `crates/sandbox/src/lib.rs` — the modules and the exports.

## Produces

```rust
// generate.rs — as the design spells them
pub fn generate(case_file: &CaseFile, folder: &Path, now: Timestamp) -> Result<Generated, GenerateError>;
#[derive(Debug, PartialEq, Eq)]
pub struct Generated { pub fresh: bool, pub written: Vec<PathBuf>, pub kept: Vec<PathBuf> }
#[derive(Debug, thiserror::Error)]
pub enum GenerateError { NotASandbox { folder: PathBuf }, Marker { folder: PathBuf, error: MarkerError },
                         OtherFeature { folder: PathBuf, feature: String, features: Vec<String> },
                         ThroughLink { path: PathBuf }, NotAFolder { path: PathBuf },
                         Write { path: PathBuf, source: std::io::Error } }   // the design's messages
// checklist.rs
pub fn checklist(case_file: &CaseFile) -> String;
// case_path.rs, crate-private
pub(crate) fn moment(now: Timestamp, age: Option<&str>) -> Timestamp;   // now − age_seconds, saturating at 0; no age: now
// lib.rs: pub use checklist::checklist; pub use generate::{GenerateError, Generated, generate};

// careful_fs.rs, crate-private; every path is absolute, below the canonical sandbox folder
pub(crate) enum Made { Written, Kept }
pub(crate) fn make_folders(base: &Path, relative: &Path, out: &mut Vec<(PathBuf, Made)>) -> Result<(), GenerateError>;
pub(crate) fn write_file(path: &Path, content: Content<'_>) -> Result<Made, GenerateError>;   // create_new
pub(crate) enum Content<'a> { Text(&'a str), Size(u64), Empty }
pub(crate) fn make_link(path: &Path, target: &str) -> Result<Made, GenerateError>;
pub(crate) fn set_time(path: &Path, at: Timestamp) -> Result<(), GenerateError>;    // File::set_times, never a link
pub(crate) fn set_mode(path: &Path, mode: u32) -> Result<(), GenerateError>;        // fs::set_permissions
```

**The folder.** `folder` is checked with `symlink_metadata`: a link is `ThroughLink { path: folder }`, anything but a
folder `NotAFolder`. A missing `folder` is made: its nearest existing ancestor is canonicalized once (`/var` →
`/private/var`), then each missing component is made by `fs::create_dir`, one by one, each checked first; from then
on every path is under the canonical folder. `fresh` is a folder that was missing or empty (`read_dir` yields
nothing).

**The marker of a folder that is not empty.** `<folder>/.commander-sandbox` read with `symlink_metadata`: missing, a
link, not a regular file, more than `SANDBOX_MARKER_LIMIT` bytes or not UTF-8 is `NotASandbox` (nothing is written);
a text `SandboxMarker::parse` refuses is `Marker`; a marker that does not name `case_file.feature` is
`OtherFeature { features: <the marker's, sorted> }`. Its `now()` replaces the `now` argument for everything written.

**The layout, in this order** (each written path appended to `written`, each already there to `kept`):
`.commander-sandbox` (fresh only: `SandboxMarker::new(now, [feature]).render()`, `create_new`; never rewritten),
`home`, `home/.Trash`, `EXPECTED.md` (`checklist(case_file)`, `create_new`), then case by case: its `dir`s, its
`file`s, its `link`s, in the file's order. `.commander-data` is never made (the app's `DataFolder::open` makes it).

- `make_folders`: from `base` down `relative`, each component read with `symlink_metadata`: a link is
  `ThroughLink`, a non-folder `NotAFolder`, missing is `fs::create_dir` (`Written`); a folder already there is
  `Kept` (listed in `kept` only when it is a `dir` of the case file or a layout folder, never as an implicit parent).
- `write_file`, `make_link`: the parent made by `make_folders` first; the path itself read with `symlink_metadata`:
  a link is `ThroughLink`; anything else already there is `Kept`, untouched (a changed file, a folder, an older
  `EXPECTED.md`); missing: `OpenOptions::new().write(true).create_new(true)` then `write_all` for a text, `set_len`
  for a size (sparse), nothing for an empty file; `std::os::unix::fs::symlink(target, path)` for a link. An
  `AlreadyExists` from `create_new` is `Kept` too. Every other IO error is `Write { path, source }`.
- **Times**, after every write: each `written` path that is not a link, deepest first (most components first, then
  the order written), gets `moment(now, age)` — its spec's age, `now` for everything without one (implicit folders,
  `home`, `home/.Trash`, `EXPECTED.md`, the marker) — as its modified and accessed time (`File::open` then
  `File::set_times`; a folder opens read-only on macOS).
- **Modes**, last: each written `dir` and `file` with a `mode`, deepest first, `fs::set_permissions` with
  `Permissions::from_mode(mode)`; so a `0o000` folder is closed after everything below it is written and timed.
- Nothing calls `remove_*`, `rename`, `create_dir_all` or opens a path for writing without `create_new`.

**`checklist`**, exactly (LF line ends, one blank line between blocks, a trailing LF):

```
# Sandbox: demo

Negative cases first. Nothing outside this folder may change.

- [ ] **1. a peek at a file shows that it is not a folder and changes nothing** (negative)
  - In the left panel, put the cursor on `notes.txt`.
  - In the left panel, run `demo.peek`.
  - `home/notes.txt` still holds “notes”.
  - Nothing in the sandbox changed.
- [ ] **2. a peek lists a folder's entries with their sizes** (positive)
  - In the left panel, put the cursor on `photos`.
  - In the left panel, run `demo.peek`.
  - `home/photos/a.jpg` is 2 048 bytes.

To start again: `rm -rf sandbox/demo`, then `npm run sandbox -- demo`.
```

- Steps: `open` "In the left panel, open `<name>`.", `parent` "In the right panel, go up.", `cursor` "In the left
  panel, put the cursor on `<name>`.", `select` "In the left panel, select `a`, `b`.", `activate` "Make the right
  panel active.", `run` "In the left panel, run `<action>`."
- Expectations: `text` "`<path>` holds “<text>”." (a negative case: "still holds"), `size` "`<path>` is 2 048
  bytes." (thousands grouped by a space; `1` is "1 byte"), `folder` "`<path>` is a folder.", `link` "`<path>` is a
  link to `<target>`.", `absent` "`<path>` is gone."; a negative case ends "Nothing in the sandbox changed."
- When a `dir` of the file has a mode without `0o700`, the last line reads "To start again:
  `chmod -R u+rwx sandbox/<feature>`, then `rm -rf sandbox/<feature>`, then `npm run sandbox -- <feature>`."

## Tests

Every test builds its folder in a `FixtureTree::build(&[])` and its case file with `CaseFile::parse`; `now` is
`Timestamp::from_secs(1_700_000_000)`; a test that sets a mode without `0o700` gives `0o700` back before the tree is
dropped.

- `generate.rs` — negative `refuses_a_folder_that_is_not_empty_and_has_no_marker` (a folder holding `notes.txt`:
  `NotASandbox`, `tree_report` of the folder unchanged), `refuses_a_damaged_marker` (`hello\n` →
  `Marker { error: Signature }`), `refuses_a_sandbox_of_another_feature` (`demo` then `panels` into one folder →
  `OtherFeature { feature: "panels", features: ["demo"] }`), `refuses_a_folder_that_is_a_link` (`ThroughLink`, the
  link's target still empty), `refuses_a_link_inside_on_a_written_path` (a sandbox of one file, then a link
  `home/photos` → `<tree>/outside`, then a top-up whose case file adds `home/photos/a.jpg`:
  `ThroughLink { path: …/home/photos }`, `outside/` still empty), `refuses_a_file_where_a_folder_goes` (a file
  `home/photos` put there: `NotAFolder`), `never_overwrites_a_changed_file_when_topping_up` (`home/notes.txt` rewritten
  to `mine`, a top-up: it holds `mine` and is in `kept`, `EXPECTED.md` changed by hand is kept too),
  `never_removes_an_entry_it_did_not_make` (`home/extra.txt` added by hand is there after a top-up, untouched); also
  `refuses_a_marker_that_is_a_link` (`NotASandbox`).
- positive `makes_the_layout_with_marker_home_and_trash` (`fresh`; `written` starts with `.commander-sandbox`,
  `home`, `home/.Trash`, `EXPECTED.md`; the marker is `SandboxMarker::new(now, ["demo"]).render()`; `EXPECTED.md` is
  `checklist`; no `.commander-data`), `writes_texts_sizes_as_sparse_files_and_links` (a text read back; a
  `2_147_483_648`-byte file whose `MetadataExt::blocks() * 512` is under 1 MiB; a link whose `read_link` is `../x`
  and whose `symlink_metadata` is a link), `sets_ages_from_now_and_modes_last` (an age `3d` → modified
  `1_699_740_800`; an implicit folder and `home` → `1_700_000_000`; `home/locked` `0o000`; `home/ro` `0o555` holding
  `home/ro/a.txt`), `tops_up_what_is_missing` (`home/notes.txt` moved out of the sandbox with `fs::rename` into the
  tree's `aside/`, and a case file grown by `home/new.txt`: both are in `written` of the top-up, the rest in `kept`,
  `fresh` is false), `keeps_the_markers_now_when_topping_up` (made at `1_700_000_000`, topped up with
  `1_800_000_000`: the new entry's time is `1_700_000_000`, the marker byte for byte unchanged),
  `makes_a_missing_folder_and_its_parent` (`<tree>/sandbox/demo`, neither there), `a_link_above_the_folder_is_resolved`
  (`<tree>/via` → `<tree>/real`, generating into `<tree>/via/demo` writes under `<tree>/real/demo`).
- `case_path.rs` — positive `an_age_counts_back_from_now` (`moment(1_700_000_000, "90s")` is `1_699_999_910`,
  `"3d"` is `1_699_740_800`, none is `now`, an age past the epoch is `0`).
- `checklist.rs` — positive `lists_negatives_first_with_steps_and_expectations` (the exact text above, from the two
  cases of `demo` written in the test), `a_negative_case_ends_with_nothing_changed`,
  `every_step_and_expectation_has_its_sentence` (each `Step` and each expectation kind, `size = 1` "1 byte",
  `2_147_483_648` "2 147 483 648 bytes"), `a_locked_folder_says_how_to_remove_it` (`mode = 0o000` → the `chmod` line).

## Checks

- `cargo nextest run -p commander-sandbox`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:machete`

## Docs

None (the generator is documented with its binary in plan 04's `docs/testing.md`).

## Commit

`feat(sandbox): the generator writes and tops up a sandbox, and its checklist`
