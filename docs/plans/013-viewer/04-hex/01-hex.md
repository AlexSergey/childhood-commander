# 013/04/01 — Hex

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, app, ui, docs

The mode Hex for every file, and the mode a file of unknown bytes opens in. It slides, searches, goes to a place and
copies by what plan 03 built; new are the rows, the search by bytes and the two ways to copy. The design:
[`../00-design.md`](../00-design.md), Goal 3, "`commander-content`", "The core" (`HexBody`, `CopyWhat::Bytes`), "Go to".

**After this step** F3 shows something of every file.

## Consumes

- 03/01: `Blocks`, `TextEncoding`. 03/02: the window, the place, `sliding-rows.ts`, `useTextRows`, `PlaceBar`. 03/03:
  `Finder`, `FindStep`, `FindState::Found { offset, column }`, `TextPoint`, `read_place(text, offsets)`, `kit.FindBar`,
  `WINDOW_MARKS`. 03/04: `CopyWhat`, `COPY_LIMIT`, `Desktop::copy_text`, `use-selection.ts`.
- 01/03: `ViewerMode::Hex`, `modes`; 01/04: `viewer-hex` (`3`). 02/02 to 02/04 and 03/02: the tests that name the modes
  of a file, which all gain `Hex` here.

## Files

- `crates/content/src/hex.rs` (new), `find.rs`, `find/pattern.rs`, `find/bytes.rs` (new), `lib.rs`.
- `crates/core/src/viewer/{request,view}.rs`, `texts.rs`, `lib.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/viewer.rs`, `viewer/{session,worker,find,copy}.rs`, `viewer/hex.rs` (new);
  `crates/engine/tests/it/viewer_hex.rs` (new), `main.rs`, `viewer.rs`, `viewer_text.rs`.
- The bindings. `app/ui/src/logic/hex-selection.ts` (new), `use-viewer.ts`, `use-find.ts`, `use-selection.ts`,
  `models.ts`; `kit/contract.ts`, `kit/index.ts`; `themes/modern/hex-rows.tsx`, `hex-rows.css` (new), `find-bar.tsx`,
  `index.ts`; `test/plain-kit/index.tsx`; `locales/en.json`; `e2e/viewer-hex.spec.ts` (new), `e2e/fixtures/viewer.ts`.

## Produces

```rust
// crates/core/src/viewer/view.rs
ViewerBody::Hex(HexBody)
pub struct HexBody { pub rows: Vec<HexRow>, pub size: u64, pub anchor: u64 }
/// Up to 16 bytes, `offset` a multiple of 16. `text`: one character a byte. `marks`: bytes of the row, from and to.
pub struct HexRow { pub offset: u64, pub bytes: Vec<u8>, pub text: String, pub marks: Vec<[u8; 2]> }
// crates/core/src/viewer/request.rs
FindHow::Bytes
CopyWhat::Bytes { from: u64, to: u64, as_text: bool }                        // `to` is not copied

// crates/content/src/hex.rs
pub const HEX_ROW: u64 = 16;
/// At most `count` rows from the one that holds `offset`, their `marks` empty; none at the end of the file.
pub fn hex_rows(bytes: &dyn Bytes, offset: u64, count: u32) -> Result<Vec<HexRow>, ContentError>;
/// `4D 5A 90`: two capitals a byte, one space between.
pub fn hex_text(bytes: &[u8]) -> String;

// crates/content/src/find.rs
FindProblem::BadBytes
impl Finder {
    /// `Bytes`: pairs of hex digits, spaces anywhere between pairs. Any other `how`: the text as `encoding` writes it.
    pub fn bytes(query: &FindQuery, encoding: TextEncoding) -> Result<Self, FindProblem>;
    /// Fills in the marks of `rows`, which touch; reads the few bytes beside them that a match may reach into.
    pub fn mark_bytes(&self, bytes: &dyn Bytes, rows: &mut [HexRow]) -> Result<(), ContentError>;
}
```

