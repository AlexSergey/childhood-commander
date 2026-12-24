//! A CSV or TSV file as a table: read, parsed and sorted by the session's worker, with neither the lock nor a reader
//! held while it is parsed or sorted.

use std::fmt;
use std::sync::Arc;

use commander_content::{FileKind, Finder, NoTable, TABLE_COLUMNS, TABLE_ROWS, Table, TextEncoding};
use commander_core::{
    CancelToken, CommandError, CopyWhat, TableBody, TableColumn, TableRow, TableSort, VIEWER_LIMIT_COLUMNS,
    VIEWER_LIMIT_ROWS, VIEWER_NOTE_GROWN, VIEWER_NOTE_NOT_CSV, ViewerBody, ViewerMode, ViewerPlace, core_text,
};

use super::copy::Copied;
use super::reader::ShownBytes;
use super::rows::{
    self, CELL_CHARS, NotShown, SearchFrom, Work, above, copied, cut, is_within_limit, rows_about, search_rows,
};
use super::session::{Session, Start};
use super::text::Marker;
use super::worker::{Taken, Unread, answer, change, note};
use crate::engine::Inner;

/// The most characters of all cells of a row that are sent: one row of any table is within a window.
const ROW_CHARS: usize = 262_144;

/// What a session knows of its file as a table.
#[derive(Clone, Default)]
pub(super) struct Tabled {
    /// In the order of the rows shown; `None` until it is read.
    table: Option<Ordered>,
    /// The order asked for.
    sort: Option<TableSort>,
    /// The place of its rows and how many before it were wished for. A table has no byte place: that of the text stays
    /// as it was.
    pub(super) place: (ViewerPlace, u32),
}

/// Prints how large it is, never a name or a cell.
impl fmt::Debug for Tabled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tabled")
            .field("table", &self.table.as_ref().map(|table| &table.table))
            .field("sort", &self.sort)
            .field("place", &self.place)
            .finish()
    }
}

/// A table in an order. A clone is the same table.
#[derive(Clone)]
pub(super) struct Ordered {
    table: Arc<Table>,
    /// The rows by a column; `None` for the order of the file.
    sorted: Option<(TableSort, Arc<Vec<u32>>)>,
}

/// What the worker is to do next for the rows that are waited for.
enum Step {
    Read { encoding: TextEncoding, tabs: bool },
    Sort(Arc<Table>, TableSort),
    Show { table: Ordered, at: ViewerPlace, before: u32, marker: Option<Marker> },
}

impl Tabled {
    /// Forgets the table and its sort: what is read next may be another one. The place stays, but one in a sorted table
    /// is none in the order of the file.
    pub(super) fn forget(&mut self) {
        self.table = None;
        if self.sort.take().is_some() {
            self.place = Default::default();
        }
    }

    /// The table to search, in the order shown.
    pub(super) fn to_search(&self) -> Option<Ordered> {
        self.table.clone()
    }

    /// `what`, a whole cell, which may be empty, or the cells of a row.
    pub(super) fn text_of(&self, what: CopyWhat) -> Copied {
        let Some(table) = self.table.as_ref().map(|table| &table.table) else { return Copied::Nothing };
        match what {
            CopyWhat::Cell { row, column } if row < table.rows() && columns_of(table).contains(&column) => {
                copied(table.cell(row, column))
            }
            CopyWhat::Row { row } if row < table.rows() => row_text(table, row).map_or(Copied::TooLarge, Copied::Text),
            _ => Copied::Nothing,
        }
    }
}

/// The whole cells of a row with a tab between two, a tab or a line end in one as a space; `None` above `COPY_LIMIT`.
fn row_text(table: &Table, row: u32) -> Option<String> {
    let mut text = String::new();
    for column in columns_of(table) {
        if column > 0 {
            text.push('\t');
        }
        let mut left = table.cell(row, column);
        while let Some(at) = left.find(['\t', '\r', '\n']) {
            let (before, rest) = left.split_at(at);
            text.push_str(before);
            text.push(' ');
            left = rest.strip_prefix("\r\n").or_else(|| rest.get(1..)).unwrap_or_default();
        }
        text.push_str(left);
        if !is_within_limit(&text) {
            return None;
        }
    }
    Some(text)
}

fn columns_of(table: &Table) -> std::ops::Range<u32> {
    0..u32::try_from(table.columns().len()).unwrap_or(TABLE_COLUMNS)
}

impl Ordered {
    fn sort(&self) -> Option<TableSort> {
        self.sorted.as_ref().map(|(sort, _)| *sort)
    }

    /// The number in the file of the row at `place` in the order shown.
    fn row(&self, place: u32) -> u32 {
        self.sorted.as_ref().and_then(|(_, rows)| rows.get(place as usize).copied()).unwrap_or(place)
    }

    fn cells(&self, place: u32) -> impl Iterator<Item = &str> {
        let row = self.row(place);
        columns_of(&self.table).map(move |column| self.table.cell(row, column))
    }

    /// The place of the next row with a match from `from`, the row found last or, when nothing is found yet, the one at
    /// the place shown. `tell` is told before each row how much is behind, of `whole`.
    pub(super) fn find(
        &self,
        finder: &Finder,
        from: SearchFrom,
        back: bool,
        cancel: &CancelToken,
        mut tell: impl FnMut(u32, u32),
    ) -> Option<u32> {
        let total = self.table.rows();
        search_rows(
            total,
            from,
            back,
            cancel,
            |behind| tell(behind, total),
            |place| self.cells(place).any(|cell| finder.is_in(cell, &mut || !cancel.is_cancelled())),
        )
    }

