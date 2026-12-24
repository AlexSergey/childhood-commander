//! The search in a text or in the bytes shown: a thread of its own reads the file from the place shown, or from the one
//! found last, to its end and once more from the other end. The session's worker shows what it found.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use commander_content::{Blocks, Bytes, FindProblem, FindStep, Finder, RawRow, TextEncoding, Tree, row_start};
use commander_core::{
    CancelToken, ContentError, FileStamp, FindQuery, FindState, FindView, HexRow, TableBody, Text, TextArg, TextPoint,
    TextRow, TreeBody, VIEWER_FIND_BAD_BYTES, VIEWER_FIND_BAD_PATTERN, VIEWER_FIND_EMPTY, VIEWER_FIND_NOT_IN_ENCODING,
    VIEWER_FIND_TOO_LARGE, ViewerBody, ViewerMode, ViewerPlace, core_text,
};

use super::ROWS_BEFORE;
use super::hex::{hex_row_at, hex_row_end};
use super::lines::Lines;
use super::reader::ShownBytes;
use super::rows::SearchFrom;
use super::session::{Held, Session, Start, Work};
use super::table::Ordered;
use super::text::{Marker, place_in, row_marks};
use super::tree;
use super::worker::{self, Taken};
use crate::engine::Inner;
use crate::sizes::Throttle;

/// The name of the thread that searches, at most one a session.
const THREAD_NAME: &str = "commander-viewer-find";

/// All of the file, as `FindState::Searching` says it.
const WHOLE: u16 = 10_000;

/// What the thread of a session takes its work from. A clone is the same. Its lock is held for a moment and never with
/// another taken under it, so it may be taken under the state's.
#[derive(Clone, Default)]
pub(super) struct Finding(Arc<Slot>);

#[derive(Default)]
struct Slot {
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Default)]
struct Waiting {
    /// The search asked for last.
    job: Option<Job>,
    has_thread: bool,
    closed: bool,
}

/// One search.
struct Job {
    bytes: ShownBytes,
    /// Whose rows are read before the next block.
    lines: Lines,
    query: FindQuery,
    encoding: TextEncoding,
    /// The mode of what is searched: a text, bytes, a table or a tree.
    mode: ViewerMode,
    /// What is read already of a table or a tree.
    rows: Option<Rows>,
    back: bool,
    from: Origin,
    /// Of the same query, once it was compiled.
    finder: Option<Arc<Finder>>,
    cancel: CancelToken,
}

/// What is searched row by row: a match is at the number of its row.
enum Rows {
    /// In the order shown.
    Table(Ordered),
    /// In the order of the file, folded or not.
    Tree(Arc<Tree>),
}

/// Where a search begins.
enum Origin {
    /// At the row at a place.
    Place(ViewerPlace),
    /// At the side of the match found last where the search goes on.
    Found(TextPoint),
}

/// What a session knows of the search in its text or its bytes.
#[derive(Debug, Default)]
pub(super) struct Search {
    /// The mode it was asked in last: what is found in a text is nothing in the bytes.
    mode: Option<ViewerMode>,
    asked: Option<Asked>,
    marked: Option<Marked>,
    /// Of the marks that are looked for by the worker.
    unwanted: CancelToken,
    /// The note that says why the last search broke off.
    note: Option<Text>,
}

/// A search that is not answered.
#[derive(Debug)]
struct Asked {
    /// The number of its request.
    number: u32,
    query: FindQuery,
    back: bool,
    cancel: CancelToken,
    /// Whether it is asked anew, for a file that changed.
    is_again: bool,
    /// Of the file it reads.
    stamp: Option<FileStamp>,
    /// What its thread came to; the worker says it.
    answer: Option<Answer>,
}

/// What the rows shown are marked by.
#[derive(Clone, Debug)]
struct Marked {
    query: FindQuery,
    finder: Arc<Finder>,
    /// Where the match the search is at starts and ends; in a tree the offset is the number of its node.
    found: Option<(TextPoint, TextPoint)>,
}

#[derive(Debug)]
enum Answer {
    Found {
        finder: Arc<Finder>,
        from: TextPoint,
        to: TextPoint,
    },
    /// `error` is why it was not looked for in the whole file.
    NotFound {
        finder: Option<Arc<Finder>>,
        error: Option<ContentError>,
    },
    Invalid(Text),
    /// The file is another one.
    Changed,
}

