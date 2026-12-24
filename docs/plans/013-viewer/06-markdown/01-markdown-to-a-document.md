# 013/06/01 — Markdown to a document

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, markdown, scripts, docs

The crate `commander-markdown` turns a Markdown text into the core's typed `Document`; `read_address` in the core tells
what an address written in a file means. Both are pure. The design: [`../00-design.md`](../00-design.md), "The document
of Markdown", "An address in a file", "`commander-markdown` and `commander-html`", "Limits".

**After this step** nothing is seen yet; both are proved by goldens, tables and property tests.

## Consumes

- As built: the workspace's lints, `TABLE` of `scripts/check-crate-deps.ts` with its test, `ts-rs`'s derives as in
  `crates/core/src/breakdown.rs`, the way goldens are written again (`UPDATE_GOLDEN=1`).
- 01/02: the row of `commander-content` in the crate table and in the architecture, as the model of a new crate's row.

## Files

- `Cargo.toml`, `Cargo.lock`; `crates/markdown/{Cargo.toml,src/lib.rs}` (new),
  `src/{builder,html,front_matter,anchors,limits}.rs`, `src/tests.rs`; `crates/markdown/tests/it/{main,golden}.rs`
  (new).
- `crates/core/src/{lib,viewer}.rs`, `viewer/document.rs` (new), `address.rs`, `address/tests.rs` (new).
- `fixtures/viewer/markdown/{every-construct.md,every-construct.json}` (new; kept byte for byte by
  `.prettierignore` and `.gitattributes` since 02/02).
- `scripts/check-crate-deps.ts`, `scripts/check-crate-deps.test.ts`; `.commitlintrc.cjs`: the scope `markdown`. Docs,
  below.

## Produces

### The core

`viewer/document.rs`, public from the crate's root, each type with `Clone, Debug, PartialEq, Eq, Serialize, TS`, the
enums tagged `kind`, kebab-case:

```rust
pub struct Document { pub front_matter: Vec<[String; 2]>, pub blocks: Vec<Block>, pub outline: Vec<OutlineItem>, pub cut: bool }
/// A heading: its level, its text without styles, and the place of its block among `Document.blocks`: a heading inside a quote
/// or a list has the place of that block.
pub struct OutlineItem { pub level: u8, pub text: String, pub block: u32 }
pub enum Block {
    Heading { level: u8, inlines: Vec<Inline>, anchor: String },
    Paragraph { inlines: Vec<Inline> },
    Quote { blocks: Vec<Block> },
    List { start: Option<u64>, items: Vec<ListItem> },
    Code { language: Option<String>, text: String },
    Table { align: Vec<Align>, head: Vec<Vec<Inline>>, rows: Vec<Vec<Vec<Inline>>> },
    Footnote { label: String, blocks: Vec<Block> },
    Details { summary: Vec<Inline>, blocks: Vec<Block> },
    Rule,
}
pub struct ListItem { pub task: Option<bool>, pub blocks: Vec<Block> }
pub enum Align { None, Left, Centre, Right }
pub enum Inline {
    Text { text: String }, Code { text: String }, Break,
    Styled { style: InlineStyle, inlines: Vec<Inline> },
    /// `here`: the anchor of a link into this very document; the engine sets it (06/02).
    Link { link: u32, here: Option<String>, inlines: Vec<Inline> },
    Image { address: Option<String>, alt: String },
    FootnoteRef { label: String },
}
pub enum InlineStyle { Strong, Emphasis, Strikethrough, Sub, Sup, Key }
```

`start` is `#[ts(type = "number | null")]`.

`address.rs`:

