# The viewer on F3: video, audio, documents and the rest

**Since:** 2026-12-04

## Problem

Viewing a file on F3 (a key of the [hotkeys](./hotkeys.md) module) is very important to the user. The viewer must show
video and audio, with a beautiful player that has every control — for audio the cover when the file has one — and its
own hotkeys for seeking and the rest; and documents: Word files, ODT, Excel, PowerPoint and many more formats (the
user, 2026-12-04).

## Direction

- **A module of its own**, `commander-module-viewer`, opened on the entry under the cursor; it picks a viewer by the
  file's type (by its content, not only its extension): media, document, image, PDF, text, and a hex view as the
  fallback for anything else.
- **Media**: the player is ours, drawn by every theme. Controls: play and pause, a seek bar with time, volume and mute,
  speed, full screen, the previous and next file of the folder. Audio shows its cover art (from the file's tags, or a
  cover image in the folder) with the title, artist and album. Its own keys: seek back and forward by small and large
  steps, volume, speed, frame by frame for video (a keymap of the hotkeys module).
- **Documents**: Word (doc, docx), OpenDocument (odt, ods, odp), Excel (xls, xlsx), PowerPoint (ppt, pptx), RTF, and
  more. The candidates, to compare in the module's plan: macOS's own previews (Quick Look renders most office formats
  with no extra software), or our own renderers per format; probably both — the system's preview as the broad
  fallback, our own where we want more (a spreadsheet's sheets, a presentation's slides one by one).
- **A browser-side preview library was surveyed** (2026-12-06; the notes are in `NO_COMMIT/`). It renders office
  documents, Apple iWork, PDF, mail, diagrams, archives' listings, 3D, code and media in the web view, offline, under
  Apache-2.0. Taking all of it is not possible: its CAD part is AGPL, one office engine ships as a compiled binary
  with private source, another part is MPL-2.0, and its sub-dependencies' licences are not checked yet. It wants a
  newer WebKit than the app's minimum, macOS 13, provides; it draws its own interface, which no theme reaches; and it
  reads the file in the web view, where the core should be the one that opens it. It may be taken in part, a format
  at a time, or used as a source of ideas for our own renderers; decided by the module's plan. The user is open to raising the app's minimum macOS if
  that helps (2026-12-06); the plan checks which WebKit features the chosen formats really need, since a library's
  stated minimum may be only the oldest version it was tested on.
- **Their own ideas**: images browsed through the folder and zoomed ([image viewer](./image-viewer.md)); HTML
  rendered with no JavaScript ([HTML viewer](./html-viewer.md)); Markdown rendered in the theme's look
  ([Markdown viewer](./markdown-viewer.md)); 3D models with their textures ([3D viewer](./3d-viewer.md)).
- **Formats WebKit cannot play** (MKV, AVI, FLAC…): through the system's media frameworks or a bundled decoder under
  a permissive licence; decided by the plan, with rule 7 of [`../rules.md`](../rules.md) on licences.
- **The architecture holds** (plan [002](../plans/002-base-architecture/00-design.md)): the core opens and reads the
  file and sends typed views (`Media`, `Document` join the closed set of `ModuleView`, added to every kit together);
  the web view gets the file's content through a narrow, read-only channel for that one file, never a path it may
  choose. Nothing leaves the Mac: no online converter ([`../restrictions/privacy.md`](../restrictions/privacy.md)).
- Open: editing (F4) is another idea; huge files (a 50 GB video, a 2 GB log) streamed, never read whole; archives'
  files viewed without unpacking; whether the viewer is a panel, a window or both.