/// What the worker does with an answer once the session has it.
enum Next {
    Nothing,
    Publish,
    /// The place found is in the rows shown, which are marked anew.
    Mark(Shown, Marker),
    /// The rows about the place found are to be read.
    Read(Asked),
    /// The search begins anew, in a file that is looked at again unless it was since.
    Again(Asked),
}

/// The rows shown, to be marked.
enum Shown {
    Text(Vec<RawRow>),
    Hex(Vec<HexRow>),
}

/// The marks of the rows shown.
enum Marks {
    Text(Vec<Vec<[u32; 2]>>),
    Hex(Vec<Vec<[u8; 2]>>),
}

impl Finding {
    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.0.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Has `job` done in place of the one that waits; whether a thread is to be started for it. The one there is takes
    /// it once it is back from its read.
    fn begin(&self, job: Job) -> bool {
        let mut waiting = self.lock();
        if waiting.closed {
            return false;
        }
        waiting.job = Some(job);
        let is_first = !std::mem::replace(&mut waiting.has_thread, true);
        drop(waiting);
        self.0.changed.notify_all();
        is_first
    }

    /// The thread goes once it is back from its read; what it reads is cancelled by the token of its search.
    pub(super) fn close(&self) {
        let mut waiting = self.lock();
        waiting.closed = true;
        waiting.job = None;
        drop(waiting);
        self.0.changed.notify_all();
    }

    /// No thread could start: the next search tries again.
    fn not_started(&self) {
        let mut waiting = self.lock();
        waiting.has_thread = false;
        waiting.job = None;
    }

    /// The next search, once there is one; `None` once closed.
    fn take(&self) -> Option<Job> {
        let idle = |waiting: &mut Waiting| !waiting.closed && waiting.job.is_none();
        let waited = self.0.changed.wait_while(self.lock(), idle);
        waited.unwrap_or_else(PoisonError::into_inner).job.take()
    }
}

/// Prints nothing of a search.
impl fmt::Debug for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Finding").field("has_thread", &self.lock().has_thread).finish_non_exhaustive()
    }
}

impl Session {
    /// Has `query` searched for, in place of what is searched for now; nothing in a mode without rows. What is waited
    /// for by now is done before it.
    pub(super) fn find(&mut self, asked: u32, query: &FindQuery, back: bool) {
        if !self.has_rows() {
            return;
        }
        // Whatever it comes to: the user's later act.
        self.end_wish();
        self.stop_find();
        // The rows that are being marked come at once: the answer marks them anew.
        self.search.unwanted.cancel();
        self.search.mode = Some(self.view.mode);
        self.search.asked = Some(Asked::new(asked, query.clone(), back, false));
        self.mailbox.put(Work::Find);
    }

    /// Cancels the search under way without a wait. What was found before stays.
    pub(super) fn stop_find(&mut self) {
        if let Some(asked) = self.search.asked.take() {
            asked.cancel.cancel();
            self.heard(asked.number);
        }
    }

    /// The search ends, its marks go; whether anything of it was shown.
    pub(super) fn end_find(&mut self) -> bool {
        self.stop_find();
        let had_note = self.take_note();
        self.forget_found() || had_note
    }

    /// Takes the note of the search away; whether there was one.
    fn take_note(&mut self) -> bool {
        let note = self.search.note.take();
        if let Some(note) = &note {
            self.view.notes.retain(|other| other != note);
        }
        note.is_some()
    }

    /// What was found is of no file any more; a search asked for goes on. Whether anything of it was shown.
    pub(super) fn forget_found(&mut self) -> bool {
        self.search.unwanted.cancel();
        self.search.marked = None;
        self.clear_marks();
        self.view.find.take().is_some()
    }

    /// The mode shown now ends the search under way. What was found stays for the way back, unless this mode has rows
    /// of another kind.
    pub(super) fn leave_find(&mut self) {
        self.stop_find();
        if self.has_rows() && self.search.mode != Some(self.view.mode) {
            self.end_find();
        } else {
            self.leave_search();
        }
    }

    /// Ends the search under way, as if it was not asked for. What was found by one that is over stays.
    pub(super) fn leave_search(&mut self) {
        self.stop_find();
        if matches!(&self.view.find, Some(FindView { state: FindState::Searching { .. }, .. })) {
            self.forget_found();
        }
    }