```rust
/// What an address written in a shown file means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    /// This very page, at `fragment` (empty: its top).
    Here { fragment: String },
    /// A file of the root; `path` is relative to the root, made of plain names.
    Inside { path: PathBuf, fragment: Option<String> },
    /// `http`, `https` or `mailto`, as it is written.
    Web { address: String },
    Refused,
}
/// The longest address that is read; a longer one is `Refused`.
pub const ADDRESS_LENGTH: usize = 2_048;
/// Pure. `page`: the file shown, relative to its root.
pub fn read_address(page: &Path, text: &str) -> Address;
/// Whether the browser may be given `text`: what `read_address` calls `Web`. The adapter of `Desktop` asks it again.
pub fn is_web_address(text: &str) -> bool;
```

`read_address`, in this order; the first that fits decides:

| #   | The text, white space at its ends removed                                                                                                                                                        | Answer                        |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------- |
| 1   | longer than `ADDRESS_LENGTH` bytes                                                                                                                                                               | `Refused`                     |
| 2   | a control character, a line or paragraph separator, or a character that turns the direction of the text (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069)                             | `Refused`                     |
| 3   | empty                                                                                                                                                                                            | `Here` with an empty fragment |
| 4   | a backslash anywhere before `?` and `#`                                                                                                                                                          | `Refused`                     |
| 5   | begins with `#`                                                                                                                                                                                  | `Here`, the rest decoded      |
| 6   | begins with `/` (so `//host` too)                                                                                                                                                                | `Refused`                     |
| 7   | a scheme (`[A-Za-z][A-Za-z0-9+.-]*:`), any case: `http` or `https` with `//`, a host that is not empty and no `@` before the path; `mailto` with something after it and no `%0a`, `%0d` or `%00` in it, its headers too, in any case                            | `Web`                         |
| 8   | any other scheme (`file`, `javascript`, `data`, `view`, …), or one of these that fails 7                                                                                                               | `Refused`                     |
| 9   | a path: `?` and what follows it dropped, the fragment taken off and decoded; the path split at `/`, each part decoded **once**, then `.` dropped and `..` taking off a part of the page's folder | `Inside`                      |

In 9 it is `Refused` when an escape of the path is broken or does not decode to UTF-8, a decoded part holds `/`, a
backslash, a NUL or another control character, `..` would leave the root, or nothing is left. `%2e%2e` is `..`, so it is
folded like it; `%252e` is the name `%2e`. A user's name in a web address (`https://bank.example@other.example`) is
refused, as it is there to mislead.

The path is a wish, not a check: who opens the file still resolves it and refuses a link that leads out (06/03, the
channel).

### `commander-markdown`

`pulldown-cmark = { version = "=0.13.6", default-features = false }` in `[workspace.dependencies]`. The crate depends on
`commander-core` and it; its tests on `proptest`, `serde_json` and `commander-testing`. `#![forbid(unsafe_code)]`.

```rust
/// The largest Markdown file shown as a document, in bytes; `read_markdown` is given no more (06/02 looks at it).
pub const MARKDOWN_LIMIT: u64 = 8 * 1024 * 1024;
pub const MARKDOWN_BLOCKS: usize = 20_000;
pub const MARKDOWN_INLINES: usize = 200_000;
pub const MARKDOWN_DEPTH: usize = 32;

/// The addresses of links and images stay as written, by their number; the engine reads them with `read_address`.
#[derive(Debug, PartialEq, Eq)]
pub struct Read { pub document: Document, pub links: Vec<String>, pub images: Vec<String> }
pub fn read_markdown(text: &str) -> Read;
```

- `Inline::Image.address` holds the number of the image as text, `Inline::Link.here` is `None`.
- On: tables, footnotes, strikethrough, task lists, front matter between `---`.
- **One loop over the parser's events with a stack of our own.** A tight list item's text comes without a paragraph: it
  is put in one. A soft line end is a space, a hard one `Break`. Texts next to each other are joined.
- **Raw HTML**: a small reader of single tags. `br` is `Break`; `sub`, `sup`, `kbd` are styles; `details` and `summary`
  make a `Details`, whose blocks go on until `</details>` or the end of the block it stands in. A comment is dropped.
  Any other tag is text, as it is written, its attributes too.
