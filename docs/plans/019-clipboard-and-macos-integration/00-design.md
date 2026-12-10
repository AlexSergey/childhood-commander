# 019 — Clipboard and macOS integration: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, operations, macos,
system, modules, testing, sandbox, app, ui, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up the idea "Drag and drop with other apps, as in Finder" (since 2026-12-04): the file manager the user works
with on the Mac today does not let a folder be dragged out of its window into another app, such as a browser, and that
annoys the user a lot. The user wants no such limits: dragging between the panels and other apps must work as it does
from Finder (the user, 2026-12-04).

## Goals

1. **Copy as text**: the names, the full paths, the paths relative to the panel's folder, the list of files with
   their details (name, size, modified date), of the selection or the cursor's entry.
2. **Files through the clipboard with Finder, both ways**: ⌘C puts the real files on the pasteboard; ⌘V pastes files
   copied in Finder or here as a copy, ⌥⌘V as a move, into the active panel's folder; ⌘V with text or a picture on
   the pasteboard (and no files) makes a new file of it in that folder, under a name asked for.
3. **Drag and drop with no limits**: out of the app into any app that takes a drop from Finder; into the app from
   Finder or any app; between the panels. A folder held under a drag opens after a moment (spring-loaded), in the
   panel or a zone tab, so a drop can go deep without letting go.
4. **Open as the Mac does**: the default app (Launch Services), Open with… (the apps that can open it, and any app
   picked), reveal in Finder, Quick Look, the Share menu, run a program or a script from the panel.
5. **Our own rules for Enter, F3 and F4** per extension (associations), over the default app.
6. **Coming in**: a Finder service "Open in Childhood Commander", a drop on the Dock icon, the app opened on given
   folders.
7. **Private and safe**: nothing is sent anywhere without the user's action ([privacy](../../restrictions/privacy.md));
   every write is a copy or move `Operation` of plan [005](../005-first-operations/00-design.md) with plan
   [006](../006-dialogs/00-design.md)'s confirmation.

## Non-goals

- Copying text out of the viewer: plan [013](../013-viewer/readme.md); the clipboard in multi-rename: plan
  [015](../015-multi-rename/readme.md).
- Dragging out of an archive (files promised, not yet written): plan [016](../016-archives/readme.md) adds it on this
  plan's drag.
- The keys and the menus that reach these actions, the context menu with Finder's services: plan
  [021](../021-commands/readme.md); user commands that start a program with arguments: plan 021 too.
- Running in the terminal under the panels: plan [024](../024-terminal/readme.md).
- Paste as a symbolic link: plan [018](../018-properties-and-columns/readme.md)'s `MakeLink`, offered here only when
  018 is built.

## Design

### Ports and where the code lives

