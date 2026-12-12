# 018 — Properties, permissions, tags and columns: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, operations, macos,
system, store, modules, testing, sandbox, app, ui, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

This plan takes the catalogue's links and system properties, its attributes (in their macOS meaning) and its columns.

## Goals

1. **A properties view** (Get info, ⌘I): for one item its name, kind, where it is, size (a folder's computed size and
   its counts of files and folders), created, modified, accessed and changed dates, permissions, owner and group, the
   flags hidden and locked, Finder tags, extended attributes (name and size), and for a link its target; for a group
   the count, the total size and the values the items share.
2. **Change the attributes** of one item or a group: POSIX permissions, the group (and the owner where macOS lets the
   user), the flags hidden and locked, Finder tags (add, remove, set), the created, modified and accessed dates,
   removing extended attributes — the quarantine attribute among them — optionally into folders, never through a link.
3. **Links**: make a symbolic link or a Finder alias to the item under the cursor in the other panel's folder (or
   here, under a name asked for); follow a link to its target.
4. **Columns per panel**: each panel shows the columns the user chose, in the user's order and widths, and sorts by
   any of them (plan [007](../007-sorting-tabs/00-design.md)'s sort, grown).
5. **Where an app comes from**: for an app, an installer, a disk image or any signed file, its signature (signed or
   not, by whom, the team), whether Apple notarized it, whether it carries the quarantine of a download and from
   where, and for an app its architectures (Apple silicon, Intel, universal); shown in the properties and available
   as columns.
6. **Safe**: every change is an `Operation`, planned, confirmed (plan [006](../006-dialogs/00-design.md)) and run by
   `commander-operations` (plan [005](../005-first-operations/00-design.md)); nothing elevates.

## Non-goals

- The folder size itself and the counts of a selection: plan
  [009](../009-selection-and-folder-sizes/readme.md); this plan shows what it computes.
- Copying names and paths, Open with, reveal in Finder: plan [019](../019-clipboard-and-macos-integration/readme.md).
- The context menu and the keys that reach these actions: plan [021](../021-commands/readme.md).
- Colours of files by their attributes: plan [025](../025-appearance/readme.md).
- Metadata columns from the file's content (photo, audio tags) and search by them: idea
  [metadata columns](../../ideas/metadata-columns.md).
- Access control lists: shown as "has an ACL" only; editing them is not planned.

## Design

### Metadata and the columns in the core

- `Metadata { created, modified, accessed, changed: Option<Timestamp>, mode: Permissions, owner: Principal, group:
  Principal, flags: Flags, tags: Vec<Tag>, xattrs: Vec<XattrInfo { name, size }>, link_target: Option<LinkTarget>,
  kind: Option<KindName>, has_acl: bool }`. `Permissions` is the 12 bits as a typed value (`rwx` for user, group,
  others, plus set-user-id, set-group-id, sticky), never a string; `Principal { id: u32, name: Option<String> }`;
  `Flags { hidden, locked }` (`UF_HIDDEN`, `UF_IMMUTABLE`); `Tag { name, colour: Option<TagColour> }`.
- `Column` is a closed enum: `Name, Extension, Size, Modified, Created, Accessed, Kind, Permissions, Owner, Group,
  Tags, LinkTarget`. A panel's `Columns { shown: Vec<ColumnShown { column, width }> }`; `Name` is always shown.
- The listing reads only what the shown columns need (`ColumnSet` passed to `FolderSource::list`), so a panel with
  the default columns costs what it costs today; the properties view reads the full `Metadata` of its items once.
- The `MetadataSource` port (`metadata(path) -> Result<Metadata, SourceError>`): `commander-system` reads the POSIX
  part safely (`std::os::unix::fs::MetadataExt`); `commander-macos` adds what needs a system call (the creation date,
  the BSD flags, the tags, the extended attributes, the user and group names, the kind's localised name from Launch
  Services), every call in its `ffi` with a `// SAFETY:` comment. `commander-testing` gets `FakeMetadataSource`.
- The hidden flag already marks an entry hidden in the listing (plan [010](../010-navigation/00-design.md)); this
  plan shows it and changes it.

### Columns and sorting

- `Sort { key: Column, direction }` replaces plan 007's four keys; every column sorts. Names compare as plan 007
  says; permissions by their number; owner and group by name; tags by the first tag's name, untagged last; kind by
  its name; a missing value sorts last in both directions, as plan 007 built it for its four keys. Folders before files
  and `..` first hold as in plan 007.
- A command `set_columns { panel, columns }` and `resize_column { panel, column, width }`; the engine checks them
  (known columns, `Name` kept, widths within bounds) and sends `PanelChanged`. The UI keeps nothing but the drag in
  progress.
- The sort of each panel is kept in plan 007's hidden settings, `core.panels.left-sort` and `core.panels.right-sort`,
  whose options (`<key>-<direction>`) grow with the columns; an older app reads an option it does not know as the
  default and keeps it in the file. The columns of each panel are kept beside them, so each panel has its own between
  launches.
- The column chooser: a dialog of plan 006's kind listing every column with a check and an order (opened from View
  and from the header's context menu, which starts here: plans 021 and 007 left its place empty); widths by dragging the
  header's edges.

### The properties view: module `properties`

- Actions `properties.info` (⌘I; `Applies::Entry`, on the selection when there is one) and `properties.change`
  (Change attributes and dates…). Both read through `MetadataSource` in their `ModuleContext`; `info` shows a
  `ModuleView::Properties` (a new view of the closed set: labelled rows, each value a typed `Text` arg).
- For a group, a row shows the shared value or "mixed"; the size and counts come from plan 009's computation, shown
  as it streams and cancellable.

### Changing attributes: `Operation::ChangeAttributes`

- `ChangeAttributes { items, changes: AttributeChanges, into_folders: Recursion }` where every field of
  `AttributeChanges` is `Keep | Set(value)` (for a group a bit can be kept, set or cleared on its own):
  `permissions: [BitChange; 12]`, `owner`, `group`, `hidden`, `locked`, `tags: TagChange (Add | Remove | Replace)`,
  `created`, `modified`, `accessed: DateChange (Keep | Set(Timestamp) | Now)` (`Now` from the `Clock` port),
  `remove_xattrs: Vec<XattrName>`. `Recursion` is `ItemsOnly | Into { files: bool, folders: bool }`.
- **Planned** like plan 005: the walk lists every item it will touch (links changed as themselves, never entered),
  checks what the user may change (owner only by its owner, group only to one of the user's groups, a locked item
  must be unlocked in the same change first) and reports the items it cannot touch before anything is written.
- **Confirmed**: the dialog names the items (or the count and the first names) and every change in words; removing
  an extended attribute says it cannot be undone; removing `com.apple.quarantine` says plainly that macOS will no
  longer check the item when it is opened, and is its own choice, never part of "remove all". The default answer is
  never the change.
- **Executed** by `commander-operations` item by item, each checked again right before it (the item still what the
  plan saw), through a `MetadataWriter` port implemented in `commander-macos` (`chmod`, `chown`, `chflags`,
  `setattrlist` for the dates, `removexattr`, tags through the tags' extended attribute); progress, cancel between
  items, a report of what failed and why. Nothing elevates: a refusal of the system is reported, never retried as
  administrator.

### Links: module `links`

- `links.symlink` and `links.alias`: `Operation::MakeLink { target: Location, at: Location, name, kind: LinkKind
  (Symbolic | Alias), path: LinkPath (Relative | Absolute) }`. The name is asked (default `<name> alias` for an alias,
  the item's name for a link in the other folder) and validated as plan 006's new folder name; an existing name is
  refused. A symbolic link is made with `std::os::unix::fs::symlink` in `commander-operations`; an alias's bookmark
  data through `commander-macos`.
- `links.follow`: opens the target's folder with the cursor on the target (`Outcome::Navigate`, inside a zone; a
  target in another zone opens that zone); a broken link says so and changes nothing.

### Safety and the reach

- Every new operation passes `GuardedOperations`: in a sandbox every item, the link's location and the link's target
  must lie inside the sandbox's `home`; a dry run logs the change and does nothing.
- `ChangeAttributes` and `MakeLink` are checked by `check_listed` like the others: they act on the listed selection
  or the cursor's entry, and the link's place is one of the two shown folders.

### Testing

- Negatives first: an owner change refused by the system; a locked item; a recursion that meets a link (not entered,
  reported); a date the volume cannot store; a tag name with a line break refused; quarantine not removed without its
  own confirmation; a link onto an existing name; a broken link followed.
- `commander-testing` fakes for both ports; sandbox case files `properties.toml`, `attributes.toml`, `links.toml`
  (plan [004](../004-sandbox/readme.md)) with their golden reports; e2e: the properties view, the change dialog and
  the column chooser, keyboard only, in every state.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Two modules**: `properties` (the view and the change) and `links`; the columns are the core's panel model, not
   a module.
2. **Quarantine removal is offered**, as a separate, explicit choice with its own warning, never by default.
3. **No administrator rights**, even for an owner change: what macOS refuses is reported.
4. **Every column sorts**, extending plan 007's sort; each panel keeps its own columns, widths and sort.
5. **Aliases too**, not only symbolic links, since Finder makes and follows them.

The user's choices of 2026-12-10, from a look at the ideas of other file managers:

6. **Signature, notarization, quarantine and architectures** are read and shown, never changed here (the quarantine's
   removal stays decision 2's explicit choice).

## Agent's calls (to check)

1. The default columns stay plan 007's: Name, Extension, Size, Modified.
2. A symbolic link is made relative when target and link are on the same volume, absolute otherwise; the dialog may
   switch it.
3. ACLs are shown as present, not edited.
4. Group changes use a tri-state per permission bit and per flag (keep, set, clear).
5. The macOS calls go through the `objc2` family of crates where an Objective-C API is needed (Launch Services kind
   names, aliases), added to [`../../dependencies.md`](../../dependencies.md) when built.
6. The signature and notarization are read through the Security framework's static code calls in
   `commander-macos`'s `ffi`, the architectures from the Mach-O header by the core; read lazily, for the cursor's
   item and the columns shown.
