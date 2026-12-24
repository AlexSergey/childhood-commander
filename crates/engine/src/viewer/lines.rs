//! The lines of a text shown: a thread of its own reads the file once, from its start to its end, and counts them. It
//! tells the session's worker once the rows shown have numbers, and once all is counted.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use commander_content::{Bytes, INDEX_BLOCK, LineIndex, TextEncoding};
use commander_core::{CancelToken, ContentError, LineEndings, ViewerPlace};

use super::reader::ShownBytes;
use super::session::{Held, Mailbox, Work};
use crate::engine::Inner;

/// The name of the thread that counts, at most one a session.
const THREAD_NAME: &str = "commander-viewer-index";

/// What is counted of the text of a session, and what its thread takes its work from. A clone is the same. Its lock is
/// held for a moment and never with another taken under it, so it may be taken under the state's.
#[derive(Clone, Default)]
pub(super) struct Lines(Arc<Slot>);

#[derive(Default)]
struct Slot {
    counting: Mutex<Counting>,
    changed: Condvar,
}

#[derive(Default)]
struct Counting {
    /// The count of the file and the encoding shown; `None` until the text was shown, and once either is another one.
    run: Option<Run>,
    /// What waits for the thread.
    job: Option<Job>,
    has_thread: bool,
    /// Whether rows are read that the user waits for: no block is begun meanwhile.
    rows_first: bool,
    /// The worker is told once this byte is reached: the end of rows that were shown without numbers.
    wanted_end: Option<u64>,
    /// The worker is told once this line is counted.
    wanted_line: Option<u64>,
    closed: bool,
}

/// One count of a file, from its start.
struct Run {
    cancel: CancelToken,
    /// Under a lock of its own, never taken under another one: a block is counted, and one is read for a question, with
    /// it.
    index: Arc<Mutex<LineIndex>>,
    seen: Seen,
    end: Option<End>,
}

/// What the index says after each block.
#[derive(Clone, Copy)]
struct Seen {
    read_to: u64,
    lines: u64,
    endings: LineEndings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// The whole file is counted.
    Done,
    /// A read failed: what was counted holds, and there is no more.
    Broken,
    /// The file is another one, or shorter than it said.
    Changed,
}

struct Job {
    bytes: ShownBytes,
    cancel: CancelToken,
    index: Arc<Mutex<LineIndex>>,
}

/// What is known of the number of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Numbering {
    /// It is the first line.
    First,
    /// It is counted, and a block has to be read for its number.
    ToRead,
    /// It is not counted yet, or never will be.
    Unknown,
}

/// What the count of the lines says at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Told {
    /// How the lines end, as far as they are counted; `None` before anything is.
    pub(super) endings: Option<LineEndings>,
    /// How many there are, once all are counted.
    pub(super) count: Option<u64>,
    pub(super) numbering: Numbering,
}

/// While it lives the thread begins no block.
pub(super) struct RowsFirst(Lines);

impl Lines {
    fn lock(&self) -> MutexGuard<'_, Counting> {
        self.0.counting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Counts the lines of `bytes` from now on; whether a thread is to be started for it. The one there is takes it
    /// once it is back from its read.
    pub(super) fn begin(&self, bytes: &ShownBytes, encoding: TextEncoding) -> bool {
        let mut counting = self.lock();
        if counting.closed {
            return false;
        }
        let index = LineIndex::new(encoding);
        let seen = Seen::of(&index);
        let (cancel, index) = (CancelToken::new(), Arc::new(Mutex::new(index)));
        counting.job = Some(Job { bytes: bytes.until(&cancel), cancel: cancel.clone(), index: Arc::clone(&index) });
        counting.run = Some(Run { cancel, index, seen, end: None });
        let is_first = !std::mem::replace(&mut counting.has_thread, true);
        drop(counting);
        self.0.changed.notify_all();
        is_first
    }

    /// Whether the lines are counted, or were.
    pub(super) fn has_run(&self) -> bool {
        self.lock().run.is_some()
    }

    /// Forgets what was counted: the thread is not waited for, and what it reads is no answer any more.
    pub(super) fn stop(&self) {
        let mut counting = self.lock();
        if let Some(run) = counting.run.take() {
            run.cancel.cancel();
        }
        counting.job = None;
        counting.wanted_end = None;
        counting.wanted_line = None;
        drop(counting);
        self.0.changed.notify_all();
    }

