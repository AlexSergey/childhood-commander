# 013/05/01 — CSV as a table

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, app, ui, docs

A CSV or TSV file opens as a table: the separator and the header row are found, the columns have a width, a click on a
column's name sorts. The design: [`../00-design.md`](../00-design.md), "The view" (`TableBody`), "`commander-content`"
("CSV"), "Limits".

**After this step** F3 on `prices.csv` shows a grid; a file that is no table, or too large for one, is shown as text and
says why; `2` shows the raw text at any time.

## Consumes

- 01/02: `Bytes`, `FileKind::{Csv, Tsv}`. 01/03: `ViewerRequest`, `ViewerView { modes, mode, notes, body }`,
  `ViewerMode::Table`, the text `core.viewer.mode.table`, `Session`, its worker and mailbox, `Session.work`,
  `HUNG_VIEWERS`, `FakeContent`. 01/05: `kit.Viewer`, `logic/use-viewer.ts`.
- 03/01: `TextEncoding`, `guess_encoding`. 03/02: `ViewerRequest::Show`, `ViewerPlace`, `SetEncoding`, `VIEWER_ROWS`,
  `WINDOW_BYTES`. 03/03: `Finder::{text, marks}`, `FindView`, `FindState`, the thread `commander-viewer-find`,
  `kit.FindBar`. 03/04: `ViewerRequest::Copy`, `CopyWhat`, `COPY_LIMIT`, `core.viewer.copied`,
  `core.viewer.copy.too-large`. 03/05: `whole_text` and `NotWhole` (`viewer/reader.rs`).
- As built: `name_key` (`crates/core/src/order.rs`), `CancelToken`, `visibleRange` and `scrollToShow`
  (`app/ui/src/kit/virtual-range.ts`), `TextArg::{Count, Size, List}`.

## Files

- `Cargo.toml`, `Cargo.lock`, `crates/content/{Cargo.toml,src/lib.rs}`; `crates/content/src/table.rs`,
  `table/{separator,numbers,tests}.rs` (new).
- `crates/core/src/{order,lib,texts}.rs`, `viewer/{request,view}.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/viewer/table.rs` (new), `viewer/rows.rs` (new: the window, the search by rows and the fall back,
  which 05/02 uses too), `viewer/{session,worker,reader,find,copy}.rs`; `crates/engine/tests/it/viewer_table.rs` (new),
  `main.rs`.
- `app/tauri/tests/bindings.rs`, `app/ui/src/ipc/bindings.generated.ts` (written by its test).
- `app/ui/src/logic/{use-viewer.ts,use-table.ts (new),models.ts,index.ts}`, `kit/{contract,index}.ts`,
  `themes/modern/{table.tsx,table.css}` (new), `themes/modern/{viewer.tsx,index.ts}`, `test/plain-kit/index.tsx`,
  `test/fixtures.ts`, `locales/en.json`, their tests; `app/ui/e2e/{viewer-table.spec.ts,fixtures/tables.ts}` (new).
- Docs, below.

## Produces

### `commander-content`

`csv = { version = "=1.4.0" }` in `[workspace.dependencies]`; only `commander-content` uses it.

```rust
/// The most rows and columns of a table; more of either is shown as text.
pub const TABLE_ROWS: u32 = 1_000_000;
pub const TABLE_COLUMNS: u32 = 1_000;

/// A CSV or TSV text read whole. The fields lie in one string with their ends beside it, not in a string each.
#[derive(Debug)]
pub struct Table { /* private */ }

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NoTable {
    #[error("there is one column")] NotATable,
    #[error("it has too many rows")] TooManyRows,
    #[error("it has too many columns")] TooManyColumns,
    #[error("it was cancelled")] Cancelled,
}

impl Table {
    /// `tabs`: the file is a TSV, its separator is the tab and none is looked for.
    pub fn read(text: String, tabs: bool, cancel: &CancelToken) -> Result<Self, NoTable>;
    /// The records below the header.
    pub fn rows(&self) -> u32;
    pub fn columns(&self) -> &[TableColumn];
    /// The whole field; empty for a missing one.
    pub fn cell(&self, row: u32, column: u32) -> &str;
    /// The rows by a column; `None` once cancelled.
    pub fn sorted(&self, sort: TableSort, cancel: &CancelToken) -> Option<Vec<u32>>;
}
```

In `commander-core`, `order.rs`: `pub fn text_order_key(text: &str) -> Box<[u8]>`, which is `name_key(text,
OsStr::new(text))`: words sort in a table as names do in a panel.

**Reading.** The `csv` reader is `flexible`, with `has_headers(false)`, the quote `"` doubled, both line ends. An empty
line is no record.

