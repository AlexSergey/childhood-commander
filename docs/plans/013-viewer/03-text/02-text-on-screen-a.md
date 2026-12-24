# 013/03/02a — Text on screen, part A: the rows

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, app, ui, docs

F3 on a text shows it. The window holds at most 256 rows about the place shown and slides as the user scrolls; the
scroll bar goes anywhere in the file at once. The design: [`../00-design.md`](../00-design.md), "Behaviour" (Text), "The
core" (`TextBody`), "The engine", "The UI" (Text and hex), "Limits"; agent's calls 21 and 22.

**After this step** a 2 GB log opens at once, and its end is one key away. The line numbers, the choice of the encoding
and the wrap are part B's.

## Consumes

- 03/01: `Blocks`, `TextEncoding`, `guess_encoding`, `rows_from`, `rows_before`, `row_start`.
- 01/03: `ViewerRequest`, `ViewerView`, `ViewerBody`, `ViewerMode`, `Session` with its `Mailbox` (one waiting request
  **of each kind**, numbered, in the order they came) and `Shown.held`, `ShownBytes` over `ContentSource` or
  over a phone's bytes (`viewer/reader.rs`), the rule for `Changed`, `CommandError::UnknownViewer`,
  `Event::ViewerChanged`, `ipc.viewer`.
- 01/05: `kit.Viewer`, `logic/use-viewer.ts`, `e2e/fixtures/viewer.ts`. 01/04: `use-viewer-keys.ts`.
- 02/02 to 02/04: the modes of a picture, which gain `Text` here.
- As built: `engine_with_content` (`crates/engine/tests/it/support/mod.rs`), `FakeContent::reads`.

## Files

- `crates/core/src/viewer/{request,view}.rs`, `crates/core/src/lib.rs`.
- `crates/engine/src/viewer.rs`, `crates/engine/src/viewer/{session,worker,info}.rs`, `viewer/text.rs` (new);
  `crates/engine/tests/it/viewer_text.rs` (new), `main.rs`, `viewer.rs` (the tests that name the modes of a file).
- `app/tauri/tests/bindings.rs`, `app/ui/src/ipc/bindings.generated.ts`.
- `app/ui/src/logic/sliding-rows.ts`, `use-text-rows.ts` (new) with tests, `use-viewer.ts`, `models.ts`, `index.ts`;
  `kit/contract.ts`, `kit/index.ts`; `themes/modern/text-rows.tsx`, `text-rows.css`, `place-bar.tsx` (new) with tests,
  `themes/modern/index.ts`; `test/plain-kit/index.tsx`; `locales/en.json`.
- `app/ui/e2e/fixtures/viewer.ts`, `core-mock.ts`, `viewer-text.spec.ts` (new), its screenshots.

## Produces

```rust
// crates/core/src/viewer/request.rs
Show { viewer: ViewerId, at: ViewerPlace, before: u32, asked: u32 },         // `asked`: 03/03 part B, "Notes"
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ViewerPlace { Start, End, Offset { offset: u64 }, Fraction { of: u16 } }      // `of` 10 000; above it is `End`

// crates/core/src/viewer/view.rs
pub const VIEWER_ROWS: u32 = 256;
pub const WINDOW_BYTES: usize = 1024 * 1024;
ViewerBody::Text(TextBody)
pub struct TextBody { pub rows: Vec<TextRow>, pub size: u64, pub anchor: u64, pub encoding: String, pub guessed: bool,
                      pub answers: u32 }                                     // 03/03 part B, "Notes"
pub struct TextRow { pub offset: u64, pub end: u64, pub text: String }

// crates/engine/src/viewer/text.rs
/// The window about `at`, read through `Blocks` made for this call.
pub(super) fn text_body(bytes: &dyn Bytes, text: &TextShown, at: &ViewerPlace, before: u32) -> Result<TextBody, ContentError>;
/// How the session's file is read as text.
pub(super) struct TextShown { encoding: TextEncoding, guessed: bool }
```

Every `u64` is `#[ts(type = "number")]`.

