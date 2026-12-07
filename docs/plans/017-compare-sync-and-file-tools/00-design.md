# 017 — Comparing and synchronising folders, file tools: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, compare, digest, engine,
operations, system, modules, store, app, ui, testing, sandbox, e2e, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up two ideas (removed with this plan):

- **Synchronise folders**: comparing the panels shows what differs; the user also needs to make two folders the same:
  copy what is missing or newer from one to the other, through all their subfolders (the user, 2026-12-06).
- **File tools**: small tools on files are missing: checking that a download is intact, cutting a big file into parts
  and joining them back, and seeing whether two files are the same (the user, 2026-12-06, from the survey of the
  menus).

## Goals

1. **Compare two folders** (by default the two panels' folders), through all subfolders or one level: pairs matched
   by name, compared by size, date and optionally content; each pair marked **same**, **only left**, **only right**,
   **newer left**, **newer right** or **different**; so the missing, new, changed and same files are found.
2. **Filters**: only the differences, the same ones, one side, a name pattern (the pattern language of plan
   [012](../012-search/00-design.md)), files only, empty folders shown or not.
3. **Synchronise**: one way (left to right or back: copy the new, update the changed), two ways (each side gets what
   it lacks and the newer version), empty folders created or not; deleting what the target lacks by rules (all, or
   those matching a pattern) as a separate, explicit choice.
4. **The plan before the act**: every entry's action shown (copy →, copy ←, delete, skip) and changeable; nothing
   written until the user confirms the list; each act checked again right before it.
5. **Checksums**: made (CRC32, MD5, SHA-1, SHA-256, SHA-512, BLAKE3) for the selected files, one sum file or one per
   file; verified from a sum file, or from one sum pasted, each file reported matching, different, missing or
   unreadable; the failed ones verified again alone; an optional verify after a copy.
6. **Split and combine**: a file cut into parts of a chosen size or a preset, with a small description holding the
   original's name, size and checksum; the parts joined back and checked.
7. **Compare two files by content**: identical or not, and for binary files the first differing offsets.
8. All of it off the UI's thread, big files streamed in blocks, stoppable, with progress.

## Non-goals

- Text compare with the differences highlighted line by line and the editor's highlighting: plan
  [014](../014-editor-and-text-compare/readme.md); this plan's file compare opens it for text files.
- Marking the differences in the two panels by selection ("compare the panels" in one folder): plan
  [009](../009-selection-and-folder-sizes/00-design.md).
- Synchronising with an archive (the idea [sync with an archive](../../ideas/sync-with-archive.md); archives are plan [016](../016-archives/readme.md)) and remote
  folders (plan [022](../022-connections/readme.md)): they come when those zones give a `FolderSource` and a writer.
- Scheduled or automatic synchronisation: never ([`../../rules.md`](../../rules.md), rule 8).

## Design

### Where the code lives

- **`commander-compare`** (new, `crates/compare`, depends on `commander-core`): no IO; pairs two trees read through
  `FolderSource`, classifies each pair, applies the filters, builds the sync plan as data. The engine runs it and owns
  the compare view (the crate table grows `commander-engine → commander-compare`).
- **`commander-digest`** (new, `crates/digest`, depends on `commander-core`, `crc32fast`, `md-5`, `sha1`, `sha2`,
  `blake3`): the algorithms over a stream of blocks, the sum-file formats (read and write), the split description.
  Used by `commander-compare` (content), `commander-operations` (combine, verify after copy) and the engine's `Digests`
  port for modules. `blake3` is shared with plan 012's duplicates.
- **`commander-module-file-tools`** (`modules/file-tools`): the actions `checksums-make`, `checksums-verify`, `split`,
  `combine`, `compare-contents`, their forms and reports; it reads digests through a new `Digests` port of its
  `ModuleContext` (a file hashed in blocks, cancellable; two files compared) and requests writes as `Operation`s.
- **`commander-operations`**: the new operations `Synchronise`, `CreateFile`, `Split`, `Combine`, and the copy's
  verify; the only writer.
- Reading goes through the `ContentSource` port (plan 012, shared with the viewer of plan
  [013](../013-viewer/readme.md)).

### Compare

```
CompareOptions { left: Location, right: Location, depth: All | One, by: { size, date, content },
                 date_tolerance: Seconds(u32), ignore_hour_shift: bool, filter: CompareFilter }
Pair { path: RelativePath, left: Option<Meta>, right: Option<Meta>, state: Same | OnlyLeft | OnlyRight
       | NewerLeft | NewerRight | Different, action: CopyRight | CopyLeft | DeleteLeft | DeleteRight | Skip }
```

- Names are matched in Unicode normalized form, case ignored when either volume ignores it.
- Dates: a tolerance of 2 s (exFAT and FAT volumes), an option to ignore an exact one-hour shift (summer time on such
  volumes). Content: compared byte by byte only for pairs of equal size, in blocks, stopped at the first difference.
- A link is compared as a link (its target text), never followed; a folder against a file of the same name is
  **different** and its action is skip, always.
- The compare view is the engine's, like a panel: a `RowWindow` of pairs, the two sides' columns, the filter, the
  counts per state. Events `CompareProgress`, `CompareChanged`; commands `start_compare`, `set_compare_filter`,
  `set_pair_action { pairs, action }`, `synchronise`, `close_compare`. Enter on a pair of files opens the file compare
  (text: plan 014).

### Synchronise

- **Modes** set the default actions: **one way** (only on one side, or newer there → copy across), **mirror** (one way
  plus delete what the target lacks), **two ways** (copy each way; **different** with no newer side → skip, the user
  picks). "Create empty folders" on or off. Mirror is a preset of one way with deletion on, not a mode of its own.
- **Deletion** of what one side lacks is off by default; on, it can be limited by a pattern ("delete only `*.tmp`");
  it always goes to the Trash, never permanently, and its own confirmation names the items or their count and the
  first names ([`../../restrictions/deletion-safety.md`](../../restrictions/deletion-safety.md)).
- **The confirmation** sums the plan: copies each way, replacements, deletions, bytes. Confirmed, the engine requests
  `Operation::Synchronise { steps: Vec<SyncStep { action, from, to, expect: Expect { left, right } }> }`.
- **The run** (`commander-operations`): each step checks `expect` (size, date, identity as the compare saw them); an
  item changed or gone since is skipped and reported, never overwritten. Copies go the way plan
  [005](../005-first-operations/00-design.md) copies (a temporary name, then into place); a replaced item goes to the
  Trash; deletions go through the single deletion point to the Trash. Progress, cancel between steps (and inside a
  big file), a report of what was done, skipped and failed. The copy's conflict question (plan
  [006](../006-dialogs/00-design.md)) is not asked again for a replacement the user confirmed in the list; any
  conflict the list did not show is asked.