    /// The rows about `at`: the one at the place, the rows below it and then those above, as many as a window holds.
    fn body(&self, at: ViewerPlace, before: u32, marker: Option<&Marker>) -> TableBody {
        let total = self.table.rows();
        let columns = self.table.columns();
        let limit = CELL_CHARS.min(ROW_CHARS / columns.len().max(1));
        let weight = |row: &TableRow| row.cells.iter().map(String::len).sum();
        let (top, mut rows) = rows_about(total, at, before, |place| self.sent(place, limit), weight);
        if let Some(marker) = marker {
            // The whole cells are looked through, also what is cut of them.
            let cells = (top..).take(rows.len()).map(|place| self.cells(place));
            let matches = marker.rows_with(cells);
            rows.iter_mut().zip(matches).for_each(|(row, is_match)| row.marked = is_match);
        }
        let columns = columns.iter().map(|column| TableColumn { name: cut(&column.name, limit), ..*column });
        TableBody {
            columns: columns.collect(),
            first: top,
            rows,
            total,
            sort: self.sort(),
            answers: 0,
            gone: 0,
            read: 0,
        }
    }

    fn sent(&self, place: u32, limit: usize) -> TableRow {
        let cells = self.cells(place).map(|cell| cut(cell, limit)).collect();
        TableRow { row: self.row(place), cells, marked: false }
    }
}

impl Session {
    /// Sorts the table shown by `column`, once more the other way, and then not at all; it goes to its first row,
    /// unless the user went elsewhere since. What was found is of the order before. Whether there is something to say
    /// at once. Nothing while no table is shown.
    pub(super) fn sort_table(&mut self, asked: u32, column: u32) -> Result<bool, CommandError> {
        let ViewerBody::Table(body) = &self.view.body else {
            self.heard(asked);
            return Ok(false);
        };
        if column as usize >= body.columns.len() {
            return Err(CommandError::UnknownViewer);
        }
        let had_find = self.end_find();
        self.go_to_first_row(asked);
        let sort = &mut self.file.tabled.sort;
        *sort = match *sort {
            Some(TableSort { column: sorted, descending }) if sorted == column => {
                (!descending).then_some(TableSort { column, descending: true })
            }
            _ => Some(TableSort { column, descending: false }),
        };
        Ok(had_find)
    }

    /// The rows waited for, and what is to be done for them; `None` once they are told, or none are waited for.
    fn next_step(&mut self, turn: &CancelToken) -> Option<Step> {
        if self.view.mode != ViewerMode::Table || !self.file.awaits_rows {
            return None;
        }
        let encoding = self.file.reads_as()?.encoding();
        let Tabled { table, sort, place: (at, before) } = &mut self.file.tabled;
        let Some(table) = table else {
            return Some(Step::Read { encoding, tabs: self.file.kind == Some(FileKind::Tsv) });
        };
        if let Some(sort) = sort.filter(|sort| table.sort() != Some(*sort)) {
            return Some(Step::Sort(Arc::clone(&table.table), sort));
        }
        if sort.is_none() {
            table.sorted = None;
        }
        let (table, at, before) = (table.clone(), *at, *before);
        Some(Step::Show { table, at, before, marker: self.marker(turn) })
    }

    /// Shows the rows read about `at`; others are waited for when another place was asked for since.
    fn tell_table(&mut self, mut body: TableBody, at: ViewerPlace, before: u32, finder: Option<&Arc<Finder>>) {
        self.reached(at);
        if self.file.tabled.place == (at, before) {
            self.file.awaits_rows = false;
        }
        self.search.keep_row_marks(&mut body, finder);
        (body.gone, body.read) = self.numbers_told();
        self.view.body = ViewerBody::Table(body);
    }
}

/// Shows the rows of the table that the session waits for: the file is read and parsed once, then sorted when it is to
/// be, and each is kept. Another sort ends it.
pub(super) fn show(inner: &Arc<Inner>, start: &Start, taken: &Taken, bytes: &ShownBytes) -> Result<(), Box<Unread>> {
    rows::show_by_steps((inner, start, taken), bytes, ViewerMode::Table, Session::next_step, take)
}

/// Does one step with no lock held, and gives what came of it to the session.
fn take(work: &Work<'_>, step: Step) -> Result<(), NotShown> {
    let Work { inner, start, taken, bytes, turn } = *work;
    match step {
        Step::Read { encoding, tabs } => {
            let table = Arc::new(read(work, encoding, tabs)?);
            drop(change(inner, start, taken, |session| {
                session.file.tabled.table = Some(Ordered { table, sorted: None });
                if bytes.has_grown() {
                    note(session, core_text(VIEWER_NOTE_GROWN));
                }
            }));
        }
        Step::Sort(table, sort) => {
            let rows = Arc::new(table.sorted(sort, turn).ok_or(NotShown::Left)?);
            drop(change(inner, start, taken, |session| {
                session.file.tabled.table = Some(Ordered { table, sorted: Some((sort, rows)) });
            }));
        }
        Step::Show { table, at, before, marker } => {
            let body = table.body(at, before, marker.as_ref());
            answer(inner, start, taken, |session| {
                session.tell_table(body, at, before, marker.as_ref().map(|marker| &marker.finder));
            });
        }
    }
    Ok(())
}

/// The file read whole, then parsed.
fn read(work: &Work<'_>, encoding: TextEncoding, tabs: bool) -> Result<Table, NotShown> {
    let text = rows::text_of(work, encoding)?;
    Table::read(&text, tabs, work.turn).map_err(|error| match error {
        NoTable::NotATable => NotShown::NotOne(core_text(VIEWER_NOTE_NOT_CSV)),
        NoTable::TooManyRows => above(VIEWER_LIMIT_ROWS, TABLE_ROWS),
        NoTable::TooManyColumns => above(VIEWER_LIMIT_COLUMNS, TABLE_COLUMNS),
        NoTable::Cancelled => NotShown::Left,
    })
}
