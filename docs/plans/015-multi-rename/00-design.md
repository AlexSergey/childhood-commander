# 015 — Multi-rename: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, modules, operations, macos,
engine, store, app, ui, testing, sandbox, e2e, docs

**Updated:** 2026-12-09 — rename in place by a slow double-click.

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up the idea "Multi-rename" (removed with this plan): renaming many files at once by one rule — numbering
photos, changing a part of every name, fixing the case — is missing (the user, 2026-12-06, from the survey of the
menus).

## Goals

1. **A rename dialog for the selected entries** (from a folder or from search results of plan
   [012](../012-search/00-design.md)), hundreds and thousands in one run.
2. **Names built from pieces**: a name mask and an extension mask made of the old name, a part of it, the extension,
   a counter (start, step, width), the date and time, the parent folder's name, the file's information (size,
   dates), text from the clipboard; prefixes, suffixes, a new extension.
3. **Rules after the mask**: find and replace (plain or a regular expression with groups), characters removed, the
   case changed (all lower, all upper, first letter, each word).
4. **A preview before the act**: a table of old and new names, each new name editable by hand; conflicts and invalid
   names marked; nothing is renamed until the user confirms.
5. **Safe** ([`../../restrictions/deletion-safety.md`](../../restrictions/deletion-safety.md)): a name that would
   replace another item is refused, never overwritten; renamed in an order that never collides.
6. **One operation** through `commander-operations` (plan [005](../005-first-operations/00-design.md)), with
   progress, cancel, a report, and a record of every rename for the journal of plan
   [020](../020-background-operations/readme.md).
7. **Presets**: rules saved under a name; the last rule remembered.
8. **Rename in place** (the user, 2026-12-09): a slow double-click on an entry's name — a second click after a pause,
   unlike the quick double-click that opens it — turns the name into a field in the row, the name selected up to its
   extension for a file and whole for a folder; Enter renames through plan 005's single rename (the same checks, never
   replacing), Escape leaves it as it was. A click that starts a drag or lands on another row is not a rename.

## Non-goals

- Undo itself: plan [020](../020-background-operations/readme.md)'s journal and the idea
  [undo](../../ideas/undo.md) use this plan's records; this plan adds no undo command of its own.
- Names from a file's metadata (photo date taken, audio tags): the idea [metadata columns](../../ideas/metadata-columns.md).
- The single rename's dialog (Shift+F6): plan 005; this plan adds only its in-place form (goal 8).

## Design

### Where the code lives