- **Front matter**: each line `key: value` is a pair, quotes around the value taken off; a line that is none is added to
  the value above it. At most 100 pairs, more set `cut`. `---` or `...` ends it. A heading (`#`) after an empty line
  tells that it is a document between two rules, which stays a text; it is a comment when a pair follows it at once and
  no line of plain words stands between it and the end.
- **An anchor** is the heading's text in lower case, spaces as `-`, only letters with their marks, digits, `-` and `_`
  kept, composed (NFC), as the engine makes a link's `here`; the second of a name gets `-1`.

| Limit                                                                                                             | What happens above it                                                           |
| ----------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| `MARKDOWN_BLOCKS`: blocks, list items and table rows                                                              | the reading stops, what is open is closed, `cut`                                |
| `MARKDOWN_INLINES`: inlines, a table's empty cells counted                                                        | the same                                                                        |
| `MARKDOWN_DEPTH`: quotes, lists, details, footnotes, styles and links one in another                              | a deeper one is not made, its content goes on in the deepest that is; not `cut` |

A paragraph of many marks has no limit of its own: 0.13.4 took the square of them, 0.13.6 does not (the plan's
conclusions), and a limit cut ordinary tables, change logs and code (V83).

**To be measured in this step**, with 0.13.6 in release, by an `#[ignore]`d test with a reason: a file of
`MARKDOWN_LIMIT` bytes made of paragraphs of marks, of `[`, of `<`, of back quotes and of nested quotes. The times go to
the plan's conclusions. When one takes more than 2 s, `MARKDOWN_LIMIT` is lowered to the MiB that stays under it, here
and in the design's table of limits; a larger file is shown as text (06/02).

`TABLE`: `['commander-markdown', ['commander-core']]`.

## Tests

`crates/core/src/address/tests.rs`, negative, each a table of texts:

- `another_scheme_is_refused`: `javascript:alert(1)`, `JaVaScRiPt:x`, `java\tscript:x`, `file:///etc/passwd`,
  `data:text/html,x`, `view://localhost/x`, `ftp://h/x`, `blob:x`, `x-apple.systempreferences:`, `tel:1`
- `a_host_without_a_scheme_is_refused`: `//host/x`, `\\host\x`, `/\host`
- `an_absolute_path_is_refused`: `/etc/passwd`, `/`
- `a_path_that_leaves_the_root_is_refused`: `../x`, `a/../../x`, `%2e%2e/x`, `.%2E/x`, `..%2fx`, `a%2f..%2f..%2fx`
- `a_broken_escape_is_refused`: `%`, `%4`, `%zz`, `%ff`, `%00`, `a%0ab`, `a%5cb`
- `a_web_address_that_misleads_is_refused`: `https://bank.example@other.example/`, `https://`, `http:x`,
  `https://a\u{202e}b`
- `an_address_that_is_too_long_is_refused`, `mailto_with_nothing_is_refused`
- `an_escape_is_decoded_once` (`%252e%252e/x` is a folder named `%2e%2e`)
- `any_text_stays_inside_or_is_refused` (proptest: the path of `Inside` has only plain parts)

Positive: `a_file_beside_the_page`, `a_file_above_the_page_and_below_the_root` (`../x.md` from `docs/a.md`),
`a_name_with_spaces_and_accents`, `a_fragment_alone_is_here`, `a_fragment_after_a_file`, `a_query_is_dropped`,
`web_addresses_as_they_are_written` (any case of the scheme, a host in Cyrillic),
`is_web_address_agrees_with_read_address` (proptest).

`crates/markdown/src/tests.rs`, negative:

- `ten_thousand_nested_quotes_are_32_deep`, `ten_thousand_nested_styles_are_32_deep`, `lists_in_lists_are_32_deep`
- `block_20001_cuts_the_document`, `a_table_of_empty_cells_cuts_at_the_inlines`
- `ordinary_text_of_many_marks_comes_whole`: a table of 1 300 rows with two bold cells, a list of 2 500 lines, a fence
  of 3 000 lines of comments