    /// `stop`, and the thread goes.
    pub(super) fn close(&self) {
        self.lock().closed = true;
        self.stop();
    }

    /// Lets the rows be read before the next block, until the answer is dropped.
    pub(super) fn rows_first(&self) -> RowsFirst {
        self.lock().rows_first = true;
        RowsFirst(self.clone())
    }

    /// Whether the thread found another file, which nobody was told of yet.
    pub(super) fn has_changed(&self) -> bool {
        self.lock().run.as_ref().is_some_and(|run| run.end == Some(End::Changed))
    }

    /// The file changed again and is not counted anew: what was counted is all there is.
    pub(super) fn give_up(&self) {
        if let Some(run) = &mut self.lock().run {
            run.end = Some(End::Broken);
        }
    }

    /// No thread could start: nothing is counted, and the next count tries again.
    fn not_started(&self) {
        let mut counting = self.lock();
        counting.has_thread = false;
        counting.job = None;
        drop(counting);
        self.give_up();
    }

    /// What is counted by now, and what is known of the number of the first of the `rows`, given by where they start
    /// and end. All of it is told at one moment: no count ends in between.
    pub(super) fn told(&self, rows: Option<(u64, u64)>) -> Told {
        let mut counting = self.lock();
        let numbering = rows.map_or(Numbering::Unknown, |(offset, end)| counting.numbering(offset, end));
        let run = counting.run.as_ref();
        let is_done = |run: &&Run| run.end == Some(End::Done);
        Told {
            endings: run.filter(|run| run.seen.read_to > 0 || is_done(run)).map(|run| run.seen.endings),
            count: run.filter(is_done).map(|run| run.seen.lines),
            numbering,
        }
    }

    /// Whether `line` is counted, or never will be; else the worker is told once it is.
    pub(super) fn has(&self, line: u64) -> bool {
        let mut counting = self.lock();
        let is_there = counting.run.as_ref().is_some_and(|run| run.is_over() || run.seen.lines >= line);
        if !is_there {
            counting.wanted_line = Some(line);
        }
        is_there
    }

    /// Where `line` starts, once `has` said so; the end of the file for one that is not there. Reads at most one block.
    pub(super) fn place_of(&self, bytes: &dyn Bytes, line: u64) -> Result<ViewerPlace, ContentError> {
        let index = self.lock().run.as_ref().map(|run| Arc::clone(&run.index));
        let Some(index) = index else { return Ok(ViewerPlace::End) };
        let offset = locked(&index).offset_of(bytes, line)?;
        Ok(offset.map_or(ViewerPlace::End, |offset| ViewerPlace::Offset { offset }))
    }

    /// The number of the line that holds `offset`, once `told` said that it is to be read. Reads at most one block;
    /// a panic of it is a failed read.
    pub(super) fn number_of(&self, bytes: &dyn Bytes, offset: u64) -> Result<Option<u64>, ContentError> {
        let index = self.lock().run.as_ref().map(|run| Arc::clone(&run.index));
        let Some(index) = index else { return Ok(None) };
        let read = catch_unwind(AssertUnwindSafe(|| locked(&index).line_at(bytes, offset)));
        read.unwrap_or(Err(ContentError::Failed))
    }

    /// The next file to count, once there is one; `None` once closed.
    fn take(&self) -> Option<Job> {
        let idle = |counting: &mut Counting| !counting.closed && counting.job.is_none();
        let waited = self.0.changed.wait_while(self.lock(), idle);
        waited.unwrap_or_else(PoisonError::into_inner).job.take()
    }

    /// Waits while rows are read; whether the block may be read: not once `cancel` is cancelled.
    pub(super) fn may_read(&self, cancel: &CancelToken) -> bool {
        let is_second = |counting: &mut Counting| counting.is_second(cancel);
        drop(self.0.changed.wait_while(self.lock(), is_second).unwrap_or_else(PoisonError::into_inner));
        !cancel.is_cancelled()
    }

