# 013/08/02a — Quick Look, part A: the thumbnail and the app

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, macos, testing,
app, ui, docs

The info of a PDF, a video or a font gets the system's thumbnail and the name of the app that opens it. The design:
[`../00-design.md`](../00-design.md), "The two ports", "The view" (`Info`), "Limits"; agent's calls 2, 7 and 9.

**After this step** F3 on a PDF shows its first page as a picture with its facts.

## Consumes

- 01/03: `ViewerBody::Info { preview, quick_look }` (made as `None` and `false`), `FactView`, `Session`'s worker and
  mailbox, `ViewerView.said`, `ViewerId`. 01/02: `FileKind::{Drawn, Binary}`. 01/05: `ViewerInfo`.
- 02/01: `p/<n>` of the channel, a session's token. 02/03: `Previews`, `Picture`, `PreviewError`, `MacPreviews`,
  `FakePreviews`, the store of the pictures the engine made.
- 03/04: `Desktop`, `DesktopError`, `MacDesktop`, `AppDesktop` (the main thread, at most 2 s), `FakeDesktop`,
  `objc2-app-kit`.
- 08/01: a session's `quick`, which asks for no thumbnail of a link or a file in the cloud.

## Files

- `Cargo.toml`, `crates/macos/Cargo.toml`: `objc2-quick-look-thumbnailing` `=0.3.2`, `default-features = false`, only
  the features used; `Cargo.lock`.
- `crates/core/src/{previews,desktop,texts}.rs`, `locales/en.json`.
- `crates/engine/src/viewer/{info,worker,session}.rs`, their tests; `crates/engine/tests/it/viewer.rs`.
- `crates/macos/src/{previews.rs,desktop.rs}`, `ffi/{previews.rs,desktop.rs}`;
  `crates/testing/src/{fake_previews,fake_desktop}.rs`; `app/tauri/src/desktop.rs`.
- `app/ui/src/themes/modern/viewer-info.tsx`, its test, `app/ui/e2e/viewer.spec.ts`, `core-mock.ts`.
- `docs/dependencies.md`, `docs/architecture/README.md`.

## Produces

```rust
// core, previews.rs
/// The longest wait for the system's thumbnail.
pub const PREVIEW_WAIT: Duration = Duration::from_secs(5);
// PreviewError
    /// The system gave no answer in time, or before the wait was given up.
    #[error("the system did not answer")] Silent,
// trait Previews
    /// The system's thumbnail of the file, waited for at most `PREVIEW_WAIT` and given up at a cancel: then `Silent`.
    fn thumbnail(&self, path: &Path, side: u32, cancel: &CancelToken) -> Result<Picture, PreviewError>;

// core, desktop.rs, trait Desktop
    /// The name of the app that opens `path`, as Finder shows it; `None` when macOS knows none.
    fn default_app(&self, path: &Path) -> Option<String>;

// engine, viewer/info.rs
/// The longer side of a thumbnail, in pixels.
const PREVIEW_SIDE: u32 = 1024;

// content, detect.rs
/// Whether a name is, by its extension, that of what the viewer shows itself.
pub fn is_named_as_shown(name: &str) -> bool;
```