- `a_script_is_text`: `<script>x</script>`, `<img src=x onerror=y>`, `<a href="javascript:x">` come back as `Text`, no
  `Link`, no `Image`
- `details_left_open_end_with_the_text`, `an_end_tag_without_its_start_is_dropped`
- `front_matter_that_is_not_closed_is_text`, `pair_101_is_dropped_and_cuts`
- `any_text_is_read` (proptest over any string and over the marks of Markdown: no panic, depth at most 32, every `link`
  and image number below the length of its list, every `OutlineItem.block` below that of `blocks`)
- `the_deepest_document_is_written_and_dropped` (`serde_json` writes it)

Positive: `a_tight_item_has_a_paragraph`, `headings_with_one_text_have_their_own_anchors`,
`a_heading_in_a_quote_is_in_the_outline`, `a_reference_link_has_its_address`, `an_empty_text_is_an_empty_document`.

`crates/markdown/tests/it/golden.rs`, positive: `every_construct_is_as_the_golden` (`every-construct.md`: each variant
of `Block`, `Inline`, `InlineStyle` and `Align` at least once, which the test counts).

`crates/core`: `a_document_is_tagged` (one of each variant). `scripts/check-crate-deps.test.ts`: `commander-markdown`
may not depend on the engine.

## Checks

- `cargo nextest run -p commander-core -p commander-markdown`, `UPDATE_GOLDEN=1` once for the new golden, its text read
- `npm run test:scripts`, `npm run check:crate-deps`, `npm run check:machete`, `npm run check:deny`, `npm run
check:locks`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/dependencies.md`: `pulldown-cmark` 0.13.6 (MIT), no default features, and what it brings (`bitflags`, `memchr`,
  `unicase`).
- `docs/architecture/README.md`: the crate's row and its line in the picture of the crates.
- `../00-design.md`: `MARKDOWN_LIMIT`, when the measure lowers it. `docs/testing.md`: the golden,
  `fixtures/viewer/markdown/`.

## Pre-flight

- Nothing can stop a call of the parser, so its input has the bound: `MARKDOWN_LIMIT` bytes, `MARKDOWN_NESTING`
  steps.
- Raw HTML makes no element but the seven tags named; everything else is text. There is no variant that holds markup.
- `read_address` is the one reader of addresses: 06/03 and 07/02 follow by it, 07/01 rewrites by it. It opens nothing.
- The commit's own scope is new: `.commitlintrc.cjs` is staged with it, or the hook refuses the message.

## Commit

`feat(markdown): a Markdown text read into a typed document`

## Notes from the implementation

- **`DocumentItem`, not `ListItem`**: the core and the wire have a `ListItem` of a module's view.
- **`Debug` by hand** on every type that holds a text or an address, `Read` and `Address` too (V35, V36).
- **`MARKDOWN_NESTING`** is new, 50 million: the parser goes through every open quote and list at every line. The
  measures and the other two slow kinds, front matter and a lone `\r`, are in [the plan's conclusions](./readme.md).
- **Front matter** is ours: at the start of the file alone, its first line a pair, indented lines and those of `-` or
  `#` added to the value above. Lines between two rules stay text.
- **HTML**: `details` in a line ends the paragraph before it and goes on after that paragraph, up to its own end. A
  tag that can make no node where it stands (`summary` outside `details`, `details` in a heading) is text. A comment
  without an end is text, as it would hide the rest.
- The words of an image are plain text; a link in a link is its text; an address of mail gets `mailto:`; a paragraph of
  a comment alone is not made; a heading without words is not in the outline; the language ends at a comma too.
- `commander-testing` is not used by the tests, so it is no dependency.
- **`read_address`**: what the table left open is in the design, "An address in a file".
- The measure by hand, when the parser is updated: `cargo nextest run --release -p commander-markdown --run-ignored only
  --no-capture`. Its files are in four tests, each a process of its own: one that reads them all grows to 5 GB, though
  no file takes over 0.6 GB.
