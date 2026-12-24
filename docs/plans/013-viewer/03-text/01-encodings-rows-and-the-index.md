# 013/03/01 — Encodings, rows and the index

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, docs

All that text needs and that is pure: the encoding guessed, a file cut into rows from any offset, forward and back, and
the index that knows the number of a line. Nothing is shown yet. The design: [`../00-design.md`](../00-design.md),
"`commander-content`" (Encodings, A row), "Dependencies", "Limits"; agent's call 4.

**After this step** `commander-content` gives the last rows of a 2 GB text after a read of less than 2 MiB.

## Consumes

- 01/02: the crate `commander-content`, `Bytes { size, read_at }` (`bytes.rs`), `detect` (`detect.rs`). 01/01:
  `ContentError`.

## Files

- `Cargo.toml` (workspace dependencies), `crates/content/Cargo.toml`: `encoding_rs` `=0.8.44`, `chardetng` `=1.0.0`,
  `memchr` `=2.8.3`; `proptest` for the tests. `Cargo.lock`.
- `crates/content/src/lib.rs`, `bytes.rs`, `detect.rs`; new: `encodings.rs`, `rows.rs`, `rows/cut.rs`, `index.rs`.
- `crates/core/src/viewer/view.rs` (`LineEndings`), `crates/core/src/lib.rs`.
- `fixtures/viewer/encodings/`: one file for each name of `ENCODINGS`, of a few lines, written by our own test code (a
  test compares them with what `encoding_rs` encodes; `UPDATE_GOLDEN=1` writes them).
- Docs, below.

## Produces

```rust
// crates/core/src/viewer/view.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum LineEndings { Lf, Crlf, Cr, Mixed, None }

// crates/content/src/bytes.rs
/// How much `Blocks` reads at once, and how many it keeps (1 MiB in all).
pub const READ_BLOCK: u32 = 64 * 1024;
const BLOCKS_KEPT: usize = 16;
/// Reads whole blocks at multiples of `READ_BLOCK` and keeps the last ones, so many small reads are few large ones. Made
/// for one request, on one thread.
pub struct Blocks<'a>;
impl<'a> Blocks<'a> { pub fn new(bytes: &'a dyn Bytes) -> Self; }
impl Bytes for Blocks<'_> {}

// crates/content/src/encodings.rs
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TextEncoding(&'static encoding_rs::Encoding);
/// The names of the standard, in the order they are offered.
pub const ENCODINGS: &[&str];
impl TextEncoding {
    pub const UTF_8: Self;
    /// `None` for a name that is not in `ENCODINGS`; the case counts.
    pub fn named(name: &str) -> Option<Self>;
    pub fn name(self) -> &'static str;
    /// Every wrong byte is U+FFFD; a byte order mark is a character like any other.
    pub fn decode(self, bytes: &[u8]) -> String;
}
pub struct Guess { pub encoding: TextEncoding, pub bom: u8, pub sure: bool }
pub fn guess_encoding(head: &[u8], whole: bool) -> Guess;

// crates/content/src/rows.rs
pub const ROW_BYTES: u64 = 16 * 1024;
const CUT_EVERY: u64 = ROW_BYTES / 2;
const SYNC_BYTES: u64 = 64 * 1024;
pub struct RawRow { pub offset: u64, pub end: u64, pub goes_on: bool, pub text: String }
/// At most `count` rows from `offset`, a row's start. Empty at the end of the file.
pub fn rows_from(bytes: &dyn Bytes, encoding: TextEncoding, offset: u64, count: u32) -> Result<Vec<RawRow>, ContentError>;
/// At most `count` rows that end at `offset` (a row's start, or the size), in the file's order.
pub fn rows_before(bytes: &dyn Bytes, encoding: TextEncoding, offset: u64, count: u32) -> Result<Vec<RawRow>, ContentError>;
/// The start of the row that holds `offset`; of the last row for the size and above; 0 for an empty file.
pub fn row_start(bytes: &dyn Bytes, encoding: TextEncoding, offset: u64) -> Result<u64, ContentError>;

// crates/content/src/index.rs
pub const INDEX_BLOCK: u32 = 1024 * 1024;
/// The line ends before each block of the file: 8 bytes a MiB. It reads nothing by itself to grow, so its owner reads
/// with no lock held.
pub struct LineIndex;
impl LineIndex {
    pub fn new(encoding: TextEncoding) -> Self;
    /// The next bytes, from `read_to()`: a whole `INDEX_BLOCK`, or the file's last ones.
    pub fn take(&mut self, block: &[u8]);
    /// No more bytes: a last line without a line end counts, a last lone `\r` is a line end.
    pub fn finish(&mut self);
    pub fn lines(&self) -> u64;  pub fn read_to(&self) -> u64;  pub fn endings(&self) -> LineEndings;
    /// The number, from 1, of the line that holds `offset`; `None` past what was taken. Reads at most one block.
    pub fn line_at(&self, bytes: &dyn Bytes, offset: u64) -> Result<Option<u64>, ContentError>;
    /// Where line `line` starts; `None` for 0 and for a line not found yet. Reads at most one block.
    pub fn offset_of(&self, bytes: &dyn Bytes, line: u64) -> Result<Option<u64>, ContentError>;
}
```

