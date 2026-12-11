# 009/05/01 — The cases

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** sandbox, e2e, ui, docs

The selection and the folder sizes proved in the sandbox, as every feature a person can try is (rules, 6): the case
file `fixtures/sandboxes/selection.toml`, negatives first, every case in its own folder, with its goldens and its
checklist; `selection` becomes a feature of the core (`CORE_FEATURES`) and has its test; the UI replays the cases
without a `command` step. A case file learns to lay out bytes that are not UTF-8 (`hex`), for the list that is not
text. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The sandbox cases"); "Safety and testing";
the plan's agent's calls 1–3 ([`readme.md`](./readme.md)).

## Consumes

01/04: the keys of the classic preset (Space → `toggle-by-key`, ⌘A, ⇧⌘A, ⇧⌘I, `*`, ⌃⌘=, ⌃⌘R) and the runner's
`CoreCall::Select`. 01/03: a run with a skipped item keeps it selected. 01/05: the mask dialog's `folders` box (its case
is `select-by-mask.toml`'s p6, already there). 02/04: `End::Settled { panel }` (a sizing's, a count's and a load's end),
Space's sizing in the runner, the size and count commands' calls. 02/03: `core.panel.counted`, `.counted.partial`.
02/02: `core.panel.summary.sized`, `.at-least`. 03/02: `Step::Command { panel, command }` (`do = "command"`), the UI's
skip of a case with a `command` step. 03/01: the compare form (`differ`, `folders`, `ignore-case`; Compare), the
statuses `core.panel.compared`, `.compared.none`. 03/03: `load-selection` and the statuses `core.panel.list.*`.
03/05: `save-selection`, the save form (`file`, `form`; Save), `WriteText` and its conflict question. The sandbox as
built: `CaseFile`, `FileSpec` (`crates/sandbox/src/case_file.rs`), `check_text_and_size` (`case_checks.rs`),
`Run::case` (`generate.rs`), `Content`, `write_file` (`careful_fs.rs`), `CaseFileError::TextAndSize`; the runner's
`root_reads_a_locked_folder` (`crates/e2e/tests/sandboxes/run.rs`); `TESTED`, `CORE_FEATURES`
(`crates/e2e/tests/sandboxes.rs`).

## Files

- `crates/sandbox/src/case_file.rs` — `FileSpec.hex`; `CaseFileError::TwoContents` in place of `TextAndSize`,
  `CaseFileError::BadHex`; the tests; the repository test's list gains `selection`.
- `crates/sandbox/src/case_checks.rs` — `check_contents` in place of `check_text_and_size` (at most one of `text`,
  `size`, `hex`; `hex` well formed).
- `crates/sandbox/src/careful_fs.rs` — `Content::Bytes(&[u8])`, written as is.
- `crates/sandbox/src/generate.rs` — `Run::case` writes a `hex` file as `Content::Bytes` (decoded by
  `case_file::hex_bytes`); `crates/sandbox/src/generate/tests.rs`.
- `fixtures/sandboxes/selection.toml` (new) — the cases below.
- `fixtures/sandboxes/golden/selection.txt`, `selection.json` (new, written by `UPDATE_GOLDEN=1`).
- `crates/e2e/tests/sandboxes.rs` — `TESTED = ["commands", "demo", "file-operations", "hotkeys", "panels",
  "select-by-mask", "selection"]` (`[&str; 7]`), `CORE_FEATURES = &["panels", "select-by-mask", "selection"]`,
  `the_selection_cases_hold`.
- `app/ui/e2e/sandboxes.spec.ts`, `sandbox-cases.ts` — nothing new unless a replayed case below needs it: the keys are
  `effective` already (01/04, 02/04), a `command` step skips its case (03/02).
- `docs/testing.md` — below.

## Produces

```rust
// crates/sandbox/src/case_file.rs
pub struct FileSpec { /* … */
    /// The content as hexadecimal byte pairs, spaces allowed between pairs (`ff fe 61 0a`): bytes that need not be
    /// UTF-8.
    pub hex: Option<String>,
}
pub enum CaseFileError { /* … */
    /// A file with more than one of `text`, `size` and `hex`.
    #[error("`{case}`: `{path}` has more than one of text, size and hex")]
    TwoContents { case: String, path: String },
    /// A `hex` that is not pairs of hexadecimal digits.
    #[error("`{case}`: the hex of `{path}` is not pairs of hexadecimal digits")]
    BadHex { case: String, path: String },
}
/// The bytes of a `hex` content; `None` when it is not pairs of hexadecimal digits (spaces between pairs ignored).
pub(crate) fn hex_bytes(hex: &str) -> Option<Vec<u8>>;

// crates/sandbox/src/careful_fs.rs
pub(crate) enum Content<'a> { /* … */ Bytes(&'a [u8]) }
```