    /// Keeps how far the count of `cancel` is, `end` when it ended; whether the worker is to be told. Nothing is kept
    /// of one that was stopped.
    fn keep(&self, cancel: &CancelToken, seen: Option<Seen>, end: Option<End>) -> bool {
        let mut counting = self.lock();
        let Some(run) = counting.run.as_mut().filter(|_| !cancel.is_cancelled()) else { return false };
        run.seen = seen.unwrap_or(run.seen);
        run.end = end;
        let (seen, is_over) = (run.seen, run.is_over());
        let has_line = counting.wanted_line.take_if(|line| is_over || seen.lines >= *line).is_some();
        let has_rows = counting.wanted_end.take_if(|end| seen.read_to >= *end).is_some();
        has_line || has_rows || matches!(end, Some(End::Done | End::Changed))
    }
}

impl Counting {
    /// Whether the count of `cancel` waits for rows that are read.
    fn is_second(&self, cancel: &CancelToken) -> bool {
        self.rows_first && !cancel.is_cancelled()
    }

    /// What is known of the line that holds `offset`, the start of rows that end at `end`. Until the lines are counted
    /// up to there it is nothing, and the worker is told once they are.
    fn numbering(&mut self, offset: u64, end: u64) -> Numbering {
        let Some(run) = self.run.as_ref().filter(|run| run.is_over() || run.seen.read_to >= end) else {
            self.wanted_end = Some(end);
            return Numbering::Unknown;
        };
        if offset >= run.seen.read_to {
            return Numbering::Unknown;
        }
        // Most texts are opened at their start and never scrolled: nothing is read for the first line.
        if offset == 0 { Numbering::First } else { Numbering::ToRead }
    }
}

impl Drop for RowsFirst {
    fn drop(&mut self) {
        self.0.lock().rows_first = false;
        self.0.0.changed.notify_all();
    }
}

impl Run {
    /// Whether no more will be counted. A file that changed is counted anew.
    fn is_over(&self) -> bool {
        matches!(self.end, Some(End::Done | End::Broken))
    }
}

impl Seen {
    fn of(index: &LineIndex) -> Self {
        Self { read_to: index.read_to(), lines: index.lines(), endings: index.endings() }
    }
}

/// Prints how far the count is, nothing of the file.
impl fmt::Debug for Lines {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let counting = self.lock();
        let run = counting.run.as_ref();
        f.debug_struct("Lines")
            .field("read_to", &run.map(|run| run.seen.read_to))
            .field("end", &run.and_then(|run| run.end))
            .field("has_thread", &counting.has_thread)
            .finish_non_exhaustive()
    }
}

fn locked(index: &Mutex<LineIndex>) -> MutexGuard<'_, LineIndex> {
    // Its owner ends it when a panic broke a block off: what it says of the blocks before holds.
    index.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts the thread that counts `lines` and tells `mailbox`. It holds a clone of `held`, so its session is away until
/// it is back. When none can start there are no numbers, and nothing is said.
pub(super) fn spawn(inner: &Inner, lines: &Lines, mailbox: &Mailbox, held: &Arc<Held>) {
    let (counted, told, held) = (lines.clone(), mailbox.clone(), Arc::clone(held));
    let work = move || {
        let _held = held;
        run(&counted, &told);
    };
    if inner.workers.spawn(THREAD_NAME, work).is_err() {
        lines.not_started();
        mailbox.put(Work::Count);
    }
}

fn run(lines: &Lines, mailbox: &Mailbox) {
    while let Some(job) = lines.take() {
        let tell = || mailbox.put(Work::Count);
        // A panic of the disk's adapter ends the count as a read that fails does.
        let counted = catch_unwind(AssertUnwindSafe(|| count(lines, &job.bytes, &job.cancel, &job.index, tell)));
        if counted.is_err() && lines.keep(&job.cancel, None, Some(End::Broken)) {
            tell();
        }
    }
}

