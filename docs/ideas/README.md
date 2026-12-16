# Ideas

The user's ideas and the agent's proposals that are not planned yet: no design, no date, often only a sentence or
two. Unlike [`../deferred/`](../deferred/README.md), which holds agreed work postponed to a known stage, an idea may
still be dropped or reshaped. When one is taken up it gets a design and a plan in `../plans/`: everything the idea
held is carried into the design, and the idea's file and row are removed in the same change, so nothing is written
twice (the user, 2026-12-07). An idea only part of which a plan takes keeps the rest and names that plan.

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

| Idea | Since | From | What |
| --- | --- | --- | --- |
| [More languages](./more-languages.md) | 2026-12-04 | user | languages beyond English; the dictionaries are laid by plan 002 |
| [The viewer on F3: video, audio and documents](./viewer.md) | 2026-12-04 | user | a player with every control and covers, office documents, fonts; the rest is plan 013 |
| [Undo of file operations](./undo.md) | 2026-12-06 | user | undo checked against the disk, never overwriting; plan 020's journal is its base |
| [Viewing 3D models: 3DS with its textures](./3d-viewer.md) | 2026-12-06 | user | a 3D view on F3, textures found beside the model, OBJ and glTF too |
| [Modules by other authors](./third-party-modules.md) | 2026-12-07 | user | modules loaded at run time, isolated, their reach declared |
| [Cloud storage through the services' own interfaces](./cloud-services.md) | 2026-12-07 | user | clouds without a File Provider as zones, signed in by the user |
| [Settings carried to another Mac, a portable mode](./settings-export-and-portable.md) | 2026-12-07 | user | the store exported and imported; settings kept beside the app |
| [Writing to protected folders with administrator rights](./administrator-rights.md) | 2026-12-07 | user | a refused operation repeated with rights, through a narrow helper |
| [Proxies and transfers between two servers](./server-proxies-and-transfers.md) | 2026-12-07 | user | proxies per connection; a copy between servers done by them |
| [Columns and search by a file's own metadata](./metadata-columns.md) | 2026-12-07 | user | photo, audio and document metadata as columns and search criteria |
| [Synchronising a folder with an archive](./sync-with-archive.md) | 2026-12-07 | user | plan 017's synchronisation with an archive on one side |
| [iPhones as folders](./iphones.md) | 2026-12-07 | user | an iPhone's files as a place of the panels, by plan 023's seam |
| [Android phones over Wi-Fi, and their whole file system](./android-over-wifi-and-adb.md) | 2026-12-07 | user | a phone over Wi-Fi as a connection; the developer bridge over USB |
| [A folder tree beside the list](./folder-tree-pane.md) | 2026-12-07 | user | a tree pane following the panel, folders read as expanded |
| [More archive formats](./more-archive-formats.md) | 2026-12-07 | user | BZ2, XZ, ZSTD, CAB beyond plan 016's set |
| [Several terminal sessions, scrollback in the viewer](./terminal-sessions-in-tabs.md) | 2026-12-07 | user | terminal tabs under the panels; the output read in the viewer |
| [Diagrams and formulas in Markdown](./markdown-diagrams-and-math.md) | 2026-12-07 | user | diagram blocks drawn and formulas typeset, offline |
| [A notification when a long operation ends](./operation-notifications.md) | 2026-12-07 | user | a macOS notification when a background operation ends or waits |
| [Benchmarks and performance budgets](./performance-budgets.md) | 2026-12-10 | user | measured times and memory with budgets; small files copied in parallel; quiet when idle |
| [Git in the panels](./git-in-panels.md) | 2026-12-10 | user | a git client in a panel: status and marks, history with graph and filters, versions, blame, branch switch |
| [Untrusted files decoded in a separate process](./decode-in-a-helper.md) | 2026-12-10 | user | images and documents decoded in a helper, so a crafted file cannot take the app down |
| [The result of an operation shown before it runs](./operation-preview.md) | 2026-12-10 | user | the destination as it will be, walked as a virtual folder before anything is written |
| [Unreadable entries shown with their error](./unreadable-entries.md) | 2026-12-10 | user | an entry whose metadata fails stays listed, marked, with its reason |
| [One search field from empty to content](./search-window-flow.md) | 2026-12-10 | user | recent files when empty, loose name matches, then content matches; for plan 012 |
| [Groups in the list](./grouping-in-the-list.md) | 2026-12-10 | user | entries grouped by kind or date under collapsible headers; to think over |
| [Copying from damaged media](./copy-from-damaged-media.md) | 2026-12-10 | user | a rescue copy that retries, skips unreadable blocks and reports what was lost |
| [An agent drives the running app](./agent-control.md) | 2026-12-16 | user | a local, opt-in control interface for AI agents: commands and reads, never past the safety rules |
