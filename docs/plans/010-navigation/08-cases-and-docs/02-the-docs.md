# 010/08/02 — The docs

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, docs

The docs read again against the code of the whole plan, and the pages only the end of the plan can write: what the
data folder keeps and why it stays on the Mac, the checks by hand of the navigation that an agent runs with the user,
and the testing doc's lines. Then `npm run pre-push` on the branch. The design: [`../00-design.md`](../00-design.md),
"Docs changed by the plan", "Safety and privacy", "Limits"; decisions 6, 7, 10 and 15; agent's calls 6, 17 and 19.

**After this step** a reader of `docs/` finds every part of the navigation as built: the shown rows, history and recent
folders, the pickers, the favourites and their file, the session's file, the new commands, events, threads and
settings, the agent's reads and tools, and how to check it all by hand.

## Consumes

Every step of 01 to 07 and 08/01, as committed: each step wrote the architecture's lines of what it built (its own
"Docs"); this step reads them together against the code and writes what lies across plans.

## Files

- `docs/architecture/README.md`: "Crates" (the rows of `commander-core`, `commander-engine`, `commander-store`,
  `commander-system`, `commander-macos`, `commander-control`, `commander-testing`), "The panels" (the shown rows, the
  filters, quick search, history and recent folders, the places, Go to folder, both panels and the link, the pickers,
  the favourites as tabs and as a list, a favourite following its folder), the threads' table (`commander-favourites`,
  `commander-session`, `commander-completion`, `commander-picker`), "Events and commands" (every IPC command of the
  design's list, the events `picker-changed`, `favourites-changed`, `linked-changed`, `folder-completions`, the
  `Snapshot`'s `picker`, `favourites`, `linked`), "The app's data folder and settings" (`session.json`,
  `favourites.json`, their broken copies kept aside `session.broken.json` and `favourites.broken.json`, then `-2` …
  `-9`; the settings `core.panels.show-hidden`, `core.panels.keep-history`), "UI" (the kit's `FilterBar`, `QuickSearch`,
  `Picker`, the favourites in `ZoneTabs`, the completion list; the logic hooks).
