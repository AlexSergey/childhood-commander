# 013 — The viewer on F3 and quick view: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, content, system, macos,
app, ui, testing, e2e, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up the ideas of the viewer's frame, text, hex and images (the media player and office documents stay in
[`../../ideas/viewer.md`](../../ideas/viewer.md)), the quick view, images, Markdown and HTML. Their words: viewing a
file on F3 is very important to the user (the user, 2026-12-04); "the cursor on a file in the right panel, F3, and the
left panel shows its content — text, HTML and the rest" (the user, 2026-12-04); go through the other pictures of the
folder without closing the viewer, and zoom (the user, 2026-12-06); Markdown shown rendered, as a finished document
(the user, 2026-12-06); HTML shown rendered, as a page with its styles and pictures (the user, 2026-12-06).

## Goals

1. **F3 opens the viewer** on the entry under the cursor, picked by the file's content, not only its extension: text,
   hex (the fallback for anything else), image, Markdown, HTML, info. Keys switch the mode; Esc closes it.
2. **Text**: the encoding detected and changeable, long lines wrapped or not, search, go to a line or a position,
   select, copy. A huge file (a 2 GB log) is read in parts, never whole.
3. **Hex**: offsets, bytes and their characters; search by bytes or text; go to an offset.
4. **Images**: fit (default), 1:1, zoom around the pointer, pan, rotate the view, browse the folder's pictures.
5. **Markdown** rendered in the theme's look; **HTML** rendered as its page, with **no JavaScript, ever** (the user,
   2026-12-06); nothing remote until the user asks for images.