**The case file** (`feature = "selection"`). Each case opens its own folder in the left panel (`open left <case>`)
first; "key" is a `key` step on the left panel (`modifiers` as written); "command" a `command` step on the left panel;
every case keeps its tree as laid out ("tree unchanged") unless said:

| #  | Kind     | Name                                                         | Tree (`home/<case>/…`)                                                   | Steps after the open, and what the `.txt` golden shows |
| -- | -------- | ------------------------------------------------------------ | ------------------------------------------------------------------------ | ------------------------------------------------------- |
| n1 | negative | the parent row is never selected by Space, ⌘A or *           | `a.txt`                                                                  | cursor `..`; key `Space` (nothing selected, the cursor on `a.txt`); key `a` [command] (`selected=1`); key `*` (`selected=0`) |
| n2 | negative | a link to a folder is counted as itself, never followed      | folders `box/`, `elsewhere/`; `elsewhere/big.bin` (size 1048576); link `box/to-elsewhere` → `../elsewhere` | cursor `box`; command `count-entries` → `core.panel.counted` with `files=0`, `folders=1`, `links=1` and the link's own size (12 bytes), never the 1 MiB |
| n3 | negative | a folder that cannot be read makes the count partial         | folders `box/`, `box/locked/` (mode `0o000`); `box/a.txt` (`abc`)       | cursor `box`; command `count-entries` → `core.panel.counted.partial` with `unreadable=1` and `size` 3 bytes |
| n4 | negative | loading a folder says only a file holds a list               | folder `docs/`, `a.txt`                                                  | cursor `docs`; command `load-selection` → `core.panel.list.not-a-file`, `selected=0` |
| n5 | negative | a list over 1 MiB is refused                                 | `big.txt` (size 1048577), `a.txt`                                        | cursor `big.txt`; command `load-selection` → `core.panel.list.too-large`, `selected=0` |
| n6 | negative | a list that is not UTF-8 is refused                          | `list.txt` (hex `ff fe 61 0a`), `a.txt`                                  | cursor `list.txt`; command `load-selection` → `core.panel.list.not-text`, `selected=0` |
| n7 | negative | saving onto an existing selection.txt asks and Skip keeps it | `a.txt` (`a`), `selection.txt` (`old`)                                   | select `a.txt`; command `save-selection`; answer `confirm` (the defaults: `selection.txt`, names) → the conflict question; answer `skip` → `operation-finished` done with a skipped line; `selection.txt` still `old` |
| p1 | positive | Space selects a folder, moves on and sizes it                | folder `docs/` with `docs/a.bin` (size 1000), `docs/b.bin` (size 24); `z.txt` | cursor `docs`; key `Space` → `docs` selected, the cursor on `z.txt`, then the settled panel with `core.panel.summary.sized(count=2, selected=1, size=1024 bytes)` |
| p2 | positive | ⌘A selects all, ⇧⌘A none, ⇧⌘I inverts                       | `a.txt`, `b.txt`, `c.txt`                                                | key `a` [command] (`selected=3`); key `a` [shift, command] (`selected=0`); cursor `a.txt`; key `Space` (`selected=1`, the cursor on `b.txt`); key `i` [shift, command] (`selected=2`: `b.txt`, `c.txt`) |
| p3 | positive | the same extension selects every .jpg, the case ignored      | `a.jpg`, `B.JPG`, `c.txt`, folder `d.jpg/`                               | cursor `a.jpg`; key `=` [control, command] → `selected=2` |
| p4 | positive | a copy that skips one item keeps it selected and Restore brings back the rest | `src/a.txt` (`new a`), `src/b.txt` (`b`), `dst/a.txt` (`old a`) | open left `src`; open right `p4`, then `dst`; select left `a.txt`, `b.txt`; run left `file-operations.copy`; answer `confirm`; answer `skip` (the conflict of `a.txt`) → the left panel listed again with `a.txt` selected (`selected=1`); key `r` [control, command] → `selected=2`. After: `dst/a.txt` `old a`, `dst/b.txt` `b`, `src/` unchanged |
| p5 | positive | of ten common files the eleventh, only in the right panel, is selected | `left/f01.txt` … `left/f10.txt` and `right/f01.txt` … `right/f11.txt`, each its own name as text | open left `left`; open right `p5`, then `right`; command `compare-panels`; answer `confirm` (the defaults) → left `selected=0`, `core.panel.compared.none`; right `selected=1` (`f11.txt`), `core.panel.compared(count=1)` |
| p6 | positive | a saved selection loads back to the same entries             | `a.txt`, `b.txt`, `c.txt`                                                | select `a.txt`, `c.txt`; command `save-selection`; answer `confirm` → done, the panel listed again with the cursor on `selection.txt` and `a.txt`, `c.txt` still selected (a saved list keeps the selection, ruling C5); key `a` [shift, command] (`selected=0`); command `load-selection` → `selected=2` (`a.txt`, `c.txt`), `core.panel.list.loaded-all(selected=2)`. After: `selection.txt` is `a.txt\nc.txt\n` |
| p7 | positive | the status line says the selected size, at least while a folder is not sized | `a.bin` (size 1000), `b.bin` (size 24), folder `docs/` with `docs/x.bin` (size 100) | select `a.bin`, `b.bin` → `core.panel.summary.sized(count=3, selected=2, size=1024 bytes)`; select `docs` → `core.panel.summary.at-least(count=3, selected=3, size=1024 bytes)`; command `size-selected-folders` → settled with `core.panel.summary.sized(count=3, selected=3, size=1124 bytes)` |

