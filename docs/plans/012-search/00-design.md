# 012 — Search: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, search, engine, system, macos,
store, operations, app, ui, testing, sandbox, e2e, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up the idea "Search" (removed with this plan): the user badly misses searching for files by a name pattern
(`*test.*`, `*.txt`), by the text inside them, narrowed by a name pattern (`*.txt` containing "test"), and by a regular
expression over the content (the user, 2026-12-06).

## Goals

1. **By name**: a whole name, a part of it, masks (`*`, `?`, `[a-z]`), several masks in one field (`*.txt; *.md`),
   masks that exclude (`*.log` but not `debug*`), an extension; case ignored by default, case-sensitive on request.
2. **By content**: plain text or a regular expression, case-sensitive or not, whole words, the encoding detected or
   chosen (UTF-8, UTF-16, the legacy single-byte ones), "files that do not contain" it, binary files skipped unless
   asked; narrowed by a name mask (`*.txt` containing "test").
3. **By size** (from–to), **by date** (created or modified, from–to or "in the last N days"), **by kind** (files,
   folders), **empty** files and folders, **by attributes and tags**: hidden, locked, readable/writable/executable,
   the owner, a Finder tag, an extended attribute, the quarantine mark, links and aliases.
4. **Where**: the current folder, the selected folders, both panels' folders, a whole volume or several; how deep
   (this folder only, N levels, all); hidden files or not; inside archives once plan
   [016](../016-archives/readme.md) exists.
5. **Fast**: off the UI's thread, in parallel, results streamed as they are found, stopped at once; big files read in
   blocks, never whole; Spotlight's index as a fast path where it can answer.
6. **Results as a panel**: a virtual folder where every operation works (view, copy, move, delete, select, rename);
   a jump to a found file's folder with the cursor on it; for a content search, the matching line with the match
   highlighted, and the viewer opened at it.
7. **Duplicates**: files the same by name, by size, by content, shown in groups.
8. **Search within the results**, and **saved searches** run again by name.

## Non-goals

- The quick filter of the current folder (filter by name, masks and exclusions without leaving the folder): plan
  [010](../010-navigation/00-design.md). It uses this plan's pattern language.
- Selection by mask: plan [009](../009-selection-and-folder-sizes/00-design.md), same pattern language.
- Opening archives as folders: plan [016](../016-archives/readme.md); search descends into them through its sources.
- Searching servers and phones: they become searchable when plans [028](../028-servers/readme.md) and
  [023](../023-android-devices/readme.md) give them a `FolderSource`; nothing of this plan is local-only but the index.
- Search by metadata (photo, audio tags, document properties): the idea [metadata columns](../../ideas/metadata-columns.md).
- The viewer itself (plan [013](../013-viewer/readme.md)); the results as a folder tab (plan
  [011](../011-folder-tabs/readme.md)).

## Design

### Where the code lives

- **`commander-core`**: `NamePattern` (`crates/core/src/name_pattern.rs`), the one pattern language of search, selection
  (009) and the quick filter (010), created by whichever of them is built first; the query as data (`SearchQuery`),
  the ports `ContentSource` (a file read in blocks, the same port the viewer of plan 013 reads through) and
  `FileIndex`; the result types and the new events.
- **`commander-search`** (new, `crates/search`, depends on `commander-core`, `regex`, `encoding_rs`, `blake3`): no
  IO of its own; the walk over `FolderSource`s, the matchers, the content scanner, the duplicate grouping. Pure enough
  to test on fake sources. The engine depends on it (the crate table grows `commander-engine → commander-search`).
- **`commander-engine`**: runs a search on a worker pool, owns the results listing and its panel, the commands.
- **`commander-system`**: `LocalContentSource`; the attributes come from the attributes port of plan
  [018](../018-properties-and-columns/readme.md) (this plan creates its read side if it is built first).
- **`commander-macos`**: `SpotlightIndex`, the `FileIndex` adapter over the system's metadata query, its calls in
  `ffi` only.
- **`commander-store`**: `searches.json` in the data folder (saved searches).

### The pattern language (`NamePattern`)

`*` any run, `?` one character, `[a-z]` a class; `;` separates alternatives; `|` starts the exclusions
(`*.txt; *.md | draft*`); a mask ending in `/` applies to folders only (`| node_modules/` skips them); a mask with no
`*`, `?` or `[` matches as a part of the name (`report` finds `old report.txt`). Names are compared in Unicode
normalized form (NFC), case ignored unless asked. Parsed once into a typed form; a malformed mask is refused with the
core's text before the search starts.

### The query and the run

```
SearchQuery { roots: Vec<Location>, depth: All | Levels(n), names: NamePattern, kind: Any | Files | Folders,
              content: Option<ContentQuery { text, mode: Plain | Regex, case, whole_words, encoding: Detect | Fixed(e),
                                             negate, include_binary }>,
              size: Option<Range<u64>>, created / modified: Option<DateRange>, empty: Option<bool>,
              attributes: Vec<AttributeTest>, hidden: bool, archives: bool, index: IndexUse, within: Option<ResultsId> }
```

- **The walk**: a breadth-first walk over each root's `FolderSource`, a pool of `available_parallelism` workers (at
  most 8), `std::thread` and channels, no async. Links and aliases are listed and matched as themselves, never
  entered; a walk never crosses into another volume unless that volume is a root (no double walk of the system's
  firmlinks). An unreadable folder is counted and reported at the end, never fatal.