- **The separator**: each of `,` `;` tab `|` reads the first 20 records; it fits when all have the same number of
  fields, at least two. Of those that fit the one with the most fields wins, then the first in that order. None fits:
  `NotATable`. A TSV of one column is `NotATable` too. No record at all: `NotATable`.
- **The header**: the first record is it when no field of it is a number and some field below one is. Without a header
  the columns are named `1`, `2`, ….
- **A record with another number of fields** is kept. `columns` has as many as the longest record; a missing cell is
  empty.
- **An unbalanced quote** is no error of the reader: the rest of the text becomes one field. Among the first 20 records
  the counts then differ, so it is `NotATable`; further down it is one long cell, cut on screen.
- **A number**: an optional sign, digits, at most one decimal point, an optional exponent. A decimal comma counts only
  where the separator is not the comma. `numeric` is true when every cell of the column that is not empty is one, and
  there is one.
- **The width** is the longest of the name and the cells of the first 1 000 rows, in characters, held to 4..=60.
- **Counted while read**: the row above `TABLE_ROWS`, or the first record with more than `TABLE_COLUMNS` fields, stops
  the reading at once. The memory is at most the text twice and four bytes a field: no cell is a `String`.

**Sorting** is stable, so equal cells keep the order of the file. A numeric column sorts by value (`f64::total_cmp`),
any other by `text_order_key`. Empty cells are last in both directions.

### The wire (`crates/core/src/viewer/`)

```rust
// request.rs, ViewerRequest
    SortTable { viewer: ViewerId, column: u32 },
// request.rs, ViewerPlace: `Row { row: u32 }`
// request.rs, CopyWhat
    Cell { row: u32, column: u32 }, Row { row: u32 },

// view.rs, ViewerBody
    Table(TableBody),

pub struct TableBody {
    pub columns: Vec<TableColumn>, pub first: u32, pub rows: Vec<TableRow>, pub total: u32,
    pub sort: Option<TableSort>,
}
pub struct TableColumn { pub name: String, pub width: u16, pub numeric: bool }
/// `row`: its number in the file, from 0, whatever the sort. `marked`: a cell of it matches the search.
pub struct TableRow { pub row: u32, pub cells: Vec<String>, pub marked: bool }
pub struct TableSort { pub column: u32, pub descending: bool }
```

`first` and `ViewerPlace::Row` are places in the order shown; `CopyWhat::{Cell, Row}` name a row by its number in the
file. On the wire: `{"kind":"sort-table","viewer":7,"column":2}`,
`{"kind":"table","columns":[…],"first":0,"rows":[…],"total":3,"sort":null}`.
**A cell sent** is cut at `min(1 024, 262 144 / columns)` characters, with `…`: one row of 1 000 columns is never above
`WINDOW_BYTES`, and a window has at least one row. A column's name is cut the same way.

### The engine

```rust
// viewer/reader.rs
/// The largest file shown as a table or a tree: the `limit` they give to `whole_text`.
pub(crate) const STRUCTURED_LIMIT: u64 = 50_000_000;

// viewer/rows.rs
/// The rows sent for `at`: `(first, count)`, at most `VIEWER_ROWS`, `before` of them above the place.
pub(crate) fn window(total: u32, at: ViewerPlace, before: u32) -> Option<(u32, u32)>;
/// The next row from `from` for which `matches`, going round the end once; `None` when none or cancelled.
pub(crate) fn find_row(total: u32, from: u32, back: bool, cancel: &CancelToken, matches: impl Fn(u32) -> bool) -> Option<u32>;
/// The mode cannot show this file: it leaves `modes`, `note` is added, the text is shown.
pub(crate) fn fall_back(session: &mut Session, mode: ViewerMode, note: Text);
```

A fall back shows `Text`, which every file has since 03/02, so there is always a mode to fall back to.

- A file of kind `Csv` or `Tsv` has the modes `[Table, Text, Hex, Info]` and opens on `Table`. The worker reads and
  parses on its own thread; until then the body is `Opening`. The reading of the file is inside `readers` as every
  read; the parsing and the sorting are outside of it and off the engine's lock, so an eject never waits for them.
- **`Session.work`** (01/03b) is a new token for each work the worker takes; `Reload` and the end of the session cancel
  it, and a result is published only while its token is not cancelled. The parsing and the sorting take it. New here:
  `SetMode` and `SetEncoding` cancel it too, under the lock as they are accepted, but never a look, which every mode
  needs.
- `window`: `Start`, `End`, `Fraction` and `Row` are answered; a `Row` past the end is the last one. `Offset` and `Line`
  are `None`, and such a `Show` changes nothing.
- `SortTable`: the first time a column is ascending, the second descending, the third in the order of the file; another
  column begins at ascending. The window goes to the first row. A column that is not there is `UnknownViewer`. Sorting
  runs on the worker with the token.
