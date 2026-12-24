# 013 — The viewer on F3 and quick view: design

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, markdown, html, engine,
system, macos, modules, control, testing, sandbox, e2e, app, ui, scripts, docs

**Updated:** 2026-12-22 — the design read again against the code at `2d3a6155`, after plans 021 (commands, keymap), 009,
007, 023 (phones), 022 (volumes), 029 (agent control) and 010 (navigation): what is stale is corrected, the open
question is settled, the "Implementation" section and the plans are written. Approved by the user's word of the same day
(decision 12).

**Updated:** 2026-12-22 — cross-checked with the step files: every gap found while they were written is settled here and
in the agent's calls 17 to 36; the steps with two parts are two tasks.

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
   2026-12-06); nothing remote.
6. **File info**: name, kind, size, dates, permissions, owner, the default app, and what the mode knows (an image's
   dimensions, a text's encoding, line endings and lines).
7. **Quick view**: the other panel shows the file under the active panel's cursor and follows it.
8. **Quick Look** shows the formats we do not draw (PDF, video, audio, office, fonts), so F3 never shows nothing.
9. **Structured data**: CSV and TSV shown as a table (the separator and the header row detected, columns sized, sorted
   by a click), JSON and XML as a tree whose branches fold, with search; the raw text one key away. A file too big
   or not valid falls back to text, saying why.

## Non-goals

- **Remote images on request**: they need the network guard of plan [028](../028-servers/readme.md). The viewer counts
  the remote images and says they are not loaded; no button for them. Step 07/02 writes the item in
  [`docs/deferred/`](../../deferred/README.md), due with plan 028.
- The media player with every control and covers, office documents with our own renderers, 3D models: ideas
  [`viewer.md`](../../ideas/viewer.md) and [`3d-viewer.md`](../../ideas/3d-viewer.md); until then Quick Look shows them.
- Editing (F4) and comparing texts: plan [014](../014-editor-and-text-compare/00-design.md), which shares the viewer's
  encodings, language names and highlighter.
- Viewing a file inside an archive: plan [016](../016-archives/00-design.md). Search opening the viewer at a match: plan
  [012](../012-search/readme.md).
- Thumbnails and the strip of pictures: plan [025](../025-appearance/readme.md). Metadata such as EXIF and audio tags:
  idea [`metadata-columns.md`](../../ideas/metadata-columns.md). Decoding in a process of its own: idea
  [`decode-in-a-helper.md`](../../ideas/decode-in-a-helper.md).
- Following a file as it grows. The viewer says that it grew; `⌘R` reads it again.

## Design

### What is built and what changes (2026-12-22)

- **Built, extended here**: the port `ContentSource` (plan 009, `crates/core/src/content.rs`) reads a file's head on the
  disk; it gains positioned reads. `KeyContext` has only `Panels`; it gains `Viewer`.
- **Built, used as is**: the overlay's form (one request, one view in the snapshot, one event: the breakdown and the
  picker), the engine's workers, readers and cancel tokens, the walk that counts a folder, the frame's slot that covers
  the panels while they stay mounted, the core's commands with their keys in both presets.
- **Changed by plan 021**: a command is a `KeyCommand` with a row in `core_commands()`. `⌃` with a letter is a
  text-editing key and shows in no menu, so the draft's `⌃Q` becomes `⌃⌘V`.
- **Changed by plan 023**: a phone gives a file as one stream from its start, so a phone's file is read whole into
  memory up to a limit, and refused above it.
- **Changed by plan 029**: an agent may open, close and switch the viewer; the file's content is never in what it reads.
- **Dropped**: the draft's `PanelMode`. The quick view lies beside the panels' state and covers one of them, so the
  panel under it keeps its folder, cursor and window with no code of its own.

### Behaviour

- **Which mode opens**: an image, Markdown, HTML, CSV or TSV, JSON or XML opens rendered; other text as text; a folder
  and a format we do not draw on its info; anything else as hex. SVG is an image, never a page. The modes the file has
  are shown as tabs.
- **F3 on a link** shows the file it points to, and says so. The quick view shows the link's own info: it never follows
  a link unasked.
- **Text**: the window holds at most 256 rows around the place shown, so wrapped rows need no known height. The place is
  an offset in the file: the end of a 2 GB file is one read away, and the line numbers appear when the index gets there.
  No row is longer than 16 KiB: a line longer than 8 KiB may be shown as several rows, the first with its number.
- **Images**: `←` and `→` go through the folder's pictures while the picture fits, and move it when it is zoomed;
  closing leaves the panel's cursor on the last one shown. A slideshow stops at the last picture.
- **Links** in Markdown and HTML: a file of the shown file's folder opens in the viewer, with Back; an `http`, `https`
  or `mailto` address asks "Open in your browser?" ("Write a mail?") and names the address; anything else says that it
  is not opened.
- **The quick view** follows the active panel's cursor after 80 ms of rest. It shows no more than the info of a file on
  a phone above 8 MiB, of a file that is only in the cloud, and of a link. Tab, or `⌃⌘V` again, ends it; so does `Esc`
  when no sizing is running. The wheel scrolls it; F3 opens the file in full.
- **Copy to the other panel** under a quick view goes to the folder below it, and the question names that folder as
  always.

### Safety and privacy

- The viewer only reads. The one write of the user's is the clipboard, on `⌘C`.
- A file is untrusted. HTML runs in a sandboxed frame with no script and a policy that allows only the viewer's own
  channel; the channel serves only pictures and styles below the shown file's folder. Every parser has a limit on size,
  depth and count.
- Nothing is sent. An address is opened by the user's browser, after a question.
- No content goes to the debug journal, the logs, an error or an agent.

## Implementation

Written on 2026-12-22 from the code at `2d3a6155`. Every contract here is exact: a step that needs a change to it
changes it here first, in the same commit, and names it in its plan's conclusions. A step reads the files it changes
again.

### What exists and this plan changes

- **`ContentSource`** (`crates/core/src/content.rs`): `read_head(&Path, limit)`; adapter `LocalContent`
  (`crates/system/src/content.rs`, no link followed, no wait on a pipe); fake `FakeContent`. Disk paths only.
- **Phones**: `ZoneFiles::{look, open}` (`crates/core/src/zone_files.rs`): a stream from the start.
- **Overlays**: `crates/engine/src/breakdown.rs` (request, worker, view, `zones_changed`), `Snapshot.breakdown`,
  `Event::BreakdownChanged`; the UI's `use-breakdown.ts`.
- **Keys**: `crates/engine/src/keys.rs` names `KeyContext::Panels` in `stored_changes`, `base_bindings`,
  `key_editor_view` and `edit`; `merge_keymap` works on one context already.
- **The shell**: no custom scheme and no navigation hook; the policy in `app/tauri/tauri.conf.json` allows `'self'`
  alone.
- **`commander-macos`** has no AppKit, ImageIO or Quick Look; nothing opens an address or writes the clipboard.

### Where the code lives

