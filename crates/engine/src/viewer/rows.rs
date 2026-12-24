//! What a table and a tree share: the steps their file is read and shown by, the window of rows known by their number,
//! the search through them, and the way back to the text for a file that is none.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use commander_content::TextEncoding;
use commander_core::{
    ByteSize, CancelToken, ContentError, CoreKey, Text, TextArg, VIEWER_NOTE_TOO_LARGE, VIEWER_ROWS, ViewerMode,
    ViewerPlace, WINDOW_BYTES, core_text,
};

use super::copy::{COPY_LIMIT, Copied};
use super::reader::{NotWhole, STRUCTURED_LIMIT, ShownBytes, whole_text};
use super::session::{Session, Start};
use super::worker::{Taken, Unread, answer, change};
use crate::engine::Inner;

/// From this part of the rows on, `Fraction` is the last one.
const WHOLE: u16 = 10_000;

/// The most characters of a cell, a name or a value that are sent.
pub(super) const CELL_CHARS: usize = 1_024;

/// Why a file is not shown in the mode of its kind.
pub(super) enum NotShown {
    /// Something else is asked for, which has begun its own work.
    Left,
    /// It is of no such kind, and why.
    NotOne(Text),
    Failed(ContentError),
}

/// What the worker does a step with.
pub(super) struct Work<'a> {
    pub(super) inner: &'a Inner,
    pub(super) start: &'a Start,
    pub(super) taken: &'a Taken,
    pub(super) bytes: &'a ShownBytes,
    pub(super) turn: &'a CancelToken,
}