    /// What marks the rows that are read in `turn`.
    pub(super) fn marker(&mut self, turn: &CancelToken) -> Option<Marker> {
        let Marked { query, finder, .. } = self.search.marked.as_ref()?;
        let unwanted = CancelToken::new();
        // The search that waits is for something else: its answer does not wait for these marks.
        if self.search.asked.as_ref().is_some_and(|asked| asked.query != *query) {
            unwanted.cancel();
        }
        let marker = Marker { finder: Arc::clone(finder), turn: turn.clone(), unwanted: unwanted.clone() };
        self.search.unwanted = unwanted;
        Some(marker)
    }

    /// Has the rows marked by `query`, as if it was found.
    #[cfg(test)]
    pub(super) fn mark_all_by(&mut self, query: &FindQuery) {
        let finder = Finder::text(query, TextEncoding::UTF_8).map(Arc::new).unwrap();
        self.mark_by(query, Some(&finder), None);
    }

    fn clear_marks(&mut self) {
        match &mut self.view.body {
            ViewerBody::Text(body) => body.rows.iter_mut().for_each(|row| row.marks.clear()),
            ViewerBody::Hex(body) => body.rows.iter_mut().for_each(|row| row.marks.clear()),
            ViewerBody::Table(body) => body.rows.iter_mut().for_each(|row| row.marked = false),
            ViewerBody::Tree(body) => body.rows.iter_mut().for_each(|row| row.marked = false),
            _ => {}
        }
    }

    /// The search asked for, for its thread. `None` when there is none, or nothing to read.
    fn begin_find(&mut self, bytes: impl FnOnce(&Self, &CancelToken) -> Option<ShownBytes>) -> Option<Job> {
        let (Some(asked), Some(text)) = (self.search.asked.take(), self.file.reads_as()) else { return None };
        let bytes = bytes(self, &asked.cancel)?;
        let (rows, place) = match self.view.mode {
            ViewerMode::Table => (Some(Rows::Table(self.file.tabled.to_search()?)), self.file.tabled.place.0),
            ViewerMode::Tree => (Some(Rows::Tree(self.file.treed.to_search()?)), self.file.treed.place.0),
            _ => (None, self.file.place.0),
        };
        let marked = self.search.marked.as_ref().filter(|marked| marked.query == asked.query);
        let found = marked.and_then(|marked| marked.found);
        let job = Job {
            bytes,
            lines: self.lines.clone(),
            query: asked.query.clone(),
            encoding: text.encoding(),
            mode: self.view.mode,
            rows,
            back: asked.back,
            from: found.map_or(Origin::Place(place), |(from, to)| {
                Origin::Found(match self.view.mode {
                    _ if asked.back => from,
                    // A match may begin inside the one before it.
                    ViewerMode::Hex => TextPoint { offset: from.offset.saturating_add(1), column: 0 },
                    _ => to,
                })
            }),
            finder: marked.map(|marked| Arc::clone(&marked.finder)),
            cancel: asked.cancel.clone(),
        };
        self.search.asked = Some(Asked { stamp: self.file.stamp, ..asked });
        Some(job)
    }

    /// Whether the search of `cancel` is still asked for.
    fn awaits(&self, cancel: &CancelToken) -> bool {
        self.search.asked.is_some() && !cancel.is_cancelled()
    }

    /// Says how far the search for `query` is.
    fn tell_searching(&mut self, query: &FindQuery, finder: &Arc<Finder>, done: u16) {
        if self.search.marked.as_ref().is_none_or(|marked| !Arc::ptr_eq(&marked.finder, finder)) {
            self.mark_by(query, Some(finder), None);
            self.clear_marks();
        }
        self.view.find = Some(FindView { query: query.clone(), state: FindState::Searching { done } });
    }

    fn mark_by(&mut self, query: &FindQuery, finder: Option<&Arc<Finder>>, found: Option<(TextPoint, TextPoint)>) {
        self.search.marked = finder.map(|finder| Marked { query: query.clone(), finder: Arc::clone(finder), found });
    }