| Crate                                | What                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `commander-core`                     | `content.rs` (extended), `zone_files.rs` (`zone_whole`), `viewer.rs` and `viewer/` (`request.rs`, `view.rs`, `document.rs`: the types of the wire; `place.rs`: `read_place`), `address.rs` (`read_address`), `previews.rs` (the port `Previews`), `desktop.rs` (the port `Desktop`), `keymap.rs` (`KeyCommand::View`, `QuickView`, `Viewer`), `keymaps.rs` (`KeyContext::Viewer`), `commands.rs`, `texts.rs`, `settings/core_settings.rs` |
| `commander-content` (new)            | pure, no IO: `bytes.rs` (the trait `Bytes`), `detect.rs`, `encodings.rs`, `line_ends.rs`, `rows.rs`, `index.rs`, `language.rs`, `hex.rs`, `find.rs`, `picture.rs` (dimensions from the header), `table.rs`, `tree.rs`, `json.rs`, `xml.rs`                                                                                                                                                                                                                |
| `commander-markdown` (new)           | `read_markdown`: `pulldown-cmark` to the core's `Document`                                                                                                                                                                                                                                                                                                                                                                                |
| `commander-html` (new)               | `make_safe`: a page without scripts, by `html5ever`                                                                                                                                                                                                                                                                                                                                                                                     |
| `commander-engine`                   | `viewer.rs` and `viewer/` (`session.rs`, `worker.rs`, `reader.rs`, `info.rs`, `text.rs`, `lines.rs`, `hex.rs`, `find.rs`, `copy.rs`, `picture.rs`, `browse.rs`, `rows.rs`, `table.rs`, `tree.rs`, `pages.rs`, `links.rs`, `quick.rs`, `channel.rs`); `keys.rs` per context; `engine.rs` (the methods)                                                                                                                                     |
| `commander-system`                   | `content.rs` (`LocalContent`'s new reads)                                                                                                                                                                                                                                                                                                                                                                                                 |
| `commander-macos`                    | `owners.rs` (the names of an owner, by `getpwuid_r` and `getgrgid_r`), `metadata.rs` (`is_dataless`), `previews.rs` (`MacPreviews`), `desktop.rs` (`MacDesktop`), `ffi/{owners,previews,desktop,quick_look}.rs`                                                                                                                                                                                                                           |
| `commander-module-hotkeys`           | `presets.rs`: the table gets a context per row                                                                                                                                                                                                                                                                                                                                                                                            |
| `commander-control`                  | `words.rs` (`ViewerRead`), `tools/reads.rs`, `tools.rs` (`NOT_EXPOSED`), `player/calls.rs`                                                                                                                                                                                                                                                                                                                                                |
| `commander-testing`                  | `FakeContent` (the new reads), `FakePreviews`, `FakeDesktop`                                                                                                                                                                                                                                                                                                                                                                              |
| `commander-sandbox`, `commander-e2e` | `Step::View`, `expect.viewer`; `viewer` in `CORE_FEATURES`; `fixtures/sandboxes/viewer.toml`                                                                                                                                                                                                                                                                                                                                              |
| `commander-app`                      | `view_channel.rs` (the scheme), `links.rs` (the navigation hook), `desktop.rs` (`AppDesktop`: to the main thread), `commands.rs`, `compose.rs`, `tauri.conf.json`                                                                                                                                                                                                                                                                         |
| `app/ui`                             | `logic/use-viewer.ts`, `use-viewer-keys.ts`, `use-taken-keys.ts`, `use-text-rows.ts`, `use-table.ts`, `use-picture.ts`, `use-highlight.ts`; the kit's `Viewer`, `ViewerInfo`, `TextRows`, `HexRows`, `Picture`, `Table`, `Tree`, `MarkdownPage`, `HtmlPage`, `FindBar`; `plain-kit`; `e2e/core-mock.ts`                                                                                                                                                   |

**The split** follows "Rules of the layout" of the [architecture](../../architecture/README.md): a crate of its own for
a part with a heavy dependency of its own. Markdown and HTML each bring a parser nobody else needs. Text, hex, the table
and the trees share the encodings and small dependencies, so they stay together in `commander-content`, which plan 014
takes whole without either parser. The types of the wire are in the core, as every view is.

`TABLE` of `scripts/check-crate-deps.ts`: `commander-content`, `commander-markdown` and `commander-html` each
`['commander-core']`; `commander-engine` gains the three.

### Dependencies

Versions and licences looked up on 2026-12-22. The step that adds one writes it in
[`dependencies.md`](../../dependencies.md).

| Package                                                                 | Version                     | Licence                              | Added by | For                                                 |
| ----------------------------------------------------------------------- | --------------------------- | ------------------------------------ | -------- | --------------------------------------------------- |
| `encoding_rs`                                                           | 0.8.44                      | (Apache-2.0 OR MIT) AND BSD-3-Clause | 03/01    | decoding; plan 014 encodes with it                  |
| `chardetng`                                                             | 1.0.0                       | Apache-2.0 OR MIT                    | 03/01    | the encoding of a text without a BOM                |
| `memchr`                                                                | 2.8.3 (locked)              | Unlicense OR MIT                     | 03/01    | line ends                                           |
| `regex`                                                                 | 1.13.2 (locked)             | MIT OR Apache-2.0                    | 03/03    | search                                              |
| `regex-syntax`                                                          | 0.8.12 (locked)             | MIT OR Apache-2.0                    | 03/03    | what an expression costs to search with             |
| `csv`                                                                   | 1.4.0                       | Unlicense/MIT                        | 05/01    | CSV and TSV                                         |
| `quick-xml`                                                             | 0.42.0 (locked)             | MIT                                  | 05/02    | XML; the locked version, so there is no second copy |
| `pulldown-cmark`                                                        | 0.13.6, no default features | MIT                                  | 06/01    | Markdown                                            |
| `html5ever`                                                             | 0.40.1 (locked)             | MIT OR Apache-2.0                    | 07/01    | the tokenizer and tree builder of HTML              |
| `objc2-image-io`, `objc2-core-graphics`                                 | 0.3.2                       | Zlib OR Apache-2.0 OR MIT            | 02/03    | pictures WebKit may not draw                        |
| `objc2-app-kit`                                                         | 0.3.2 (locked)              | Zlib OR Apache-2.0 OR MIT            | 03/04    | the clipboard, the browser, the panel's classes     |
| `objc2-quick-look-ui`, `objc2-quick-look-thumbnailing`                  | 0.3.2                       | Zlib OR Apache-2.0 OR MIT            | 08/02    | Quick Look                                          |
| `@codemirror/language`, `@codemirror/language-data`, `@lezer/highlight` | 6.13.1, 6.5.2, 1.2.5        | MIT                                  | 03/05    | highlighting, shared with plan 014                  |

- **Not `lol_html`**, which the draft named: 3.0.3 needs `cssparser` and `selectors`, both MPL-2.0, which
  [the restriction](../../restrictions/dependencies.md) allows for Tauri alone.
- JSON has no dependency: a scanner of our own keeps the order, the duplicates and the numbers as written.
  `serde_json`, a development dependency there, is its oracle in a property test.

### The core

**Reading a file** (`content.rs`, step 01/01):

```rust
/// What tells that a path is still the file that was opened. `Debug` prints no path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileStamp { pub device: u64, pub inode: u64, pub size: u64, pub modified_ns: i128 }

/// What the system says of a file or a folder, without reading it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFacts {
    pub kind: EntryKind,               // never `Parent`
    pub stamp: FileStamp,
    pub created: Option<Timestamp>,
    pub modified: Option<Timestamp>,
    pub mode: u32,                     // the twelve permission bits
    pub owner: String,                 // the names, else the numbers
    pub group: String,
    pub link_to: Option<PathBuf>,      // a link's own text
    pub in_the_cloud: bool,            // `SF_DATALESS`: reading it makes macOS download it
}

/// The bytes read; `grown` when the file is longer than its stamp says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk { pub bytes: Vec<u8>, pub grown: bool }

pub trait ContentSource: Send + Sync {
    fn read_head(&self, path: &Path, limit: u64) -> Result<Head, ContentError>;   // as today
    /// Never through a link.
    fn facts(&self, path: &Path) -> Result<FileFacts, ContentError>;
    /// The path with every link resolved; `NotFound` for a link to nothing.
    fn resolve(&self, path: &Path) -> Result<PathBuf, ContentError>;
    /// At most `len` bytes from `offset`; fewer only at the end. The file is opened for this read alone and its stamp
    /// compared: `Changed` for another device or inode, a smaller size, or the same size with another time.
    fn read_at(&self, path: &Path, stamp: &FileStamp, offset: u64, len: u32) -> Result<Chunk, ContentError>;
    /// The file `inside` below the folder `root`, whole. `root` is resolved and opened with `O_NOFOLLOW_ANY`, each part
    /// from the one above it with `openat` and `O_NOFOLLOW`: `Outside` for an absolute path, `..`, an empty part or a
    /// link anywhere, also above `root`; `TooLarge` above `limit`. Opened once and read 1 MiB at a time, `cancel` looked
    /// at before each block: `Failed` once it is cancelled.
    fn read_below(&self, root: &Path, inside: &Path, limit: u64, cancel: &CancelToken) -> Result<Vec<u8>, ContentError>;
}
```

Two rules the disk's adapter and the fake share are functions beside the port:

```rust
impl FileStamp {
    /// Whether `now` is longer than this stamp; `Changed` for another device or inode, then `NotAFile` unless it
    /// `is_file`, then `Changed` for a smaller size or the same size with another time.
    pub fn grown_in(&self, now: &FileStamp, is_file: bool) -> Result<bool, ContentError>;
}
/// The names of `inside`, from the top; `Outside` for an absolute or empty path, an empty part, `.` or `..`.
pub fn parts_below(inside: &Path) -> Result<Vec<&OsStr>, ContentError>;
```

`ContentError` gains `Changed`, `Outside` and `TooLarge`. No file stays open between two reads, so an eject waits for
one read at most. `root` is a resolved path. A phone's file is read whole by `zone_whole` (`zone_files.rs`, 01/03): 64
KiB at a time, the token looked at between two, `TooLarge` above the limit.

**The request and its parts** (`viewer/request.rs`). `ViewerId` is a `session_id!`: a new number for each file shown.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ViewerMode { Image, Markdown, Html, Table, Tree, Text, Hex, Info }

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ViewerRequest {
    Open { panel: PanelId },                                              // 01/03
    Close,                                                                // 01/03
    SetMode { viewer: ViewerId, mode: ViewerMode },                       // 01/03
    Reload { viewer: ViewerId },                                          // 01/03
    Browse { viewer: ViewerId, step: BrowseStep },                        // 02/04
    Mark { viewer: ViewerId },                                            // 02/04
    /// `asked` here, in `Find` and in `GoTo`: the sender's own number, above the one before; `TextBody` tells it. 03/03
    Show { viewer: ViewerId, at: ViewerPlace, before: u32, fills: bool, asked: u32 }, // 03/02; `fills` 03/03
    SetEncoding { viewer: ViewerId, encoding: Option<String> },           // 03/02; `None` detects again
    Find { viewer: ViewerId, query: FindQuery, back: bool, asked: u32 },  // 03/03; the same query goes on
    EndFind { viewer: ViewerId },                                         // 03/03
    GoTo { viewer: ViewerId, text: String, asked: u32 },                  // 03/03
    Copy { viewer: ViewerId, what: CopyWhat, read: u32 },                 // 03/04; `read`: of the text selected in
    SortTable { viewer: ViewerId, column: u32, asked: u32 },              // 05/01; `asked` as in `Show`
    Fold { viewer: ViewerId, node: u32, open: bool, asked: u32 },         // 05/02; `asked` as in `Show`
    Follow { viewer: ViewerId, link: u32 },                               // 06/03
    Back { viewer: ViewerId },                                            // 06/03
    ToggleQuickView,                                                      // 08/01
    QuickLook { viewer: ViewerId },                                       // 08/02
}

pub enum BrowseStep { Next, Previous }                                    // kebab-case
/// Where the window of rows begins. `Fraction` is of 10 000; `Line` comes with 03/02 part B, `Row` (the table, the tree) with 05/01.
pub enum ViewerPlace { Start, End, Offset { offset: u64 }, Line { line: u64 }, Fraction { of: u16 }, Row { row: u32 } }
pub struct FindQuery { pub text: String, pub how: FindHow, pub match_case: bool, pub whole_words: bool }
pub enum FindHow { Text, Regex, Bytes }                                   // `Bytes`: 04/01
/// A place in the text shown: the row's offset and the UTF-16 units before it in the row. Made by 03/03; `CopyWhat` by 03/04.
pub struct TextPoint { pub offset: u64, pub column: u32 }
pub enum CopyWhat {
    All,
    Text { from: TextPoint, to: TextPoint },
    Bytes { from: u64, to: u64, as_text: bool },
    Cell { row: u32, column: u32 }, Row { row: u32 }, Node { node: u32 },
}
```

Each step adds its own variants, with the engine's answer to them. A variant's enums are tagged like `ViewerRequest`.

**The view** (`viewer/view.rs`):

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ViewerView {
    pub viewer: ViewerId,
    pub panel: PanelId,                 // whose entry it is
    pub name: String,
    pub modes: Vec<ViewerMode>,         // those the file has, in the order of the enum
    pub mode: ViewerMode,
    pub facts: Vec<FactView>,           // the info; it fills in as it is known
    pub body: ViewerBody,
    pub notes: Vec<Text>,               // what the user must know: grown, changed, fell back to text and why
    pub said: Option<Text>,             // what the last act came to ("Copied."); 03/04
    pub browse: Option<BrowseView>,     // 02/04
    pub find: Option<FindView>,         // 03/03
    pub can_go_back: bool,              // 06/03
    pub origin: ViewerId,               // 06/03: the number the file was opened under first; `Back` brings it again
}
pub struct FactView { pub label: Text, pub value: Text }

#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ViewerBody {
    Opening,                                                    // nothing is read yet
    Failed { reason: Text },
    Info { preview: Option<String>, quick_look: bool },         // `preview`: an address of the channel, 08/02
    Image { address: String, width: Option<u32>, height: Option<u32>, next: Option<String> },
    Text(TextBody), Hex(HexBody), Table(TableBody), Tree(TreeBody),
    Markdown { document: Arc<Document>, read: u32 },            // `read` as `TextBody`'s; left out: in `notes`; 06/02
    Html { address: String },                                   // the same
}
pub struct BrowseView { pub at: u32, pub of: u32, pub marked: bool }

pub struct TextBody {
    pub rows: Vec<TextRow>,             // at most 256
    pub size: u64,                      // the file's
    pub anchor: u64,                    // the row asked for: the UI puts it at the top
    pub encoding: String, pub guessed: bool, pub endings: LineEndings,
    pub encodings: Vec<String>,         // `ENCODINGS`, for the list; 03/02 part B
    pub answers: u32,                   // `asked` of the last request these rows answer, whatever became of it; 03/03
    pub gone: u32,                      // `asked` of the last `GoTo` or `Find` that moved the text and is shown; 03/03
    pub read: u32,                      // looks that found the file; a change is another text: no selection; 03/04
    pub language: Option<String>,       // a name of `LANGUAGES`; 03/05
    pub whole: bool,                    // of a language, at most 2 MB and kept: `read_viewer_text` gives it; 03/05
}
pub struct TextRow {
    pub offset: u64, pub end: u64,      // the bytes of the row, its line end counted
    pub line: Option<u64>,              // from 1; `None` until the index gets there, and on a row that goes on
    pub text: String,
    pub marks: Vec<[u32; 2]>,           // the matches, UTF-16 units; 03/03
    pub start: Option<u32>,             // the UTF-16 units before the row in the whole text, when `whole`; 03/05
}
pub enum LineEndings { Lf, Crlf, Cr, Mixed, None }

pub struct HexBody {
    pub rows: Vec<HexRow>, pub size: u64, pub anchor: u64,
    pub answers: u32, pub gone: u32, pub read: u32,                              // as those of `TextBody`
}
pub struct HexRow { pub offset: u64, pub bytes: Vec<u8>, pub text: String, pub marks: Vec<[u8; 2]> }

pub struct FindView { pub query: FindQuery, pub state: FindState }
#[serde(tag = "kind", …)]
pub enum FindState {
    Searching { done: u16 }, Found { offset: u64, column: u32, to: TextPoint }, NotFound, Invalid { reason: Text },
}
// `Found`: a `TextPoint`'s two and the end of the match, in the next row when it goes over a cut; in hex the byte and
// 0, in a table or a tree the row's place in the order shown and 0.

pub struct TableBody {
    pub columns: Vec<TableColumn>, pub first: u32, pub rows: Vec<TableRow>, pub total: u32,
    pub sort: Option<TableSort>,
    pub answers: u32, pub gone: u32, pub read: u32, // as those of `TextBody`; `gone`: of a `SortTable` or a `Find`
}
pub struct TableColumn { pub name: String, pub width: u16, pub numeric: bool }   // width in characters, 4 to 60
pub struct TableRow { pub row: u32, pub cells: Vec<String>, pub marked: bool }   // a cell cut at 1 024 characters
pub struct TableSort { pub column: u32, pub descending: bool }

pub struct TreeBody {
    pub first: u32, pub rows: Vec<TreeRow>, pub total: u32,     // `total`: the rows not folded away
    pub folds: u32,                     // another number, another order: no row of the one stands beside one of the other
    pub answers: u32, pub gone: u32, pub read: u32,             // as those of `TextBody`; `gone`: of a `Find`
}
pub struct TreeRow {
    pub parent: Option<u32>, pub at: u32, pub of: u32,          // the row it is in; its place among those in it, from 1
    pub node: u32, pub depth: u16, pub name: Option<String>, pub value: String,  // both cut at 1 024 characters
    pub kind: TreeKind, pub children: u32, pub open: bool, pub marked: bool,
}
pub enum TreeKind { Object, Array, Text, Number, Flag, Null, Element, Attribute, Comment }
```

- `Snapshot` gains `viewer: Option<ViewerView>` (01/03) and `quick_view: Option<ViewerView>` (08/01; it covers the panel
  other than `panel`). `Event` gains `ViewerChanged { viewer: Option<ViewerView> }` and
  `QuickViewChanged { quick_view: Option<ViewerView> }`, each the whole view: 256 rows of 16 KiB would be 4 MiB, so a
  window is also cut at `WINDOW_BYTES` (1 MiB) of text.
- **`notes`** are the file's (a link, grown, changed, fell back to text) and then those of the body shown (`scaled`,
  `cut`, `remote-images`; of a page `scripts`, `frames`, `remote-images`, `media`, `remote-styles`): the second go with
  their mode and come back with it.