- **`commander-macos`** (created by plan 005 if not before): every call in its `ffi`, through the `objc2` family of
  crates: `MacPasteboard` (`NSPasteboard`: text, file URLs), `MacLauncher` (`NSWorkspace` and Launch Services: open,
  open with, the apps for a file, reveal, launch), `QuickLook` (`QLPreviewPanel`), `Sharing`
  (`NSSharingServicePicker`), `DragOut` (`NSDraggingSession` with file URLs on the window's view).
- **Ports in `commander-core`**: `Pasteboard { write_text, write_files(&[PathBuf]), read_files() ->
  Option<Vec<PathBuf>> }` and `Launcher { open, open_with(path, AppRef), apps_for(path) -> Vec<AppChoice>,
  reveal(&[PathBuf]), preview(&[PathBuf]), share(&[PathBuf], anchor) }`. `commander-testing` fakes both; no test
  touches the real pasteboard or launches an app.
- **The module `clipboard`** declares the copy actions (`clipboard.copy-names`, `copy-paths`, `copy-relative-paths`,
  `copy-list`, `copy-files`, `paste`, `paste-move`) and turns them into requests; **the module `open`** declares
  `open.default`, `open.with`, `open.reveal`, `open.quick-look`, `open.share`, `open.run` and owns the associations.
  Modules never call a port that writes or launches: they return `Outcome::Request(Operation)` or a new
  `Outcome::Launch(LaunchRequest { items, with: LaunchWith })`, which the engine checks (`check_listed`) and hands to
  the `Launcher`.

### The clipboard

- Text: one line per item, in the panel's order; the list with details is tab-separated `name size modified`, the
  date in ISO 8601 and the size in bytes, so it pastes into a spreadsheet. A name that holds a line break is written
  as is and the report says so.
- ⌘C of files writes the file URLs and the names as text, as Finder does. There is no "cut" state: ⌥⌘V moves, as in
  Finder, so nothing hidden waits on the clipboard.
- **Paste** reads the file URLs and asks the engine for `Copy { items, to }` (or `Move`) into the active panel's
  folder. The items come from outside the panels, so the engine admits them by a new `Origin::Pasteboard`: every path
  absolute, existing, read without following a link; the confirmation lists them (the count and the first names) and
  the destination, so the user confirms exactly what will be copied. Conflicts ask as plan 006 does.

### Drag and drop

All of the idea holds:

- **Out of the app**: dragging entries from a panel starts a native macOS drag session with the real files and
  folders (their file URLs on the pasteboard), so any app that takes a drop from Finder takes it from us: a browser's
  upload field, a mail, a chat, an editor, the Dock, the Desktop, Finder itself. Several selected entries go as one
  drag. The UI sends `start_drag { panel, entries }` (ids); the engine resolves the paths; the shell starts the
  session through `DragOut`. The web view never gets a path to hand out by itself.
- **Into the app**: the shell receives the native drop (Tauri's window drop event: the paths and the position) and
  hands the paths to the engine as a `PendingDrop`; the UI gets `DropOffered { drop, position }`, finds the panel or
  the folder row under it and sends `accept_drop { drop, panel, onto: Option<EntryId>, modifiers }`. The core picks
  copy or move with Finder's modifiers (Option copies, Command moves; with neither, a move on the same volume and a
  copy across volumes) and runs the same confirmed `Copy` or `Move` as a paste, with its usual confirmation of
  overwrites ([deletion safety](../../restrictions/deletion-safety.md)).
- **Between the panels**: the same drag, handled inside the app: a drop whose items are listed in a panel is checked
  by `check_listed` like F5 and F6.
- **Every theme gets it**: it lives below the kit; a theme only draws the drop target.
- A drop onto the app's icon in the Dock opens the folder (a file: its folder with the cursor on it) in the active
  panel.
- An entry an operation is still writing cannot start a drag; the drag is refused with a notice.

### Opening

- **Enter on a file** (and ⌘↓, ⌘O) runs `open.default`: the first association rule that matches, else the default
  app through Launch Services. An app bundle launches; Show package contents enters it as a folder.
- **Open with…**: the apps Launch Services offers for the item, the default marked, and "Other…" to pick any app
  (the system's open panel, limited to applications).
- **Associations**: `Association { matches: Vec<Extension>, on: OpenKey (Enter | View | Edit), with: OpenWith
  (DefaultApp | App(AppRef) | Viewer | Editor | UserCommand(id)) }`, kept as the module's settings, edited on its
  section of the settings screen; F3 and F4 open the built-in viewer and editor (plans
  [013](../013-viewer/readme.md), [014](../014-editor-and-text-compare/readme.md)) unless a rule says otherwise.
- **Run a program or a script**: an executable file or a script opens through Launch Services as Finder opens it
  (a `.command` in Terminal, an app launched); the app itself starts no process here. A file that would run asks a
  confirmation that names it, every time.
- **Reveal in Finder**, **Quick Look** (⌘Y; the panel follows the cursor while it is open) and **Share** (the
  system's picker for the items): local calls; a file leaves the Mac only through the service the user picks.

### Coming in

- **The Finder service** "Open in Childhood Commander" (`NSServices` in the app's `Info.plist`, for folders and
  files): the folder opens in the active panel, a file's folder with the cursor on it.
- **Given folders**: the documents macOS hands the app (Tauri's `RunEvent::Opened`: `open -a`, the Dock, the
  service) open in the active panel. A path outside every zone or missing is reported with a notice; nothing else
  changes. The command-line arguments (`--left`, `--right`) and the hand-off to the running app are plan
  [024](../024-terminal/00-design.md)'s.

### Safety, privacy and the reach

- Every write is plan 005's `Copy` or `Move`, through `GuardedOperations`: in a sandbox every pasted or dropped source
  and the destination must lie inside the sandbox's `home`; a dry run logs it.
- A development build launches no app and opens nothing: `Launcher` is a logging stand-in outside a release build, so
  a test or a sandbox never starts a program.
- Nothing reads the pasteboard but a paste the user asked for.

### Testing

- Negatives first: a paste with no files on the pasteboard; a pasted path that is gone or is a link (copied as a
  link); a paste into the folder it came from (keep both asked); a drop onto a file row; a drop with modifiers held;
  a drag of an entry being written; a missing default app; a refused run.
- Fakes of `Pasteboard` and `Launcher`; sandbox case files `clipboard.toml`, `drop.toml`, `open.toml` (plan
  [004](../004-sandbox/readme.md)) with their golden reports; e2e: copy as text, paste, drop between panels, Open
  with…, keyboard only where it applies.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Finder's model for files on the clipboard**: ⌘C copies, ⌘V pastes a copy, ⌥⌘V moves; no cut state.
2. **The drag out is our own call** through `commander-macos`'s `ffi` and `objc2`, which the pasteboard, Quick Look
   and Share need anyway, rather than a plugin.
3. **A file still being written cannot be dragged**; files promised by an archive come with plan 016.
4. **A drop on the Dock icon opens the folder** (a file: its folder, cursor on it).
5. **Associations are our own rules** per extension for Enter, F3 and F4, over Launch Services' default app.
6. **Programs run only through Launch Services** in this plan, after a confirmation each time; starting a process
   with arguments is plan 021's.

The user's choices of 2026-12-10, from a look at the ideas of other file managers:

7. **Text or a picture pasted becomes a new file**; nothing is replaced: a taken name asks as any copy does.
8. **Spring-loaded folders** while dragging, into the panels and the zone tabs.

## Agent's calls (to check)

1. Relative paths are relative to the active panel's folder.
2. The list with details is tab-separated with ISO dates and sizes in bytes.
3. Quick Look is ⌘Y, since Space selects in the classic layout.
4. The modules are `clipboard` and `open`.
5. No command-line tool is installed; folders come through `open -a`, the Dock and the service.
6. The pasted file's proposed name is `Pasted text.txt` or `Pasted image.png` (a picture is written as PNG).
7. A spring-loaded folder opens after about a second, a setting; leaving it before then cancels, and the panel goes
   back to its folder when the drag ends without a drop there.