    /// Takes the answer of the search, and what is left to do for it.
    fn take_answer(&mut self) -> Next {
        let Some(answer) = self.search.asked.as_mut().and_then(|asked| asked.answer.take()) else {
            return Next::Nothing;
        };
        let Some(asked) = self.search.asked.take() else { return Next::Nothing };
        let is_tree = self.view.mode == ViewerMode::Tree;
        let answer = match answer {
            // The number of a node in the file before says nothing of this one.
            Answer::Found { .. } if is_tree && asked.stamp != self.file.stamp && !asked.is_again => {
                return Next::Again(asked);
            }
            Answer::Changed if !asked.is_again => return Next::Again(asked),
            Answer::Changed => Answer::NotFound { finder: None, error: Some(ContentError::Changed) },
            other => other,
        };
        self.heard(asked.number);
        self.take_note();
        let query = &asked.query;
        let state = match answer {
            Answer::Found { finder, from, to } => {
                self.mark_by(query, Some(&finder), Some((from, to)));
                let at = |point: TextPoint| {
                    if is_tree {
                        TextPoint { offset: self.file.treed.place_of(point.offset).into(), column: 0 }
                    } else {
                        point
                    }
                };
                let (from, to) = (at(from), at(to));
                let state = FindState::Found { offset: from.offset, column: from.column, to };
                self.view.find = Some(FindView { query: query.clone(), state });
                let turn = self.new_turn();
                if let Some((rows, marker)) = self.rows_with(from.offset).zip(self.marker(&turn)) {
                    self.gone = asked.number;
                    return Next::Mark(rows, marker);
                }
                self.await_found(asked.number, from.offset, ROWS_BEFORE);
                return Next::Read(asked);
            }
            Answer::NotFound { finder, error } => {
                // The marks of the same query hold when the rest could not be read.
                let is_same = self
                    .search
                    .marked
                    .as_ref()
                    .zip(finder.as_ref())
                    .is_some_and(|(old, new)| Arc::ptr_eq(&old.finder, new));
                if error.is_none() || !is_same {
                    self.mark_by(query, finder.as_ref(), None);
                    self.clear_marks();
                }
                if let Some(note) = error.map(worker::reason_of).filter(|note| !self.view.notes.contains(note)) {
                    self.view.notes.push(note.clone());
                    self.search.note = Some(note);
                }
                FindState::NotFound
            }
            Answer::Invalid(reason) => {
                self.search.marked = None;
                self.clear_marks();
                FindState::Invalid { reason }
            }
            Answer::Changed => return Next::Nothing,
        };
        self.view.find = Some(FindView { query: asked.query, state });
        Next::Publish
    }

    /// The rows shown, when the one at `offset`, or the byte there, is among them.
    /// Those of a table or a tree are always sent anew: they are at hand.
    fn rows_with(&self, offset: u64) -> Option<Shown> {
        match &self.view.body {
            ViewerBody::Text(body) => {
                let has_row = body.rows.iter().any(|row| row.offset == offset);
                has_row.then(|| Shown::Text(self.file.numbers.raw_rows(body)))
            }
            ViewerBody::Hex(body) => {
                let has_byte = body.rows.iter().any(|row| (row.offset..hex_row_end(row)).contains(&offset));
                has_byte.then(|| Shown::Hex(body.rows.clone()))
            }
            _ => None,
        }
    }

    /// Begins the search anew, unless another one was asked for since, or another mode.
    fn find_again(&mut self, asked: Asked) {
        if self.search.asked.is_none() && self.has_rows() && self.search.mode == Some(self.view.mode) {
            self.search.asked = Some(Asked::new(asked.number, asked.query, asked.back, true));
            self.mailbox.put(Work::Find);
        }
    }
}

impl Search {
    /// Marks `rows` with the place found; those that `finder` marked lose their marks when it marks no more.
    pub(super) fn keep_marks(&self, rows: &mut [TextRow], finder: Option<&Arc<Finder>>) {
        let is_by = |marked: &&Marked| finder.is_some_and(|finder| Arc::ptr_eq(finder, &marked.finder));
        match self.marked.as_ref().filter(is_by) {
            None => rows.iter_mut().for_each(|row| row.marks.clear()),
            Some(Marked { found: Some((from, to)), .. }) => mark_found(rows, *from, *to),
            Some(_) => {}
        }
    }

    /// `keep_marks` for rows of bytes.
    pub(super) fn keep_byte_marks(&self, rows: &mut [HexRow], finder: Option<&Arc<Finder>>) {
        let is_by = |marked: &&Marked| finder.is_some_and(|finder| Arc::ptr_eq(finder, &marked.finder));
        match self.marked.as_ref().filter(is_by) {
            None => rows.iter_mut().for_each(|row| row.marks.clear()),
            Some(Marked { found: Some((from, to)), .. }) => mark_bytes_found(rows, from.offset, to.offset),
            Some(_) => {}
        }
    }
}