- `docs/restrictions/privacy.md`, "Local data only": `session.json` (the panels' last folders, back and forward, the
  recent folders: paths only, never a file's contents; with "Keep the history between launches" off only the panels'
  folders, the active panel and their masks) and `favourites.json` (the user's own list), both in the app's data
  folder, never sent, never in a log beyond what plan 029's journal allows; "Clear history" empties memory and file
  (ruling C6).
- `docs/restrictions/deletion-safety.md`: one line under the rules that hold for navigation, if the file has a place
  for it: navigation writes no user's file; removing a favourite touches no folder (ruling C3). Nothing else changes.
- `docs/testing.md`: the steps `filter`, `quick-search` and `pick` of the case file (if 01/04 and 05/03 did not write
  them whole), `MemoryNavigation`, `FakeSource::is_folder`, a fake volume's `uuid`, the Playwright specs of 08/01, the
  tests' counts measured at the end of the plan (the line "Measured on …", in the form it has).
- `docs/test-cases/navigation.md` (new) and its row in `docs/test-cases/README.md`'s "Files" and "Results".
- `crates/core/src/recent.rs`: the doc comment of `RecentLists` — "plans 010 and 012 add theirs" becomes "plan 012
  adds its own; plan 010 keeps its lists in `session.json`".
- `docs/known-issues/`, `docs/deferred/`, `docs/hacks/`, `docs/ideas/`: what the plan left (one entry each, with its
  row in the index): at least the rename by a conflict's answer that a favourite does not follow (design, "Risks"), if
  it was seen; and the ideas the plan took up are gone from `docs/ideas/` (they were folded into the design).

## Produces

### `docs/test-cases/navigation.md`

The header (`**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** <the step's day> · **Modules:** docs`), then in
the form of [testing](../../../testing.md), "Checks by hand", as `volumes.md` is: the prefix `NV`, the setup, the stops,
and one table of acts (`#`, Stop, Who, Do, Read and expect, The user looks). Nothing in it names a path, a volume or a
favourite of the user's: the check makes its own folders under a place the user names.

**Setup**: `npm run build`; the app started from the built bundle; the bridge in the agent's configuration; the user's
switch "Let an agent control this window" on; `read_window()`: `agent.place` `real-disk`. shell: the act folder
`NV/` with `a/b/c/`, `same/x/` and `other/x/`, `.dot.txt`, a file marked hidden (`chflags hidden`), `report.txt`,
`notes.md`; a disk image of our own (`hdiutil create`, HFS+ or APFS, 50 MB), attached, with `inside/` in it.

**Stops**: S1 before the app is quit and started again (`NV-08`): the user quits it; S2 before the image is detached
and attached again (`NV-10`): the user's yes; S3 at the end: may the act folder and the image be removed?

**Acts** (each with its row of the table):

| Case | What |
| --- | --- |
| `NV-01` | Show hidden files: `.dot.txt` and the flagged file shown by default; the user turns it off (`⇧⌘.`, the agent cannot: `not-exposed`): both gone from the rows and the count; on again |
| `NV-02` | The quick filter (`filter(L, "rep")`), the mask filter (`run_command(L, "filter-by-mask")`, `answer` with `mask`), the count of what is not shown, `clear-filters`; the user looks at the bar |
| `NV-03` | Quick search typed by the user in the window: the cursor on `report.txt`; a text no name holds is said |
| `NV-04` | Back and forward (`go-back`, `go-forward`), the panel's history picker (`show-history`), a folder removed by the shell shown missing and skipped |
| `NV-05` | The places: `open-home`, `open-desktop`, `open-documents`, `open-downloads`, `open-applications`, `open-root`; `show-places` and a disk picked |
| `NV-06` | Go to folder (`go-to-folder`, `answer` with `folder`): `~`, a relative path, a file, a refused URL, a path that names nothing; the user looks at the completion list while typing |
| `NV-07` | Both panels: `swap-panels`, `mirror-panel`, `open-in-other`, `toggle-linked` over `same/` and `other/`, the link turning itself off |
| `NV-08` | Kept between launches (S1): the panels open where they were left, back works; "Keep the history between launches" off (the user, in the settings): only the folders come back; "Clear history" (the user) |
| `NV-09` | Favourites: `+` named by the user, a group, a letter, a both-panels one; renamed and moved by the app's operations; deleted by the app: removed with its notice |
| `NV-10` | A favourite on the image (S2): detached, its tab greyed and inert; attached again, back; a second image of the same name attached alone: the favourite is not its (decision 15) |

### The architecture's lines

Each part as the code has it, in the doc's words; every name of a type, a command, an event, a setting, a file and a
thread checked by a search of the code before it is written (`rg -n '<name>' crates app modules`).

## Tests

None new: a doc found wrong against the code is fixed in the doc; a code found wrong against the design is a `fix`
commit of its own, with its test, before this one.

## Checks

- every name the docs give is found in the code (the searches above); every link of the changed docs resolves
- `npm run pre-push` on the step's commit: every lint, `check:crate-deps`, `check:locks`, `knip`, `machete`, `deny`, the
  scripts' tests and the whole coverage run (Rust ≥ 90 % lines)
- `git diff main -- docs` read once for a path, a name or a product that must not be there: none

## Docs

Every file above.

## Commit

`docs(docs): plan 010 — the navigation in the docs, its checks by hand`

## Pre-flight

- Each step wrote the architecture's lines of what it built (ruling C9), privacy's lines came with 06/02
  (`session.json`) and 07/03 (`favourites.json`), `aside.rs` with 06/01: this step reads them all against the code and
  writes only what lies across plans; it adds no second account of the same thing.
- `npm run pre-push` runs the whole coverage: a crate under 90 % lines is a `test` commit of its own first.