- **The character** of a byte is the ASCII one for 0x20 to 0x7E, else `.`: no encoding is guessed for bytes.
- **Modes**: `Hex` for every file after `Text`; `Binary` opens on it, `Drawn` stays on the info. An empty file has no
  rows.
- **The window** is 03/02's, by arithmetic: the anchor's row is `offset / 16 × 16`, `End` the last row, `before` rows
  above, `VIEWER_ROWS` in all, in one read of at most 4 KiB. The place is the same as the text's, so `2` and `3` show
  the same part of the file. No index runs for it; `ViewerPlace::Line` gives the start.
- **A search by bytes**: a `TextPoint` is the match's first byte with `column` 0, also in `Found`. A step reads
  `FIND_BLOCK` and the length of the pattern less one byte more, so **a match over a block's border is found, once**.
  Matches may overlap: the next one is the first that starts after the found one's start.
- **`BadBytes`** for an odd number of digits (`4D5`), a letter that is no digit (`4G`), `0x`, or no pair at all.
- **A text in bytes**: `NotInEncoding` as in 03/03; unless `match_case` each character is looked for in either case, in
  the bytes of the encoding. `whole_words` counts for text rows alone. `Regex` is not offered in hex and is taken as
  `Text`; in the text mode `Bytes` is taken as `Text`.
- The encoding is the text mode's: the one the user chose there, else the guessed one.
- **Marks** of overlapping matches are joined; a match over two rows is marked in both.
- **Copy**: `as_text` false gives `hex_text`, which the find field takes back; true decodes the bytes by the encoding.
  `to` past the file is its end; from above to is turned over. `COPY_LIMIT` is that of what is written: in hex a third
  of it in bytes, looked at before any read. `All` is every byte as hex.
- **GoTo** in hex reads a number alone as an offset (`read_place(text, true)`); past the end it is the last row.

**UI**

- `kit.HexRows` (`HexRowsProps = { readonly model: HexRowsModel }`): `role="document"`, each row the offset in hex (at
  least 8 digits, `aria-hidden`), the bytes in two groups of eight, the characters. A short last row keeps the columns.
  It slides by `useTextRows`: `HexRow` with its end (`offset + bytes.length`) is a row of `RowsWindow`. `w` and `e` do
  nothing here.
- **Selection** by bytes, kept as `{ from, to, pane }` in `hex-selection.ts`: a drag in the bytes copies hex, one in the
  characters copies text; both panes show it, the other one weaker.
- The find bar offers "Bytes" in hex in place of "Regular expression" and "Whole words". The query stays when the mode
  changes; the search ends.

| Key                          | English                       |
| ---------------------------- | ----------------------------- |
| `core.viewer.find.bad-bytes` | Bytes are written like 4D 5A. |
| `ui.viewer.find.bytes`       | Bytes                         |

## Tests

`crates/content/src/hex.rs`, negative: `an_empty_file_has_no_row`, `an_offset_past_the_end_has_no_row`,
`a_failed_read_is_the_callers_error`, `a_control_byte_is_a_dot`. Positive: `an_offset_inside_a_row_is_that_row`,
`the_last_row_is_shorter`, `writes_bytes_as_pairs`.

`crates/content/src/find/bytes.rs`, negative: `refuses_half_a_byte` (`4D5`), `refuses_what_is_no_digit` (`4G`),
`refuses_no_bytes_at_all`, `a_text_the_encoding_cannot_write_is_refused`, `a_step_reads_little_more_than_a_block`.
Positive: `a_match_over_a_blocks_border_is_found_once` (forward and back, at each place about the border),
`a_match_at_the_very_end_is_found`, `overlapping_matches_are_each_met`, `finds_a_text_in_either_case` (Cyrillic in
windows-1251 and UTF-16LE), `marks_a_match_over_two_rows`, `marks_a_match_that_began_before_the_window`. Property:
`finds_what_a_plain_look_through_all_finds`.

