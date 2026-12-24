//! What parts the cells of a table.

use commander_core::CancelToken;
use csv::StringRecord;

use super::NoTable;
use super::records::{Records, Shared};

/// What may be it, the likelier first.
const SEPARATORS: [u8; 4] = *b",;\t|";

/// How many records must agree.
const LOOKED_AT: usize = 20;

/// The separator by which the first records have as many fields each, and the most of them.
pub(super) fn separator_of(text: &str, cancel: &CancelToken) -> Result<u8, NoTable> {
    let mut best = None;
    for separator in SEPARATORS {
        let fields = fields_by(text, separator, cancel)?;
        if fields > best.map_or(1, |(_, most)| most) {
            best = Some((separator, fields));
        }
    }
    best.map(|(separator, _)| separator).ok_or(NoTable::NotATable)
}

/// How many fields each of the first records has; 0 when they differ or when there is none.
fn fields_by(text: &str, separator: u8, cancel: &CancelToken) -> Result<usize, NoTable> {
    let shared = Shared::default();
    let mut records = Records::of(text, separator, &shared, cancel);
    let mut record = StringRecord::new();
    let mut fields = 0;
    for read in 0..LOOKED_AT {
        if !records.next(&mut record)? {
            break;
        }
        if read > 0 && record.len() != fields {
            return Ok(0);
        }
        fields = record.len();
    }
    Ok(fields)
}
