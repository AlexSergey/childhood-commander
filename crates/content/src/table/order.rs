//! The rows of a table by a column.

use std::cmp::Ordering;

use commander_core::CancelToken;

/// How many rows are read or sorted between two looks at the token.
pub(super) const ROWS_AT_ONCE: usize = 4_096;

/// How much of the cells is read for their keys between two looks at the token, but for a cell that is larger alone.
pub(super) const KEYS_AT_ONCE: usize = 4 * 1024 * 1024;

/// The rows by `keys`, one a row: equal ones keep their order, and those without a key are last in both directions.
/// `None` once cancelled.
pub(super) fn ordered<K>(
    keys: &[Option<K>],
    descending: bool,
    compare: impl Fn(&K, &K) -> Ordering,
    cancel: &CancelToken,
) -> Option<Vec<u32>> {
    let by_key = |one: &u32, other: &u32| match (&keys[*one as usize], &keys[*other as usize]) {
        (Some(one), Some(other)) if descending => compare(other, one),
        (Some(one), Some(other)) => compare(one, other),
        (one, other) => one.is_none().cmp(&other.is_none()),
    };
    let mut order: Vec<u32> = (0..).take(keys.len()).collect();
    // The sort of the standard library cannot be stopped, but it joins two sorted halves in one pass.
    let mut sorted = ROWS_AT_ONCE;
    loop {
        for rows in order.chunks_mut(sorted) {
            if cancel.is_cancelled() {
                return None;
            }
            rows.sort_by(by_key);
        }
        if sorted >= order.len() {
            return Some(order);
        }
        sorted *= 2;
    }
}