- **Modes.** Every file, of any kind, gains `Text`, in the order of the enum (`[Image, Text, Info]`, `[Text, Info]`); a
  folder does not. A kind of text (Markdown, HTML, CSV, TSV, JSON, XML, Text) opens on it; `Binary` and `Drawn` still
  open on the info. The encoding is guessed from the head the session has read; for a kind that is no text it is UTF-8
  unless there is a byte order mark, `guessed`.
- **The window.** The anchor is the row that holds the place: `Start` the first, `End` the last, `Fraction` the row at
  `size × of / 10 000` (counted in `u128`). First the anchor; then up to `before` rows above it (at most 255), as long
  as they take at most half of `WINDOW_BYTES`; then rows below, up to `VIEWER_ROWS` and `WINDOW_BYTES`; then, when the
  file's end is reached, more above. For `End` the room is all above. The text is counted decoded, in bytes of UTF-8.
  Rows are read 32 at a time, so a file of 16 KiB rows is not read four times over. The anchor is there whatever its
  size.
- **Stale work.** `viewer()` numbers the request within its kind and keeps an `Offset` as the session's place at once;
  the worker looks at the number before each 32 rows and again under the lock before it publishes. `Show` in a mode
  without rows changes nothing and is no error.
- **The place** goes from mode to mode and through `Reload`; after a file that shrank it is the end.

UI, in `logic/sliding-rows.ts`, pure, each with its tests:

```ts
/** A place the rows are asked about; where a line starts is the core's to find. */
export type FilePlace = Exclude<ViewerPlace, { kind: 'line' }>;
/** What the kit measured: the first and the last row seen, how far the first is scrolled past (px, and as a part of its
 *  height), and the part of the last one down to the view's edge. */
export type SeenRows = {
  readonly bottom: number;
  readonly bottomPart: number;
  readonly past: number;
  readonly top: number;
  readonly topPart: number;
};
/** The row to put at the top, scrolled past by `past` pixels and `part` of its height. */
export type RowPlace = { readonly offset: number; readonly part: number; readonly past: number };
export type RowsWindow = {
  readonly anchor: number;
  readonly rows: readonly { readonly end: number; readonly offset: number }[];
  readonly size: number;
};
/** The thumb: where it starts and how much it covers, each 0 to 1. */
export type Thumb = { readonly from: number; readonly length: number };

/** The top row to ask the rows about, or null. */
export const slideFrom = (shown: RowsWindow, seen: SeenRows): null | number;
/** How many rows to wish for above it. */
export const beforeOf = (shown: null | RowsWindow, seen: null | SeenRows): number;
/** Where the rows of a new window are put; `jump`: the place they answer, or null for a slide. */
export const placeIn = (shown: RowsWindow, before: null | RowPlace, jump: FilePlace | null): RowPlace;
/** The same as `beforeOf` for a slide: more where the view went above the rows held. */
export const beforeSlide = (shown: RowsWindow, seen: SeenRows): number;
/** Whether the first and the last row of the file are held. */
export type HeldEnds = { readonly isEnd: boolean; readonly isStart: boolean };
export const endsOf = (shown: RowsWindow): HeldEnds;
/** Where the rows are put for a jump inside them. */
export const placeOf = (shown: RowsWindow, place: FilePlace): RowPlace;
export const startsInside = (shown: RowsWindow, place: FilePlace): boolean;
export const thumbOf = (shown: RowsWindow, seen: SeenRows): Thumb;
```

in `logic/rows-sheet.ts`, for every view of rows that slide (text, hex):