impl Search {
    /// `keep_marks` for the rows of a table: the row found is marked, also where the limit of the marks left it out.
    pub(super) fn keep_row_marks(&self, body: &mut TableBody, finder: Option<&Arc<Finder>>) {
        let is_by = |marked: &&Marked| finder.is_some_and(|finder| Arc::ptr_eq(finder, &marked.finder));
        match self.marked.as_ref().filter(is_by) {
            None => body.rows.iter_mut().for_each(|row| row.marked = false),
            Some(Marked { found: Some((from, _)), .. }) => {
                let found = (u64::from(body.first)..).zip(&mut body.rows).find(|(place, _)| *place == from.offset);
                if let Some((_, row)) = found {
                    row.marked = true;
                }
            }
            Some(_) => {}
        }
    }
}

impl Search {
    /// `keep_marks` for the rows of a tree, as `keep_row_marks`: the node found is marked, wherever it is by now.
    pub(super) fn keep_node_marks(&self, body: &mut TreeBody, finder: Option<&Arc<Finder>>) {
        let is_by = |marked: &&Marked| finder.is_some_and(|finder| Arc::ptr_eq(finder, &marked.finder));
        match self.marked.as_ref().filter(is_by) {
            None => body.rows.iter_mut().for_each(|row| row.marked = false),
            Some(Marked { found: Some((from, _)), .. }) => {
                if let Some(row) = body.rows.iter_mut().find(|row| u64::from(row.node) == from.offset) {
                    row.marked = true;
                }
            }
            Some(_) => {}
        }
    }

    /// The node of a tree that was found last.
    pub(super) fn found_at(&self) -> Option<u64> {
        self.marked.as_ref()?.found.map(|(from, _)| from.offset)
    }

    /// The node of a tree that the search under way came to, until it is told; `None` when it read another file than
    /// the one of `stamp`, whose numbers say nothing of this one.
    pub(super) fn to_reveal(&self, stamp: Option<FileStamp>) -> Option<u64> {
        match self.asked.as_ref().filter(|asked| asked.stamp == stamp)?.answer.as_ref()? {
            Answer::Found { from, .. } => Some(from.offset),
            _ => None,
        }
    }
}

impl Asked {
    fn new(number: u32, query: FindQuery, back: bool, is_again: bool) -> Self {
        Self { number, query, back, cancel: CancelToken::new(), is_again, stamp: None, answer: None }
    }
}

/// Marks the match from `from` to `to` where the limit of the marks left it out.
fn mark_found(rows: &mut [TextRow], from: TextPoint, to: TextPoint) {
    let mut mark = |offset, mark: [Option<u32>; 2]| {
        if let Some(row) = rows.iter_mut().find(|row| row.offset == offset) {
            let end = || u32::try_from(row.text.encode_utf16().count()).unwrap_or(u32::MAX);
            let mark = [mark[0].unwrap_or(0), mark[1].unwrap_or_else(end)];
            // The marks of a row that the limit cut short are its first ones.
            if !row.marks.contains(&mark) {
                row.marks.push(mark);
            }
        }
    };
    if from.offset == to.offset {
        mark(from.offset, [Some(from.column), Some(to.column)]);
    } else {
        mark(from.offset, [Some(from.column), None]);
        mark(to.offset, [None, Some(to.column)]);
    }
}

/// Marks the bytes from `from` to `to` where the limit of the marks left them out.
fn mark_bytes_found(rows: &mut [HexRow], from: u64, to: u64) {
    for row in rows {
        let (start, end) = (from.max(row.offset), to.min(hex_row_end(row)));
        if start >= end {
            continue;
        }
        let column = |at: u64| u8::try_from(at - row.offset).unwrap_or(u8::MAX);
        let (start, end) = (column(start), column(end));
        // The marks of a row that the limit cut short are its first ones.
        if !row.marks.iter().any(|[from, to]| *from <= start && end <= *to) {
            row.marks.push([start, end]);
        }
    }
}