- Every `u64` of the wire is `#[ts(type = "number")]`, as `ByteSize` is.

**The document of Markdown** (`viewer/document.rs`, 06/01):

```rust
pub struct Document { pub front_matter: Vec<[String; 2]>, pub blocks: Vec<Block>, pub outline: Vec<OutlineItem>, pub cut: bool }
pub struct OutlineItem { pub level: u8, pub text: String, pub block: u32 }
pub enum Block {
    Heading { level: u8, inlines: Vec<Inline>, anchor: String },
    Paragraph { inlines: Vec<Inline> },
    Quote { blocks: Vec<Block> },
    List { start: Option<u64>, items: Vec<DocumentItem> },
    Code { language: Option<String>, text: String },
    Table { align: Vec<Align>, head: Vec<Vec<Inline>>, rows: Vec<Vec<Vec<Inline>>> },
    Footnote { label: String, blocks: Vec<Block> },
    Details { summary: Vec<Inline>, blocks: Vec<Block> },
    Rule,
}
pub struct DocumentItem { pub task: Option<bool>, pub blocks: Vec<Block> }
pub enum Align { None, Left, Centre, Right }
pub enum Inline {
    Text { text: String }, Code { text: String }, Break,
    Styled { style: InlineStyle, inlines: Vec<Inline> },
    Link { link: u32, here: Option<String>, inlines: Vec<Inline> },   // `here`: an anchor of this document; else the address stays in the engine
    Image { address: Option<String>, alt: String },              // `None`: remote, or outside the folder
    FootnoteRef { label: String },
}
pub enum InlineStyle { Strong, Emphasis, Strikethrough, Sub, Sup, Key }
```

The `Debug` of `Document`, `OutlineItem`, `Block`, `DocumentItem`, `Inline`, of `Address` below and of `Read` in
`commander-markdown` is written by hand: it prints kinds and sizes, never a text or an address of the file. `Align` and
`InlineStyle` are plain words on the wire. (`DocumentItem`, as the core has a `ListItem` already.)

**An address in a file** (`address.rs`, 06/01), used by Markdown, HTML and the links; pure:

```rust
pub enum Address { Here { fragment: String }, Inside { path: PathBuf, fragment: Option<String> }, Web { address: String }, Refused }
/// `page`: the file shown, relative to its root. Percent escapes are decoded once. `Web`: `http`, `https`, `mailto`.
/// `Refused`: any other scheme, `//host`, an absolute path, a path that leaves the root, a NUL, a backslash or another control
/// character, a user's name in a web address, more than `ADDRESS_LENGTH` (2 048 bytes).
pub fn read_address(page: &Path, text: &str) -> Address;
/// What `read_address` calls `Web`, without white space at its ends; the adapter of `Desktop` asks it again.
pub fn is_web_address(text: &str) -> bool;
/// The hosts that are not written in ASCII, in ASCII (`xn--…`), those of a `mailto` too.                     06/03
pub fn ascii_hosts(address: &str) -> Vec<String>;
```

- **The host of a web address is what it looks like, or the address is refused**: ASCII letters, digits, `-`, `.`, `_`
  and a port, or an IPv6 address in brackets; no escape; of other alphabets no unseen character, no sign that passes for
  a slash or a dot, and none that a browser reads as an ASCII one (`／`, `＠`, `ａ`). A letter of another alphabet that
  looks like a Latin one is told by the question, which says the host in ASCII beside the whole address; a host that has
  no such form is refused (06/03, by `idna`). The path may hold an `@`, and no character that is not seen but those that
  emoji and some scripts are written with (`docs/restrictions/privacy.md`).
- **A path** is the one a browser opens: an empty part (`a//b`) is no folder, as to the system, but a `..` after it
  takes it away and nothing else (`a//../b` is `a/b`), and of the white space at the ends that of ASCII alone goes. A
  name of dots and white space alone is refused, as some file systems read `.. ` as `..`; so is a decoded character that
  turns the text. A name stays in the Unicode form it is written in. Nothing before the fragment but a query is refused,
  as nothing is left.
- **A fragment** opens nothing: one that cannot be decoded stays as it is written, and the address holds. It finds its
  heading in either Unicode form: the anchor and the link's `here` are both composed, by `composed` of the core.
- **`mailto`** with the escape of a line end or a NUL, in its headers too, is refused: it could begin another header.

**The two ports**, both called off the engine's lock:

```rust
/// `previews.rs`. Pictures the system decodes. Bytes in, a PNG out; `MacPreviews`, `FakePreviews`.
pub trait Previews: Send + Sync {
    /// Upright by its orientation, its longer side at most `side` pixels.                                   02/03
    fn picture(&self, bytes: &[u8], side: u32) -> Result<Picture, PreviewError>;
    /// The system's thumbnail of the file, waited for at most `PREVIEW_WAIT`, or until `cancel` (V102).      08/02
    fn thumbnail(&self, path: &Path, side: u32, cancel: &CancelToken) -> Result<Picture, PreviewError>;
}
pub struct Picture { pub png: Vec<u8>, pub width: u32, pub height: u32 }   // the size of the original
pub enum PreviewError { Unreadable, TooLarge, Silent }                     // `Silent`: 08/02

/// `desktop.rs`. What the viewer asks of the Mac, each on the user's own act.
pub trait Desktop: Send + Sync {
    fn copy_text(&self, text: &str) -> Result<(), DesktopError>;            // 03/04
    /// `http`, `https` and `mailto` alone, checked again here.
    fn open_address(&self, address: &str) -> Result<(), DesktopError>;      // 06/03
    fn default_app(&self, path: &Path) -> Option<String>;                   // 08/02
    fn show_quick_look(&self, path: &Path) -> Result<(), DesktopError>;     // 08/02
    fn close_quick_look(&self);                                             // 08/02
}
pub enum DesktopError { Refused, Failed }                                  // `Refused`: 06/03
```

`Ports` gains `previews` (02/03) and `desktop` (03/04). `Host` gains both; `Host::system(app)` makes `AppDesktop`
(`app/tauri/src/desktop.rs`), which sends each act of AppKit to the main thread and waits at most `DESKTOP_WAIT` for it
to begin; an act given up is not done later, and one that has begun is waited for, so the answer is true. In a sandbox
and a dry run `open_address` answers `Refused`, so no test and no sandbox opens a browser; the clipboard works there, as
it is the user's own act and no file is written.

**Commands** (`keymap.rs`, `commands.rs`, 01/04):

```rust
View,                              // `view`: File menu (0, 1), the entry's context menu, `Applies::Entry`
QuickView,                         // `quick-view`: View menu (4, 0), checked while it is on, `Applies::Anywhere`; 08/01
Viewer { act: ViewerAct },         // `viewer-<act>`: no menu, `Applies::Anywhere`
```

`CoreCommand` and `Described` gain `at: KeyContext`. The palette lists the commands of `Panels` alone. A command is
known only in its own context: a stored change in the other one is dropped, an edit refused as unknown. Without a keymap
provider `default_viewer_keymap()` has Escape alone.

### `commander-content`

```rust
pub trait Bytes {                                       // the engine reads through the port; a test from memory
    fn size(&self) -> u64;
    fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError>;
}
impl Bytes for Vec<u8> {}                               // a phone's file, and the tests
// 01/02
pub enum FileKind { Picture(PictureKind), Markdown, Html, Csv, Tsv, Json, Xml, Text, Drawn, Binary }
pub enum PictureKind { Jpeg, Png, Gif, WebP, Bmp, Svg, System }        // `System`: HEIC, AVIF, TIFF, RAW, ICNS, PSD, JPEG XL
pub fn detect(head: &[u8], whole: bool, name: &str) -> FileKind;       // `Drawn`: PDF, audio, video, office, fonts
pub fn picture_size(head: &[u8]) -> Option<(u32, u32)>;                // 02/02
// 03/01
pub struct TextEncoding(/* of ENCODINGS */);  pub const ENCODINGS: &[&str];
pub struct Guess { pub encoding: TextEncoding, pub bom: u8, pub sure: bool }
pub fn guess_encoding(head: &[u8], whole: bool) -> Guess;
pub struct RawRow { pub offset: u64, pub end: u64, pub goes_on: bool, pub text: String }
pub fn rows_from(bytes: &dyn Bytes, encoding: TextEncoding, offset: u64, count: u32) -> Result<Vec<RawRow>, ContentError>;
pub fn rows_before(bytes: &dyn Bytes, encoding: TextEncoding, offset: u64, count: u32) -> Result<Vec<RawRow>, ContentError>;
/// The start of the row that holds `offset`.
pub fn row_start(bytes: &dyn Bytes, encoding: TextEncoding, offset: u64) -> Result<u64, ContentError>;
pub struct LineIndex;                                                  // the count of line ends before each 1 MiB block
impl LineIndex {
    pub fn new(encoding: TextEncoding) -> Self;
    /// The next bytes, from `read_to()`: a whole `INDEX_BLOCK`, or the last ones. The caller read them, with no lock held.
    pub fn take(&mut self, block: &[u8]);
    pub fn finish(&mut self);                                          // no more bytes
    pub fn lines(&self) -> u64;  pub fn read_to(&self) -> u64;  pub fn endings(&self) -> LineEndings;
    /// This and the next read at most one block, whatever the length of the lines.
    pub fn line_at(&self, bytes: &dyn Bytes, offset: u64) -> Result<Option<u64>, ContentError>;
    pub fn offset_of(&self, bytes: &dyn Bytes, line: u64) -> Result<Option<u64>, ContentError>;
}
// 03/03, 04/01
pub struct Finder;                                                     // compiled once
pub enum FindProblem { Empty, BadPattern, TooLarge, BadBytes, NotInEncoding }
impl Finder {
    pub fn text(query: &FindQuery, encoding: TextEncoding) -> Result<Self, FindProblem>;
    pub fn bytes(query: &FindQuery, encoding: TextEncoding) -> Result<Self, FindProblem>;   // "4D 5A", else the text
    /// The rows of about one `FIND_BLOCK` from `from`, forward or back; the match, or where to go on, or the end.
    /// `go_on` is asked before each run of the expression; `false` ends it.
    pub fn step(&self, bytes: &dyn Bytes, from: TextPoint, back: bool, go_on: &mut dyn FnMut() -> bool)
        -> Result<FindStep, ContentError>;
    /// The matches of each row; `before` and `after`: the rows beside them, for a match over a cut. Those found until
    /// `go_on` says `false` or `MARKS_WORK` is spent.
    pub fn row_marks(&self, before: Option<&RawRow>, rows: &[RawRow], after: Option<&RawRow>,
        go_on: &mut dyn FnMut() -> bool) -> Vec<Vec<[u32; 2]>>;
    pub fn marks(&self, text: &str) -> Vec<[u32; 2]>;                  // one text by itself: a name, a value
    /// Whether a cell of a table has a match, for a finder made for UTF-8; no once `go_on` says `false`.        05/01
    pub fn is_in(&self, cell: &str, go_on: &mut dyn FnMut() -> bool) -> bool;
    /// Which rows of cells have a match, as far as `go_on` and `MARKS_WORK` let it.                          05/01
    pub fn rows_with(&self, rows: impl IntoIterator</* of texts */>, go_on: &mut dyn FnMut() -> bool) -> Vec<bool>;
    /// Fills in the marks of `rows`; reads the few bytes beside them that a match may reach into.             04/01
    pub fn mark_bytes(&self, bytes: &dyn Bytes, rows: &mut [HexRow]) -> Result<(), ContentError>;
}
pub enum FindStep { Found { from: TextPoint, to: TextPoint }, GoOn { from: TextPoint }, End, Stopped }
pub fn language_of(name: &str, first_line: &str) -> Option<&'static str>;                  // 03/05
pub fn hex_rows(bytes: &dyn Bytes, offset: u64, count: u32) -> Result<Vec<HexRow>, ContentError>; // 04/01
pub fn hex_text(bytes: &[u8]) -> String;                                                   // 04/01: `4D 5A`
// 05: both read a whole decoded text of at most 50 MB
pub struct Table;  impl Table { pub fn read(text: &str, tabs: bool, cancel: &CancelToken) -> Result<Self, NoTable>; … }
pub struct Tree;   impl Tree { pub fn json(…) -> Result<Self, NoTree>;  pub fn xml(…) -> Result<Self, NoTree>; … }
```

