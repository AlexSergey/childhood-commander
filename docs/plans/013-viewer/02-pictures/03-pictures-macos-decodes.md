# 013/02/03 — Pictures macOS decodes

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, macos, engine, testing, e2e
(its ports), app, docs

HEIC, AVIF, TIFF, RAW, ICNS, PSD and JPEG XL, and whatever the web view should not be given as it is, are decoded by
macOS to a PNG of at most 8 192 pixels a side, and the viewer says when that is smaller. The design:
[`../00-design.md`](../00-design.md), "The two ports", "Pictures", "Dependencies", "Risks" (decoding in our own
process); agent's call 9.

**After this step** every picture the Mac can read is drawn.

## Consumes

- 01/02: `PictureKind::System`. 01/03: the worker, `catch_unwind`, `Shown.held`, `PHONE_LIMIT`.
- 02/01: `read_path`, `Channel`, `Engine::serve`, `PICTURE_LIMIT`. 02/02: `ViewerBody::Image`, `PICTURE_PIXELS`,
  `address_of`.
- As built: `Ports`, `Host`, `Host::system()`, the `ffi` module's rules.

## Files

- `crates/core/src/previews.rs` (new), `lib.rs`, `texts.rs`, `locales/en.json`.
- `crates/macos/src/previews.rs`, `ffi/previews.rs` (new), `ffi.rs`, `lib.rs`, `Cargo.toml`; the workspace's
  `Cargo.toml`, `Cargo.lock`.
- `crates/engine/src/{engine,testing}.rs` (`Ports`), `viewer/{picture,channel,session,worker}.rs`.
- `crates/testing/src/fake_previews.rs` (new), `lib.rs`.
- Every place that builds `Ports`: `crates/engine/tests/it/{journal,support/mod}.rs`,
  `crates/e2e/tests/it/{browse,menu,menu_changes,support/mod}.rs`, `app/tauri/src/compose.rs`, `compose/tests.rs`.
- `crates/engine/tests/it/viewer.rs`; `deny.toml` if its table of licences or users asks for the new crates.

## Produces

```rust
// crates/core/src/previews.rs
/// Pictures the system decodes. Bytes in, a PNG out; called off the engine's lock.
pub trait Previews: Send + Sync {
    /// Upright by its orientation, its longer side at most `side` pixels.
    fn picture(&self, bytes: &[u8], side: u32) -> Result<Picture, PreviewError>;
}
/// `width` and `height` are the original's, upright. `Debug` prints the size of the PNG, not its bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture { pub png: Vec<u8>, pub width: u32, pub height: u32 }
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PreviewError {
    #[error("the picture could not be read")] Unreadable,
    #[error("the picture is too large")] TooLarge,
}                                          // 08/02 adds `thumbnail` and `Silent`

// crates/macos/src/previews.rs
#[derive(Clone, Copy, Debug, Default)]
pub struct MacPreviews;                    // impl Previews, by ImageIO

// crates/engine/src/engine.rs: Ports { …, pub previews: Arc<dyn Previews> }
// app/tauri/src/compose.rs:    Host  { …, previews: Arc<dyn Previews> }

// crates/engine/src/viewer/picture.rs
pub(crate) const PICTURE_SIDE: u32 = 8_192;

// crates/macos/src/previews.rs
/// More pixels than this are not decoded at all.
const DECODE_PIXELS: u64 = 400_000_000;

// crates/testing/src/fake_previews.rs
/// A PNG of 1 × 1 for a picture of the size given, or a refusal; it keeps how many bytes and which side it was asked with.
pub struct FakePreviews { /* … */ }
impl FakePreviews {
    pub fn of(width: u32, height: u32) -> Self;
    pub fn refusing(error: PreviewError) -> Self;
    pub fn held(self) -> (Self, Arc<Gate>);
    pub fn panicking() -> Self;
    pub fn asked(&self) -> Vec<(usize, u32)>;
}
```

