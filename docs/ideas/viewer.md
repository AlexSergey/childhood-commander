# The viewer on F3: video, audio and documents

**Since:** 2026-12-04

## Problem

Viewing a file on F3 is very important to the user. The viewer must show video and audio, with a beautiful player that
has every control — for audio the cover when the file has one — and its own hotkeys for seeking and the rest; and
documents: Word files, ODT, Excel, PowerPoint and many more formats (the user, 2026-12-04).

Plan [013](../plans/013-viewer/00-design.md) took the rest of this idea: the viewer's frame (F3, picking the mode by
the file's content, the read-only view channel), text, hex, images, Markdown, HTML, the file's info, the quick view,
and Quick Look as the fallback, which shows media and office documents until this idea is planned. What stays here
is the media player and our own renderers of documents.

## Direction

- **Media**: the player is ours, drawn by every theme. Controls: play and pause, a seek bar with time, volume and mute,
  speed, full screen, the previous and next file of the folder. Audio shows its cover art (from the file's tags, or a
  cover image in the folder) with the title, artist and album. Its own keys: seek back and forward by small and large
  steps, volume, speed, frame by frame for video (a keymap of plan [021](../plans/021-commands/readme.md)).
- **Documents**: Word (doc, docx), OpenDocument (odt, ods, odp), Excel (xls, xlsx), PowerPoint (ppt, pptx), RTF, and
  more. The candidates, to compare in the plan: macOS's own previews (Quick Look renders most office formats with no
  extra software; plan 013 uses it as the fallback), or our own renderers per format; probably both — the system's
  preview as the broad fallback, our own where we want more (a spreadsheet's sheets, a presentation's slides one by
  one).
- **A browser-side preview library was surveyed** (2026-12-06; the notes are in `NO_COMMIT/`). It renders office
  documents, Apple iWork, PDF, mail, diagrams, archives' listings, 3D, code and media in the web view, offline, under
  Apache-2.0. Taking all of it is not possible: its CAD part is AGPL, one office engine ships as a compiled binary
  with private source, another part is MPL-2.0, and its sub-dependencies' licences are not checked yet. It wants a
  newer WebKit than the app's minimum, macOS 13, provides; it draws its own interface, which no theme reaches; and it
  reads the file in the web view, where the core should be the one that opens it. It may be taken in part, a format
  at a time, or used as a source of ideas for our own renderers; decided by the plan. The user is open to raising the
  app's minimum macOS if that helps (2026-12-06); the plan checks which WebKit features the chosen formats really
  need, since a library's stated minimum may be only the oldest version it was tested on.
- **Fonts** (the user, 2026-12-10): a font file shown with a sample text the user can edit, every style it holds
  (regular, bold, italic…), its character set and its names, rather than only Quick Look's one sample.
- **3D models**: their own idea, [3D viewer](./3d-viewer.md).
- **Formats WebKit cannot play** (MKV, AVI, FLAC…): through the system's media frameworks or a bundled decoder under
  a permissive licence; decided by the plan, with rule 7 of [`../rules.md`](../rules.md) on licences.
- **The architecture holds**: the core opens and reads the file (plan 013's content source) and sends typed views
  (`Media`, `Document` join the viewer's modes, added to every kit together); the web view gets the file's content
  through plan 013's read-only view channel for that one file, never a path it may choose. Nothing leaves the Mac: no
  online converter ([`../restrictions/privacy.md`](../restrictions/privacy.md)).
- Open: huge media (a 50 GB video) streamed through the view channel, never read whole.