- **`commander-module-multi-rename`** (`modules/multi-rename`): the action `multi-rename.open` (applies to the
  selection, else the cursor's entry), its form and preview, its texts and settings; it computes the new names and
  requests `Operation::Rename` as data. It never writes.
- **`commander-core`**: the rule as data (`RenameRule`), the pure function `preview(rule, entries, cx) ->
  Vec<PreviewRow>`, the name checks (`check_name`), and `Operation::Rename`. Shared by the module and the executor's
  re-check.
- **`commander-operations`**: executes `Rename`: the order, the temporary names, the exclusive rename, the records.
- **`commander-macos`**: the exclusive rename (`renamex_np` with `RENAME_EXCL`) in `ffi`, behind a port, so the
  system refuses a target that appeared since the preview.
- **`regex`** is added to the third-party crates a module may use (`MODULE_THIRD_PARTY` of
  `scripts/check-crate-deps.ts`): it starts no process and reads no environment.

### The rule

```
RenameRule { name_mask: String, ext_mask: String,
             counter: Counter { start: i64, step: i64, width: u8, per_folder: bool },
             replace: Vec<Replace { find, with, mode: Plain | Regex, case: bool, scope: Name | Extension | Both,
                                    first_only: bool }>,
             remove: Option<Remove { from: i32, count: u32 }>, case: Keep | Lower | Upper | FirstLetter | EachWord,
             date_source: Modified | Created | Now, overrides: Map<EntryId, String> }
```

Mask pieces (our own syntax, braces): `{name}`, `{name:2-5}` (characters, from 1, negative from the end), `{ext}`,
`{counter}`, `{date:YYYY-MM-DD}` and `{time:hh-mm-ss}` (tokens `YYYY MM DD hh mm ss`), `{parent}`, `{parent:2}` (the
grandparent), `{size}`, `{clip}` (the n-th line of the clipboard's text for the n-th entry); any other text is kept
as is, so a prefix or a suffix is plain text around `{name}`. Defaults `{name}` and `{ext}`. Steps in order: masks,
find and replace, remove, case, then the row's manual override. `Now` reads the injected clock; the clipboard comes
through the port of plan [019](../019-clipboard-and-macos-integration/readme.md), and until it exists the form has a
field to paste the lines into. The counter follows the order the entries are shown in the panel.

### The preview and its checks

The form is a dialog of plan [006](../006-dialogs/00-design.md)'s system: a `Form` view (shared with plan 012) and a
table windowed like a panel (`RowWindow`), so a thousand rows cost one window. Every edit goes to the module, which
answers with a new preview (the module contract grows `Module::update` for forms, whichever plan needs it first).
Each row: old name, new name, a state:

- **Refused**: empty, `.` or `..`, a `/` or a NUL, longer than 255 bytes in UTF-8; two rows with the same new name in
  one folder, compared the way the volume compares (case ignored on a case-insensitive volume, Unicode normalized); a
  new name equal to an item in the folder that is not part of the rename. A refused row blocks the run until it is
  fixed or left out (each row can be left out).
- **Warned**: a name starting with `.` (it becomes hidden), a `:` (Finder shows it as `/`), leading or trailing
  spaces, a changed extension.
- **Unchanged**: skipped.

### How the rename runs

1. The confirmation names the count and the folder(s) (plan 006); the module requests `Operation::Rename { steps:
   Vec<RenameStep { item: Location, identity: FileId, to: String }> }`; the engine checks it is exactly the listed
   selection (`check_listed`).
2. The executor checks again: each item is still the same file (`FileId`: device and inode), each target still free.
3. **Order**: children before their folders (deepest first), so the paths of the rest stay valid; within a folder a
   chain is ordered so each target is free when it is reached; a cycle (`a → b`, `b → a`) and a case-only change
   (`a.txt → A.txt` on a case-insensitive volume) go through a temporary name in the same folder
   (`.cc-rename-<n>`, checked free).
4. Every rename is exclusive (`RENAME_EXCL`): an item that appeared at the target since the preview makes that step
   fail, never be replaced.
5. Cancel stops between steps; a failure or a cancel first renames every item under a temporary name back to its old
   name, so no item is left under one. The report lists what was renamed, skipped and failed, with the core's texts.
6. **Records**: the report carries `RenameRecord { folder, from, to, identity }` for each done step, in order, the
   data plan 020's journal keeps and an undo replays backwards.

### Presets and settings

Presets are named rules in the module's data (`commander-store`, `rename-presets.json`, written atomically); the last
rule is a module setting, restored when the dialog opens. The key is `⌃M` until plan
[021](../021-commands/readme.md)'s hotkeys.

### Testing

Negatives first: every refused name; a duplicate new name; a target that exists outside the set; a target that
appears between the preview and the act (refused by `RENAME_EXCL`); an item replaced by another file since the preview
(`FileId` differs); a cancel and a failure mid-way (no temporary name left); a regular expression that does not
compile. Then: each mask piece, counters, dates on a fixed clock, find and replace with groups, the case rules, a
swap, a three-cycle, a case-only rename, a folder and its children in one run, 1 000 files. The module harness of
`commander-testing`; a sandbox case file `fixtures/sandboxes/multi-rename.toml` with its golden report; e2e: the
dialog keyboard only, the preview, a run.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **A module of its own**, `multi-rename`, requesting one `Rename` operation; the rule and the preview are pure
   functions of the core.
2. **A conflict blocks the run**: no "rename only the valid ones"; the user fixes a row or leaves it out.
3. **No recursive renaming of folders' contents** in the dialog: the search's results panel (plan 012) gives the
   entries of a whole tree to rename.
4. **No undo command in this plan**: the records feed plan 020's journal, so there is one undo, not two.
5. **Our own mask syntax** in braces, with the pieces above.
6. **Rename in place by a slow double-click** belongs here (the user, 2026-12-09), goal 8; a quick double-click opens.

## Agent's calls (to check)

1. The temporary name `.cc-rename-<n>` in the same folder; restored on any failure.
2. The counter follows the panel's shown order; `per_folder` restarts it in each folder.
3. `regex` allowed to modules; no other new dependency.
4. A changed extension is warned, not refused.