/// Shows the rows that the session waits for in `mode`, if it waits for some: `next` tells the next step under the
/// lock, `take` does it with no lock held, until none is left. A file that is not of the mode is shown as text. Another
/// mode, another encoding and the end of the work end it, and nothing of it is told then; another place does not, for
/// it needs the same file.
pub(super) fn show_by_steps<S>(
    (inner, start, taken): (&Arc<Inner>, &Start, &Taken),
    bytes: &ShownBytes,
    mode: ViewerMode,
    next: impl Fn(&mut Session, &CancelToken) -> Option<S>,
    take: impl Fn(&Work<'_>, S) -> Result<(), NotShown>,
) -> Result<(), Box<Unread>> {
    let mut turn = None;
    drop(change(inner, start, &taken.for_mode(None), |session| {
        if session.view.mode == mode && session.file.awaits_rows {
            turn = Some(session.new_turn());
        }
    }));
    let Some(turn) = turn else { return Ok(()) };
    let taken = taken.for_turn(mode, turn.clone());
    let bytes = bytes.until(&turn);
    let work = Work { inner, start, taken: &taken, bytes: &bytes, turn: &turn };
    loop {
        let mut step = None;
        drop(change(inner, start, &taken, |session| step = next(session, &turn)));
        let Some(step) = step else { return Ok(()) };
        // A panic of the disk's adapter or of the parser is a failed read.
        let done = catch_unwind(AssertUnwindSafe(|| take(&work, step)));
        match done.unwrap_or(Err(NotShown::Failed(ContentError::Failed))) {
            Ok(()) => {}
            Err(NotShown::Left) => return Ok(()),
            Err(NotShown::NotOne(why)) => {
                answer(inner, start, &taken, |session| fall_back(session, mode, why));
                return Ok(());
            }
            Err(NotShown::Failed(error)) => return Err(Unread::boxed(taken, error)),
        }
    }
}

/// The text of the file read whole, each block inside `readers`.
pub(super) fn text_of(work: &Work<'_>, encoding: TextEncoding) -> Result<String, NotShown> {
    whole_text(work.bytes, encoding, STRUCTURED_LIMIT, work.turn).map_err(|error| match error {
        NotWhole::TooLarge => NotShown::NotOne(too_large(TextArg::Size(ByteSize::new(STRUCTURED_LIMIT)))),
        NotWhole::Cancelled => NotShown::Left,
        NotWhole::Content(error) => NotShown::Failed(error),
    })
}

/// The file has more than `count` of what `limit` names.
pub(super) fn above(limit: CoreKey, count: u32) -> NotShown {
    let limit = core_text(limit).with("count", TextArg::Count(count.into()));
    NotShown::NotOne(too_large(TextArg::List(vec![limit])))
}

/// The note of a file above `limit`.
pub(super) fn too_large(limit: TextArg) -> Text {
    core_text(VIEWER_NOTE_TOO_LARGE).with("limit", limit)
}

/// `text` of the file, to be copied: a text that is there is copied also when it is empty.
pub(super) fn copied(text: &str) -> Copied {
    if is_within_limit(text) { Copied::Text(text.to_owned()) } else { Copied::TooLarge }
}

pub(super) fn is_within_limit(text: &str) -> bool {
    u64::try_from(text.len()).is_ok_and(|len| len <= COPY_LIMIT)
}

/// `text`, or as much of it as makes `limit` characters with the `…` after it.
pub(super) fn cut(text: &str, limit: usize) -> String {
    if text.char_indices().nth(limit).is_none() {
        return text.to_owned();
    }
    let end = text.char_indices().nth(limit.saturating_sub(1)).map_or(0, |(at, _)| at);
    format!("{}…", text.get(..end).unwrap_or_default())
}

/// The row of `total` that `at` names, the last one past the end. `None` when there is none, and for a place that only
/// a text or bytes have.
pub(crate) fn row_at(total: u32, at: ViewerPlace) -> Option<u32> {
    let last = total.checked_sub(1)?;
    match at {
        ViewerPlace::Start => Some(0),
        ViewerPlace::Row { row } => Some(row.min(last)),
        ViewerPlace::Fraction { of } if of < WHOLE => {
            u32::try_from(u64::from(total) * u64::from(of) / u64::from(WHOLE)).ok()
        }
        ViewerPlace::End | ViewerPlace::Fraction { .. } => Some(last),
        ViewerPlace::Offset { .. } | ViewerPlace::Line { .. } => None,
    }
}

/// The rows sent for `at`: `(first, count)`, at most `VIEWER_ROWS`, `before` of them above the place. At the end more
/// rows above take the room that is left.
pub(crate) fn window(total: u32, at: ViewerPlace, before: u32) -> Option<(u32, u32)> {
    let row = row_at(total, at)?;
    let above = row.saturating_sub(before.min(VIEWER_ROWS - 1));
    let first = above.min(total.saturating_sub(VIEWER_ROWS));
    Some((first, VIEWER_ROWS.min(total - first)))
}

/// The rows about `at` and the place of the first: the one at the place, the rows below it and then those above, as many
/// as a window holds. `sent` gives the one at a place, `weight` the bytes of its texts.
pub(super) fn rows_about<R>(
    total: u32,
    at: ViewerPlace,
    before: u32,
    sent: impl Fn(u32) -> R,
    weight: impl Fn(&R) -> usize,
) -> (u32, Vec<R>) {
    let (first, count) = window(total, at, before).unwrap_or_default();
    let anchor = row_at(total, at).unwrap_or_default();
    let mut rows = VecDeque::new();
    let mut bytes = 0;
    let mut has_room = |row: &R| {
        let is_first = bytes == 0;
        bytes += weight(row).max(1);
        is_first || bytes <= WINDOW_BYTES
    };
    for place in anchor..first.saturating_add(count) {
        let row = sent(place);
        if !has_room(&row) {
            break;
        }
        rows.push_back(row);
    }
    let mut top = anchor;
    for place in (first..anchor).rev() {
        let row = sent(place);
        if !has_room(&row) {
            break;
        }
        rows.push_front(row);
        top = place;
    }
    (top, Vec::from(rows))
}

/// Where a search among rows begins.
#[derive(Clone, Copy)]
pub(super) enum SearchFrom {
    /// At the row at a place.
    Place(ViewerPlace),
    /// After the row found last, in the way of the search.
    Found(u32),
}

/// The next row of `total` for which `matches`, as `find_row`. `tell` is told before each row how many are behind.
pub(super) fn search_rows(
    total: u32,
    from: SearchFrom,
    back: bool,
    cancel: &CancelToken,
    tell: impl FnMut(u32),
    matches: impl Fn(u32) -> bool,
) -> Option<u32> {
    let last = total.checked_sub(1)?;
    let next = |row: u32| if row >= last { 0 } else { row + 1 };
    let previous = |row: u32| row.checked_sub(1).unwrap_or(last);
    let from = match from {
        SearchFrom::Found(row) if !back => next(row),
        SearchFrom::Place(at) if !back => row_at(total, at)?,
        SearchFrom::Found(row) => previous(row),
        SearchFrom::Place(at) => previous(row_at(total, at)?),
    };
    let told = RefCell::new((0, tell));
    find_row(total, from, back, cancel, |row| {
        let (behind, tell) = &mut *told.borrow_mut();
        tell(*behind);
        *behind += 1;
        matches(row)
    })
}

/// The next row from `from` for which `matches`, going round the end once; `None` when none or cancelled.
pub(crate) fn find_row(
    total: u32,
    from: u32,
    back: bool,
    cancel: &CancelToken,
    matches: impl Fn(u32) -> bool,
) -> Option<u32> {
    let from = from.min(total.checked_sub(1)?);
    let way: Box<dyn Iterator<Item = u32>> = if back {
        Box::new((0..=from).rev().chain((from + 1..total).rev()))
    } else {
        Box::new((from..total).chain(0..from))
    };
    way.take_while(|_| !cancel.is_cancelled()).find(|row| matches(*row)).filter(|_| !cancel.is_cancelled())
}

/// The mode cannot show this file: it leaves `modes`, `note` is said beside the text, which is shown in its place.
pub(crate) fn fall_back(session: &mut Session, mode: ViewerMode, note: Text) {
    session.view.modes.retain(|offered| *offered != mode);
    session.file.body_notes.push((ViewerMode::Text, note));
    let is_shown = session.view.mode == mode;
    if is_shown {
        session.show_mode(ViewerMode::Text);
    }
    session.file.refuse(mode, !is_shown);
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn row(row: u32) -> ViewerPlace {
        ViewerPlace::Row { row }
    }

    /// The rows asked about, in turn, when none matches.
    fn way(total: u32, from: u32, back: bool) -> Vec<u32> {
        let asked = RefCell::new(Vec::new());
        let found = find_row(total, from, back, &CancelToken::new(), |row| {
            asked.borrow_mut().push(row);
            false
        });
        assert_eq!(found, None);
        asked.into_inner()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_row_past_the_end_is_the_last_window() {
            for at in [row(1_000), row(u32::MAX), ViewerPlace::End, ViewerPlace::Fraction { of: 10_000 }] {
                assert_eq!(window(1_000, at, 0), Some((744, 256)), "{at:?}");
                assert_eq!(window(3, at, 96), Some((0, 3)), "{at:?}");
            }
            assert_eq!(window(1_000, ViewerPlace::Fraction { of: u16::MAX }, 0), Some((744, 256)));
        }

        #[test]
        fn no_rows_give_no_window() {
            for at in [ViewerPlace::Start, ViewerPlace::End, row(0), ViewerPlace::Fraction { of: 5_000 }] {
                assert_eq!(window(0, at, 0), None, "{at:?}");
            }
            assert_eq!(find_row(0, 0, false, &CancelToken::new(), |_| true), None);
        }

        #[test]
        fn a_place_of_a_text_gives_no_window() {
            for at in [ViewerPlace::Offset { offset: 1 }, ViewerPlace::Line { line: 1 }] {
                assert_eq!(window(10, at, 0), None, "{at:?}");
            }
        }

        #[test]
        fn a_search_goes_round_once() {
            assert_eq!(way(5, 2, false), [2, 3, 4, 0, 1]);
            assert_eq!(way(5, 2, true), [2, 1, 0, 4, 3]);
            assert_eq!(way(5, 9, true), [4, 3, 2, 1, 0]);
        }

        #[test]
        fn a_cancelled_search_ends() {
            let cancel = CancelToken::new();
            let found = find_row(5, 0, false, &cancel, |row| {
                assert_eq!(row, 0, "nothing is asked about after the cancel");
                cancel.cancel();
                true
            });

            assert_eq!(found, None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_rows_before_are_above_the_place() {
            assert_eq!(window(1_000, row(500), 96), Some((404, 256)));
            assert_eq!(window(1_000, row(50), 96), Some((0, 256)));
            assert_eq!(window(1_000, row(500), 5_000), Some((245, 256)), "the row itself is among them");
            assert_eq!(window(1_000, ViewerPlace::Fraction { of: 5_000 }, 0), Some((500, 256)));
        }

        #[test]
        fn finds_the_next_row_and_the_one_before() {
            let matches = |row: u32| row == 1 || row == 4;
            let find = |from, back| find_row(6, from, back, &CancelToken::new(), matches);

            assert_eq!((find(2, false), find(5, false)), (Some(4), Some(1)));
            assert_eq!((find(3, true), find(0, true)), (Some(1), Some(4)));
        }
    }
}
