# 013/01/02 — What a file is

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** content (new), scripts, docs

The crate `commander-content`: pure, no IO. It says what a file is by its first bytes, and by its name only among the
kinds of text. The design: [`../00-design.md`](../00-design.md), "`commander-content`", "Where the code lives"; decision
13; agent's call 6.

**After this step** nothing the user sees changes; 01/03 asks it.

## Consumes

01/01: `ContentError`.

## Files

- `crates/content/Cargo.toml`, `crates/content/src/{lib,bytes,detect}.rs` (new). Dependencies: `commander-core` alone.
- `Cargo.lock` (by cargo); `scripts/check-crate-deps.ts` (`TABLE`) and `scripts/check-crate-deps.test.ts`.
- `.commitlintrc.cjs`: the scope `content`.
- Docs, below.

## Produces

```rust
// crates/content/src/bytes.rs
/// A file's bytes by place: the engine reads through the port, a test and a phone's file from memory.
pub trait Bytes {
    fn size(&self) -> u64;
    /// At most `len` bytes from `offset`; fewer only at the end.
    fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError>;
}
impl Bytes for Vec<u8> { /* never fails */ }

// crates/content/src/detect.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind { Picture(PictureKind), Markdown, Html, Csv, Tsv, Json, Xml, Text, Drawn, Binary }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureKind { Jpeg, Png, Gif, WebP, Bmp, Svg, System }   // `System`: HEIC, AVIF, TIFF, RAW, ICNS, PSD, JPEG XL
/// How many bytes `detect` is given at most.
pub const HEAD_BYTES: u64 = 64 * 1024;
/// What the file is by its first bytes; `whole` when they are all of it. The name decides only among the kinds of text.
pub fn detect(head: &[u8], whole: bool, name: &str) -> FileKind;   // `Drawn`: PDF, audio, video, office, fonts
```

`TABLE` of the guard: `['commander-content', ['commander-core']]`. `commander-engine`'s row changes in 01/03, with its
`Cargo.toml`.

### How `detect` decides, in this order

1. **By magic bytes at the start**, whatever the name:

   | Bytes                                                                                                                                      | Kind                 |
   | ------------------------------------------------------------------------------------------------------------------------------------------ | -------------------- |
   | `FF D8 FF`                                                                                                                                 | `Jpeg`               |
   | `89 50 4E 47 0D 0A 1A 0A`                                                                                                                  | `Png`                |
   | `GIF87a`, `GIF89a`                                                                                                                         | `Gif`                |
   | `RIFF` ____ `WEBP`                                                                                                                         | `WebP`               |
   | `BM` with a header size at 14 of 12, 40, 52, 56, 64, 108 or 124                                                                            | `Bmp`                |
   | `II 2A 00`, `MM 00 2A`, `II 2B 00`, `MM 00 2B`, `IIRO`, `IIRS`, `II 55 00`, `FUJIFILMCCD-RAW`                                              | `System` (TIFF, RAW) |
   | `icns`, `8BPS`, `00 00 00 0C 4A 58 4C 20 0D 0A 87 0A`, `FF 0A` when the name ends in `.jxl`                                                | `System`             |
   | `ftyp` at 4 with the brand `heic`, `heix`, `heim`, `heis`, `hevc`, `hevx`, `mif1`, `msf1`, `avif`, `avis`, `crx `                          | `System`             |
   | `ftyp` at 4 with any other brand, `OggS`, `fLaC`, `ID3`, `caff`, `1A 45 DF A3`, `RIFF` ____ `WAVE` or `AVI `, `FORM` ____ `AIFF` or `AIFC` | `Drawn`              |
   | `%PDF-`, `{\rtf`, `D0 CF 11 E0 A1 B1 1A E1`, `OTTO`, `ttcf`, `true`, `wOFF`, `wOF2`                                                        | `Drawn`              |
   | `00 01 00 00` with the name `.ttf`; `FF FB`, `FF F3`, `FF F2` with the name `.mp3`                                                         | `Drawn`              |
   | `PK 03 04` with the name `.docx`, `.xlsx`, `.pptx`, `.odt`, `.ods`, `.odp`, `.epub`, `.pages`, `.numbers`, `.key`                          | `Drawn`              |
   | `bplist00`                                                                                                                                 | `Binary`             |

   `true` counts only with the name `.ttf`: a text may begin with the word.

