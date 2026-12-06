# Ideas

The user's ideas and the agent's proposals that are not planned yet: no design, no date, often only a sentence or
two. Unlike [`../deferred/`](../deferred/README.md), which holds agreed work postponed to a known stage, an idea may
still be dropped or reshaped. When one is taken up it gets a design and a plan in `../plans/`, and its file here links
there.

The **From** column tells the user's ideas from the agent's proposals. An agent's proposal becomes the user's idea when
the user accepts it (its **From** turns to `user`), or is removed.

## Format

One file per idea, `<topic>.md`:

```markdown
# <Idea>

**Since:** YYYY-MM-DD · **Proposed by:** the agent (only on the agent's proposals)

## Problem

<What is missing or painful.>

## Direction

<A rough approach, open questions.>
```

## Ideas

| Idea                                                                              | Since      | From | What                                                                                       |
| --------------------------------------------------------------------------------- | ---------- | ---- | ------------------------------------------------------------------------------------------ |
| [Themes in the style of the classic file managers](./themes.md)                   | 2026-12-04 | user | text-mode, classic desktop and modern themes; the kit is laid by plan 002                  |
| [More languages](./more-languages.md)                                             | 2026-12-04 | user | languages beyond English; the dictionaries are laid by plan 002                            |
| [Drag and drop with other apps, as in Finder](./drag-and-drop-with-other-apps.md) | 2026-12-04 | user | drag entries out to any app (a browser, a mail) and drop files in, with no limits          |
| [Hotkeys: the classic two-panel key layout, as a module](./hotkeys.md)            | 2026-12-04 | user | a hotkeys module owning the keymap; the classic layout by default, ⌘ keys too              |
| [The viewer on F3: video, audio, documents and the rest](./viewer.md)             | 2026-12-04 | user | a player with every control and covers, office documents, images, text, hex                |
| [A real terminal under the panels](./terminal-under-the-panels.md)                | 2026-12-04 | user | the user's own shell and configuration in a terminal under the panels, tied to them        |
| [Android phones as folders](./android-devices.md)                                 | 2026-12-04 | user | the most important idea: connect Android phones and work with them as folders, over USB    |
| [Connecting places: drives, cards, servers](./connections.md)                     | 2026-12-04 | user | flash drives, cards, disks and FTP (then SFTP, WebDAV, SMB) as zones of the panels         |
| [Secure storage for passwords](./secure-storage.md)                               | 2026-12-04 | user | passwords of connections in the macOS Keychain, never in plain text                        |
| [View modes: list, tree, tiles](./view-modes.md)                                  | 2026-12-04 | user | a tree and tiles with thumbnails beside the first list view, per panel                     |
| [Colour schemes for the file list](./file-list-colour-schemes.md)                 | 2026-12-04 | user | editor-like colour schemes for the panels' lists, apart from the window's theme            |
| [Quick view in the other panel](./quick-view-in-the-other-panel.md)               | 2026-12-04 | user | the other panel shows the content of the file under the cursor and follows it              |
| [Editing files: code and text](./editor.md)                                       | 2026-12-04 | user | an editor on F4 with highlighting for popular languages, search, keys and navigation       |
| [Search: by name, by content, by regular expression](./search.md)                 | 2026-12-06 | user | name patterns, text or regex in the content, narrowed by size and date, results as a panel |
| [Selection: by key, by pattern, by comparing the panels](./selection.md)          | 2026-12-06 | user | Space selects and moves on, by pattern, compare the panels, save to a file                 |
| [The macOS menu bar](./app-menu.md)                                               | 2026-12-06 | user | every command in the app's menu bar, built from the modules' actions and keys              |
| [Sorting: folders mixed with files](./sorting-options.md)                         | 2026-12-06 | user | taken up by plan 007: a setting to sort folders and files together                         |
| [Synchronise folders](./synchronise-folders.md) | 2026-12-06 | user | compare two folder trees and copy the differences, after the user checks the list |
| [Multi-rename](./multi-rename.md) | 2026-12-06 | user | rename many files by a mask, a counter, find and replace, with a preview |
| [Archives: open as folders, compress, extract](./archives.md) | 2026-12-06 | user | an archive as a folder, many extracted at once, 7z to RAR, volumes, passwords, test |
| [File tools: checksums, split and combine, compare](./file-tools.md) | 2026-12-06 | user | checksums made and verified, files split and joined, compared by content |
| [Folder tabs in the panels](./folder-tabs.md) | 2026-12-06 | user | tabs of folders over each panel, locked tabs, kept between launches |
| [Favourite folders and history](./favourites-and-history.md) | 2026-12-06 | user | favourites, back and forward, recent folders, go to folder |
| [Undo of file operations](./undo.md) | 2026-12-06 | user | a journal of operations; undo checked against the disk, never overwriting |
| [HTML files rendered on F3](./html-viewer.md) | 2026-12-06 | user | an HTML page drawn in an isolated frame, no JavaScript, remote images on request |
| [Viewing images: browse the folder, zoom](./image-viewer.md) | 2026-12-06 | user | the folder's pictures one after another, fit, 1:1, zoom and pan |
| [Hidden files and folders](./hidden-files.md) | 2026-12-06 | user | a setting, on by default: hidden entries shown; the core filters |
| [Viewing 3D models: 3DS with its textures](./3d-viewer.md) | 2026-12-06 | user | a 3D view on F3, textures found beside the model, OBJ and glTF too |
| [Markdown rendered on F3](./markdown-viewer.md) | 2026-12-06 | user | Markdown shown as a document in the theme's look, with the source a key away |