6. **File info**: name, kind, size, dates, permissions, owner, the default app, and what the mode knows (an image's
   dimensions, a text's encoding, line endings and lines).
7. **Quick view**: the other panel shows the file under the active panel's cursor and follows it.
8. **Quick Look** shows the formats we do not draw (PDF, video, audio, office, fonts), so F3 never shows nothing.
9. **Structured data**: CSV and TSV shown as a table (the separator and the header row detected, columns sized, sorted
   by a click), JSON and XML as a tree whose branches fold, with search; the raw text one key away. A file too big
   or not valid falls back to text, saying why.

## Non-goals

- The media player with every control and covers, office documents with our own renderers, 3D models: ideas
  [`viewer.md`](../../ideas/viewer.md) and [`3d-viewer.md`](../../ideas/3d-viewer.md); until then Quick Look shows them.
- Editing (F4) and comparing texts: plan [014](../014-editor-and-text-compare/00-design.md), whose highlighting the
  viewer shares.
- Viewing a file inside an archive without unpacking: plan [016](../016-archives/00-design.md) gives the archive's
  content source; the viewer reads through it unchanged. Search opening the viewer at a match: plan
  [012](../012-search/readme.md). Folder sizes in the quick view: plan [009](../009-selection-and-folder-sizes/readme.md).
- Thumbnails and the strip of pictures: the tiles of plan [025](../025-appearance/readme.md). Keys as a keymap: plan
  [021](../021-commands/readme.md). Metadata such as EXIF and audio tags: idea [`metadata-columns.md`](../../ideas/metadata-columns.md).

## Design

### Where the code lives

- **The viewer is the engine's, not a module**: a module may depend on `commander-core` alone, so it cannot hold the
  decoders, and the quick view is a mode of a panel, which the engine owns. Its actions are core actions with core
  texts (`core.viewer.*`).
- **`commander-core`**: the port `ContentSource` (`size`, `fingerprint`, `read_at(range)`: bytes of one file of a zone,
  read only, links not followed out of the zone) beside `FolderSource`; `ViewerView` and its kin as data; the panel's
  `PanelMode::Folder | QuickView { of: PanelId }`.
- **`crates/content`, `commander-content`** (new; may depend on core): detection by magic bytes, BOM and NUL bytes,
  then the extension (our own small table); decoding with `encoding_rs`, detection with `chardetng`; the line index;
  hex rows; Markdown to a typed `Document` with `pulldown-cmark`; HTML made safe with `lol_html`. No IO: it reads
  through `ContentSource`.
- **`commander-system`**: `LocalContentSource`. **`commander-macos`** (`ffi` only): ImageIO to decode what WebKit
  cannot (RAW and the rest) into PNG, the Quick Look panel and thumbnails. **`commander-engine`**: `ViewerSession`.
- **`app/tauri`**: the commands and the **view channel**, a custom scheme `view://` whose URL is
  `view://localhost/<session token>/<path inside the session's root>`; it serves only the session's file and, for
  Markdown and HTML, the files of its folder, read only through the core, `..` and links out refused. The web view
  never names a path. The app's CSP adds `img-src view: data:` and `frame-src view:`.

### Commands and views

- `open_viewer { panel, entry }` → `ViewerOpened { session, mode, info }`; `set_viewer_mode { session, mode }`;
  `viewer_window { session, from, rows }` → `ViewerWindow` (text lines or hex rows, at most 256, as the panel's
  `RowWindow`); `viewer_find { session, query, from, direction }`; `viewer_go { session, to: Line | Percent | Offset }`;
  `viewer_encoding { session, encoding }`; `viewer_browse { session, step: Next | Previous }`; `close_viewer`.
- `ViewerMode`: `Text { wrap }`, `Hex`, `Image`, `Markdown { source }`, `Html { source }`, `Info`, `QuickLook`. A mode
  that does not fit the file is not offered.

### Text and hex

- The line index is built on a worker in pages, cancellable, with a line start kept every 1 024 lines, so memory stays
  small for any size; the end of a 2 GB file is reached by seeking, and the index fills in behind.
- Encodings: UTF-8, UTF-16 LE and BE, Mac Roman, Windows-1250 to 1258, ISO-8859 family, KOI8-R and KOI8-U, IBM866,
  Shift_JIS, EUC-JP, GBK, Big5, EUC-KR; the BOM decides first, then `chardetng`, then UTF-8.
- Wrap is drawn by the UI over the core's logical lines; scrolling counts logical lines.
- Search: text with case and whole words, a regular expression, forward and back, in the chosen encoding; in hex by
  bytes (`4D 5A`) or text. It runs in the core on a worker, streaming its position.
- Select with the mouse or Shift and the keys; ⌘C copies the selection (hex rows as hex or as text). Text up to 2 MB
  is highlighted by the language the core names, with plan 014's highlighter, read only.

### Images

- The image is the view channel's URL drawn in `<img>`, so SVG is an image, never a live page; EXIF orientation is
  honoured. Formats WebKit decodes (JPEG, PNG, GIF, WebP, HEIC, AVIF, SVG, TIFF, BMP) go straight; RAW and the rest are
  decoded by ImageIO into a PNG served by the channel.
- Fit (default), 1:1, `+`, `-`, ⌘ and the wheel, a pinch around the pointer; pan by dragging or the arrows when
  zoomed; rotate the view by 90° (the file never changes). Zoom kept or reset on the next picture: a setting, reset
  by default.
- Browse: next and previous (arrows, Space, Backspace, the wheel when not zoomed) through the panel's own list, its
  order and filter, images only; wrapping at the ends a setting, off by default; "12 / 340", the size and the
  dimensions shown. The next picture is loaded in advance. Closing leaves the panel's cursor on the last one shown.
  Insert marks the picture in the panel's selection (plan 009). A slideshow by a key, its interval a setting (5 s).

### Markdown and HTML

- **Markdown**: the full common dialect (headings, lists, emphasis, links, quotes, tables, task lists,
  strikethrough, footnotes, code blocks highlighted per language) as a typed `Document` drawn by the kit, so it fits
  every theme. Front matter is a small table at the top. Diagrams and math stay code blocks. Raw HTML is sanitised:
  a short safe list (`br`, `sub`, `sup`, `kbd`, `details`, `summary`) becomes nodes, the rest is shown as text.
  Rendered and source switched by a key; an outline of the headings to jump through; a long file's blocks drawn as
  they come into view. Relative images come through the view channel; a link to another Markdown file of the folder
  opens it in the viewer, with Back to return.
- **HTML**: drawn in an `<iframe sandbox>` without `allow-scripts`, `allow-forms` or `allow-same-origin`, served by the
  view channel with its own CSP: `default-src view:; script-src 'none'; connect-src 'none'; form-action 'none';
  img-src view: data:`. `lol_html` removes scripts, event attributes, `javascript:` URLs, refresh, `base`, frames and
  objects, and counts the remote images. Relative CSS, images and the site's pages work; links inside the folder open
  in the viewer, with Back. Remote style sheets and fonts are never loaded: the viewer says so. MHTML and
  `.webarchive` go to Quick Look. Source mode is the highlighted text.
- **Links out**: a remote address or one that leaves the folder is offered to the system browser only on the user's
  click (Launch Services, plan [019](../019-clipboard-and-macos-integration/readme.md)'s port).
- **Remote images on request** (the user's decision, 2026-12-06): nothing remote is loaded when the file opens; the
  viewer says how many remote images there are and offers **Load images**, whose hint says a loaded image tells its
  server the user's address. Only images: no scripts, styles or fonts. The core fetches them through the network
  crate of plan 028 (`image/*` checked, 20 MB each, no cookies, no referrer, `http`/`https` only) and serves them by
  the view channel, so the web view's CSP stays closed to every remote origin. Asked each time, never remembered.
  [`../../restrictions/privacy.md`](../../restrictions/privacy.md) gets the exception (an explicit action of the user,
  for the file shown) in that plan.

### Quick view and Quick Look

- ⌃Q turns the other panel into `QuickView { of }`; it shows the active panel's cursor file in the same viewer, and
  a folder's counts and size (plan 009). Moving the cursor shows the next file at once: the latest move wins and
  cancels the read before it. ⌃Q again or Esc gives the panel back its folder, cursor and window as they were. It is
  a mode of the panel, not a tab (plan [011](../011-folder-tabs/readme.md)).
- **Quick Look**: a format we do not draw opens on its Info with **Quick Look** (Space), the system's panel over the
  window; the quick view shows the system's thumbnail of it beside the info. The previews are the system's own.

### Safety and privacy

- The viewer only reads: no `Operation`, no write; a file that changes while shown is re-read on its fingerprint.
- Nothing leaves the Mac without Load images; no online converter. The surveyed browser-side preview library (idea
  `viewer.md`) is not taken for these formats: they are ours.

### Testing

Negatives first: a file gone between listing and F3, a permission refused, an empty file, invalid bytes in UTF-8, a
truncated image, a path out of the session asked of the view channel, `..` and a link out, an HTML page with every
kind of script, remote CSS and a meta refresh. Then: every encoding round-trip on fixtures, the line index on a
generated 2 GB sparse file, search across page borders, browsing with a filter. The case file
`fixtures/sandboxes/viewer.toml` (plan [004](../004-sandbox/readme.md)) with its golden report; e2e: every mode,
keyboard only, the quick view following the cursor, screenshots per theme; a test that the frame's document has no
running script.

## Open questions

1. **How `commander-content` is split** (the user, 2026-12-11, by the rule of
   [`../../architecture/README.md`](../../architecture/README.md), "Rules of the layout"): a crate per part with a heavy
   dependency or a large suite of its own — for example detection and the line index, text and hex, Markdown
   (`pulldown-cmark`), HTML (`lol_html`), the structured views (CSV, JSON, XML) — or fewer. Video and audio are drawn by
   Quick Look and get no crate until the idea of a media player is planned. Decided when the plan is approved.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **The viewer is part of the engine** with the crate `commander-content`, not the module `commander-module-viewer`
   the idea proposed: a module cannot hold the decoders, and the quick view is the panel's mode.
2. **Both a full viewer and a quick view**: F3 opens the viewer over the two panels inside the main window, Esc
   returns; a separate window is a later idea. F3 always opens the full viewer; ⌃Q the quick view.
3. **The quick view is a mode of the panel**, not a tab beside its folder.
4. **Load images is asked each time**, per file shown, never remembered per file or folder.
5. **Markdown's front matter** is shown as a small table; diagrams and math formulas stay code.
6. **Markdown is rendered by a dependency** (`pulldown-cmark`, MIT) into our own typed document; huge files are drawn
   lazily, block by block.
7. **HTML**: remote style sheets are not loaded (only images, by the user's decision); forms are stopped; MHTML and
   `.webarchive` go to Quick Look.
8. **Images**: a slideshow is in; a strip of thumbnails waits for plan 025's tiles; Insert marks the shown picture.
9. **Quick Look is the fallback** for every format we do not draw, PDF included.
10. **The minimum macOS stays 13**: nothing here needs a newer WebKit.

The user's choices of 2026-12-10, from a look at the ideas of other file managers:

11. **CSV, JSON and XML have views of their own**, parsed by the core (`commander-content`) into typed views; the UI
    draws them, never parses.

## Agent's calls (to check)

1. ⌃Q for the quick view and Space for Quick Look; the final keys are plan 021's keymap.
2. Highlighting in the viewer only for text up to 2 MB; bigger text is plain.
3. A line start kept every 1 024 lines in the index; hex rows of 16 bytes.
4. Zoom is reset on the next picture by default; wrapping at the folder's ends is off by default.
5. Remote images capped at 20 MB each; the step waits for plan 028's network guard.
6. Detection by our own table of magic bytes rather than a dependency.
7. The structured views take files up to 50 MB; a table is drawn as a virtual list, like the panel.