`Blocks`, `LineIndex` and `RawRow` have a `Debug` that prints no text.

**The encoding.** `ENCODINGS`: UTF-8, UTF-16LE, UTF-16BE, macintosh, windows-1250 to windows-1258, windows-874,
ISO-8859-2 to -8, -10, -13 to -16, KOI8-R, KOI8-U, IBM866, Shift_JIS, EUC-JP, GBK, gb18030, Big5, EUC-KR. In this order:

1. A byte order mark: its encoding, `bom` 3 or 2, `sure`.
2. Valid UTF-8: `sure` when a byte is above 0x7F or the head is `whole`. A character that the head's end cuts
   (`error_len()` is `None`) is no error unless `whole`.
3. `chardetng`, fed once, ISO-2022-JP and UTF-8 denied, no domain: not `sure`. ISO-8859-8-I is given as ISO-8859-8 (the
   same bytes); any other name that is not in `ENCODINGS` as windows-1252.

`detect` takes the byte order marks from here, so there is one table of them.

**A row.** It holds at least one byte, so an empty file has none and nothing follows a last line end. Its end is the
first of: after `\n`, `\r\n` or a lone `\r`; a cut; the end of the file. `text` is without the line end, and the row at
0 is also without the byte order mark of its own encoding. `goes_on`: it starts at a cut.

- **A line end** is a byte 0x0A or 0x0D: in every encoding here but UTF-16 neither is ever a part of another character.
  In UTF-16 it is a unit at an even offset. `\r\n` is one line end, also with a block's border inside.
- **A cut** is told by the bytes near it alone, never by where the line starts: finding that in a file with no line end
  would read all of it. At each multiple of `CUT_EVERY` (G) a line is cut when there is no line end in the `CUT_EVERY`
  bytes before G. So no row is longer than `ROW_BYTES`, a line of up to `CUT_EVERY` is never cut, and a longer one may
  be.
- **At a whole character**: the cut is at G, or at the start of the character that G is inside.
  - One byte a character: G. UTF-16: 2 back when G is between the halves of a pair.
  - UTF-8: at most 3 back, to a first byte whose length reaches past G; else G.
  - Shift_JIS, EUC-JP, GBK, gb18030, Big5, EUC-KR: a byte below 0x30 is never a part of a longer character. From the
    last one in the `SYNC_BYTES` before G the characters are stepped over by their first byte; an ASCII byte where a
    second one is wanted starts a character of its own, as the decoder has it. With no such byte in `SYNC_BYTES`, from
    their start, and of the two ways to pair the bytes the one with fewer wrong characters, the first when equal.
- `row_start` looks at G below `offset`, and at the next one too, whose cut may be up to 3 bytes before it. An offset
  inside `\r\n` belongs to the row that the line end ends. In UTF-16 an odd offset is taken as the even one before it.
- `rows_before` is `row_start(offset - 1)` again and again, so both ways cannot disagree.
- An offset past the end is the end; a sum of offsets saturates.

**The index.** `lines` is the number of line ends, and one more when the last line has none; an empty file has 0. A `\r`
that ends a block waits for the next one. `endings` tells what was seen so far.

## Tests

`crates/content/src/encodings.rs`, negative: `an_unknown_name_is_no_encoding`,
`a_character_cut_by_the_heads_end_is_no_error`, `a_character_cut_by_the_files_end_is_one`,
`bytes_that_are_not_utf_8_are_not_called_so`, `a_guess_outside_the_list_is_windows_1252`,
`a_wrong_byte_is_the_replacement_character`, `an_empty_head_is_utf_8`. Positive: `each_byte_order_mark_is_sure`,
`each_fixture_is_read_in_its_encoding` (every name of `ENCODINGS`), `cyrillic_and_japanese_are_guessed`,
`ascii_alone_is_sure_only_when_whole`.