```ts
type LaidRow = { readonly height: number; readonly offset: number; readonly top: number };
export type LaidRows = { readonly height: number; readonly rows: readonly LaidRow[] };
/** How far down the sheet the rows lie, its height, and whether they stick to the top of the view. */
export type SheetDrawing = { readonly above: number; readonly height: number; readonly stops: boolean };
/** The rows as a kit lays them out: it draws, measures and scrolls, and decides nothing. */
export type RowsArea = {
  readonly draw: (drawing: SheetDrawing) => void;
  readonly laid: () => LaidRows;
  readonly line: () => number;
  readonly scrollAcross: (to: 'end' | 'start') => void;
  readonly scrollTo: (y: number) => void;
  readonly scrollTop: () => number;
  readonly view: () => number;
};
export type SheetStep = 'line-down' | 'line-up' | 'page-down' | 'page-up';
export type RowsSheet = {
  /** Other rows were drawn, or with other heights: the row of `place` stays, and nothing scrolls. */
  readonly keep: (place: RowPlace, ends: HeldEnds) => void;
  readonly measure: () => null | SeenRows;
  /** Scrolls to `place`. */
  readonly put: (place: RowPlace, ends: HeldEnds) => void;
  readonly scroll: (step: SheetStep) => void;
  /** At rest only: brings the rows back from the edge of the sheet. */
  readonly settle: () => void;
};
export const createRowsSheet = (area: RowsArea): RowsSheet;
```

and in `logic/sliding-text.ts`, one object a file, outside React:

```ts
/** Asks the core for the rows about a place; `false` when it was refused. */
export type ShowRows = (at: FilePlace, before: number) => Promise<boolean>;
/** `bar`, `digits`, `jump`, `leave`, `onArea`, `onDrawn`, `onKey`, `onResized`, `onScrolled`, `receive`, `rows`,
 *  `subscribe`. */
export const createSlidingText = (show: ShowRows, atRest?: AtRest): SlidingText;
/** Calls `act` once nothing was scrolled for 200 ms; the function it gives takes that back. */
export type AtRest = (act: () => void) => () => void;
```

- **A slide** asks for `Show { Offset(the top row), before }` when a side is short and the file goes on there. The rows
  of a window that are not seen are shared by both sides: `before` is half of them, 96 at most, and a side is short at
  half of that. **Only for a window that brings rows on that side**: the top row has moved towards it from the row the
  window is about, or gives up rows above for more below.
- **One `Show` at a time**: while one is not answered the last wish waits and goes out after it; an older wish is
  dropped.
- **A new window** keeps the top row where it was, by its offset, or by the row that now holds it. **A slide writes no
  `scrollTop`** (`RowsSheet.keep`): the rows held by both windows stay where they lie on the sheet. After a jump
  (`Home`, `End`, the scroll bar, a found place) the anchor goes to the top, as far as the end of the file allows. The
  late answer to a slide does not end the wait for a jump.
- `useTextRows(view, paused)` (`use-text-rows.ts`) holds these and gives the kit `{ bar, digits, onArea, onDrawn,
  onResized, onScrolled, rows }`. The kit measures and scrolls; it decides nothing. A place is set in a layout effect,
  before the paint.
- **The kit**: `TextRows: ComponentType<TextRowsProps>` (`{ readonly model: TextRowsModel }`): the rows in a
  `role="document"` with `tabIndex={0}`, each with `data-offset`, `white-space: pre-wrap`, `overflow-wrap: anywhere`,
  `unicode-bidi: plaintext`, `tab-size: 4`; the web view's own scroll bar hidden. `PlaceBar` (inside the theme):
  `role="scrollbar"`, `aria-valuenow` 0 to 100, `aria-controls`; a press or a drag asks `Fraction`. The thumb is never
  lower than 24 px.
- **Keys of the rows**: the arrows one line, Page Up and Page Down a page less one line (the rows held less one, where
  they do not fill the view), Home and End the file's ends;
  also with the focus on a tab.

Words: `ui.viewer.scroll` "Place in the file" (`app/ui/src/locales/en.json`), the name of the scroll bar.

## Tests

`crates/engine/tests/it/viewer_text.rs`, over `FakeContent`. Negative:

- `an_empty_file_is_a_text_without_rows`, `a_folder_has_no_text`, `bytes_that_are_not_text_open_on_the_info`
- `a_show_of_a_closed_viewer_is_refused`, `a_show_without_rows_changes_nothing`
- `a_show_overtaken_by_another_is_never_published` (the first read held by the gate, three requests sent)
- `a_show_is_not_lost_to_a_request_of_another_kind`, `a_read_that_ends_after_the_close_publishes_nothing`,
  `the_close_does_not_wait_for_a_held_read`