- `SetEncoding` reads the table again. `Reload` too. Both keep no sort. `Changed` and `grown` are as in "The engine".
- `Find` in the table: `Finder::text` over whole cells, in the order shown, from the row after the last match; the
  window moves to it. `FindState::Found { offset, column }` is the row's place in the order, `column` 0. A query of
  `Bytes` is answered as in the text mode.
- `Copy`: `Cell` the whole cell, not the cut one; `Row` its cells with tabs between them; `All` the file's text as in
  the text mode. A tab or a line end inside a cell becomes a space in `Row`. Above `COPY_LIMIT`: `copy.too-large`.

| It cannot be a table                 | The note                                                                            |
| ------------------------------------ | ----------------------------------------------------------------------------------- |
| the file is above `STRUCTURED_LIMIT` | `core.viewer.note.too-large`, `limit` a `TextArg::Size`                             |
| `TooManyRows`                        | `core.viewer.note.too-large`, `limit` a `TextArg::List` of `core.viewer.limit.rows` |
| `TooManyColumns`                     | the same with `core.viewer.limit.columns`                                           |
| `NotATable`                          | `core.viewer.note.not-csv`                                                          |

A failed read is `Failed` as in every mode, never a fall back.

| Key                                        | English                                                   |
| ------------------------------------------ | --------------------------------------------------------- |
| `core.viewer.note.too-large`               | Too large to show rendered (over {limit}): shown as text. |
| `core.viewer.note.not-csv`                 | Not a table: shown as text.                               |
| `core.viewer.limit.rows.one` / `.other`    | {count} row · {count} rows                                |
| `core.viewer.limit.columns.one` / `.other` | {count} column · {count} columns                          |

### The UI

```ts
// logic/models.ts
export type TableModel = {
  readonly columns: readonly {
    readonly name: string;
    readonly numeric: boolean;
    readonly sort: 'ascending' | 'descending' | null;
    readonly sortBy: () => void;
    readonly width: number;
  }[];
  /** The chosen cell; `column` null: the whole row, chosen by its number. */
  readonly cursor: { readonly at: number; readonly column: null | number };
  readonly point: (at: number, column: null | number) => void;
  readonly rowAt: (
    at: number,
  ) => null | { readonly cells: readonly string[]; readonly marked: boolean; readonly number: number };
  readonly showRows: (first: number, count: number) => void;
  readonly total: number;
};
// kit/contract.ts
export type TableProps = { readonly model: TableModel }; // ThemeKit.Table
```

- `kit.Table` draws `role="grid"` with `aria-rowcount` and `aria-colcount`; a column's name is a button in a
  `columnheader` with `aria-sort`; a numeric column is aligned to the end. The first column is the row's number in the
  file, from 1.
- **Only what is in view is in the document**, rows and columns both, by `visibleRange` over a fixed row height and the
  sum of the widths. 1 000 000 rows of 24 px are 24 million pixels, under what the web view can lay out.
- The cursor is the UI's own: the arrows, Page Up, Page Down, Home and End move it, and the window is asked for when it
  leaves the rows held. `←` from the first column chooses the whole row. `⌘C` sends `Cell` or `Row`, after `⌘A` it sends
  `All`.
- A cell is drawn as text on one line. Nothing of a file is ever written as HTML.
- Words in `ui.viewer.…`: `table` "Table of {name}", `table.row` "Row".

## Tests

`crates/content/src/table/tests.rs`, negative:

- `a_text_of_one_column_is_no_table`, `an_empty_text_is_no_table`, `records_of_different_lengths_are_no_table`
- `an_unbalanced_quote_at_the_start_is_no_table`, `an_unbalanced_quote_further_down_is_one_cell`
- `a_table_of_1001_columns_is_refused`, `a_record_of_1001_fields_after_the_first_20_is_refused`
- `a_row_above_the_limit_is_refused` (1 000 001 records of `1,2`), `a_table_of_exactly_the_limits_is_read` stands beside
  it
- `a_cancelled_read_ends`, `a_cancelled_sort_ends`
- `any_text_is_read_or_refused` (proptest over any string of up to 4 KiB of `a1.,;\t|"\n\r é`: no panic, every cell can
  be asked)

Positive: `finds_each_separator`, `the_separator_with_the_most_columns_wins`, `a_tsv_looks_for_no_separator`,
`finds_the_header_over_numbers`, `words_alone_have_no_header`, `a_quoted_field_keeps_its_separator_quote_and_line_end`,
`a_missing_cell_is_empty`, `a_decimal_comma_is_a_number_between_semicolons`, `sorts_numbers_by_value`,
`sorts_words_as_a_panel_does`, `empty_cells_are_last_both_ways`, `equal_cells_keep_the_order_of_the_file`,
`widths_are_held_between_4_and_60`.

