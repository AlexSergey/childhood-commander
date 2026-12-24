//! A CSV or TSV text as rows and columns.

use std::fmt;

use commander_core::{CancelToken, TableColumn, TableSort, text_order_key};
use csv::StringRecord;

use numbers::Numbers;
use order::{KEYS_AT_ONCE, ROWS_AT_ONCE, ordered};
use records::{Records, Shared};
use separator::separator_of;

mod numbers;
mod order;
mod records;
mod separator;

#[cfg(test)]
mod tests;

/// The most rows a table has below its header; a text of more is shown as text.
pub const TABLE_ROWS: u32 = 1_000_000;

/// The most columns a table has; a text of more is shown as text.
pub const TABLE_COLUMNS: u32 = 1_000;

/// Why a text is no table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NoTable {
    /// Its records do not agree on how many columns there are, or on one alone.
    #[error("there is one column")]
    NotATable,
    /// It has more than `TABLE_ROWS`.
    #[error("it has too many rows")]
    TooManyRows,
    /// It has more than `TABLE_COLUMNS`.
    #[error("it has too many columns")]
    TooManyColumns,
    /// The reading was cancelled.
    #[error("it was cancelled")]
    Cancelled,
}

/// How many rows tell how wide a column is wished, and between what.
const MEASURED_ROWS: usize = 1_000;
const NARROWEST: usize = 4;
const WIDEST: usize = 60;

/// A CSV or TSV text read whole. The fields lie in one string with their ends beside it, not in a string each.
pub struct Table {
    /// The fields of all records, one after the other.
    fields: String,
    /// Where each field ends in `fields`.
    ends: Vec<u32>,
    /// The place in `ends` of the first field of each record.
    records: Vec<u32>,
    columns: Vec<TableColumn>,
    /// Whether the first record names the columns.
    named: bool,
    numbers: Numbers,
}

/// Prints how large it is, never a name or a cell.
impl fmt::Debug for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Table")
            .field("rows", &self.rows())
            .field("columns", &self.columns.len())
            .finish_non_exhaustive()
    }
}

impl Table {
    /// Reads `text`, whose separator is looked for unless `tabs`: then the file is a TSV. Beside `text`, it takes the
    /// text once more and four bytes a field, and, while it reads, the longest record with eight bytes a field of it;
    /// what grows meanwhile may have twice the room it needs. Once it is read, the fields and their ends are all that
    /// is kept.
    ///
    /// # Errors
    ///
    /// Why it is no table. More rows or columns than a table has end the reading.
    pub fn read(text: &str, tabs: bool, cancel: &CancelToken) -> Result<Self, NoTable> {
        let separator = if tabs { b'\t' } else { separator_of(text, cancel)? };
        let shared = Shared::default();
        let mut records = Records::of(text, separator, &shared, cancel);
        let mut read = Reading::new(text.len(), Numbers::of(separator));
        let mut record = StringRecord::new();
        while records.next(&mut record)? {
            read.take(&record)?;
        }
        read.finish()
    }

    /// The records below the header.
    #[must_use]
    pub fn rows(&self) -> u32 {
        count(self.records.len()) - u32::from(self.named)
    }

    /// The columns: as many as the longest record has fields.
    #[must_use]
    pub fn columns(&self) -> &[TableColumn] {
        &self.columns
    }

    /// The whole field; empty for a missing one.
    #[must_use]
    pub fn cell(&self, row: u32, column: u32) -> &str {
        let record = row as usize + usize::from(self.named);
        self.field(record, column as usize).unwrap_or_default()
    }

    /// The rows by a column, in the order of the file where they are equal: by value when it is numeric, as the names
    /// of a panel otherwise. The empty cells are last in both directions. `None` once cancelled.
    #[must_use]
    pub fn sorted(&self, sort: TableSort, cancel: &CancelToken) -> Option<Vec<u32>> {
        if self.columns.get(sort.column as usize).is_some_and(|column| column.numeric) {
            let keys = self.keys(sort.column, |cell| self.numbers.value(cell), cancel)?;
            return ordered(&keys, sort.descending, f64::total_cmp, cancel);
        }
        let keys = self.keys(sort.column, |cell| Some(text_order_key(cell)), cancel)?;
        ordered(&keys, sort.descending, Ord::cmp, cancel)
    }