/// Counts the file block by block, each read with no lock held, until its end, a read that fails or `cancel`.
fn count(lines: &Lines, bytes: &dyn Bytes, cancel: &CancelToken, index: &Mutex<LineIndex>, tell: impl Fn()) {
    let size = bytes.size();
    let mut at = 0;
    let mut end = None;
    while end.is_none() && lines.may_read(cancel) {
        let wanted = (size - at).min(u64::from(INDEX_BLOCK));
        let read =
            if wanted == 0 { Ok(Vec::new()) } else { bytes.read_at(at, u32::try_from(wanted).unwrap_or(INDEX_BLOCK)) };
        let mut seen = None;
        match read {
            Ok(block) if u64::try_from(block.len()) == Ok(wanted) => {
                let mut index = locked(index);
                index.take(&block);
                at += wanted;
                if at == size {
                    index.finish();
                    end = Some(End::Done);
                }
                seen = Some(Seen::of(&index));
            }
            // The index takes nothing after a block that is not whole.
            Ok(_) | Err(ContentError::Changed) => end = Some(End::Changed),
            Err(_) => end = Some(End::Broken),
        }
        if lines.keep(cancel, seen, end) {
            tell();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::sync::OnceLock;
    use std::time::Duration;

    use commander_core::{ViewerBody, ViewerRequest, ViewerView};
    use commander_testing::{FakeContent, Node};

    use super::*;
    use crate::testing::{cursor_on, engine_over_content, home, next_viewer, open_left};

    const BLOCK: u64 = INDEX_BLOCK as u64;

    /// A file of `size` bytes, a line of eight after the other, that says what was read of it.
    struct Ruled<F> {
        size: u64,
        reads: RefCell<Vec<u64>>,
        /// What is done before a read at a place: how many bytes are given at most, or why none.
        before: F,
    }

    impl<F: Fn(u64) -> Result<u64, ContentError>> Bytes for Ruled<F> {
        fn size(&self) -> u64 {
            self.size
        }

        fn read_at(&self, offset: u64, len: u32) -> Result<Vec<u8>, ContentError> {
            self.reads.borrow_mut().push(offset);
            let end = self.size.min(offset + u64::from(len).min((self.before)(offset)?));
            Ok((offset..end).map(|at| if at % 8 == 7 { b'\n' } else { b'x' }).collect())
        }
    }

    fn ruled<F: Fn(u64) -> Result<u64, ContentError>>(size: u64, before: F) -> Ruled<F> {
        Ruled { size, reads: RefCell::default(), before }
    }

    /// Lines whose count of a phone's empty file is begun, for the counts a test runs by itself.
    fn begun() -> (Lines, CancelToken, Arc<Mutex<LineIndex>>) {
        let lines = Lines::default();
        assert!(lines.begin(&ShownBytes::held(&Arc::default()), TextEncoding::UTF_8));
        let job = lines.take().unwrap();
        (lines, job.cancel, job.index)
    }

    /// How often the count of `bytes` told the worker.
    fn counted(lines: &Lines, bytes: &dyn Bytes, cancel: &CancelToken, index: &Mutex<LineIndex>) -> u32 {
        let told = Cell::new(0);
        count(lines, bytes, cancel, index, || told.set(told.get() + 1));
        told.get()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_block_shorter_than_the_file_says_ends_the_count_as_changed() {
            let (lines, cancel, index) = begun();
            let file = ruled(4 * BLOCK, |at| Ok(if at == BLOCK { 100 } else { BLOCK }));

            assert_eq!(counted(&lines, &file, &cancel, &index), 1);

            assert!(lines.has_changed());
            assert_eq!((file.reads.take(), lines.told(None).count), (vec![0, BLOCK], None));
        }

        #[test]
        fn nothing_is_read_once_it_is_stopped() {
            let (lines, cancel, index) = begun();
            let file = ruled(4 * BLOCK, |at| {
                if at == BLOCK {
                    lines.stop();
                }
                Ok(BLOCK)
            });

            assert_eq!(counted(&lines, &file, &cancel, &index), 0);

            assert_eq!((file.reads.take(), lines.told(None).endings, lines.has_run()), (vec![0, BLOCK], None, false));
        }

        #[test]
        fn a_count_that_was_stopped_says_nothing_of_the_one_after_it() {
            let (lines, cancel, index) = begun();
            lines.stop();
            assert!(!lines.begin(&ShownBytes::held(&Arc::default()), TextEncoding::UTF_8), "one thread is enough");

            let seen = Seen { read_to: 7, lines: 7, endings: LineEndings::Lf };
            for end in [None, Some(End::Done), Some(End::Broken), Some(End::Changed)] {
                assert!(!lines.keep(&cancel, Some(seen), end));
            }

            assert_eq!((lines.told(None).endings, lines.told(None).count, lines.has_changed()), (None, None, false));
            assert_eq!(locked(&index).read_to(), 0);
        }

        #[test]
        fn a_failed_read_tells_only_who_waits_for_a_line() {
            for (line, told) in [(None, 0), (Some(1_000_000), 1)] {
                let (lines, cancel, index) = begun();
                if let Some(line) = line {
                    assert!(!lines.has(line));
                }
                let file = ruled(4 * BLOCK, |at| if at == 0 { Ok(BLOCK) } else { Err(ContentError::Failed) });

                assert_eq!(counted(&lines, &file, &cancel, &index), told);

                assert!(lines.has(1_000_000), "it never will be there");
                assert_eq!(lines.told(Some((BLOCK, BLOCK + 8))).numbering, Numbering::Unknown, "nor its number");
                assert_eq!((lines.told(None).count, lines.has_changed()), (None, false));
            }
        }

        /// Judged by what the thread that counts goes by, not by how long it begins nothing.
        #[test]
        fn no_block_is_begun_while_rows_are_read() {
            const GUARD: Duration = Duration::from_secs(10);
            let shown: Arc<OnceLock<Lines>> = Arc::default();
            let waits: Arc<Mutex<Vec<bool>>> = Arc::default();
            let (counted, seen) = (Arc::clone(&shown), Arc::clone(&waits));
            let content = Arc::new(FakeContent::new().judging(move |_, read| {
                // What counts the lines reads whole blocks, and so does what looks for the number of one.
                if let Some(lines) = counted.get().filter(|_| read.len < BLOCK / 2) {
                    seen.lock().unwrap().push(lines.lock().is_second(&CancelToken::new()));
                }
                Ok(())
            }));
            content.put(&home().join("a.txt"), &b"0123456\n".repeat(128 * 1024));
            let tree = [Node::Folder("home"), Node::File("home/a.txt", 1024 * 1024)];
            let setup = engine_over_content(&tree, content);
            assert!(setup.engine.wait_idle(GUARD));
            cursor_on(&setup, "a.txt");
            open_left(&setup);
            let shown_from = |from: u64| {
                let is_there =
                    |view: &ViewerView| matches!(&view.body, ViewerBody::Text(body) if body.rows[0].offset >= from);
                std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(is_there).unwrap().viewer
            };
            let viewer = shown_from(0);
            let lines = setup.engine.inner().state.lock_lenient().viewers.worked_by(viewer).unwrap().lines.clone();
            shown.set(lines.clone()).unwrap();

            let at = ViewerPlace::Offset { offset: 512 * 1024 };
            setup.engine.viewer(ViewerRequest::Show { viewer, at, before: 0, fills: false, asked: 1 }).unwrap();
            shown_from(512 * 1024);

            let waits = waits.lock().unwrap();
            assert!(!waits.is_empty() && waits.iter().all(|waits| *waits), "{waits:?}");
            assert!(!lines.lock().is_second(&CancelToken::new()), "it goes on after them");
        }

        /// The rows are read from the moment the count tells of something, so it waits before its next block.
        #[test]
        fn a_count_begins_no_block_until_the_rows_are_read() {
            let (lines, cancel, index) = begun();
            assert_eq!(lines.told(Some((0, 8))).numbering, Numbering::Unknown);
            assert!(!lines.has(2 * BLOCK / 8));
            let held = Cell::new(0);
            std::thread::scope(|scope| {
                let file = ruled(4 * BLOCK, |_| {
                    assert!(!lines.lock().is_second(&cancel), "a block is begun while rows are read");
                    Ok(BLOCK)
                });
                count(&lines, &file, &cancel, &index, || {
                    held.set(held.get() + 1);
                    let rows = lines.rows_first();
                    scope.spawn(move || drop(rows));
                });
            });
            assert_eq!(held.get(), 3, "past the rows, at the line, at the end");
        }

        #[test]
        fn a_count_that_is_stopped_does_not_wait_for_the_rows() {
            let (lines, cancel, _) = begun();
            let rows = lines.rows_first();
            std::thread::scope(|scope| {
                let waiting = scope.spawn(|| lines.may_read(&cancel));
                // The rows are never told as read: only the end of the count lets it go.
                lines.stop();
                assert!(!waiting.join().unwrap());
            });
            drop(rows);
            assert!(lines.may_read(&CancelToken::new()));
        }

        #[test]
        fn a_closed_one_begins_nothing_and_lets_its_thread_go() {
            let lines = Lines::default();
            std::thread::scope(|scope| {
                let thread = scope.spawn(|| lines.take().is_none());
                lines.close();
                assert!(thread.join().unwrap());
            });

            assert!(!lines.begin(&ShownBytes::held(&Arc::default()), TextEncoding::UTF_8));
            assert!(!lines.has_run());
        }

        #[test]
        fn a_count_no_thread_could_start_for_is_over_and_the_next_one_asks_again() {
            let lines = Lines::default();
            let bytes = ShownBytes::held(&Arc::default());
            assert!(lines.begin(&bytes, TextEncoding::UTF_8));

            lines.not_started();

            assert!(lines.has(7), "nobody is to wait for it");
            assert_eq!((lines.told(None).count, lines.told(None).endings), (None, None));
            assert!(lines.begin(&bytes, TextEncoding::UTF_8));
        }

        #[test]
        fn a_number_whose_read_panics_is_a_failed_read() {
            let (lines, cancel, index) = begun();
            counted(&lines, &ruled(16, |_| Ok(BLOCK)), &cancel, &index);
            let broken = ruled(16, |_| std::panic::resume_unwind(Box::new("the disk breaks")));

            for _ in 0..2 {
                assert_eq!(lines.told(Some((8, 16))).numbering, Numbering::ToRead);
                assert_eq!(lines.number_of(&broken, 8), Err(ContentError::Failed));
            }
        }

        #[test]
        fn nothing_of_the_file_is_printed() {
            let lines = Lines::default();
            lines.begin(&ShownBytes::held(&Arc::new(b"secret".to_vec())), TextEncoding::UTF_8);

            assert_eq!(format!("{lines:?}"), "Lines { read_to: Some(0), end: None, has_thread: true, .. }");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_count_goes_on_once_the_rows_are_read() {
            let (lines, cancel, _) = begun();
            let rows = lines.rows_first();
            assert!(lines.lock().is_second(&cancel));
            std::thread::scope(|scope| {
                let waiting = scope.spawn(|| lines.may_read(&cancel));
                drop(rows);
                assert!(waiting.join().unwrap());
            });
        }

        #[test]
        fn tells_once_past_the_rows_and_once_at_the_end() {
            let (lines, cancel, index) = begun();
            let file = ruled(5 * BLOCK + 8, |_| Ok(BLOCK));
            assert_eq!(lines.told(Some((0, 2_048))).numbering, Numbering::Unknown);

            assert_eq!(counted(&lines, &file, &cancel, &index), 2);

            assert_eq!(
                (lines.told(None).count, lines.told(None).endings),
                (Some(5 * BLOCK / 8 + 1), Some(LineEndings::Lf))
            );
            assert_eq!(lines.told(Some((0, 2_048))).numbering, Numbering::First);
            assert_eq!(lines.told(Some((5 * BLOCK, 5 * BLOCK + 8))).numbering, Numbering::ToRead);
            assert_eq!(lines.number_of(&file, 5 * BLOCK), Ok(Some(5 * BLOCK / 8 + 1)));
        }

        #[test]
        fn a_small_file_is_told_of_once() {
            for size in [0, 8, BLOCK] {
                let (lines, cancel, index) = begun();
                let file = ruled(size, |_| Ok(BLOCK));
                assert_eq!(lines.told(Some((0, size))).numbering, Numbering::Unknown);
                assert!(!lines.has(1));

                assert_eq!(counted(&lines, &file, &cancel, &index), 1, "{size}");

                assert_eq!(lines.told(None).count, Some(size / 8));
            }
        }

        #[test]
        fn a_line_is_told_of_once_it_is_counted() {
            let (lines, cancel, index) = begun();
            let line = 3 * BLOCK / 8;
            let file = ruled(5 * BLOCK, |at| {
                assert_eq!(lines.has(line), at >= 3 * BLOCK);
                Ok(BLOCK)
            });

            assert_eq!(counted(&lines, &file, &cancel, &index), 2);

            let file = ruled(5 * BLOCK, |_| Ok(BLOCK));
            assert_eq!(lines.place_of(&file, line), Ok(ViewerPlace::Offset { offset: 3 * BLOCK - 8 }));
            assert_eq!(lines.place_of(&file, u64::MAX), Ok(ViewerPlace::End));
        }
    }
}