`crates/engine/tests/it/viewer_hex.rs`, negative: `a_folder_has_no_hex`,
`bytes_above_the_limit_are_not_read_and_not_copied`, `bad_bytes_are_said_and_read_nothing`,
`a_show_overtaken_by_another_is_never_published`, `another_mode_ends_the_search`. Positive: `unknown_bytes_open_as_hex`,
`text_and_hex_show_the_same_place`, `shows_the_end_of_a_large_file_with_one_small_read`, `goes_to_an_offset`,
`finds_bytes_and_goes_on_from_the_other_end`, `copies_as_hex_and_as_text`, `a_file_of_a_phone_is_shown_as_hex`. 03/02's
`bytes_that_are_not_text_open_on_the_info` goes: its place is taken by the first.

UI, negatives first: `hex-selection.test.ts`, `hex-rows.test.tsx` (a short last row, a mark over two rows, a file above
4 GiB has longer offsets), `use-find.test.tsx` (what the bar offers by mode). Playwright `viewer-hex.spec.ts`: slides,
End, `⌘L` with `0x`, a find by bytes, a copy from each pane; one screenshot.

## Checks

- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then
  `cargo nextest run -p commander-content -p commander-core -p commander-engine -p commander-app`,
  `npm run test:e2e:core` (no golden changes)
- `npm run test --workspace app/ui`, `npm run test:e2e --workspace app/ui -- viewer-hex`, `npm run lint`, `npm run knip`

## Docs

- `docs/architecture/README.md`: the hex mode as the one of any file.

## Pre-flight

- Every read is bounded: 4 KiB for a window, `FIND_BLOCK` and a pattern's length for a step, a third of `COPY_LIMIT` for
  a copy as hex.
- `Bytes` in `FindHow` and `CopyWhat`, and `BadBytes`, are born here, so 03/03 and 03/04 have no arm without a user.
- `Hex` joins the modes of every file; a folder has the info alone, which 01/03 part B's refused mode leans on.
- No new command and no new key: `NOT_EXPOSED` stays at 30.

## Commit

`feat(engine): any file as hex in the viewer`

## Notes from the implementation

- **`HexBody` has `answers`, `gone` and `read`** too, by the rules of `TextBody`: without them a jump in hex would wait
  for ever, and a copy could take the new file at the old places.
- **The place stays finer than a row.** The row of 16 bytes that holds the place does not move it, in the core
  (`held_place`) and in the UI (`moveFiner`), so text, hex and text again end where they began. A place gone to does.
- **The UI asks when the window of the other mode does not hold its top row**: 256 rows of a text and of bytes are not
  as long, and the core knows only the place asked for last. Those first rows are not drawn: the viewer says that it
  reads until the rows about the place are there. It asks once for each change of mode, and a refusal draws the rows
  held.
- **The way back ends at the same row also when the other mode cannot put it at the top**, as at the end of the file or
  where all of it is seen: what counts is the row that came to be at the top, not the one that holds the place.
- **The random play of the UI** (`played-text.ts`) changes between text and hex, and ends with the way there and back
  from anywhere.
- **A failure that lets the decoded picture go has it decoded again** (`Session::give_nothing`): the way back from hex
  stayed at `Opening` for ever.
- **A search and a copy are bound to their mode**: neither what was found nor "Copied." comes to the other one. A query
  of nothing is `find.empty`, one of spaces alone `find.bad-bytes`.
- **Bytes to search for** are at most 4 096, else `find.too-large`.
- **Matches that touch stay two marks**, those that overlap are one. The place found is marked apart inside it.
- **The ends of a drag** are between bytes, the nearest ones, as in a text: a click selects nothing, and a drag from the
  first half of a byte to the second half of another takes both.
- **The bar to go to a place** says "Part or offset" in hex, where a number alone is an offset, and refuses with
  `go-to.refused-bytes`: `CommandError::GoToRefused` carries the mode.
- **A search back through bytes** asks after each match whether to go on: a block of one byte alone is as many matches
  as bytes.