    /// What each row is sorted by; `None` for an empty cell.
    fn keys<K>(&self, column: u32, key: impl Fn(&str) -> Option<K>, cancel: &CancelToken) -> Option<Vec<Option<K>>> {
        let mut keys = Vec::with_capacity(self.rows() as usize);
        let mut unlooked = 0;
        for row in 0..self.rows() {
            let cell = self.cell(row, column);
            unlooked += cell.len();
            if (row as usize).is_multiple_of(ROWS_AT_ONCE) || unlooked >= KEYS_AT_ONCE {
                if cancel.is_cancelled() {
                    return None;
                }
                unlooked = 0;
            }
            keys.push(if cell.is_empty() { None } else { key(cell) });
        }
        Some(keys)
    }

    fn field(&self, record: usize, column: usize) -> Option<&str> {
        let first = *self.records.get(record)? as usize;
        let end = self.records.get(record + 1).map_or(self.ends.len(), |next| *next as usize);
        let field = first.checked_add(column).filter(|field| *field < end)?;
        let from = if field == 0 { 0 } else { *self.ends.get(field - 1)? };
        self.fields.get(from as usize..*self.ends.get(field)? as usize)
    }
}

/// What is told of a column while its cells are read.
#[derive(Clone, Copy, Default)]
struct Seen {
    /// The longest of its first cells, the first record's apart.
    width: usize,
    /// Whether a cell below the first record is a number, and whether one is neither that nor empty.
    number: bool,
    other: bool,
}

/// A table under way.
struct Reading {
    fields: String,
    ends: Vec<u32>,
    records: Vec<u32>,
    seen: Vec<Seen>,
    /// Whether a field of the first record is a number: then it names nothing.
    first_has_number: bool,
    numbers: Numbers,
}

impl Reading {
    fn new(bytes: usize, numbers: Numbers) -> Self {
        Self {
            fields: String::with_capacity(bytes),
            ends: Vec::new(),
            records: Vec::new(),
            seen: Vec::new(),
            first_has_number: false,
            numbers,
        }
    }

    fn take(&mut self, record: &StringRecord) -> Result<(), NoTable> {
        // The first record may turn out to be the header, which is no row.
        if self.records.len() > TABLE_ROWS as usize {
            return Err(NoTable::TooManyRows);
        }
        if record.len() > TABLE_COLUMNS as usize {
            return Err(NoTable::TooManyColumns);
        }
        if self.seen.len() < record.len() {
            self.seen.resize(record.len(), Seen::default());
        }
        let place = self.records.len();
        self.records.push(count(self.ends.len()));
        for (field, seen) in record.iter().zip(&mut self.seen) {
            let is_number = self.numbers.is_number(field);
            if place == 0 {
                self.first_has_number |= is_number;
            } else {
                seen.number |= is_number;
                seen.other |= !is_number && !field.is_empty();
                if place <= MEASURED_ROWS {
                    seen.width = seen.width.max(width_of(field));
                }
            }
            self.fields.push_str(field);
            self.ends.push(count(self.fields.len()));
        }
        Ok(())
    }

    fn finish(self) -> Result<Table, NoTable> {
        let Self { fields, mut ends, mut records, seen, first_has_number, numbers } = self;
        if seen.len() < 2 {
            return Err(NoTable::NotATable);
        }
        let named = !first_has_number && seen.iter().any(|column| column.number);
        if records.len() - usize::from(named) > TABLE_ROWS as usize {
            return Err(NoTable::TooManyRows);
        }
        ends.shrink_to_fit();
        records.shrink_to_fit();
        let mut table = Table { fields, ends, records, columns: Vec::new(), named, numbers };
        let columns = seen.into_iter().enumerate().map(|(place, seen)| table.column(place, seen));
        table.columns = columns.collect();
        Ok(table)
    }
}

impl Table {
    /// The column at `place`, once all its cells were seen.
    fn column(&self, place: usize, seen: Seen) -> TableColumn {
        let first = self.field(0, place).unwrap_or_default();
        let name = if self.named && !first.is_empty() { first.to_owned() } else { (place + 1).to_string() };
        // Without a header the first record is a row as the others are.
        let row = if self.named { "" } else { first };
        let is_number = self.numbers.is_number(row);
        let width = seen.width.max(width_of(row)).max(width_of(&name)).clamp(NARROWEST, WIDEST);
        TableColumn {
            name,
            width: u16::try_from(width).unwrap_or(u16::MAX),
            numeric: (seen.number || is_number) && !seen.other && (is_number || row.is_empty()),
        }
    }
}

/// The characters of a cell, none counted past the widest a column is.
fn width_of(cell: &str) -> usize {
    cell.chars().take(WIDEST).count()
}

/// A count of what lies in a text of a table, which is far below 4 GB: `u32` keeps its ends small.
fn count(of: usize) -> u32 {
    u32::try_from(of).unwrap_or(u32::MAX)
}