**When**: the file is on a disk (a phone's has no path), is a regular file, is on the Mac (`in_the_cloud` false), the
body shown is `Info`, and `FileKind` is `Drawn` or `Binary`. Never for HTML, Markdown or anything we draw: their page
would be rendered by another program with rules that are not ours. macOS takes the renderer by the extension, so the
name counts as well as the bytes (V101): that of the file resolved, and the link's own. Such a file has its app and no
thumbnail. A bundle, a folder, a pipe: no thumbnail; a folder and a bundle do get `fact.app`'s row when macOS names one.

**How**, on the worker, holding no lock:

1. the info is published first, `preview: None`: nobody waits for a picture to read a size;
2. `default_app`: the fact `core.viewer.fact.app` ("Opens with") is added after `fact.modified`, its value by
   `fact.value`, and published at once (V102);
3. `thumbnail(path, PREVIEW_SIDE)`: the picture goes into the session's store and `preview` is
   `view://localhost/<token>/p/<n>`.

Any `PreviewError` leaves `preview: None`, with no note: an info without a picture is whole. The path given to macOS is
the file resolved (`facts` of what a link points to), never the link; the bytes are not checked against the stamp: the
picture is a hint, not the content. The worker looks at its cancel before each call and drops an answer that came after
it. A change of mode, a reload, another file, a close, an eject and a quit give the wait up at once (V102); until then
it counts as a held thread, at most `PREVIEW_WAIT` long.

`MacPreviews::thumbnail`: `QLThumbnailGenerationRequest` (the file's URL, the size as a square, scale 1, `Thumbnail`
alone, never the icon), `generateBestRepresentationForRequest_completionHandler`; the block sends the PNG through a
channel with room for one, waited for in pieces of `CANCEL_LOOK` (50 ms) as a `CancelToken` wakes nobody, for
`PREVIEW_WAIT` in all; on a timeout and at a cancel `cancelRequest`. An answer that comes later finds the channel closed
and is dropped. macOS makes the picture in a process of its own.

`MacDesktop::default_app`: `NSWorkspace.URLForApplicationToOpenURL`, then the app's display name without `.app`. It is
asked on the worker, not on the main thread.

`FakePreviews` gains `thumbnail`'s script (a 1 × 1 PNG, an error, `held()`), and `thumbnails() -> Vec<PathBuf>`;
`FakeDesktop` gains `with_app(name)`.

| Key                    | English    |
| ---------------------- | ---------- |
| `core.viewer.fact.app` | Opens with |

## Tests

`crates/engine/src/viewer/info.rs`'s tests and `crates/engine/tests/it/viewer.rs`, negative:

- `a_preview_that_does_not_come_leaves_the_info` (`Silent`), `the_info_is_shown_before_its_preview` (the thumbnail held)
- `a_preview_after_the_close_is_dropped`
- `no_thumbnail_is_asked_for_a_file_named_as_what_the_viewer_shows_whatever_its_bytes_say`, the same in the quick
  view and by the name of a link (V101)
- a thumbnail held is given up by another mode, a reload, the next file of the quick view, a close, an eject and a quit
  (V102)
- `no_preview_is_asked_for_a_page_a_phones_file_or_a_file_in_the_cloud`, `the_quick_view_asks_none_for_a_link`

Positive: `the_app_is_told_while_the_thumbnail_of_another_file_is_waited_for`, `a_pdf_has_its_preview_and_its_app`,
`the_preview_is_served_by_the_channel` (`Engine::serve` on the address), `a_links_target_is_what_is_asked`.

`crates/macos`, negative: `a_file_that_is_not_there_has_no_app`. A thumbnail is **not** made there: it needs services of
a logged-in session; the pure part is tested (`the_name_of_an_app_has_no_extension`).

UI, negative: no `<img>` when `preview` is null. Positive: the picture with an empty `alt`. `viewer.spec.ts`: the info
of a PDF with its preview, a screenshot.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-macos -p commander-testing -p commander-app`,
  `npm run test:e2e:core` (no golden changes)
- `npm run check:deny`, `npm run check:machete`, `npm run check:crate-deps`, `npm run check:locks`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run` on the changed tests, `npm run test:e2e:ui -- viewer.spec.ts`, `npm run lint`

## Docs

- `docs/dependencies.md`: the crate, version, licence, why.
- `docs/architecture/README.md`: `Previews::thumbnail`, `Desktop::default_app`.

For 09/02's `viewer.md` (a real window): a PDF, a video, an audio file, a font and an office file, each with its
thumbnail and app.

## Pre-flight

- `PreviewError::Silent` is born here, with its first user.
- Never for HTML or Markdown, whose page another program would draw by rules that are not ours; never for a file in the
  cloud, which the system would download.
- `unsafe` is in `ffi` alone, one operation per block with its `// SAFETY:`; the completion block owns what it sends and
  never outlives the channel's use.
- The wait is five seconds at most on the session's own worker, no lock held, and ends with the mode, the file and the
  session.

## Commit

`feat(engine): the system's thumbnail and the app that opens a file`

## Notes from the implementation

- **One thumbnail is waited for at a time** in the whole engine (`THUMBNAILS`), with a permit as a decode has, so that
  waits that were left never add up to `viewer-busy` on a healthy disk (V65). The wait for the turn ends with the mode,
  the file and the session.
- **A work of its own**, `Work::Preview`: unknown bytes open on the hex, so the info of theirs is shown by `SetMode`,
  which reads nothing and asked the worker for nothing. It is asked once a file, and what came is kept in another mode;
  what did not come before the mode changed is asked for anew.
- The worker looks at the file once more (`facts`) before it waits for its turn: a link put in its place, or a file that
  went to the cloud since it was read, is not handed over. What happens to it during the wait for the turn is not seen:
  another look under the permit would let a disk that hangs hold the only one.
- The channel gives the thumbnail at `p/0`, as it does a decoded picture. A test of the channel said a PDF gives
  nothing; it now gives its thumbnail and nothing of the file.
- Of a folder the app is told before its walk, in a view of its own. Nothing is published when macOS says neither.
- The picture is drawn below the facts, so its coming moves none of them, on the white ground of a page.
- A thumbnail larger than asked for is refused (`TooLarge`) before it is made a PNG.
- **`NSWorkspace` off the main thread**: its header names no thread for `URLForApplicationToOpenURL:`, does not mark the
  class as the main thread's, and the binding asks for no main-thread token. `openURL` stays on the main thread.
- **The names of pages** are more than `by_name` knows, which is of texts: a page kept with its parts, a mail and the
  file of an address are drawn as pages too. Extensions of source texts do not count: `.ts` is a video's as well.
- **For `viewer.md`** (09/02), in the real window: a PDF, a video, an audio file, a font and an office file, each with
  its thumbnail and its app; the cursor walking over a folder of PDFs in the quick view, and thumbnails still coming
  after many were given up: a call of the system's that never returned would hold the one permit until the app is
  started again. Whether `NSWorkspace` is slow to name an app on a healthy disk: it has no limit of time.