- **Detection** reads the first 64 KiB: the table of magic bytes; a BOM; a NUL byte outside UTF-16 means `Binary`; then
  the extension picks among the kinds of text. A name that says picture over bytes that say text is text. UTF-16 without
  a BOM and UTF-32 are `Binary`; content without a NUL byte is a text, however odd. So that a text does not become
  another kind by its first letters, a signature of up to four printable characters (`BM`, `ID3`, `OggS`, `ftyp` and
  the like) counts only with a NUL byte in the first 16 bytes, as its format holds there.
- **Encodings** (`ENCODINGS`, the names of the standard): UTF-8, UTF-16LE, UTF-16BE, macintosh, windows-1250 to
  windows-1258, windows-874, ISO-8859-2 to -8, -10, -13 to -16, KOI8-R, KOI8-U, IBM866, Shift_JIS, EUC-JP, GBK, gb18030,
  Big5, EUC-KR. The BOM first, then UTF-8 when the head is valid, then `chardetng`. A wrong byte is shown as U+FFFD. The
  encoding a page or an XML names in itself is not read; `SetEncoding` changes a wrong guess.
- **A row** ends at `\n`, `\r\n` or a lone `\r`, or at a cut: at a multiple of 8 KiB, at a whole character, when the 8
  KiB before it hold no line end. So where a row starts is told by the bytes near it alone. A match is looked for inside
  one line; a cut row is searched with 1 024 characters of the rows beside it.
- **CSV**: the separator is the one of `,` `;` tab `|` that gives the first 20 records the same number of fields, at
  least two; the first record is the header when no field of it is a number and some field below one is. A record with
  another number of fields is kept, its missing cells empty; `NoTable::NotATable` when there is one column. A column
  without a name is called by its number. The parser is fed a block at a time and the token looked at between two, so a
  file of one record, or of separators alone, is counted and refused while it is read.
- **Trees** are arenas filled by a loop, never by recursion. A node keeps places in the text; a value is read out of it
  when it is asked for: cut to the characters of a row, whole for a search.
- **XML** is read by `quick-xml`'s events. The document type is one event and is skipped: no entity of the document is
  expanded and no file or address is opened; of the references only the five of the standard and the numbers become
  their character, any other stays as written. An element left open (the line of its start tag), a second root, text
  beside the root and a document without an element are not valid. Attributes come before the other children and count
  as nodes. Text, CDATA and references next to each other are one node, none when they are white space alone; a comment
  or a processing instruction ends it. A comment beside the root is a node at the top. The declaration, the document
  type and a processing instruction are none, and the encoding a declaration names changes nothing. Line ends stay as
  written. A row of a text or a comment leaves out the white space at both ends of its value, as XML is indented: inside
  it stays, and the value held, the search and `Copy` keep it. Not every rule of the standard is checked: among others
  `]]>` in a text, `--` in a comment, `<` or a lone `&` in an attribute, a name such as `1a`, a declaration or a
  document type out of place, U+0000 and a number that names no character (shown as written) are taken without a note.

### `commander-markdown` and `commander-html`

```rust
// commander-markdown, 06/01
/// The addresses of links and images stay as written, by their number; the engine reads them with `read_address`.
pub struct Read { pub document: Document, pub links: Vec<String>, pub images: Vec<String> }
pub fn read_markdown(text: &str) -> Read;

// commander-html, 07/01
/// `links`: the addresses that leave the page, each as `read_address` gave it; the n-th is asked for by `<links_at><n>`.
pub struct SafePage {
    pub html: String, pub links: Vec<String>,
    pub scripts: u32, pub remote_images: u32, pub remote_styles: u32, pub frames: u32, pub media: u32,
}
/// `page`: the file, relative to its root. `links_at`: `view://localhost/<token>/l/`.
pub fn make_safe(html: &str, page: &Path, links_at: &str) -> Result<SafePage, TooDeep>;
```

- In `read_markdown`, `Inline::Image.address` holds the number of the image as text; the engine replaces it with an
  address of the channel, or `None`. Raw HTML: `br`, `sub`, `sup`, `kbd`, `details` and `summary` become nodes; any
  other tag is text, a comment is dropped. Tables, footnotes, strikethrough, task lists and front matter (`---`) are on.
- **Nothing stops a call of the parser**, so what makes it slow is taken out before it runs (06/01 measured it):
  - each line costs it as many steps as quotes and lists are open, whatever the line holds: 512 KiB made for it took
    over 20 s. `MARKDOWN_NESTING` bounds the sum over the lines, told from the start of each; the text is cut there;
  - its own front matter is off: it looks for it at every line of `---`, through the rest of the text each time. Ours
    is read at the start of the file alone, from a first line that is a pair. A text between two rules stays a text: a
    `# x` after an empty line is a comment only when a pair follows it at once and no plain words come before the end;
  - a lone `\r` is made a `\n`: 8 MiB of such lines took 25 s.
- `make_safe` writes the page again token by token. **Dropped with what they hold**: `script`, `iframe`, `frame`,
  `frameset`, `object`, `embed`, `applet`, `portal`, `fencedframe`, `noembed`, `noframes`. **Dropped alone**: the tags
  of `noscript` (its content stays), `base`, `form`, `animate`, `animatemotion`, `animatetransform`, `set`, `discard`,
  every `meta` but one named `viewport` (so `http-equiv=refresh` too), every `link` but one whose `rel` is `stylesheet`
  alone and whose address is local (so `dns-prefetch`, `preconnect`, `prefetch`, `preload`, `modulepreload`, `icon` and
  `manifest` too: a policy does not stop each of them); a style sheet that is `disabled` too. **Attributes dropped**:
  `on*`, `srcdoc`, `ping`, `target`, `formaction`, `action`, `download`, `manifest`, `xml:base`, `nonce`, `integrity`,
  `crossorigin`, `http-equiv`, `attributionsrc`, `imagesrcset`, `shadowrootadoptedstylesheets`; any address whose
  scheme, control characters and spaces removed, is `javascript`, `vbscript` or `data` (but `data:image/` in `src`,
  `srcset` and the `href` of an SVG `image`); a remote `src`, `srcset`, `poster` or `background`, counted.
  `<meta charset=utf-8>` is written first, as the answer is UTF-8.
- **An attribute that no list knows loses an address that is not of the folder** (V87), so a new one that loads
  something is stopped. Those that hold words, names or a style (`alt`, `title`, `value`, `class`, `style`, `aria-*`,
  `data-*`, `xmlns*`, …) keep whatever they say, and count no script.
- **What SVG draws by `href` is a part of this page or nothing** (V87): `use`, the gradients, `pattern`, `filter`,
  `mpath`, `textpath` and the like keep an address that `read_address` calls `Here`. A browser puts what `use` names in
  another file into the page, with its links, and nobody made that file safe. `image`, `feimage` and `cursor` are
  pictures: they keep one of the folder.
- **The look of ordinary old pages stays** (V87): a document type counts as today's only without identifiers, with the
  address `about:legacy-compat` alone, or when it is HTML 4.01 (its `Transitional` and `Frameset` only with an address)
  or XHTML 1.0 or 1.1 (V91); any other is left out, as today's would change the layout; `</br>` is `<br>`; in a style a
  `<` stays before white space, `=` or a digit, where it opens nothing, and a `CDATA` section around it goes; elements
  left open in a cell, an item or a paragraph end with it, so a long table of them is not deep.
- **What a browser makes of the page is bounded too** (V92, V96), as the parser's own tree builder makes it of what is
  written: the depth; the elements made beside those written, which are mostly formats left open (`b`, `font`, `a`, …)
  and opened again in each paragraph; and what `use` elements copy. The last two are bounded by `PAGE_COPIES` each, and
  in both an element counts once more for each 1 000 bytes of its tag, and in a copy for each 50 bytes of its text.
  Refused as well: elements that copy each other by `use` in a circle; more than 512 `marquee`, closed ones too, as each
  moves as long as the page is shown (V98); more than 1 028 elements and formats open at
  once, and more than 400 million looked at for all the tags together, or the measuring itself would take minutes; and a
  format moved below eight blocks and past another format, which the web view does in a way of its own. A page above one
  of these is refused as one too deep. The tree decides nothing about what is written. What patterns, masks, filters and
  CSS cost to draw is not bounded: [a known issue](../../known-issues/ui-dear-drawing-stops-the-window.md).
- **A `use` keeps its address only when that is UTF-8 once decoded** (V98): browsers read any other in two ways, and
  what is written must be what is counted.
- **`media`** counts the `video` and `audio` with an address of any kind: the channel gives no film and no sound, so the
  page says that none is played (07/02a).
- **Each address of a link is read by `read_address`.** One to the web (`http`, `https`, `mailto`) goes to `links` and
  is written as `view://localhost/<token>/l/<n>`, because WebKit stops any other address by the app's `frame-src view:`
  before the hook is asked. One of the page or of its folder stays as it is written. One that is refused, or a link
  above `PAGE_LINKS`, loses its `href`: it is drawn as text.
- This is the second wall. The first is the frame and its policy, which hold with `make_safe` taken out; a test proves
  each alone. **CSS has one barrier against the network, the policy**: `url(https://…)` and `@import` stay in the page
  and in a `.css` of its folder. The policy is tested alone for it, and the restriction says it as it is.

### The engine

```rust
impl Engine {
    /// Refused or accepted at once; the answer comes as `ViewerChanged`.
    pub fn viewer(&self, request: ViewerRequest) -> Result<(), CommandError>;
    /// The whole text of a shown file of at most 2 MB, decoded, for the highlighter; no read of the disk.  03/05
    pub fn viewer_text(&self, viewer: ViewerId) -> Result<String, CommandError>;
    /// The channel: `path` is the address's path. Reads the disk: never on the main thread.                02/01
    pub fn serve(&self, path: &str) -> Served;
    /// Whether an address with `token` may still be served; every end of a token is followed by a `ViewerChanged`,
    /// or a `QuickViewChanged` (08/01).                                                                    02/01
    pub fn is_token_alive(&self, token: &str) -> bool;
    /// Whether a frame may go to `address`: the page shown alone, its fragment aside. Any other is a click in it,
    /// handed to the viewer (07/02 part B). Called on the main thread, so it only looks and hands over.      07/02
    pub fn page_navigates(&self, address: &str) -> bool;
}
pub enum Served { Found { bytes: Vec<u8>, media: &'static str, page: bool }, NotFound }            // 503 is the shell's own
```

- **The state** holds `viewers: Viewers { full: Option<Session>, away: usize, quick: Option<Quick> }`. A `Session` is
  the last view, the file (`Location` and stamp), the token of the channel, a `CancelToken`, the way back (at most 32
  files, their places and modes and none of their bytes) and the mailbox of its worker. `away` counts the closed
  sessions whose threads are not all back. A `Quick` (08/01) is the panel followed, what its cursor was on, the session
  shown, if any, and the follower's wakes. The lock is never held over a read.
- **The first word is said under the lock**: when `Engine::viewer` returns, the snapshot holds the new viewer, or the
  new mode, with `Opening` where its body is not at hand.
- **Threads**: `commander-viewer`, one per session, takes requests from a mailbox: one waiting request of each kind,
  numbered, given in the order they came; a newer one takes the place of the older of its own kind alone.
  `commander-viewer-index` builds the line index and `commander-viewer-find` searches, each looking at the token between
  two blocks. Each read is inside `readers.enter(&zone)`. A panic is caught and becomes `ViewerBody::Failed`. An answer
  is published only while its session and its request are the current ones.