- `no_window_is_larger_than_its_limits` (a file of 1 MiB with no line end; one of 100 000 one-byte lines)
- `the_place_is_the_end_after_the_file_shrank`, `a_fraction_above_the_whole_is_the_end`

Positive: `opens_a_text_at_its_start`, `shows_the_end_with_the_rows_before_it`, `shows_rows_before_and_after_an_offset`,
`an_offset_inside_a_row_is_that_row`, `reads_at_most_two_mib_to_show_the_end` (a file of 64 MiB, the sum of `reads()`; 2
GB is 03/01's computed text), `the_place_stays_from_mode_to_mode`, `a_text_of_a_phone_is_shown`.

UI, negative first: `sliding-rows.test.ts` (no slide at either end of the file; none twice from one row with a window of
10 rows; a slide's late answer does not end a jump; a top row that is gone; an empty window; a thumb at the end is at
the end), `use-text-rows.test.tsx` (one `Show` in flight, the last wish alone goes out; keys; nothing asked after the
close), `text-rows.test.tsx`, `place-bar.test.tsx`; `sliding-rows.test.ts` has a run over a made file of 10 000 rows:
scrolled from end to end by steps, every row is met once and in order.

Playwright, `viewer-text.spec.ts`, on a mock that makes its rows from the place asked: the row at the top stays at its
height (± 1 px) when the window slides; the wheel goes through 2 000 rows; 400 steps of the wheel over late answers
and a busy page add up to the distance scrolled; nothing is above the first row after a jump; End, Home, a drag of the
bar. One screenshot.

## Checks

- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then
  `cargo nextest run -p commander-core -p commander-engine -p commander-app --locked`
- `npm run test:e2e:core` (no golden changes); `cargo clippy --workspace --all-targets --locked -- -D warnings`;
  `cargo fmt --all --check`
- `npm run test --workspace app/ui`, `npm run test:e2e --workspace app/ui -- viewer-text`, `npm run lint`,
  `npm run knip`

## Docs

- `docs/architecture/README.md`: the viewer's rows and the sliding window.

For 09/02's `viewer.md` (a real window): a flick of the trackpad through a long log does not stop or jump where the
window slides.

## Pre-flight

- No read is larger than a block, no window larger than `VIEWER_ROWS` rows and `WINDOW_BYTES`, however long a line is.
- The latest `Show` wins: the mailbox drops the one that waits, the number drops the one under way.
- The mailbox is 01/03's as it is; it is not built again.

## Notes from the implementation

- **What the kit measures has parts too.** `SeenRows` has `topPart` and `bottomPart`, `RowPlace` has `part` (of a row's
  height), and a jump is known by its place: in a file of a few rows of many screens the thumb would else stand still, a
  drag would go by whole rows, and End would show the start of the last row.
- **The sheet** came in the second round of the review. At first every slide put its rows by `scrollTop`: in WebKit
  that took away steps of the wheel, and where the rows did not fill the view each put moved another row to the top,
  which asked again. The spacer above the rows is an element of its own, not a margin: rows that stick do not go into
  theirs.
- **`useTextRows(view, paused)`** holds the state in one object a file, `logic/sliding-text.ts`, outside React: a scroll
  draws the thumb anew and nothing else. The kit gives it `RowsArea` by `onArea`.
- **A place inside the rows drawn** is gone to without asking. The same rows sent again, by a change of the notes, end
  no wait: the number told with them does (03/03 part B, "Notes").
- **The number of a request** is the token `Session.turn`: another place cancels it, so the read stops too.
- **A row that is a line's end alone** (03/01, above) is counted in the row before it: `TextRow.end` then lies after the
  line's end. `TextBody.size` is where the file ended when it ended before its size.
- **A page of `rows_from` that does not get past the place asked** is the end; `rows_from` gives none such any more.

## Commit

`feat(engine): text of any size in the viewer`