| Dependency            | Version                       | Features                                                                                                   | For                                |
| --------------------- | ----------------------------- | ---------------------------------------------------------------------------------------------------------- | ---------------------------------- |
| `objc2-image-io`      | `=0.3.2`, no default features | `std`, `CGImageSource`, `CGImageDestination`, `CGImageProperties`, those of `objc2-core-graphics` it needs | the source, the thumbnail, the PNG |
| `objc2-core-graphics` | `=0.3.2`, no default features | `std`, `CGImage`                                                                                           | the image between the two          |

`objc2-core-foundation` gains `CFData` (and `CFMutableData` where the crate names it so).

| Key                          | English                                       |
| ---------------------------- | --------------------------------------------- |
| `core.viewer.failed.picture` | The picture could not be drawn.               |
| `core.viewer.note.scaled`    | Shown smaller than it is: {width} × {height}. |

### `MacPreviews::picture`

Each call in an autorelease pool. `CGImageSourceCreateWithData` over a copy the source owns; no frame, or a status that
is not complete, is `Unreadable`. The size comes from the properties **before** anything is decoded: no size, or a side
of 0, is `Unreadable`; more than `DECODE_PIXELS` is `TooLarge`. ImageIO is then asked for the reduced picture alone,
though it may hold the full one meanwhile: `CGImageSourceCreateThumbnailAtIndex` for the first frame (a HEIF: the one
`CGImageSourceGetPrimaryImageIndex` names; an ICNS: the largest)
with `CreateThumbnailFromImageAlways`, `CreateThumbnailWithTransform`,
`ThumbnailMaxPixelSize: min(side, the longer side)` and `ShouldCacheImmediately`, and `CGImageDestination` with
`public.png` into memory. `width` and `height` are swapped for the orientations 5 to 8. `ffi/previews.rs` holds the
calls, one `unsafe` operation per block, each with its `// SAFETY:`; it takes and gives Rust types only.

### In the engine

- **What goes there**: `PictureKind::System`, and the six kinds of 02/02 whose size is unknown or above
  `PICTURE_PIXELS`; never an SVG. All with at most `PICTURE_LIMIT` bytes. They open in `Image`, `modes: [Image, Info]`;
  the facts are shown before the picture is ready.