- **Parsing** runs on the session's own thread, after its reader is given back, so neither the engine's lock nor an
  eject waits for it. A table and a tree look at a token, which another mode, `SetEncoding`, `Reload` and the end of the
  session cancel: `Session.turn`, a new one for each mode's work inside `Session.work` (01/03b), so that a parse ends
  without the look. Another sort ends the one under way; another place does not, as it needs the same table. Markdown
  and HTML cannot be stopped inside their parser: closing and another file never wait for them, their late result is
  dropped and their thread counts in `away`; another mode of the same file says `Opening` and waits for at most their
  limits.
- **A disk that does not answer** holds only its own thread. Closing works at once. `Open` is refused for none (V110,
  V115): the file takes the place of the one shown and is `Opening` at once. While 4 viewer threads of closed sessions
  have not come back its own thread waits, and after `VIEWER_PATIENCE` (1 s) the body is `Failed` with the text of
  `ViewerBusy`; the file is shown as soon as one is back. A close, another file, an eject and the quit end the wait. The
  guard of a thread tells the engine when it ends.
- **Browsing reuses the session** (V41), so a step is never refused `ViewerBusy`. A newer step cancels the work before
  it. A thread at a work is left behind, counted in `away`, and another takes its place: always when it decodes,
  otherwise while fewer than `HUNG_VIEWERS` are away; from then on the step waits for it (V63). So no step waits for a
  read that hangs until four of them do.
- **Decodes** (V61): at most `DECODES` pictures are decoded by macOS at a time in the whole engine. The permit is taken
  after the file is read, just before the decode, with neither the lock nor a reader held, so a disk that hangs holds
  none. The end of the work or another mode ends the wait at once and the read after its block, and drops the bytes; the
  session is looked at again after the wait, and the permit comes back after a failure or a panic too. The picture shown
  alone is decoded, never the one ahead.
- **Thumbnails** have one permit of their own (`THUMBNAILS`, 1), taken as a decode's is. With the two of the decodes
  that is fewer than `HUNG_VIEWERS`, so a cursor that walks over PDFs whose thumbnails take 5 s each never makes the
  quick view `viewer-busy` (V65). Whatever ends the wait for a turn gives up a thumbnail that was asked for as well
  (V102). None is asked for a file whose name is of what the viewer shows itself, whatever its bytes say (V101).
- **The place in a folder** is counted from the panel's rows. A shown file that is gone from them, or filtered out,
  keeps the place it had and cannot be marked; there is no place only for what is no picture or once the panel is in
  another folder. The view follows the panel at once.
- **A zone that goes away** closes the sessions on it (`viewer::zones_changed`, called beside
  `breakdown::zones_changed`); an eject cancels them first. `shutdown` cancels all.
- **`Changed`** during a read: the file is looked at again and shown from the same place, once; a second time in a row
  is `Failed`. `grown` adds a note, and nothing is read again unasked.
- **A phone's file** is read whole through `ZoneFiles::open`, 64 KiB at a time with the token looked at, up to 64 MiB,
  also when its info alone is shown: every mode needs it. Its channel serves that file alone, so its document or page
  has no pictures.
- **A table** (`viewer/table.rs`, 05/01) is read, sorted and shown in steps by the worker, each looked at under the lock
  before and after. It has a place of its own, a row in the order shown: the text's byte place stays as it was, so text,
  table and text again end where they began. The table and its sort outlive the mode; `Reload`, a changed file and
  another encoding drop both, and a place in a sorted table with them. `SortTable` turns through the column up, down and
  the file's order, ends the search and goes to the first row, unless the user went elsewhere since. `Offset`, `Line`
  and `GoTo` are none of a table's, `Row` of it alone: a `Show` of another kind is answered and changes nothing.
- **A tree** (`viewer/tree.rs`, 05/02) goes by the same steps and rules, which `viewer/rows.rs` keeps for both. `Fold`
  leaves the window where it is and ends a search under way, as a sort does; a node found before stays found, at its new
  place or at that of the branch that hides it. The folds go with the tree: `Reload`, a changed file and another
  encoding drop them and count as a change of `folds`.
  A node found in a file that has changed since opens no branch of the tree read anew. An XML file is shown by the same
  steps; `Format` says which reader reads it. In a row an element's name stands in angle brackets with the number of
  its children while folded, an attribute has `=`, a comment its marks, slanted and weaker.
- **A document** (`viewer/pages.rs`, 06/02) is read below its resolved folder and must then still be the file that was
  looked at. It is kept with its channel until `Reload`, a changed file or another encoding, each of which reads it anew
  with a new token; a parse under way is left by a `turn` of its own, as a table's. The parser runs on the session's one
  thread, so parses never pile up: the next work waits for the one under way, which 06/01 measured at under a second. A
  panic of it is `Failed` in that mode alone.
- **A file that cannot be shown in its own mode** (`fall_back`) loses that mode and shows its text, with the note beside
  the text alone. After a `Reload`, a change or another encoding the mode is offered again; it is gone to unless the
  user chose another one, or an encoding, since.
- **A link** to another volume belongs to the zone of the file it leads to, so that zone's eject closes it.
- **Find in a rendered document or page** changes the mode to Text and opens the bar there.
- **A folder**: its facts, with the count and the size from `walk`, on a disk that is not a network volume. One read
  only in part says so in a note, by the panel's text for a partial count (`core.panel.counted.partial`); one that could
  not be listed has no count and the note `core.breakdown.unreadable`.
- **`Reload`** cancels the walk or the phone's read under way through `Session.work` and does not wait for it: a phone's
  read stops between two blocks. Its late result is dropped.
- **A look that failed** leaves nothing to read: another mode shows the failure again, never `Opening`.

**Errors** (`CommandError`, code and text): `UnknownViewer` (`unknown-viewer`): "The file is no longer shown.";
`ViewerBusy` (`viewer-busy`): "The disk of the files opened before does not answer. Try again later.", the reason of a
`Failed` body and never a refusal; `NothingToView`
(`nothing-to-view`): "There is no file under the cursor.". A mode the file does not have is refused as `UnknownViewer`
too: the UI offers only `modes`. `GoToRefused` (`go-to-refused`, 03/03) has the text of `go-to.refused`, in hex of
`go-to.refused-bytes`. What a worker finds later is no refusal: `copied`, `copy.too-large`, `copy.failed`,
`link.refused`, `link.outside`, `link.failed`, `quick-look.failed` and `quick-look.phone` go into `ViewerView.said`,
which the next request empties.

### The view channel

- The app registers the scheme `view` with `register_asynchronous_uri_scheme_protocol`. The address is
  `view://localhost/<token>/<path below the root>`, each part percent-encoded. The token is 32 hex digits from the
  standard library's randomly keyed hasher: a new one for each session and each `Reload`, for a page whenever it is read
  anew (`SetEncoding`, a file that changed), also when the file is the same; dead when the session ends. A page, its
  list of links, its token and its channel are one thing: kept together, as when another mode is shown and left, or
  replaced together, under one lock. A step to the picture loaded ahead keeps the token, as it has its address; any
  other step has a new one (02/04), and no name is given twice under one token. A name that is not UTF-8 has no address:
  such a picture opens on its info, such a page as text.
- **The first part of the path says what may be served**: `f/` the root's files, `p/<n>` a picture the engine made (a
  decoded one, a thumbnail). `l/<n>` is the n-th link of a page that leaves it: nothing is served there, it is a 404
  like any other, and only the hook reads it. For an image session `f/` serves the shown picture and the next one alone,
  each by its exact name: they may have two roots, when the one shown is a link's target in another folder; for
  Markdown, pictures; for HTML, the page shown, pictures and `.css`. What a file is comes from its bytes (`detect`), a
  style's from its name.
- **Refused, all as 404 with an empty body**: another host or method than `GET`, a token that is not alive, a query, an
  escape that does not decode to UTF-8, and whatever `read_below` refuses. Nothing says why.
- **Every answer** has `X-Content-Type-Options: nosniff`, `Cache-Control: no-store`, `Referrer-Policy: no-referrer` and
  `Content-Security-Policy`. For a page:

  ```text
  default-src 'none'; img-src view: data:; style-src view: 'unsafe-inline'; form-action 'none'; base-uri 'none'; sandbox
  ```

  For anything else: `default-src 'none'; style-src 'unsafe-inline'; sandbox`.

- **Threads**, named `commander-view`: at most 4 per token and 16 in all, so one disk that does not answer cannot stop
  the pictures of another. Four tokens whose reads hang hold all 16 (a `Reload` gives a new token): the pictures of the
  next wait until a read comes back. 4 096 requests wait, at most 2 048 of one token, as a page may ask for hundreds of
  pictures at once; the next is answered 503. When a token ends, what waits for it is answered 404 at once: the shell
  looks at `is_token_alive` whenever the viewer changed.
- **Limits**: an image 128 MiB, a style 4 MiB, a page 16 MiB. Whole bodies only: no range is answered.
- **The app's policy**, in `csp` and `devCsp`: `img-src 'self' data: view:` and `frame-src view:`. `frame-src` was
  closed by `default-src 'self'`. `tests/config.rs` pins both.
- **What holds a frame** is, in this order, `frame-src view:`, which WebKit looks at before it asks the app, and the
  frame's `sandbox`; then the navigation hook. `frame-src` is never widened. The window's own page has the hook alone,
  which Tauri does not ask about an address its `Url` cannot parse, so nothing in the UI navigates it (lint rules,
  02/01).
- **The navigation hook** (`links.rs`, a plugin with `on_navigation`) lets through the app's own page and `about:blank`
  (02/01), and exactly the page shown, its fragment aside, as `Engine::page_navigates` says (07/02).
- **A page is kept in its channel** (`From::Page`), with the token its links were written with: the page, its links, its
  token and its channel are one value, so none can stand beside another's.
- **A click in a page** thus always comes to the hook as an address of `view:`, and is refused there: `f/<path>`, a file
  of the root, and `l/<n>`, for which the engine takes the n-th address of the list its session keeps. Either goes by
  `read_address` to the viewer's worker, which opens the file or asks the question of 06/03.
- **Tauri takes a registered scheme for a local origin of the IPC.** So a script in a page would be trusted by its
  origin. None runs: the frame's `sandbox`, the policy and `make_safe` each stop it, and the key of the IPC is given to
  the main frame alone. No capability names the scheme. A request without the key gets no answer and its command does
  not run; the test has a control with the key.

**Pictures**: JPEG, PNG, GIF, WebP, BMP and SVG go to the web view as they are, when their header says at most 100
million pixels. The size is looked for in the first 1 MiB. The size the facts name is the picture's as it is seen: its
EXIF orientation is read from the same head and counted (sides swapped for 5 to 8; one that cannot be read counts
as 1). While the picture's bytes are not there the body says the delayed "Reading…", to VoiceOver too, and the web
view's own menu does not open on a picture, which could copy its address and the token in it. Every other picture goes
through `Previews::picture` (the longer side at most 8 192 pixels), so nothing depends on what the WebKit of macOS 13
can decode. One above 400 million pixels is `TooLarge` before anything is decoded, and ImageIO is asked for the reduced
picture alone; it may hold the full one meanwhile ("Risks" has the figures). Of a file of several pictures the first is
shown, of a HEIF the one it names its primary (V59), of an ICNS the largest. A picture that was cut off is drawn as far
as it goes when ImageIO calls it complete: a PNG, a JPEG, a BMP, a PSD, an ICNS (V60). An SVG in `<img>` runs no script
and loads nothing.

The channel judges a picture again on the very bytes it gives, by the same rule as the look: a file replaced since gets
no further than the first one would. A file replaced between the read of its first bytes and the look of the channel
counts as `Changed`: the viewer looks once more by itself, and shows what is there without `⌘R`. A body that holds an
address holds a token, so its `Debug` is written by hand and prints neither.

### The shell and the wire

`commands.rs` (each `#[tauri::command(async)]`): `viewer(request: ViewerRequest) -> Result<(), Refusal>` (01/03) and
`read_viewer_text(viewer: ViewerId) -> Result<String, Refusal>` (03/05); both in `generate_handler!`, `build.rs` and the
capability. In the UI: `ipc.viewer(request)`, `ipc.readViewerText(viewer)`.

### The UI

- **The full viewer** is drawn in a slot of the frame of its own, `viewer`, beside `settings`, which covers the panels;
  they stay mounted and inert. The quick view is drawn over the other panel by `PanelProps.cover`: the panel stays
  mounted below, inert and hidden. Both draw the same `kit.Viewer`.