- n3 lays out a folder of mode `0o000`: `the_selection_cases_hold` is skipped where such a folder can still be read
  (`root_reads_a_locked_folder`, the tests run as root), as `the_panels_cases_hold` is; the runner's `Restore` gives
  the folder its mode back when the case ends.
- p5's twenty-one files are written with the sandbox's "now" as their date (no `age`), so no common file is newer.
- The UI replays n1, p1, p2, p3 and p4 by their keys and steps; n2–n7, p5, p6 and p7 hold a `command` step and are
  skipped with its reason.
- `npm run sandbox -- selection` lays out the fourteen folders; `EXPECTED.md` says each step in words (the `command`
  step: "In the left panel, choose “…” from the menu.").

## Tests

- `crates/sandbox/src/case_file.rs`, negative: `rejects_two_contents` (was `rejects_a_text_and_a_size`; also `text`
  with `hex`), `rejects_a_hex_that_is_not_pairs` (`"f"`, `"zz"` → `BadHex`). Positive: `reads_a_hex_content`
  (`hex = "ff fe 61 0a"` → `hex_bytes` is `[0xff, 0xfe, 0x61, 0x0a]`), `every_case_file_of_the_repository_is_valid`
  (with `selection`).
- `crates/sandbox/src/generate/tests.rs`, positive: `a_hex_file_is_written_byte_for_byte`.
- `crates/e2e/tests/sandboxes.rs`, positive: `the_selection_cases_hold` (skipped, with its line, where root reads a
  folder of mode 000); `every_case_file_has_its_test` and
  `every_registered_module_has_a_case_file` pass with the new feature.
- `app/ui/e2e/sandboxes.spec.ts` replays the five cases above with the others.

## Checks

- `cargo nextest run -p commander-sandbox`
- `npm run test:e2e:core` (fails only for the missing goldens), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the two new
  goldens read against the table (each status, `selected=`, the settled sizes, the trees), no other golden changed,
  then `npm run test:e2e:core` again
- `npm run test:e2e:ui`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run sandbox -- selection` once (into the ignored `sandbox/`): `EXPECTED.md` lists the fourteen cases

## Docs

`docs/testing.md`, "Sandboxes": `selection.toml`, 7 negative and 7 positive cases; `CORE_FEATURES` names `panels`,
`select-by-mask` and `selection`; a file's content is `text`, `size` (sparse) or `hex` (bytes that need not be text),
one of them at most.

## Commit

`test(sandbox): the selection's cases`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- p6 follows ruling C5: the save keeps `a.txt` and `c.txt` selected, so the case unselects all (⇧⌘A) before the load
  proves the list selects them again.
- p4 follows ruling C9: the copy's run ends `Done` with a skipped line, so `a.txt` (not in `done`) stays selected and
  `b.txt` (in `done`) does not; Restore (⌃⌘R) brings it back because a copy keeps names (01/02's `KEEPING`).
- The `command` steps of `count-entries` and `size-selected-folders` end at `End::Settled` through 03/02's shared
  `call`; `load-selection` too (03/03); `save-selection` at `End::Saved` (03/05).
- n3's folder of mode `0o000` is given its mode back by the runner's guard; nothing is removed outside the temporary
  folder; the trees of n1–n6 and p1–p3, p5, p7 stay unchanged byte for byte.