- The worker reads the file whole (`read_at` in blocks of 1 MiB, the token between two; a phone's is in `held`), leaves
  `readers`, and only then asks the port: a decoder that takes long never holds an eject. It cannot be stopped; its
  answer is dropped when the session is closed, and its thread counts as not come back until it does (`HUNG_VIEWERS`).
- The PNG is kept in the session as picture `0`, served as `view://localhost/<token>/p/0` with `image/png`. `read_path`
  takes `p/<n>`: `n` in digits without a sign or a leading zero, nothing after it. A PNG above `PICTURE_LIMIT` is asked
  for once more with half the side.
- `ViewerBody::Image.width` and `height` are the original's; when the PNG is smaller, `note.scaled` says them.
  `fact.dimensions` too. **A note of the body goes with its mode**: the session keeps the file's notes and the body's
  apart, and `ViewerView.notes` is the first and then the second while that mode is shown. 06/02 and 07/02 use the same
  place.
- `Unreadable`, `TooLarge` and a panic of the port are `Failed { failed.picture }` in the mode `Image`; the info stays a
  tab away.
- `SetMode` to `Info` and back asks for nothing again: the picture is kept while the session lives.

## Tests

`crates/macos/src/previews.rs`, on pictures the test makes itself with `CGImageDestination`, and the fixtures of 02/02.
Negative: `bytes_that_are_no_picture_are_unreadable`, `a_truncated_picture_is_unreadable`, `no_bytes_are_unreadable`,
`a_header_of_100_001_by_100_001_pixels_is_too_large_undecoded`; positive: `a_tiff_becomes_a_png_of_its_size`,
`a_large_picture_is_no_larger_than_the_side`, `a_small_one_is_not_enlarged`,
`a_turned_picture_stands_upright_with_its_sides_swapped`, `a_heic_becomes_a_png` (made by the system in the test; where
the Mac has no encoder for it, the test says so and ends).

`crates/engine/tests/it/viewer.rs`, negative: `a_picture_macos_cannot_read_is_failed_and_keeps_its_info`,
`a_panic_of_the_decoder_is_failed`, `closing_during_a_decode_is_at_once_and_its_answer_is_dropped`,
`an_eject_does_not_wait_for_a_decoder`, `a_picture_above_the_limit_never_reaches_the_decoder`,
`an_svg_never_reaches_the_decoder`; positive: `a_heic_is_decoded_and_served`,
`a_png_of_too_many_pixels_goes_through_the_decoder`, `a_scaled_picture_says_its_real_size`,
`info_and_back_decodes_once`, `the_note_of_a_scaled_picture_goes_with_its_mode`, `a_phones_heic_is_decoded_from_memory`.
02/02's three tests "opens on its info" change to what holds now.

`viewer/channel.rs`, negative: `a_picture_that_was_not_made_is_refused`, `a_number_written_otherwise_is_refused`
(`p/00`, `p/+0`, `p/`, `p/0/x`, `p/99999999999`), `a_decoded_session_serves_no_file`; positive:
`the_decoded_picture_is_served_as_png`.

## Checks

- `cargo nextest run -p commander-core -p commander-macos -p commander-testing -p commander-engine -p commander-app
  --locked`
- `npm run test:e2e:core`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo fmt --all --check`
- `npm run check:crate-deps`; `npm run check:machete`; `npm run check:deny`; `npm run check:locks`

## Docs

- `docs/dependencies.md`: the two rows, `objc2-core-foundation`'s new feature, the count of packages.
- `docs/architecture/README.md`: the port `Previews`; what is decoded by whom. `docs/restrictions/shown-files.md`:
  `p/<n>`.

For 09/02's `viewer.md` (a real window): a HEIC and a RAW of a real camera, upright; a TIFF of several pages shows the
first; how long a RAW of 50 MB takes, and that Escape works meanwhile.

## Pre-flight

- The size is read from the properties before any decoding; we never ask for a frame above 8 192 pixels a
  side, but ImageIO may hold the full one: the measured peaks are in the design, "Risks".
- `unsafe` is in `ffi/previews.rs` alone, one operation per block, each with its `// SAFETY:`.
- The decoder runs with no lock held and after the reader is given back; it cannot be stopped, so its thread counts in
  `away` (01/03 part B) when the viewer is closed.
- `PreviewError::Silent` and `thumbnail` are 08/02's: nothing here is dead.
- `Host::system()` keeps its signature here; 03/04 gives it the app.

## Notes from the implementation

- **What `ImageIO` says of a file that was cut off** is less than the plan took for granted: its status is "complete"
  for any file given whole at once. A TIFF without its pixels and a GIF give no picture, a HEIC and an AVIF fail when
  the PNG is written: `Unreadable`. A PNG, a JPEG, a BMP, a PSD and an ICNS give what there is of them, without a word:
  they are drawn as far as they go (V60).
- `ImageIO` tells no size for a header whose pixels cannot be in a file that short: such a PNG or TIFF is `Unreadable`,
  not `TooLarge`; nothing is decoded either way. The test of `TooLarge` uses a BMP of one bit a pixel.
- The PNG keeps the profile, 16 bits and the transparency; CMYK becomes sRGB. It has no orientation, so nothing turns
  it a second time.
- `Decoding` in `Shown` says how far macOS is. A picture is decoded once a file: an answer that comes while the info is
  shown is kept.
- A file that changed between its first bytes and its whole read is looked at once more, as 01/03 does.
- An exception of Objective-C from `ImageIO` ends the app: `catch_unwind` holds a panic of Rust alone. Named as a risk
  in the design, beside the idea [`decode-in-a-helper.md`](../../../ideas/decode-in-a-helper.md).
- A HEIF shows its primary picture, whatever its place (V59): the size, the orientation and the pixels are of one index.
  One longer than the first picture of its file is drawn smaller than it is, and the viewer says so:
  [known issue](../../../known-issues/macos-heif-picture-no-longer-than-the-first.md).
- The width and the height of `ViewerBody::Image` are those of the picture as it is seen, no longer the header's.
- `Ports` is not built in `crates/engine/tests/it/journal.rs` nor `compose/tests.rs`: neither changed.

## Commit

`feat(macos): the viewer shows the pictures macOS decodes`