/// `Work::Find`: gives the search asked for to its thread.
pub(super) fn begin(inner: &Arc<Inner>, start: &Start, held: &Arc<Held>, taken: &Taken) {
    let finding = {
        let mut state = inner.state.lock_lenient();
        let session = state.viewers.worked_by(start.started);
        session.and_then(|session| {
            let job = session.begin_find(|session, cancel| taken.bytes(inner, &session.file, cancel))?;
            session.finding.begin(job).then(|| session.finding.clone())
        })
    };
    let Some(finding) = finding else { return };
    let begun = Start { started: start.started, mailbox: start.mailbox.clone(), wakes: start.wakes.clone() };
    let (thread, searched, held) = (finding.clone(), Arc::clone(inner), Arc::clone(held));
    let work = move || {
        let _held = held;
        run(&searched, &thread, &begun);
    };
    if inner.workers.spawn(THREAD_NAME, work).is_err() {
        finding.not_started();
        let failed = Answer::NotFound { finder: None, error: Some(ContentError::Failed) };
        if let Some(session) = inner.state.lock_lenient().viewers.worked_by(start.started) {
            session.answer(failed);
        }
    }
}

impl Session {
    /// Keeps what the thread came to, and has the worker say it.
    fn answer(&mut self, answer: Answer) {
        if let Some(asked) = &mut self.search.asked {
            asked.answer = Some(answer);
            self.mailbox.put(Work::Found);
        }
    }
}

fn run(inner: &Arc<Inner>, finding: &Finding, start: &Start) {
    while let Some(job) = finding.take() {
        // A panic of the disk's adapter is a failed read.
        let failed = Answer::NotFound { finder: None, error: Some(ContentError::Failed) };
        let answer = catch_unwind(AssertUnwindSafe(|| search(inner, start, &job))).unwrap_or(Some(failed));
        let mut state = inner.state.lock_lenient();
        let session = state.viewers.worked_by(start.started).filter(|session| session.awaits(&job.cancel));
        if let Some((session, answer)) = session.zip(answer) {
            session.answer(answer);
        }
    }
}

/// Searches the file, each block read with no lock held; `None` once cancelled.
fn search(inner: &Arc<Inner>, start: &Start, job: &Job) -> Option<Answer> {
    let compile = match job.mode {
        ViewerMode::Hex => Finder::bytes,
        ViewerMode::Table | ViewerMode::Tree => finder_of_cells,
        _ => Finder::text,
    };
    let compiled = job.finder.clone().map_or_else(|| compile(&job.query, job.encoding).map(Arc::new), Ok);
    let finder = match compiled {
        Ok(finder) => finder,
        Err(problem) => return Some(Answer::Invalid(reason_of(problem, job.encoding))),
    };
    let mut throttle = Throttle::new(inner.ports.clock.millis());
    let mut told = None;
    let tell = |done| {
        if told == Some(done) || !throttle.due(inner.ports.clock.millis()) {
            return;
        }
        told = Some(done);
        let mut state = inner.state.lock_lenient();
        let session = state.viewers.worked_by(start.started).filter(|session| session.awaits(&job.cancel));
        if let Some(session) = session {
            session.tell_searching(&job.query, &finder, done);
            worker::publish(inner, start.started, state);
        }
    };
    let found = match &job.rows {
        Some(rows) => Ok(look_through_rows(job, rows, &finder, tell)),
        None => look_through(job, &finder, tell),
    };
    if job.cancel.is_cancelled() {
        return None;
    }
    Some(match found {
        Ok(Some((from, to))) => Answer::Found { finder, from, to },
        Ok(None) => Answer::NotFound { finder: Some(finder), error: None },
        Err(ContentError::Changed) => Answer::Changed,
        Err(error) => Answer::NotFound { finder: Some(finder), error: Some(error) },
    })
}

/// What is searched for in the cells of a table or the texts of a tree, which are UTF-8 by now; what the encoding of
/// the file has not is said all the same.
fn finder_of_cells(query: &FindQuery, encoding: TextEncoding) -> Result<Finder, FindProblem> {
    Finder::text(query, encoding)?;
    Finder::text(query, TextEncoding::UTF_8)
}

/// The next row with a match, as `look_through`: its place in the order shown is the offset, of a tree the number of
/// its node.
fn look_through_rows(
    job: &Job,
    rows: &Rows,
    finder: &Finder,
    mut tell: impl FnMut(u16),
) -> Option<(TextPoint, TextPoint)> {
    let from = match job.from {
        Origin::Place(at) => SearchFrom::Place(at),
        Origin::Found(point) => SearchFrom::Found(u32::try_from(point.offset).unwrap_or(u32::MAX)),
    };
    let tell = |behind: u32, total: u32| tell(part_of(total.into(), behind.into()));
    let row = match rows {
        Rows::Table(table) => table.find(finder, from, job.back, &job.cancel, tell),
        Rows::Tree(tree) => tree::find(tree, finder, from, job.back, &job.cancel, tell),
    }?;
    let found = TextPoint { offset: row.into(), column: 0 };
    Some((found, found))
}

