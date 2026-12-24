# 013/02/02 — A picture on screen

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, modules,
control, e2e, app, ui, docs

JPEG, PNG, GIF, WebP, BMP and SVG are drawn in the viewer: fitted, at 1:1, zoomed around the pointer, moved, turned. The
design: [`../00-design.md`](../00-design.md), "Pictures", "The UI", "The keys"; "Limits".

**After this step** F3 on such a picture shows it; the info is a tab away. Other pictures open on their info until
02/03.

## Consumes

- 01/02: `FileKind::Picture`, `PictureKind`. 01/03: `ViewerView`, `ViewerBody`, `ViewerMode::Image`, `Shown.held`,
  `SetMode`.
- 01/04: `ViewerAct`, the table of the presets, `viewerCommand`, `useViewerKeys`, `NOT_EXPOSED`.
- 01/05: `kit.Viewer`, `ViewerBodyModel`, `useViewer`, `mockCore.viewer`.
- 02/01 part A: `Channel`, `Token`, `read_path`, `Engine::serve`, `PICTURE_LIMIT`; part B: the scheme and the app's
  `img-src view:`.

## Files

- `crates/content/src/picture.rs` (new), `lib.rs`.
- `crates/core/src/viewer/view.rs`, `keymap.rs`, `commands.rs`, `texts.rs`, `locales/en.json`.
- `crates/engine/src/viewer/picture.rs` (new), `viewer/{channel,session,worker,info}.rs`;
  `crates/engine/tests/it/viewer.rs`.
- `modules/hotkeys/src/presets.rs`; `crates/control/src/tools.rs` (`NOT_EXPOSED`); `crates/e2e/tests/it/agent/reads.rs`
  (its list).
- The bindings and `app/tauri/tests/bindings.rs`; goldens that hold `keymap-changed`.
- `app/ui/src/logic/{picture-view,use-picture}.ts` (new),
  `logic/{models,index,use-viewer,use-viewer-keys,viewer-command}.ts`, `kit/{contract,index}.ts`,
  `themes/modern/picture.tsx` and `picture.css` (new), `themes/modern/{viewer.tsx,index.ts,modern.css}`,
  `test/plain-kit/index.tsx`, `src/locales/en.json`, their tests; `e2e/viewer-pictures.spec.ts` (new),
  `e2e/fixtures/viewer.ts`, `e2e/core-mock.ts`.
- `fixtures/viewer/pictures/` (new): one small file per kind, written by our own code or by hand; and its `README.md`
  line. `.prettierignore` gains `fixtures/viewer` and `.gitattributes` `fixtures/viewer/** -text`: no tool and no
  checkout may rewrite a fixture's bytes (03/01's line ends, 07/01's hostile files). Each is far below the guard's 1
  MiB.

## Produces