2. **Text or not**: `FF FE 00 00` and `00 00 FE FF` (UTF-32, which nothing here decodes) are `Binary`; a BOM of UTF-8,
   UTF-16LE or UTF-16BE is text; else a NUL byte anywhere in the head is `Binary`. UTF-16 without a BOM is `Binary`.
3. **SVG**: a text whose first element, after a BOM, white space, the XML declaration, comments and a `DOCTYPE`, is
   `svg`. When the head ends before the first element, `whole` false and the name `.svg` say `Svg`.
4. **By the name**, without regard to case: `md`, `markdown`, `mdown`, `mkd` `Markdown`; `html`, `htm`, `xhtml` `Html`;
   `csv` `Csv`; `tsv`, `tab` `Tsv`; `json`, `geojson`, `webmanifest` `Json`; `xml`, `plist`, `xsd`, `xsl`, `xslt`,
   `rss`, `atom`, `kml`, `gpx`, `svg` (its first element is not `svg`) `Xml`.
5. **By how the text begins**, white space aside: `<?xml` `Xml`; `<!doctype html` or `<html`, in any case, `Html`.
6. Else `Text`. An empty file is a text, by its name among the kinds of text. A picture's name over text bytes is a
   text.

No index into `head` may panic: every look is `get` or `starts_with`.

## Tests

`crates/content/src/detect.rs`. `mod negative`:

- `a_picture_name_over_text_bytes_is_text`, `a_text_that_begins_with_bm_is_text`, `the_word_true_is_no_font`
- `a_nul_byte_makes_it_binary`, `utf_32_is_binary`, `utf_16_without_a_bom_is_binary`, `a_binary_property_list_is_binary`
- `an_unknown_zip_is_binary`, `a_text_name_over_binary_bytes_is_binary`
- `a_head_cut_at_every_length_never_panics` (each magic row, cut from 0 to its length)
- `an_svg_name_over_another_xml_is_xml`

`mod positive`:

- `every_magic_row_is_its_kind` (a table with a row per line above), `a_picture_is_known_under_any_name`
- `a_bom_makes_a_text_of_nul_bytes`, `every_text_name_is_its_kind`, `a_name_in_capitals_is_the_same`
- `an_svg_is_known_after_a_declaration_a_comment_and_a_doctype`, `an_svg_whose_beginning_is_cut_is_known_by_its_name`
- `a_page_without_a_name_is_known_by_its_beginning`, `an_empty_file_is_a_text_of_its_name`

`detect.rs` also holds a property test (`proptest`, a workspace development dependency already):
`any_bytes_under_any_name_have_a_kind`.

`crates/content/src/bytes.rs`: negative `a_place_past_the_end_gives_nothing`; positive `a_part_in_memory_is_given`.

`scripts/check-crate-deps.test.ts`: negative `refuses commander-content depending on commander-engine`.

## Checks

- `cargo nextest run -p commander-content --locked`; `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo fmt --all --check`; `npm run check:crate-deps`; `npm run test:scripts`; `npm run check:machete`
- `npm run check:deny`; `npm run check:locks`

## Docs

- `docs/architecture/README.md`, "Crates": the row `commander-content` ("what a file is by its bytes; pure, no IO") with
  its one edge, and the graph.
- `docs/dependencies.md`: `proptest` gains content.
- `docs/quality.md`, "Layer 4": the scope `content` in the list.

## Pre-flight

- `commander-content` does no IO and depends on `commander-core` alone, `proptest` in its tests.
- UTF-16 without a byte order mark and UTF-32 are `Binary` here, so no later step promises to decode them unasked.
- A text is never taken for another kind because it begins with a few matching letters (ruling V33, it narrows the
  table above): a signature of up to four printable characters (`IIRO`, `IIRS`, `icns`, `8BPS`, `BM`, `ftyp` at 4,
  `OggS`, `fLaC`, `ID3`, `caff`, `OTTO`, `ttcf`, `true`, `wOFF`, `wOF2`) counts only with a NUL byte in the first 16
  bytes of the head. The longer ones count as the table says.
- The commit's own scope is new: `.commitlintrc.cjs` is staged with it, or the hook refuses the message.

## Commit

`feat(content): what a file is, by its first bytes`