- **Text and hex** keep at most 256 rows in the document. Near an edge of them the UI asks `Show` from the top row's
  offset, with at most 96 rows before it, more where the view went above the rows held. The rows lie on a tall sheet
  (`logic/rows-sheet.ts`): when the answer comes the rows held before stay where they are and nothing is scrolled, as a
  `scrollTop` that is written loses steps of the wheel. Only a jump, a key and a rest of 200 ms write it. The scroll
  bar is our own (`role="scrollbar"`): its place is `offset / size`, a drag asks `Fraction`.
- **The selection** is two `TextPoint`s kept in the logic, drawn over the rows, so it outlives the rows that scroll
  away. `⌘C` may come as the key or as the Edit menu's `copy` event: whichever comes first is taken, the other dropped.
  Selecting and copying are acts of the user: they end the wait for a place gone to.
- **The table** (`logic/held-table.ts`, `use-table.ts`) keeps the rows about the view, put together from as many windows
  as it takes, for one of the core may be cut at `WINDOW_BYTES`; it asks for one at a time. Its cursor is the UI's own
  and is what `⌘C` copies; it is by its place in the order shown, and copied by the number of its row in the file. The
  numbers of the requests are the file's (`ask-numbers.ts`), one row of them for the text, the bytes and the table. A
  search begins at the cursor. The kit draws the rows and the columns in view and tells which rows are seen.
- **The tree** (`logic/held-tree.ts`, `use-tree.ts`) holds its rows as the table (`logic/held-rows.ts`), let go at each
  change of `folds`. The cursor stays on its node, or goes to the branch that hides it; nothing is copied until its row
  is known. A turn counts at once: a second Enter before the answer turns the branch back.
  A sheet is at most 32 000 000 px high; the scroll of a longer tree is spread over its rows.
- **Highlighting**: `@codemirror/language-data` loads the one language named by the core, in a chunk of its own;
  `highlightTree` with `classHighlighter` gives classes, no style, as the policy asks. It runs in a Web Worker of its
  own, one at a time and only when `whole` is true, as no step of a parser can be stopped: the worker keeps the text and
  its tree and gives the runs of the rows asked for. It is ended after 5 s without an answer and at once by another
  text, mode or the close, and gives up a parser that keeps too much memory. At rest the rows in view that had no answer
  are asked for from the top one on. Until the runs of a row come, and whenever any of it fails, the row is plain.
- **The document** (`logic/use-document.ts`, `document-colours.ts`; the kit's `markdown-page.tsx`,
  `markdown-blocks.tsx`, `document-start.ts`, `document-outline.tsx`): one step draws at most 60 blocks, nested ones,
  items and rows counted, 3 000 parts of lines and 100 000 UTF-16 units, so a list, a table or a line of the whole file
  is no exception. The way to a heading, a footnote or the end draws ten steps a frame. The views of one document share
  the first copy of it, by `viewer` and `read`; the place is kept a viewer, over the modes and a reload. Code is
  coloured one block at a time by the one worker, only while it is in view and within the bounds of the text's; what
  fails or takes too long stays plain, and the next block has its turn; of a block with more than 20 000 runs only the
  start is coloured. The outline is a list beside the page and closes once a heading is gone to, or by Escape, which
  closes the viewer only then (V85). A place gone to is one wish (V71, V85): done once reached, ended by any later act
  of the user, never followed twice.
- **The picture**: the scale and the place are set on the element's `style` from script, which the policy allows. `⌘`
  with the wheel, a wheel with `ctrlKey` and `gesturechange` zoom around the pointer, from 1/32 to 32.
- **Wrap, zoom, rotation, the outline, select all and the slideshow** are the UI's own state: their acts never reach the
  engine. The slideshow's timer sends `Browse { Next }`.
- **The page's frame** gives no key to the window while it has the focus, so the focus goes back to the viewer after a
  press in it; Tab enters it for scrolling by the keyboard.
- **Under the open viewer** the native bar gets none of the panels' chords; `quit`'s asks from the window. In a text
  field the keys of text editing stay the field's. A key the viewer took stays taken until it is released. A choice
  with the mouse closes the viewer and then runs, but a file command, one that starts or asks for an operation, only
  closes it. The core says which (`KeyCommand::works_on_files`, a match with no wildcard: actions, user commands and
  Save Selection; `Snapshot.file_command_kinds`), and `useKeymap`'s one path decides, for the bar, a context menu, the
  palette and the button bar alike. An agent's command does not pass it and keeps the rule of `agent_may`.
- **Focus** goes to the viewer when it opens and back to the panel when it closes (`useFocusReturn`). Rows are a
  `role="document"`, the table a `grid`, the tree a `tree`; the state of a search is said in a live region.

### The keys (`modules/hotkeys/src/presets.rs`)

Context `Panels`: `view` — classic `F3`, `⌘Y`; Mac `⌘Y`. `quick-view` — both `⌃⌘V`, classic also `⇧F3`.

Context `Viewer`, the same in both presets but where said (`Snapshot` and `KeymapChanged` gain
`viewer_keymap: Vec<KeyBinding>`; the key editor lists the rows of both contexts, and a chord is taken only within one):

| Command `viewer-…`                | Keys                                   | Goes to                                              |
| --------------------------------- | -------------------------------------- | ---------------------------------------------------- |
| `close`                           | `Escape`; classic also `F3`; both `⌘Y` | `Close`                                              |
| `rendered`, `text`, `hex`, `info` | `1`, `2`, `3`, `4`                     | `SetMode` (`rendered`: the first mode before `Text`) |
| `reload`                          | `⌘R`                                   | `Reload`                                             |
| `next`, `previous`                | `n`, `p`                               | `Browse`                                             |
| `mark`                            | `m`; classic also `Insert`             | `Mark`                                               |
| `slideshow`                       | `s`                                    | the UI                                               |
| `zoom-in`, `zoom-out`             | `⌘=` `+` `⇧+`, `⌘-` `-`                | the UI                                               |
| `actual-size`, `fit`              | `⌘0`, `⌘9`                             | the UI                                               |
| `rotate-right`, `rotate-left`     | `r`, `⇧R`                              | the UI                                               |
| `wrap`                            | `w`                                    | the setting                                          |
| `encoding`                        | `e`                                    | the UI's list, then `SetEncoding`                    |
| `find`                            | `⌘F`; classic also `F7`                | the UI's find bar                                    |
| `find-next`, `find-previous`      | `⌘G`, `⇧⌘G`                            | `Find`                                               |
| `go-to`                           | `⌘L`                                   | the UI's field, then `GoTo`                          |
| `select-all`, `copy`              | `⌘A`, `⌘C`                             | the UI, `Copy`                                       |
| `outline`                         | `o`                                    | the UI                                               |
| `back`                            | `⌘[`                                   | `Back`                                               |
| `quick-look`                      | `Space`                                | `QuickLook`                                          |

The arrows, Page Up and Page Down, Home and End move what is shown; they are the viewer's own, not in the keymap, as the
picker's are. While a field of the viewer has the focus only `Escape` and the chords with `⌘` are the viewer's.
Each step adds the acts it builds: `close`, `rendered`, `text`, `hex`, `info` and `reload` with 01/04.

**Go to** takes a line (`120`), a part (`50%`) or an offset (`0x1F00`); in hex a number alone is an offset.

### Settings (section Viewer)

| Key                             | Kind, default     | Label                                 | Step  |
| ------------------------------- | ----------------- | ------------------------------------- | ----- |
| `core.viewer.wrap`              | toggle, on        | Wrap long lines                       | 03/02 |
| `core.viewer.keep-zoom`         | toggle, off       | Keep the zoom on the next picture     | 02/04 |
| `core.viewer.around`            | toggle, off       | Go from the last picture to the first | 02/04 |
| `core.viewer.slideshow-seconds` | number 1 to 60, 5 | Seconds per picture in a slideshow    | 02/04 |

The settings screen draws a number as a stepper (02/04).

### The agent

- `read_window` gains `viewer: { name, mode, modes, notes, failed, at, of }` and `quickView`, the same; `failed` is our
  own reason. **Never** a row, a cell, a match, a heading or the query of a search.
- **The question of a link** holds an address from the file: `Asker::OpenAddress` is `AskedBy::Viewer`, its body the
  `QuestionBody::Address`, which says only what opens it (`OpenedBy`). An agent gets a `null` message and a `null`
  danger and may only cancel it, in a sandbox too (06/03).
- `list_commands` lists the exposed commands of the viewer beside those of the panels (01/04). A played command that
  shows a file ends at `End::Viewed` (01/04), `quick-view` turned on at `End::QuickViewed` (08/01 part B).