```rust
// crates/content/src/picture.rs
/// The width and the height the header says; `None` when it does not say them in `head`, and for an SVG.
pub fn picture_size(head: &[u8]) -> Option<(u32, u32)>;
// crates/content/src/orientation.rs
pub fn picture_quarter_turned(head: &[u8]) -> bool;

// crates/core/src/viewer/view.rs
pub enum ViewerBody { /* … */
    /// `address`: of the channel. The size is the picture's as it is seen, `None` for an SVG.
    Image { address: String, width: Option<u32>, height: Option<u32> },          // 02/04 adds `next`
}
// crates/core/src/keymap.rs
pub enum ViewerAct { /* … */ ZoomIn, ZoomOut, ActualSize, Fit, RotateRight, RotateLeft }

// crates/engine/src/viewer/picture.rs
pub(crate) const PICTURE_PIXELS: u64 = 100_000_000;
/// How far a header is read for its size: a JPEG may hold a preview and a colour profile before it.
pub(crate) const PICTURE_HEAD: u32 = 1024 * 1024;
// crates/engine/src/viewer/channel.rs
/// `view://localhost/<token>/f/<name>`, every byte but `A–Z a–z 0–9 - . _ ~` percent-encoded. `None` for a name that is not UTF-8.
pub(crate) fn address_of(token: &Token, inside: &Path) -> Option<String>;
```

- **Which mode**: a picture that is drawn has `modes: [Image, Info]` and opens in `Image`. It is drawn when it is an SVG
  of at most `PICTURE_LIMIT`, or when its size is known, at most 100 million pixels, no side is 0, and the file is at
  most `PICTURE_LIMIT`. Any other has `[Info]` alone in this step, and so has one whose name is not UTF-8, as it has no
  address. 03/02 adds `Text` to every file, 04/01 `Hex`: the tests here name what holds now.
- **`picture_size`** by the format's own header: PNG `IHDR`; GIF and BMP (a negative height is its absolute value); WebP
  `VP8 `, `VP8L`, `VP8X`; JPEG the first `SOF0`–`SOF15` but `C4`, `C8` and `CC`, going from segment to segment. It never
  reads outside `head` and never loops: each segment moves on by at least 2 bytes.
- **The size is the picture's as it is seen**: the header's sides, swapped when the EXIF orientation is 5 to 8.
  `picture_quarter_turned` reads it from the same head, where the web view turns by it: a JPEG's `APP1`, a PNG's `eXIf`
  before the data, a WebP's `EXIF` chunk. Of the TIFF it reads the first directory alone, so no offset leads in a
  circle. One it cannot read, or that lies beyond the head, counts as 1.
- **`serve` looks again**: after `detect` it asks `picture_size` of what it read; above `PICTURE_PIXELS`, or without a
  size when it is no SVG, it is `NotFound`. A file replaced after it was looked at gets no further than the first one
  would.
- **A phone's picture**: the channel is made over `Shown.held`; `f/<name>` gives those bytes, and no disk is read. Its
  name is compared as the shown file's is.
- `fact.dimensions` is put after the size; none for an SVG.
- **`Changed`** cannot be seen by the web view: a file that changes while it is drawn stays as it was until `⌘R`.
  `Reload` makes a new session token, so the address is another and the picture is asked for again.
- The address is given only with a live channel; `Image` never comes with an empty one.

| Key                                                     | English                         |
| ------------------------------------------------------- | ------------------------------- |
| `core.viewer.fact.dimensions` / `fact.dimensions.value` | Dimensions / {width} × {height} |
| `ui.viewer.picture`                                     | Picture: {name}                 |
| `ui.viewer.picture-failed`                              | The picture could not be drawn. |

| Command `viewer-…` | Name              | Description                                                            | Both presets    |
| ------------------ | ----------------- | ---------------------------------------------------------------------- | --------------- |
| `zoom-in`          | Zoom In           | Shows the picture larger.                                              | `⌘=`, `+`, `⇧+` |
| `zoom-out`         | Zoom Out          | Shows the picture smaller.                                             | `⌘-`, `-`       |
| `actual-size`      | Actual Size       | Shows a point of the picture as a point of the screen.                 | `⌘0`            |
| `fit`              | Fit to the Window | Shows the whole picture.                                               | `⌘9`            |
| `rotate-right`     | Rotate Right      | Turns the picture on the screen to the right; the file stays as it is. | `r`             |
| `rotate-left`      | Rotate Left       | Turns the picture on the screen to the left; the file stays as it is.  | `⇧R`            |

All six are the window's own state: in `NOT_EXPOSED`, and `core_call` has none for them.

```ts
// app/ui/src/logic/picture-view.ts — pure; lengths in CSS pixels, `x` and `y` the picture's centre from the area's
export type Turn = 0 | 90 | 180 | 270;
export type Size = { readonly height: number; readonly width: number };
export type PictureView = {
  readonly fit: boolean;
  readonly scale: number;
  readonly turn: Turn;
  readonly x: number;
  readonly y: number;
};
export const MIN_SCALE = 1 / 32;
export const MAX_SCALE = 32;
export const FITTED: PictureView;
/** The scale at which the whole picture is seen; never above 1: a small picture stays its size. */
export const fitScale: (picture: Size, area: Size, turn: Turn) => number;
/** Scaled by `factor` with the point under `at` staying where it is, within the two limits. */
export const zoomAt: (
  view: PictureView,
  factor: number,
  at: { readonly x: number; readonly y: number },
  picture: Size,
  area: Size,
) => PictureView;
/** Moved, but never so far that the picture leaves the area; a side that fits stays in the middle. */
export const panBy: (view: PictureView, dx: number, dy: number, picture: Size, area: Size) => PictureView;
export const turnBy: (view: PictureView, by: -90 | 90, picture: Size, area: Size) => PictureView;
/** Whether the whole picture is seen: the arrows then go through the folder (02/04). */
export const fits: (view: PictureView, picture: Size, area: Size) => boolean;
```

- A step of `⌘=` and `⌘-` is a factor of 1.25; `actual-size` is scale 1 (a pixel of the picture as a CSS pixel), `fit`
  back to `FITTED`.
- `⌘` with the wheel and a wheel with `ctrlKey` zoom around the pointer by `Math.exp(-deltaY / 200)`; WebKit's
  `gesturechange` by its `scale` against the one at `gesturestart`. A plain wheel moves the picture; so does a drag; the
  arrows move it by 64 px while it does not fit, Page Up and Down by nine tenths of the area. Each is
  `preventDefault`ed: the web view never zooms the window.
- A size the core does not give (SVG) is the `<img>`'s `naturalWidth` and `naturalHeight` once loaded; one that has none
  is drawn as wide as the area. For every kind the loaded natural size is what is laid out: a JPEG turned by its
  orientation has its sides the other way round.
- `transform` is set on the element's `style` from script (`ref.style`), never as an attribute: the policy refuses that
  one.
- The view is dropped (`FITTED`) when `viewer` changes and when the area is resized while `fit`.
- `<img>` has `alt` "Picture: {name}", `draggable={false}`, `decoding="async"`. Its `error` event shows
  `ui.viewer.picture-failed` in its place, with the info a tab away.
- `kit.Picture`: `{ model: PictureModel }`,
  `PictureModel = { address, label, onArea, onImage, onLoaded, onFailed, failed, reading }`, where `onArea` and
  `onImage` take the two elements for the logic; the kit draws, `use-picture.ts` moves.
- Transparent pictures lie on the theme's chequered ground (two tokens), not on white.

## Tests

`crates/content/src/picture.rs`, negative: `a_truncated_header_has_no_size` (each kind cut at every length),
`a_jpeg_without_a_frame_has_no_size`, `a_jpeg_segment_of_length_0_ends_the_search`, `an_svg_has_no_size`; positive:
`the_size_of_every_kind` (the fixtures), `a_bmp_stored_from_the_top_has_its_height`,
`a_jpeg_with_a_long_preview_has_its_size`; a property test `any_bytes_give_a_size_or_none`.

`crates/engine/tests/it/viewer.rs`, negative: `a_png_of_100_001_by_100_001_pixels_opens_on_its_info`,
`a_picture_above_the_limit_opens_on_its_info`, `a_truncated_picture_opens_on_its_info`,
`image_of_a_text_is_refused_unknown_viewer`; positive: `a_picture_opens_drawn_with_its_address_and_size`,
`its_address_is_served`, `info_and_back_keeps_the_address`, `reload_gives_a_new_address_and_the_old_one_is_dead`,
`an_svg_opens_without_a_size`, `a_phones_picture_is_served_from_memory`. `viewer/channel.rs`, negative:
`a_file_replaced_by_a_huge_picture_is_refused`, `a_name_that_is_not_utf_8_has_no_address`; positive, a property test:
`an_address_reads_back_as_its_name`.

`crates/e2e/tests/it/agent/reads.rs` (the list, now 21), `modules/hotkeys/src/presets.rs` (the table), `commands.rs`
(the order).

UI. `picture-view.test.ts`, negative: `no scale leaves the limits`, `a picture that fits does not move`,
`a size of 0 does not divide`; positive: `the point under the pointer stays`, `a small picture is not enlarged to fit`,
`a turned picture fits by its other side`, `four turns come back`. `use-picture.test.tsx`: negative
`an error of the picture is said`, `a wheel with ⌘ does not reach the window`; positive `another file starts fitted`,
`the style is set from script`. `themes/modern/picture.test.tsx`: `the picture has its name`.
`e2e/viewer-pictures.spec.ts` (the mock's address is a `data:` picture), negative:
`a picture that does not load says so`; positive: `F3 shows the picture fitted`,
`⌘= and the wheel zoom around the pointer`, `a drag moves a zoomed picture`, `r turns it`, `4 shows the info`.
Screenshot `viewer-picture`.

## Checks

- `cargo nextest run -p commander-content -p commander-core -p commander-engine -p commander-module-hotkeys -p
  commander-control --locked`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then
  `cargo nextest run -p commander-app --locked`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the changes read (more bindings, nothing else), then without
- `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo fmt --all --check`
- `npm run test:ui`; `npm run test:e2e:ui`; `npm run lint:ts`; `npm run lint:code`; `npm run knip`

## Docs

- `docs/architecture/README.md`: the image body, what is drawn by the web view; the kit's `Picture`.

For 09/02's `viewer.md` (a real window): a JPEG, a PNG with transparency, an animated GIF, a WebP, a BMP and an SVG are
drawn from `view:`; a pinch, `⌘` with the wheel and a two-finger scroll; a photo turned by its orientation stands
upright; an SVG with a script and with a remote picture runs none and asks for none; a picture on a phone.

## Pre-flight

- The header's size is looked at before the web view decodes anything, and again in `serve` for a file replaced since.
- The six commands are the window's own: `NOT_EXPOSED` goes from 15 to 21, in `tools.rs` and in the list of
  `agent/reads.rs`.
- `ViewerBody::Image` changes the wire: the bindings, `ipc`, the mock and the goldens with `keymap-changed` are in this
  commit.
- `serve` judges the limit on pixels again, on the very bytes it gives.
- A file replaced between the head and the channel's look counts as `Changed`: the viewer looks once more by itself, and
  the picture shows without `⌘R`.
- The address holds a token: the body's `Debug` is written by hand and prints neither, with a test
  (`a_body_never_prints_its_address`).

## Commit

`feat(ui): pictures in the viewer, fitted, zoomed and turned`

## Notes from the implementation

- `PictureModel` has no `height` and no `name`, which the plan listed: the loaded natural size is what is laid out, and
  `label` words the name.
  `failed` is a flag, and the kit words it.
- The squares of the chequered ground keep one size on the screen: the logic writes the scale on the element as
  `--picture-scale`.
- A resize while the picture is fitted fits it again and keeps how it is turned.
- The six acts go from the keys, the palette and the menus to the picture drawn by an event of the window
  (`actOnPicture`).
- A test of `channel.rs` that pinned "another file meanwhile gives nothing out" and one that pinned "a phone's picture
  gives nothing out" held what the step changes, and were replaced.
- **While a picture is not there** the body says `ui.viewer.opening`: `reading` of the model, set 200 ms after the
  address came and dropped when the picture is laid out or fails, so a quick one never says it. The line is a live
  region of its own, empty until then, so that VoiceOver hears it.
- The web view's own menu does not open on a picture: it could save it, or copy its address and the token in it.
- A drag also ends when the area loses the pointer, and at a move with no button held.