`crates/core/src/order/tests.rs`, positive: `a_text_sorts_as_a_name`. `crates/engine/src/viewer/rows.rs`, negative:
`a_row_past_the_end_is_the_last_window`, `no_rows_give_no_window`, `a_search_goes_round_once`,
`a_cancelled_search_ends`.

`crates/engine/tests/it/viewer_table.rs`, negative:

- `a_file_above_50_mb_is_shown_as_text_and_none_of_it_is_read_whole` (`FakeContent::reads`)
- `a_text_that_is_no_table_is_shown_as_text_and_says_so` (`Table` is no longer in `modes`)
- `too_many_columns_name_the_limit`
- `a_close_while_the_table_is_read_ends_it` (`FakeContent::held`), `another_mode_drops_the_table_under_way`
- `a_column_that_is_not_there_is_refused`, `a_table_request_on_a_text_changes_nothing`
- `a_cell_and_a_row_are_cut_to_the_window` (1 000 columns of 2 000 characters: the event is at most 1 MiB of text)
- `a_row_above_the_copy_limit_is_said`

Positive: `a_csv_opens_as_a_table`, `a_window_holds_at_most_256_rows`, `sorts_three_ways_in_turn`,
`a_sort_is_kept_while_scrolling`, `finds_the_next_row_in_the_order_shown`, `copies_a_whole_cell`,
`copies_a_row_with_tabs`, `another_encoding_reads_it_again`.

`crates/core`: `sort_table_is_tagged`, `a_table_is_tagged`, `cell_and_row_are_tagged`.

UI, negative: `use-table.test.tsx` (`asks for no row it holds`, `an empty table has no cursor`), `table.test.tsx` (`a
cell with markup is drawn as text`, `draws only the columns in view`). Positive: each key, `aria-sort`, `⌘C` on a cell
and a row; both kits. `e2e/viewer-table.spec.ts`: negative, a table that falls back shows its note; positive, a click on
a name sends `sort-table`, a scroll asks `show` with `row`; a screenshot, light and dark.

## Checks

- `cargo nextest run -p commander-content -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read, then without the variable
- `npx vitest run` on the changed tests, `npm run test:e2e:ui -- viewer-table.spec.ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run lint:ts`, `npm
run lint:code`, `npm run knip`, `npm run check:machete`, `npm run check:deny`, `npm run check:locks`

## Docs

- `docs/dependencies.md`: `csv` 1.4.0 (Unlicense/MIT), used by content, and what it brings (`csv-core`).
- `docs/architecture/README.md`: the table in the viewer's part.

For 09/02's `viewer.md` (a real window): a large CSV scrolled with a trackpad both ways.

## Pre-flight

- 50 MB of text, 1 000 000 rows and 1 000 columns are counted while reading, so the memory has a bound before the file's
  end.
- The worker's body is in `catch_unwind` (01/03): a panic of a parser is `failed.unreadable`, and the text is a mode
  away.
- `viewer/rows.rs` (`window`, `find_row`, `fall_back`) and `STRUCTURED_LIMIT` are born here; 05/02 uses them.
  `Session.work` is 01/03b's.
- `Table` joins the modes of a CSV and a TSV: the tests of 03/02 that open one as text name `SetMode` now.

## Commit

`feat(content): a CSV or TSV file shown as a table`

## Notes from the implementation

Where the steps before this one had changed the contract, or a test showed a better rule:

- **`SortTable` has `asked`, `TableBody` has `answers`, `gone` and `read`**, by the rules of `TextBody`; the UI's
  numbers are one row for all modes of a file.
- **A parse and a sort look at `Session.turn`**, inside `Session.work`: another mode ends them and never the look.
  Another place leaves them, as it needs the same table.
- **A sort goes to the first row and ends the search**, whose place was one in the order before.
- **The table has a place of its own**; the text's stays. The table and its sort are kept from mode to mode and dropped
  by a reload, a changed file and another encoding.
- **The note of the fall back is beside the text alone**, and the table is offered again after a reload or in another
  encoding.
- **`⌘C` on an empty cell copies the empty text** and says so (V81), so that no older value is pasted for it. An empty
  selection of a text, and a cell or a row that is not there, copy nothing.
- **`Table::read` takes `&str`**, and a hostile record is counted while it is read, every 8 000 000 separators.
- **`TableModel`** has `all`, `label`, `said`, `moves` and `top` too, and `cursor` is `null` without a row. The keys are
  the logic's, wherever the focus is in the viewer, so both kits have them.
- **The UI puts the rows together from several windows** when one is cut at `WINDOW_BYTES`.
- Measured, release: 1 000 000 rows of 35 MB are read in 0.2 to 0.3 s and sorted in 0.6 to 0.8 s, at most 180 MB; 50 MB
  of separators in quotes take 1.1 s and 340 MB until they are refused.