### File tools

- **Checksums made**: the module hashes through `Digests` and requests `Operation::CreateFile { in, name, text }`
  (never replacing: an existing name is the conflict question). Formats: `<hex>  <name>` lines for MD5, SHA-*, BLAKE3
  (`checksums.sha256` or `<file>.sha256`), the `<name> <crc>` format with `.sfv` for CRC32; names relative, with `/`.
- **Verified**: Enter or the action on a sum file; the format and the algorithm from the extension, else the line
  shape and length (also the `ALGO (name) = hex` form); each listed file relative to the sum file's folder; a report
  with one row per file, the failed ones first, "verify the failed again". One sum pasted into the form checks the
  cursor's file.
- **Verify after copying**: an option of plan 005's copy; the executor re-reads source and copy and compares their
  digests (BLAKE3), the copy reported damaged when they differ.
- **Split**: `Operation::Split { item, part_size, to }`; presets 25 MB (mail), 100 MB, 700 MB, 4.7 GB, 4 GiB − 1 B
  (the FAT32 limit), or a size or a count of parts; parts `<name>.001`, `.002`, … and `<name>.parts.toml` (original
  name, size, part size, count, SHA-256). Every part written to a temporary name first.
- **Combine**: on a `.001` or a `.parts.toml`; every part checked present and of the expected size before anything is
  written; `Operation::Combine { parts, to, name, expect }` writes to a temporary name, checks the SHA-256 when the
  description gives one, and only then moves into place; a mismatch leaves no file under the real name.
- **Compare by content**: two files (the cursor's in each panel, or two selected): identical or not, sizes, and for
  binary files up to 16 first differing offsets with their bytes; a text file offers plan 014's compare.

### Testing

Negatives first: a pair changed between the compare and the run (skipped), a target that appeared (asked, never
replaced), a link to outside (compared as a link), a folder against a file, deletion off (nothing deleted), a
malformed sum file line, a missing or short part, a combined file with the wrong checksum, a cancel mid-file (no file
under the real name). Then each state and mode on fixture trees with a fake clock; the digests against the published
test vectors of each algorithm. Sandbox case files `fixtures/sandboxes/synchronise.toml` and
`fixtures/sandboxes/file-tools.toml` with their golden reports; e2e: a compare, a changed action, a sync, a verify,
keyboard only. A compare of two trees of 100 000 entries is measured and written in the conclusions.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Compare and synchronise is a feature of the core** (`commander-compare`, run by the engine, its own view), not a
   module: it reads two trees and drives a view like a panel.
2. **The file tools are one module**, `file-tools`, with five actions sharing the digests and the reports.
3. **One-way mirror is a preset** of one way with deletion on, not a mode of its own.
4. **Replaced and deleted items go to the Trash** in a synchronisation; there is no permanent delete in it.
5. **SHA-256 is the default algorithm**; CRC32, MD5 and SHA-1 kept for old sum files.
6. **The split description is our own small TOML file** with the original's SHA-256.
7. **Text compare with highlighted differences is plan 014's**; this plan compares bytes.

## Agent's calls (to check)

1. A date tolerance of 2 s by default; the one-hour shift ignored only when asked.
2. Two ways with **different** and no newer side defaults to skip.
3. Content compare in a folder compare only for pairs of equal size.
4. Verify after copying uses BLAKE3 and is off by default.
5. Sixteen differing offsets at most in a binary compare.