/// The first match from where the search begins to the end of its way, or, once more from the other end, to where it
/// began. `tell` is told before each run of the expression, and after each block, how much of the file is behind.
fn look_through(
    job: &Job,
    finder: &Finder,
    mut tell: impl FnMut(u16),
) -> Result<Option<(TextPoint, TextPoint)>, ContentError> {
    let size = job.bytes.size();
    let may_read = || if job.lines.may_read(&job.cancel) { Ok(()) } else { Err(ContentError::Failed) };
    let origin = match job.from {
        Origin::Found(point) => point,
        Origin::Place(at) if job.mode == ViewerMode::Hex => TextPoint { offset: hex_row_at(size, &at), column: 0 },
        Origin::Place(at) => {
            may_read()?;
            let offset = row_start(&Blocks::new(&job.bytes), job.encoding, place_in(size, &at))?;
            TextPoint { offset, column: 0 }
        }
    };
    let other_end = TextPoint { offset: if job.back { size } else { 0 }, column: 0 };
    let mut behind = 0;
    for (begin, is_second) in [(origin, false), (other_end, true)] {
        if is_second && origin == other_end {
            break;
        }
        let mut from = begin;
        loop {
            may_read()?;
            let done = part_of(size, behind + from.offset.abs_diff(begin.offset));
            let mut go_on = || {
                tell(done);
                !job.cancel.is_cancelled()
            };
            match finder.step(&job.bytes, from, job.back, &mut go_on)? {
                FindStep::Found { from, to } => return Ok(Some((from, to))),
                FindStep::End => break,
                FindStep::Stopped => return Ok(None),
                FindStep::GoOn { from: next } => from = next,
            }
            // The row where the search began has a part on each side of it.
            let is_over = if job.back { from.offset <= origin.offset } else { from.offset > origin.offset };
            if is_second && is_over {
                break;
            }
            tell(part_of(size, behind + from.offset.abs_diff(begin.offset)));
        }
        behind = if job.back { origin.offset } else { size.saturating_sub(origin.offset) };
    }
    Ok(None)
}

/// `done` of `size` bytes, of `WHOLE`.
fn part_of(size: u64, done: u64) -> u16 {
    let part = u128::from(done) * u128::from(WHOLE) / u128::from(size.max(1));
    u16::try_from(part).unwrap_or(WHOLE).min(WHOLE)
}

fn reason_of(problem: FindProblem, encoding: TextEncoding) -> Text {
    match problem {
        FindProblem::Empty => core_text(VIEWER_FIND_EMPTY),
        FindProblem::BadPattern => core_text(VIEWER_FIND_BAD_PATTERN),
        FindProblem::TooLarge => core_text(VIEWER_FIND_TOO_LARGE),
        FindProblem::BadBytes => core_text(VIEWER_FIND_BAD_BYTES),
        FindProblem::NotInEncoding => {
            core_text(VIEWER_FIND_NOT_IN_ENCODING).with("encoding", TextArg::Text(encoding.name().to_owned()))
        }
    }
}

/// `Work::Found`: shows what the search came to, the rows about it and the marks in one event.
pub(super) fn tell(inner: &Arc<Inner>, start: &Start, taken: &Taken) {
    tree::reveal_found(inner, start, taken);
    let mut state = inner.state.lock_lenient();
    let Some(session) = state.viewers.worked_by(start.started) else { return };
    match session.take_answer() {
        Next::Nothing => {}
        Next::Publish => worker::publish(inner, start.started, state),
        Next::Mark(rows, marker) => {
            let text = session.file.reads_as();
            let mode = session.view.mode;
            let bytes = taken.bytes(inner, &session.file, &marker.turn);
            drop(state);
            let marks = match rows {
                Shown::Text(rows) => {
                    let read = catch_unwind(AssertUnwindSafe(|| {
                        row_marks(&Blocks::new(bytes.as_ref()?), text?.encoding(), &marker, &rows).ok()
                    }));
                    // Without the rows beside them a match over the edge alone is not marked.
                    Marks::Text(read.ok().flatten().unwrap_or_else(|| marker.marks(None, &rows, None)))
                }
                Shown::Hex(mut rows) => {
                    for row in &mut rows {
                        row.marks.clear();
                    }
                    // Without the bytes beside them the place found alone is marked.
                    let _unread = catch_unwind(AssertUnwindSafe(|| marker.mark_bytes(bytes.as_ref()?, &mut rows).ok()));
                    Marks::Hex(rows.into_iter().map(|row| row.marks).collect())
                }
            };
            // Another place takes the turn away, and its rows come with their own marks.
            worker::answer(inner, start, &taken.for_turn(mode, marker.turn.clone()), |session| {
                session.tell_marks(marks, &marker.finder);
            });
        }
        Next::Read(asked) => {
            drop(state);
            if worker::read_found(inner, start, taken) == Err(ContentError::Changed) {
                if asked.is_again {
                    worker::show_again(inner, start, taken);
                } else {
                    again(inner, start, taken, asked);
                }
            }
        }
        Next::Again(asked) => {
            drop(state);
            again(inner, start, taken, asked);
        }
    }
}