- **Order of tests**: cheapest first — name, kind, size and dates from the listing, then attributes, then content
  only for what passed.
- **Content**: read through `ContentSource` in 1 MiB blocks; a plain text matched across block edges (the blocks
  overlap by the needle's length); a regular expression (`regex`, linear time, no backtracking blow-up) matched line
  by line, a line longer than a block matched in parts (stated in the form). The encoding: a BOM, else valid UTF-8,
  else the chosen fallback (`encoding_rs`). Binary: a NUL in the first 8 KiB, skipped unless asked. The first match
  of each file is kept: its line number, an excerpt of at most 200 characters, the match's range.
- **Spotlight's index** (`IndexUse: Auto | Never`): with `Auto`, a query the index can answer (names, kind, size,
  dates, tags; content as a pre-filter) on an indexed local volume goes to `FileIndex` first. Every hit is checked on
  the disk against the whole query and against the roots (strictly inside one, no link on the way) before it is
  shown; the results' header says they came from the index and may miss hidden files and folders the index skips,
  with one key to search the disk instead.
- **Progress**: `SearchProgress { found, folders_read, current }` at most every 100 ms of the injected clock;
  `SearchFinished { found, unreadable, stopped }`. Esc or `stop_search` stops the workers at the next entry or block.

### Results as a panel

The engine makes a results listing (`ResultsId`) and shows it in the active panel as a virtual folder: a flat list of
`Location`s with a "Folder" column (the path relative to its root) and, for content, the match. Commands work on it
as on a folder: the selection, `run_action` (copy, move, delete of plan [005](../005-first-operations/readme.md),
multi-rename of plan [015](../015-multi-rename/00-design.md)), the viewer at the match. `check_listed` checks against
the results listing; an entry deleted or moved leaves it. `reveal_found { panel, entry }` opens the entry's folder
with the cursor on it; `..` leaves the results for the folder the search started from. "Search within results" runs
a query whose roots are the listing's entries.

### Duplicates

A mode of the form: same name, same size, same content, in any combination. Content: files grouped by size, then by
a hash of their first and last 64 KiB, then by a full `blake3` hash; hard links of one file are one file, never a
pair of duplicates. The panel lists the groups in order, a group column and a stripe per group. A selection helper
selects all but one in each group (keeping the newest, the oldest or the shortest path); acting on them is the
usual, confirmed operation.

### Saved searches

A query kept under a name in `searches.json` (`{ "format": "searches", "version": 1, ... }`, written atomically),
listed in the form, run again, renamed, deleted; the last query is remembered. Roots are saved as paths and checked
when run.

### Commands, events, UI

Commands: `open_search { panel }`, `start_search { panel, query }`, `stop_search`, `reveal_found`, `save_search`,
`delete_saved_search`; each a one-line command into the engine, listed in `build.rs` and the capability. Events:
`SearchProgress`, `SearchFinished`; the results arrive as `PanelChanged`. The form is a dialog of plan
[006](../006-dialogs/00-design.md)'s system (a `Form` view, shared with plan 015), drawn by the theme; its fields
and their validation come from the core. Keys: `⇧⌘F` and `⌥F7` (`⌘F` is plan 010's quick filter).

### Safety

The search only reads; no criterion can start a write. Nothing found is ever acted on without the user's usual
action and confirmation. In a development build every root is inside the sandbox, and index hits outside it are
dropped by the root check.

### Testing

Negatives first: a malformed mask or regular expression, an unreadable folder, a link to outside the root (not
entered), a link cycle, an index hit outside the roots or stale (dropped), a binary file, a match across a block
edge, a stop mid-file. Then every criterion on fixture trees with fake `FolderSource`, `ContentSource`, `FileIndex`
and clock (`commander-testing`). A sandbox case file `fixtures/sandboxes/search.toml` with its golden report; e2e:
search, results panel, an operation on a result, keyboard only. A walk of 100 000 fixture entries is measured and
written in the conclusions.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Not a module**: the search is a feature of the core in its own crate, `commander-search`, run by the engine. It
   feeds a panel, which only the engine owns, needs `regex` and hashing, and plans 015 and 017 reuse its parts.
2. **Spotlight's index is used when it can answer** (`Auto`, a setting can turn it off); every hit is checked against
   the disk, and the results say they came from the index. Otherwise the disk is walked.
3. **Results go to the active panel** as a virtual folder, not to a list inside the dialog.
4. **Links are never followed** in a search, and there is no option to follow them in this plan.
5. **Saved searches keep the query, not the found list**: a stale list would mislead; the list lives while a panel
   (or a tab of plan 011) shows it.
6. **Duplicates by content use a full hash** after size and a partial hash; no byte-by-byte pass.

## Agent's calls (to check)

1. The pattern syntax: `;` between masks, `|` before exclusions, a trailing `/` for folders, a mask without
   wildcards as a part of the name.
2. Content search is line-based for regular expressions; a match across lines is not supported.
3. At most 8 workers; 1 MiB blocks; an excerpt of 200 characters; the first match per file only.
4. Archives are not searched unless asked, even after plan 016.
5. `⇧⌘F` and `⌥F7` open the search until the hotkeys of plan [021](../021-commands/readme.md).