- Played: `view`, `quick-view`, `viewer-close`, `-rendered`, `-text`, `-hex`, `-info`, `-reload`, `-next`, `-previous`,
  `-mark`, `-back`. In `NOT_EXPOSED`: `viewer-copy` (the user's clipboard), `viewer-quick-look` (a panel of the system),
  and those that are the window's own state or open a field of it: `-slideshow`, `-zoom-in`, `-zoom-out`,
  `-actual-size`, `-fit`, `-rotate-right`, `-rotate-left`, `-wrap`, `-encoding`, `-find`, `-find-next`,
  `-find-previous`, `-go-to`, `-select-all`, `-outline`. No new tool; the golden `tools.json` changes only if a
  description names the viewer.

### Dictionary keys

A command has `core.command.<id>.name` and `.description`; a setting its `.label` and `.description`. The names: View ·
Quick View · Close the Viewer · Show Rendered · Show as Text · Show as Hex · Show the Info · Read Again · Next Picture ·
Previous Picture · Mark the Picture · Slideshow · Zoom In · Zoom Out · Actual Size · Fit to the Window · Rotate Right ·
Rotate Left · Wrap Long Lines · Encoding… · Find in the File… · Find Next · Find Previous · Go To… · Select All · Copy ·
Outline · Back in the Viewer · Quick Look. A step writes the descriptions, one sentence each.

| Key (`core.viewer.…`)                                                  | English                                                                                                                           | Step  |
| ---------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- | ----- |
| `mode.image`, `.markdown`, `.html`, `.table`, `.tree`                  | Picture · Document · Page · Table · Tree                                                                                          | 01/03 |
| `mode.text`, `.hex`, `.info`                                           | Text · Hex · Info                                                                                                                 | 01/03 |
| `fact.name`, `.kind`, `.size`, `.created`, `.modified`                 | Name · Kind · Size · Created · Modified                                                                                           | 01/03 |
| `fact.permissions`, `.owner`, `.group`, `.link`                        | Permissions · Owner · Group · Points to                                                                                           | 01/03 |
| `fact.value`                                                           | {value} (a name, a size, a date or a path as it is, by its `TextArg`)                                                             | 01/03 |
| `fact.holds` / `fact.holds.value`                                      | Holds / {count} item · {count} items                                                                                              | 01/03 |
| `kind.<FileKind>`                                                      | Picture, Markdown, HTML, CSV, TSV, JSON, XML, Text, Document or media, Binary, Folder, Link                                       | 01/03 |
| `fact.dimensions` / `.value`                                           | Dimensions / {width} × {height}                                                                                                   | 02/02 |
| `fact.encoding`, `.endings`, `.lines`                                  | Encoding · Line endings · Lines                                                                                                   | 03/02 |
| `encoding.guessed`                                                     | {encoding}, detected                                                                                                              | 03/02 |
| `endings.mixed`, `.none`                                               | Mixed · None                                                                                                                      | 03/02 |
| `fact.app`                                                             | Opens with                                                                                                                        | 08/02 |
| `failed.gone`                                                          | The file is no longer there.                                                                                                      | 01/03 |
| `failed.permission`                                                    | You have no permission to read this file.                                                                                         | 01/03 |
| `failed.changing`                                                      | The file keeps changing. Press ⌘R to read it again.                                                                               | 01/03 |
| `failed.unreadable`                                                    | The file could not be read.                                                                                                       | 01/03 |
| `failed.phone-too-large`                                               | Files on a phone are shown up to {limit}. Copy it to the Mac first.                                                               | 01/03 |
| `failed.picture`                                                       | The picture could not be drawn.                                                                                                   | 02/03 |
| `note.link`                                                            | This is what the link "{name}" points to.                                                                                         | 01/03 |
| `note.grown`                                                           | The file has grown since it was opened. Press ⌘R to read it again.                                                                | 01/03 |
| `note.changed`                                                         | The file changed and was read again.                                                                                              | 01/03 |
| `note.scaled`                                                          | Shown smaller than it is: {width} × {height}.                                                                                     | 02/03 |
| `note.too-large`                                                       | Too large to show rendered (over {limit}): shown as text.                                                                         | 05/01 |
| `limit.rows`, `.columns` / `limit.values` (05/02)                      | {count} row · {count} rows, {count} column · {count} columns / {count} value · {count} values: the `{limit}` of `note.too-large`  | 05/01 |
| `note.not-csv`                                                         | Not a table: shown as text.                                                                                                       | 05/01 |
| `note.not-json`, `.not-xml`                                            | Not valid JSON (line {line}): shown as text. · Not valid XML (line {line}): shown as text.                                        | 05/02 |
| `note.too-deep`                                                        | Nested too deep to show rendered: shown as text.                                                                                  | 05/02 |
| `note.cut`                                                             | Only the beginning is shown rendered.                                                                                             | 06/02 |
| `note.remote-images`                                                   | {count} image on the web is not loaded. · {count} images on the web are not loaded.                                               | 06/02 |
| `note.remote-styles`                                                   | {count} style sheet on the web is not loaded. · {count} style sheets on the web are not loaded.                                   | 07/02 |
| `note.frames`                                                          | {count} embedded page is not shown. · {count} embedded pages are not shown.                                                       | 07/02 |
| `note.media`                                                           | {count} video or sound is not played. · {count} videos or sounds are not played.                                                  | 07/02 |
| `note.scripts`                                                         | Scripts are never run.                                                                                                            | 07/02 |
| `note.quick-link`                                                      | A link is not followed here. Press F3 to see what it points to.                                                                   | 08/01 |
| `note.quick-cloud`                                                     | The file is not on this Mac yet. Press F3 to download and show it.                                                                | 08/01 |
| `note.quick-phone`                                                     | Press F3 to read this file from the phone.                                                                                        | 08/01 |
| `find.too-large`                                                       | This expression is too large to search with.                                                                                      | 03/03 |
| `find.empty`, `.bad-pattern`, `.bad-bytes` (04/01), `.not-in-encoding` | Type what to find. · Not a valid regular expression. · Bytes are written like 4D 5A. · This text cannot be written in {encoding}. | 03/03 |
| `go-to.refused`                                                        | Type a line, a part such as 50%, or an offset such as 0x1F00.                                                                     | 03/03 |
| `go-to.refused-bytes`                                                  | Type an offset such as 0x1F00, or a part such as 50%.                                                                             | 04/01 |
| `copied`                                                               | Copied.                                                                                                                           | 03/04 |
| `copy.too-large`                                                       | The selection is larger than {limit}.                                                                                             | 03/04 |
| `copy.failed`                                                          | Nothing was copied.                                                                                                               | 03/04 |
| `quick-look.failed`, `.phone`                                          | Quick Look could not be opened. · Quick Look does not read a phone. Copy the file to the Mac first.                               | 08/02 |
| `link.refused`                                                         | This link is not opened: its address is not allowed.                                                                              | 06/03 |
| `link.outside`                                                         | This link is not opened: it leads outside the file's folder.                                                                      | 06/03 |
| `link.failed`, `.mail-failed`                                          | The browser could not be opened. · The mail program could not be opened.                                                          | 06/03 |
| `core.question.open-address.title`, `.mail-title`                      | Open in your browser? · Write a mail? (for a `mailto`)                                                                            | 06/03 |
| `core.question.open-address.text`, `.host`, `.open`                    | {address} · In ASCII letters it goes to: {host} · Open                                                                            | 06/03 |

The question is the engine's own (`Asker::OpenAddress`), its default Cancel, never skipped by a setting; `.host` is its
`danger`, there only for a host that is not written in ASCII. The UI's own
words (`ui.viewer.…`: the find bar's fields, "Not found", "Searching…", "Expand", "Collapse") are in
`app/ui/src/locales/en.json`.

### Limits

| Constant                                              | Value                                                    | Why                                                                                                     |
| ----------------------------------------------------- | -------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `VIEWER_ROWS`, `WINDOW_BYTES`                         | 256 rows, 1 MiB                                          | one event stays small                                                                                   |
| `ROW_BYTES`, `CUT_EVERY`, `SYNC_BYTES`                | 16 KiB, 8 KiB, 64 KiB                                    | a file with no line end; how far back a character's start is looked for                                 |
| `INDEX_BLOCK`                                         | 1 MiB                                                    | one count of 8 bytes a block, whatever the lines; how fast a cancel is seen                             |
| `FIND_BLOCK`, `REGEX_SIZE`                            | 1 MiB, 16 MiB compiled                                   | the same; an address of e-mail with bounded counts is taken, the memory is not eaten                    |
| `PIECES`                                              | 2 048 pieces of an expression                            | one run over a row is not broken off: 0.2 s at worst, 0.3 to 0.5 s on a busy Mac                        |
| `WHOLE_TEXT`                                          | 2 MB                                                     | highlighting                                                                                            |
| `PATIENCE`, `MOST_RUNS` (the UI's)                    | 5 s, 20 000 runs of a window                             | a text made to be hard keeps a processor; each run is an element of the page                            |
| `MOST_KEPT`, `LONGEST_LINE` (the UI's)                | 30 million numbers, 20 000 characters                    | a parser keeps gigabytes within a second; a regular expression outlives its worker                      |
| `MARKS_WORK`                                          | 96 Mi: bytes times the pieces of the expression          | about a second at worst; past it no more marks, the found match is always marked                        |
| `WINDOW_MARKS`                                        | 2 000                                                    | a search for one letter; the found match is always marked                                               |
| `COPY_LIMIT`, `DESKTOP_WAIT`                          | 16 MiB, 2 s                                              | the clipboard; the main thread                                                                          |
| `STRUCTURED_LIMIT`                                    | 50 MB                                                    | a table or a tree is in memory                                                                          |
| `TABLE_ROWS`, `TABLE_COLUMNS`                         | 1 000 000, 1 000                                         | above: text, saying why                                                                                 |
| `TREE_NODES`, `TREE_DEPTH`                            | 2 000 000, 512                                           | the same                                                                                                |
| `MARKDOWN_LIMIT`, `MARKDOWN_BLOCKS`, `MARKDOWN_DEPTH` | 8 MiB, 20 000, 32                                        | above the blocks `cut`; above the size text; no hostile sample of 8 MiB took over 0.8 s (06/01)          |
| `MARKDOWN_INLINES`                                    | 200 000                                                  | above: `cut`                                                                                            |
| `MARKDOWN_NESTING`                                    | 50 million steps over open quotes and lists              | above: `cut`; 0.2 to 0.8 s of a call that nothing stops                                                  |
| `PAGE_LIMIT`, `PAGE_DEPTH`, `PAGE_ATTRIBUTES`, `PAGE_COPIES` | 16 MiB, 512, 1 024 a tag, 100 000                 | above: text, saying why                                                                                 |
| `STYLE_LIMIT`                                         | 4 MiB                                                    | a `.css` of a page's folder                                                                             |
| `PICTURE_LIMIT`, `PICTURE_PIXELS`, `PICTURE_SIDE`     | 128 MiB, 100 million, 8 192                              | the web view's memory                                                                                   |
| `PICTURE_HEAD`, `DECODE_PIXELS`                       | 1 MiB, 400 million                                       | a JPEG's size may lie behind a preview; above, macOS is not asked to decode                             |
| `DECODES`                                             | 2                                                        | macOS's decoder takes memory and cores; a held arrow over photos                                        |
| `THUMBNAILS`, `PREVIEW_SIDE`                          | 1, 1 024                                                 | thumbnails waited for at once; a picture of the system's of any size                                    |
| the channel                                           | 4 threads per token, 16 in all; 4 096 wait, 2 048 of one | a disk that does not answer; a page with hundreds of pictures                                           |
| `PAGE_LINKS`, `ADDRESS_LENGTH`                        | 10 000 a page, 2 048 bytes                               | the list a page's session keeps; above, a link is drawn as text                                         |
| `PHONE_LIMIT`, `QUICK_PHONE_LIMIT`                    | 64 MiB, 8 MiB                                            | read whole over USB                                                                                     |
| `QUICK_REST`                                          | 80 ms                                                    | the cursor held down                                                                                    |
| `VIEWER_PATIENCE`                                     | 1 s                                                      | held threads of files left, in both views; then `viewer-busy`                                           |
| `PREVIEW_WAIT`                                        | 5 s                                                      | a preview that never comes                                                                              |
| `VIEWER_BACK`, `HUNG_VIEWERS`                         | 32, 4                                                    | the way back; threads that wait on dead disks                                                           |

### Test doubles and fixtures

- `FakeContent` answers the new reads from the bytes it was given: `facts`, a stamp that `put` renews, `grow`,
  `replace`, `reads()` with every offset and length, `held()` for a disk that does not answer. A 2 GB text is a `Bytes`
  that computes its lines (in the tests of `commander-content`) and a sparse file in `commander-system`'s.
- `FakePreviews` (a 1 × 1 PNG, or a refusal), `FakeDesktop` (records what it was asked).
- `fixtures/viewer/`: one small file per encoding, a picture per format we draw, written by hand or by our own code; no
  file of another project. `fixtures/viewer/hostile.html` holds every way to run a script or reach the network that
  `make_safe` names.

### Tests by plan, negatives first

- **01**: a file gone, no permission, a pipe, a file replaced between two reads, `read_below` with `..`, an absolute
  path, a link as the last and as a middle part; a disk that does not answer leaves the engine usable and the close at
  once; four of them refuse the fifth; an eject waits for the reader; a mode the file does not have. Then the info of a
  file, a folder, a link, a phone's file; the merge of two contexts, a chord free in one and taken in the other.
- **02**: each refusal of the channel by its address, a dead token, a style asked of an image session; the policy of
  each answer, byte for byte; the navigation hook's table. A truncated picture, one of 100 001 × 100 001 pixels. Then
  zoom around a point, browsing by the panel's order and filter, the cursor after the close.
- **03**: bytes that are not UTF-8, a character cut by a row's or a block's border in every multi-byte encoding, a file
  with no line end, an empty one; a pattern that does not compile; copy above the limit. Then each encoding read; the
  end of 2 GB with at most 2 MiB read before it is shown; a property test: the rows joined are the text.
- **04**: "4D5" and "4G" refused; a match across a block's border; the last row shorter than 16 bytes.
- **05**: unbalanced quotes, one column, 1 001 columns, 513 levels, an entity bomb, a trailing comma. Then sorting of
  numbers and words, folding, a property test of JSON against `serde_json`.
- **06**: `javascript:`, `file:` and `//host` links, `..`, a link's question cancelled, 10 000 nested quotes. Then the
  document of each construct as a golden.
- **07**: `hostile.html` through `make_safe` keeps nothing of its list, and what is written reads back the same (a
  second pass changes nothing but the numbered links); an `l/<n>` of another token, out of the list, or asked of the
  channel does nothing; in Playwright's WebKit the page served **without** `make_safe` under the same policy and
  frame runs no script and asks nothing outside.
- **08**: a cursor that moves through 50 files reads one; the link, the cloud and the phone are not read; a preview that
  does not come. Then the panel below as it was.
- **09**: `viewer.toml`, negatives first, played by an agent too; a canary: a word that is only in the file is in no
  event of the journal, no refusal, no `read_window` and no log of the session.

### Docs changed by the plan

The [architecture](../../architecture/README.md) (three crates, the viewer, the channel, the contexts, the threads),
[privacy](../../restrictions/privacy.md) (the viewer reads and sends nothing, an address asked first, the clipboard),
[dependencies](../../dependencies.md) (by each step), [testing](../../testing.md), a new restriction "A shown file is
untrusted" ([`shown-files.md`](../../restrictions/README.md), begun by 02/01: the channel, the frame, the hook, each
with its test), [`docs/test-cases/viewer.md`](../../test-cases/README.md) (what needs a real window),
`docs/deferred/remote-images.md` (07/02).

### Plans

Nine plans, 27 steps. Eight steps have a part A and a part B, each a file, a task and a commit of its own (01/03, 02/01,
03/02, 03/03, 05/02, 07/02, 08/01, 08/02), so 35 tasks; each builds and passes alone. **A mode is offered only from the
step that draws it**: until then its files open in the best mode built, at first the info. A step that changes the wire
changes the core, the engine, the app, the bindings, the UI's `ipc`, the mock and the goldens with it.

1. **`01-the-frame`**
   1. _Reading a file in parts_: `ContentSource`'s four reads, `LocalContent`, `FakeContent`.
   2. _What a file is_: the crate `commander-content` with `Bytes` and `detect`; the crate table, the architecture's
      row.
   3. _The viewer in the engine_: the request, the view, `Session`, its worker, the info, phones, folders and links, the
      errors, `ViewerChanged`, the command `viewer`, the UI's state and mock.
   4. _A keymap for the viewer_: `KeyContext::Viewer`, `CoreCommand.at`, `viewer_keymap`, the key editor, `view` and the
      first `viewer-…` commands in both presets.
   5. _The viewer on screen_: the frame's slot, `kit.Viewer`, the tabs of the modes, `ViewerInfo`, focus, Playwright.
2. **`02-pictures`**
   1. _The view channel_: `Engine::serve`, tokens, the scheme, the two policies, the navigation hook. The riskiest step.
   2. _A picture on screen_: `picture_size`, the image body, fit, 1:1, zoom, pan, rotate.
   3. _Pictures macOS decodes_: the port `Previews`, `MacPreviews` by ImageIO, `p/<n>`.
   4. _Through the folder_: `Browse`, `Mark`, the next one loaded ahead, the slideshow, three settings.
3. **`03-text`**
   1. _Encodings, rows and the index_: all of `commander-content` that text needs.
   2. _Text on screen_: `Show`, `SetEncoding`, `TextBody`, the index's thread, the sliding rows, the scroll bar, wrap.
   3. _Find and go to_: `Finder`, its thread, the find bar, the marks, `GoTo`.
   4. _Select and copy_: the selection, `Copy`, the port `Desktop` with the clipboard.
   5. _Highlighting_: `language_of`, `read_viewer_text`, the three npm packages, `use-highlight.ts` and its
      worker, the themes' colours.
4. **`04-hex`**
   1. _Hex_: `hex_rows`, `HexRows`, find by bytes, go to an offset, copy as hex and as text.
5. **`05-structured-data`**
   1. _CSV as a table_: `Table`, `TableBody`, `SortTable`, the grid.
   2. _JSON and XML as trees_: `Tree`, both readers, `Fold`, find in a tree, the tree on screen.
6. **`06-markdown`**
   1. _Markdown to a document_: `commander-markdown`, `document.rs`, `read_address`.
   2. _The document on screen_: `MarkdownPage`, the outline, blocks drawn as they come into view, pictures by the
      channel.
   3. _Links_: `Follow`, `Back`, the question, `Desktop::open_address`.
7. **`07-html`**
   1. _A page made safe_: `commander-html`, `hostile.html`.
   2. _The page on screen_: the frame, its policy, clicks through the hook, what was left out, the deferred item.
8. **`08-quick-view-and-quick-look`**
   1. _The quick view_: `ToggleQuickView`, following the cursor, `QuickViewChanged`, the panel's slot, `Escape`.
   2. _Quick Look_: the thumbnail, the default app, the system's panel.
9. **`09-cases-and-docs`**
   1. _The cases_: `Step::View`, `viewer.toml`, `read_window`'s `viewer`, `NOT_EXPOSED`, the agent's run, the canary.
   2. _The docs_ listed above; `docs/test-cases/viewer.md`; `npm run pre-push`.
   3. _The check with the user_ (the controller with the user at the Mac, never an implementer): a release build,
      `viewer.md`, the conclusions.

**The order of building**: as listed, a step in two parts `a` before `b`. 03 needs 01 and the section of the settings
that 02/04 makes; 04 and 05 need 03; 06 needs 02, 03 and 05/01; 07/02 needs 05/02 and 06/03; 08 needs 02/03, 03/04 and,
for what it draws, 05 and 07/02. A command added before 09/01 is put in `plays` or `NOT_EXPOSED` by its own step, as the
test of the tools demands; 09/01 adds what is read.

**Writers of the step files**, four side by side:

| Writer | Plans      | Steps | Owns the contract of                              |
| ------ | ---------- | ----- | ------------------------------------------------- |
| A      | 01, 02     | 9     | the ports, the session, the contexts, the channel |
| B      | 03, 04     | 6     | `Bytes`' readers, the sliding rows, `Desktop`     |
| C      | 05, 06, 07 | 7     | the parsers, `read_address`, the links            |
| D      | 08, 09     | 5     | the quick view, Quick Look, the agent, the docs   |

B, C and D take A's names from this text. A name that is missing here is added here first, by the controller.

### Risks

- **WebKit on macOS 13.** On macOS 27 a probe outside the app showed what 07 needs: a sandboxed frame on `view:` loads
  its styles and pictures from `view:`, runs no script, and asks for no remote picture or font. No Mac with macOS 13 was
  at hand. If the frame there does not load them, the page is shown plain; it does not become less safe. In `viewer.md`.
- **The Quick Look panel** looks for its controller along the responder chain. Whether a responder of ours placed after
  the window is found in a Tauri window is not verified. The thumbnail and the info do not depend on it; if the panel
  does not open, 09/03 takes the command out.
- **Decoding in our own process.** ImageIO and the web view read untrusted pictures. The limits on size and pixels hold
  the memory, not a fault in the decoder. An exception of Objective-C inside ImageIO is not caught and ends the app,
  with any operation running (V60): `catch_unwind` holds a panic of Rust alone. The idea
  [`decode-in-a-helper.md`](../../ideas/decode-in-a-helper.md) would hold both.
- **The memory of a decode** is ImageIO's to choose: asked for 8 192 pixels a side, it may hold the full picture. The
  peak of one decode, measured on macOS 27 without our own copies of the file (128 MiB each at most):

  | Picture                              | Peak             | Time          |
  | ------------------------------------ | ---------------- | ------------- |
  | PNG, 19 900 × 19 900, 8 / 16 bits    | 0.98 / 1.96 GB   | 1.2 / 5.3 s   |
  | TIFF, 19 900 × 19 900, 8 / 16 bits   | 1.12 / 1.56 GB   | 2.3 / 4.9 s   |
  | JPEG, 19 900 × 19 900                | 1.20 GB          | 2.0 s         |
  | JPEG 2000, 16 000 × 16 000           | 1.61 GB          | 7.6 s         |
  | HEIC, 16 000 × 16 000                | 0.57 GB          | 1.0 s         |
  | HEIC, 8 000 × 6 000, noisy           | 0.49 GB          | 1.6 s         |
  | HEIC, 6 016 × 6 016                  | 0.40 GB          | 1.1 s         |

  `DECODES` (2) bounds how many run at once, so about 4 GB at the worst of these.
- **A read that never comes back** cannot be stopped; its thread waits. The threads of the viewers are bounded by
  `HUNG_VIEWERS`, those of the view channel by their number, 16: its reads are not counted among the viewers that hang.
- **The keymap's second context** touches the key editor and the stored changes. A stored change already carries its
  context, so no file is converted.
- **`⌘C`, `⌘A` and `⌘Y` in the native bar**: the Edit menu may take the first two before the page sees them. Both ways
  are handled; which one comes is looked at in 09/03.

## Open questions

None left. The one of the draft, how `commander-content` is split, is settled by the recommended answer on the user's
word of 2026-12-22 (decision 13).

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

The user's word of 2026-12-22 (translated): "let's start 013, please work autonomously with subagents, take the
recommended decisions":

12. **The plan is approved** and built now; its open questions are settled by the recommended answers.
13. **Three crates** (the recommended answer to the open question): `commander-content` for detection, text, hex, search
    and the structured views, `commander-markdown`, `commander-html`. Why: "The split" in "Where the code lives".
14. **Remote images on request wait for plan 028** (the recommended answer): the network guard they need is not built.
    Decisions 4 and 7 stand for that day.

## Agent's calls (to check)

Those marked † change what the user sees.

1. † `⌃⌘V` for the quick view instead of decision 2's `⌃Q`, which plan 021's rules leave to text editing; `⌘Y` beside F3
   for the viewer, as Finder has it for Quick Look.
2. † Space is Quick Look; pictures go on by the arrows, `n` and `p`. The draft gave Space both.
3. † Highlighting only for text up to 2 MB; bigger text is plain. So is one whose parser needs more than 5 s or too much
   memory, one with a line over 20 000 characters for an older parser, and in a window with more than 20 000 runs the
   rows farthest from the top one, until the scroll rests at them. (Amended on 2026-12-22: parsed in a worker, not in
   slices of the window's thread, which one step of a parser held for up to 8 s. On 2026-12-23: the memory, the long
   line and the rest.)
4. The index keeps the count of line ends before each 1 MiB block (8 bytes a MiB), so one question reads at most one
   block whatever the length of the lines; hex rows of 16 bytes. (Amended on 2026-12-22 by the cross-check: it was a
   line start every 1 024 lines, which bounded neither the reads nor the memory.)
5. † Zoom is reset on the next picture by default; wrapping at the folder's ends is off by default.
6. Detection by our own table of magic bytes rather than a dependency.
7. † The structured views take files up to 50 MB.
8. `html5ever`'s tokenizer instead of the draft's `lol_html`, whose dependencies are MPL-2.0.
9. † Only JPEG, PNG, GIF, WebP, BMP and SVG are drawn by the web view; ImageIO decodes the rest to a PNG of at most
   8 192 pixels a side, and the viewer says when that is smaller than the picture.
10. † A page's own fonts are not loaded, and pictures and styles outside the shown file's folder (`../`) are not either.
11. † A file on a phone is shown up to 64 MiB, and by the quick view up to 8 MiB; the quick view neither follows a link
    nor downloads a file from the cloud.
12. † An address opens in the browser only after a question that names it.
13. † A file that grows or changes: said, and read again by `⌘R`; only a changed one is read again once by itself.
14. † Tab ends the quick view; the keyboard does not go into it.
15. An agent may open and switch the viewer but reads no content of a file; no tool for it is planned.
16. The token of the channel is not a secret that protects the files: the root, the refusals and the policy do.
17. The view channel reads with at most 4 threads per token and 16 in all; 4 096 requests wait, 2 048 of one token.
    (Amended on 2026-12-22: it was 64 and 48, and a page asks for hundreds of pictures at once.)
18. † A picture above 400 million pixels is not decoded: the viewer says that it could not be drawn. ImageIO is asked
    for the reduced picture alone.
19. † The keys of a shown page: a press in it gives the focus back to the viewer, so `Escape` always closes.
20. † Find in a rendered document or page goes to the text.
21. † A line longer than 8 KiB may be cut into rows, and a match over a cut is found; one of a regular expression longer
    than 1 024 characters over a cut may be missed, cut short or come in parts.
22. † Every file but a folder also has the mode Text, a picture and unknown bytes too; UTF-16 without a BOM opens as
    hex.
23. † What was left out of a page or a document is among the viewer's notes, not in the body, so an agent and a case
    read it.
24. CSS is kept from the network by the policy alone, and the restriction says so.
25. An agent never reads the address of a link's question and may only cancel it.
26. Markdown has a limit on its inlines, HTML on the attributes of a tag; Markdown's size
    limit is lowered by 06/01 if a hostile sample takes over 2 s.
27. † Raw HTML in Markdown (`<img>`, `<p align>`) is shown as text, as many a readme begins with it: shown to the user
    at the check.
28. † A followed link with a fragment into another file opens that file at its start.
29. † A file on a phone shows its document or page without the pictures of its folder.
30. † The panel's cursor moves with each picture browsed, not at the close; which entries are pictures is told by their
    names.
31. † The slideshow stops at any act but the mark, and waits while a question is open.
32. † A choice in the native bar closes the viewer first and then runs, but a file command only closes it: the entries
    it would act on were covered, so the user chooses again. The bar's chords, `⌘,` too, do nothing under the viewer,
    but `quit`.
33. † A picker opened on the panel under the quick view ends it; so does any change of the active panel.
34. † Quick Look also works in a sandbox, as it only shows. Its panel closes with the viewer, on browsing and before an
    eject.
35. † The system's thumbnail is asked only for what we do not draw, never for a page or a document.
36. The index reads the whole of a text once, also from a network volume, and stops at the close.
37. A link of a page to the web is written as a number, `view://localhost/<token>/l/<n>`: the app's `frame-src` stays
    closed to the web, so WebKit would never tell the app of a click on the address itself. (Added on 2026-12-22.)