impl Session {
    /// Marks the rows shown.
    fn tell_marks(&mut self, marks: Marks, finder: &Arc<Finder>) {
        match (&mut self.view.body, marks) {
            (ViewerBody::Text(body), Marks::Text(marks)) => {
                body.rows.iter_mut().zip(marks).for_each(|(row, marks)| row.marks = marks);
                self.search.keep_marks(&mut body.rows, Some(finder));
                body.gone = self.gone;
            }
            (ViewerBody::Hex(body), Marks::Hex(marks)) => {
                body.rows.iter_mut().zip(marks).for_each(|(row, marks)| row.marks = marks);
                self.search.keep_byte_marks(&mut body.rows, Some(finder));
                body.gone = self.gone;
            }
            _ => {}
        }
    }
}

/// Looks at the file that changed under the search, unless that was done since, and begins the search anew, once.
fn again(inner: &Arc<Inner>, start: &Start, taken: &Taken, asked: Asked) {
    let is_new = {
        let mut state = inner.state.lock_lenient();
        state.viewers.worked_by(start.started).is_some_and(|session| {
            session.leave_found(asked.number);
            session.file.stamp != asked.stamp
        })
    };
    if !is_new {
        worker::show_again(inner, start, taken);
    }
    if let Some(session) = inner.state.lock_lenient().viewers.worked_by(start.started) {
        session.find_again(asked);
    }
}

#[cfg(test)]
mod tests {
    use commander_core::FindHow;

    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn a_node_found_in_the_file_as_it_was_opens_nothing() {
            let stamp = |modified_ns| Some(FileStamp { device: 1, inode: 1, size: 5, modified_ns });
            let query = FindQuery { text: "a".to_owned(), how: FindHow::Text, match_case: false, whole_words: false };
            let finder = Arc::new(Finder::text(&query, TextEncoding::UTF_8).unwrap());
            let point = TextPoint { offset: 3, column: 0 };
            let answer = Some(Answer::Found { finder, from: point, to: point });
            let asked = Asked { stamp: stamp(1), answer, ..Asked::new(1, query, false, false) };
            let search = Search { asked: Some(asked), ..Search::default() };

            assert_eq!((search.to_reveal(stamp(2)), search.to_reveal(stamp(1))), (None, Some(3)));
        }

        #[test]
        fn a_search_that_is_cancelled_within_a_block_runs_the_expression_no_more() {
            for back in [false, true] {
                let bytes = ShownBytes::held(&Arc::new("a".repeat(2_000).into_bytes()));
                let query =
                    FindQuery { text: "(.*x)?".to_owned(), how: FindHow::Regex, match_case: false, whole_words: false };
                let finder = Finder::text(&query, TextEncoding::UTF_8).unwrap();
                let job = Job {
                    bytes,
                    lines: Lines::default(),
                    query,
                    encoding: TextEncoding::UTF_8,
                    mode: ViewerMode::Text,
                    rows: None,
                    back,
                    from: Origin::Place(if back { ViewerPlace::End } else { ViewerPlace::Start }),
                    finder: None,
                    cancel: CancelToken::new(),
                };
                let mut looks = 0;

                let found = look_through(&job, &finder, |_| {
                    looks += 1;
                    if looks == 3 {
                        job.cancel.cancel();
                    }
                });

                assert_eq!((found, looks), (Ok(None), 3), "back: {back}");
            }
        }
    }
}