`crates/content/src/rows.rs`, negative:

- `an_empty_file_has_no_row`, `nothing_follows_the_last_line_end`, `an_offset_past_the_end_is_the_last_row`
- `a_failed_read_is_the_callers_error`, `a_short_read_ends_the_rows_and_never_loops`
- `a_line_end_of_two_bytes_is_never_split` (`\r` as the last byte before a cut's place and before a block's border)
- `a_character_is_never_cut_in_two`: for every multi-byte encoding a line of 40 KiB of two-, three- and four-byte
  characters, shifted by 0 to 3 ASCII bytes, so each place of a character meets a cut and a border of `READ_BLOCK`
- `a_line_without_ascii_for_longer_than_the_look_back_does_not_panic` (GBK, 200 KiB)
- `a_run_of_continuation_bytes_is_cut_where_it_is`, `a_lone_half_of_a_pair_is_one_wrong_character`,
  `a_last_odd_byte_of_utf_16_is_one_wrong_character`
- `a_line_feed_inside_a_utf_16_unit_is_no_line_end` (U+0A0A, U+010A)
- `a_short_line_is_never_cut` (8 192 bytes, at every place about a cut)
- `no_row_is_longer_than_sixteen_kib`

Positive: `reads_the_three_line_ends`, `the_byte_order_mark_is_in_the_row_but_not_in_its_text`,
`a_file_with_no_line_end_is_cut_the_same_from_any_offset`, `the_end_of_two_gigabytes_is_read_with_less_than_two_mib` (a
`Bytes` that computes its 64-byte lines and adds up what is read), `the_middle_of_a_line_of_two_gigabytes_too`.
Properties (`proptest`), over valid texts in every encoding: `the_rows_joined_are_the_text`,
`rows_before_are_the_rows_from`, `the_start_of_a_row_is_the_start_of_each_of_its_bytes`; over any bytes:
`rows_touch_and_end` (each starts where the last one ended, the last ends at the size).

`crates/content/src/index.rs`, negative: `line_zero_is_nowhere`, `a_line_past_the_last_is_not_found`,
`an_offset_not_taken_yet_has_no_number`, `an_empty_file_has_no_line`, `a_line_end_across_two_blocks_counts_once`,
`a_line_longer_than_a_block_is_one_line`. Positive: `a_last_line_without_a_line_end_counts`, `tells_mixed_line_ends`,
`a_line_and_its_offset_agree` (property), `keeps_eight_bytes_a_block` (a file of line ends alone).

`bytes.rs`, negative: `a_failed_read_is_not_kept`. Positive: `small_reads_are_one`, `keeps_sixteen_blocks`.

## Checks

- `cargo nextest run -p commander-content -p commander-core`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`,
  `npm run check:crate-deps`, `npm run check:machete`, `npm run check:deny`, `npm run check:locks`

## Docs

- `docs/dependencies.md`: `encoding_rs`, `chardetng`, `memchr` with what each brings; `proptest` used by `content` too.
- `docs/testing.md`: `fixtures/viewer/encodings/`, the computed 2 GB text.

## Pre-flight

- The index is the count of line ends before each 1 MiB block, not a line start every 1 024 lines: one question reads
  one block at most, whatever the length of the lines.
- UTF-16 without a byte order mark is never guessed (01/02 calls it `Binary`); the user may choose it with
  `SetEncoding`.
- That `chardetng` 1.0.0 answers with `windows-874` and ISO-8859-8-I is to be looked up in its source in this step;
  whatever it answers outside `ENCODINGS` is windows-1252.
- `fixtures/viewer` is kept byte for byte by `.gitattributes` and `.prettierignore` since 02/02.
- No loop here can stand still: a row holds at least one byte.

## Notes from the implementation

- `LineIndex` takes nothing after a block that is not whole: a short read ends the index, so its owner stops there.
- Slow, and left so: a text of two-byte characters with no byte below 0x30 in 64 KiB. Each cut steps over the 64 KiB in
  two ways. In the review's measurement, an optimised build, 256 rows took 0.27 s forward and 0.50 s back in Shift_JIS,
  0.09 s and 0.17 s in GBK; UTF-8 took under 1 ms. It is bounded and rare; keeping the last cut in `Source` would save
  the repeats.
- When a long line's own line end stands exactly at a multiple of `CUT_EVERY`, its last row holds the line end alone: an
  empty row that goes on. Not cutting there would make a row one byte longer than `ROW_BYTES`.

## Commit

`feat(content): encodings, rows from any offset and an index of lines`
