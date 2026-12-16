//! A network volume's folders, read on threads nobody has to wait for: a server that went away holds a listing for its
//! limit at most.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use commander_core::{CancelToken, Capabilities, Entry, FolderSource, ListingSink, SourceError, ZoneState};

use crate::spaces::{Told, locked};

/// The name of every thread that lists a slow volume.
const THREAD_NAME: &str = "commander-slow-listing";

/// The longest a waiter goes without a look at its token.
const SLICE: Duration = Duration::from_millis(50);

/// How long a slow volume is waited for; the app gives 5 s.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlowLimits {
    /// How long a listing of a network volume may go without an entry read or an end; `Duration::MAX` is no limit. A
    /// slow link that moves is never over it.
    pub listing: Duration,
}

/// A source whose listings run on a thread of their own and are refused when nothing is read within the limit.
///
/// A thread that hangs is left to itself, and while it is over its limit no other begins on its mount. What it brings
/// late says only that the volume answers again: its entries are of a moment that is over, and nobody gets them.
pub(crate) struct LimitedSource {
    inner: Arc<dyn FolderSource>,
    answers: Arc<Answers>,
    limit: Duration,
}

impl LimitedSource {
    /// `inner`, a source of the mount of `answers`, with `limit` on each of its listings.
    pub(crate) fn new(inner: Arc<dyn FolderSource>, answers: Arc<Answers>, limit: Duration) -> Self {
        Self { inner, answers, limit }
    }
}

impl FolderSource for LimitedSource {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    /// A cancel is heard within `SLICE`; the thread's own token is cancelled then.
    fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
        if cancel.is_cancelled() {
            return Err(SourceError::Cancelled);
        }
        let begun = self.answers.change(|heard| heard.begin(Instant::now(), self.limit));
        let number = begun.ok_or(SourceError::NotAnswering)?;
        let (tell, told) = channel();
        let token = CancelToken::new();
        self.start(folder, Thread { answers: Arc::downgrade(&self.answers), number, token: token.clone(), tell });
        loop {
            if cancel.is_cancelled() {
                self.answers.change(|heard| heard.leave(number));
                token.cancel();
                return Err(SourceError::Cancelled);
            }
            // One that has ended has no time left to wait for: its end is in the channel.
            let left = self.answers.change(|heard| heard.left(number, Instant::now())).unwrap_or_default();
            match told.recv_timeout(left.min(SLICE)) {
                Ok(Brought::Page(entries)) => sink.page(entries),
                Ok(Brought::End(result)) => return result,
                Err(RecvTimeoutError::Timeout) => {
                    if self.answers.change(|heard| heard.give_up(number, Instant::now())) {
                        return Err(SourceError::NotAnswering);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => {
                    // The thread could not start.
                    self.answers.change(|heard| heard.end(number, false));
                    return Err(SourceError::Failed);
                }
            }
        }
    }
}

impl LimitedSource {
    /// Lists `folder` on a thread of its own, which nobody joins. One that cannot start drops `thread`, and so its end
    /// of the channel.
    fn start(&self, folder: &Path, mut thread: Thread) {
        let (source, folder) = (Arc::clone(&self.inner), folder.to_path_buf());
        let _ = thread::Builder::new().name(THREAD_NAME.to_owned()).spawn(move || {
            let token = thread.token.clone();
            let listed = catch_unwind(AssertUnwindSafe(|| source.list(&folder, &token, &mut thread)));
            thread.end(listed.unwrap_or(Err(SourceError::Failed)));
        });
    }
}

/// What the thread of a listing brings its waiter.
enum Brought {
    Page(Vec<Entry>),
    End(Result<(), SourceError>),
}

/// The thread's side of a listing. It may hang for good, so it holds its mount by a `Weak`.
struct Thread {
    answers: Weak<Answers>,
    number: u64,
    token: CancelToken,
    tell: Sender<Brought>,
}

impl Thread {
    /// The disk gave something: `hand_on` gives it to the waiter, under the lock. With nobody waiting the thread ends.
    fn brings(&self, hand_on: impl FnOnce(&Sender<Brought>) -> bool) {
        let is_taken = self.answers.upgrade().is_some_and(|answers| {
            answers.change(|heard| heard.brought(self.number, Instant::now()) && hand_on(&self.tell))
        });
        if !is_taken {
            self.token.cancel();
        }
    }

    fn end(self, result: Result<(), SourceError>) {
        let is_answer = match result {
            Ok(()) | Err(SourceError::NotFound | SourceError::NotAFolder | SourceError::PermissionDenied) => true,
            // A cancelled one may have looked at its token alone; what it read before was an answer then.
            Err(_) => false,
        };
        let Some(answers) = self.answers.upgrade() else { return };
        answers.change(|heard| {
            if heard.end(self.number, is_answer) {
                let _ = self.tell.send(Brought::End(result));
            }
        });
    }
}

impl ListingSink for Thread {
    /// Sent under the lock, so a waiter that gives up has either got the page or gave up before it.
    fn page(&mut self, entries: Vec<Entry>) {
        self.brings(|tell| tell.send(Brought::Page(entries)).is_ok());
    }

    fn entry_read(&mut self) {
        self.brings(|_| true);
    }
}

/// Whether one mount answers. Each mount has its own, so a late answer of an earlier one changes nothing of the next.
pub(crate) struct Answers {
    heard: Mutex<Heard>,
    told: Told,
}

impl Answers {
    /// Of a mount that was not asked yet; `told` is called when it falls silent and when it answers again.
    pub(crate) fn new(told: Told) -> Self {
        Self { heard: Mutex::default(), told }
    }

    /// `NotAnswering` or `Ready`.
    pub(crate) fn state(&self) -> ZoneState {
        if locked(&self.heard).is_silent { ZoneState::NotAnswering } else { ZoneState::Ready }
    }

    /// Changes what is known, and tells with no lock held when the mount fell silent by it or answers again.
    fn change<T>(&self, change: impl FnOnce(&mut Heard) -> T) -> T {
        let mut heard = locked(&self.heard);
        let was_silent = heard.is_silent;
        let changed = change(&mut heard);
        let is_news = heard.is_silent != was_silent;
        drop(heard);
        if is_news {
            self.told.tell();
        }
        changed
    }
}

/// What is known of one mount. Every decision between a thread and its waiter is made here, under one lock.
#[derive(Default)]
struct Heard {
    is_silent: bool,
    /// The listings whose threads have not come back, by number.
    under_way: BTreeMap<u64, Listing>,
    last_number: u64,
}

/// A listing under way.
struct Listing {
    /// When it began, or read its last entry.
    heard_at: Instant,
    limit: Duration,
    /// Not given up and not cancelled.
    is_waited_for: bool,
}

impl Listing {
    /// How long it may still go without an entry or an end.
    fn left(&self, now: Instant) -> Duration {
        self.limit.saturating_sub(now.saturating_duration_since(self.heard_at))
    }

    fn is_over(&self, now: Instant) -> bool {
        self.left(now).is_zero()
    }
}

impl Heard {
    /// The number of a new listing, or `None` when one is over its limit and its thread has not come back: the mount
    /// is silent then, and gets no other thread.
    fn begin(&mut self, now: Instant, limit: Duration) -> Option<u64> {
        if self.under_way.values().any(|listing| listing.is_over(now)) {
            self.is_silent = true;
            return None;
        }
        self.last_number += 1;
        self.under_way.insert(self.last_number, Listing { heard_at: now, limit, is_waited_for: true });
        Some(self.last_number)
    }

    /// How long the listing may still be waited for; `None` when it has ended.
    fn left(&self, number: u64, now: Instant) -> Option<Duration> {
        self.under_way.get(&number).map(|listing| listing.left(now))
    }

    /// Its waiter saw nothing come: whether it goes, and the mount is silent. Not when the listing ended, read an
    /// entry or brought a page meanwhile.
    fn give_up(&mut self, number: u64, now: Instant) -> bool {
        let Some(listing) = self.under_way.get_mut(&number).filter(|listing| listing.is_over(now)) else {
            return false;
        };
        listing.is_waited_for = false;
        self.is_silent = true;
        true
    }

    /// Its waiter was cancelled.
    fn leave(&mut self, number: u64) {
        if let Some(listing) = self.under_way.get_mut(&number) {
            listing.is_waited_for = false;
        }
    }

    /// It read an entry or brought a page, so the mount answers: whether somebody waits for it. Its limit begins anew.
    fn brought(&mut self, number: u64, now: Instant) -> bool {
        self.is_silent = false;
        self.under_way.get_mut(&number).is_some_and(|listing| {
            listing.heard_at = now;
            listing.is_waited_for
        })
    }

    /// Its thread came back: whether somebody waits for it. An end that is no answer leaves the mount as it was.
    fn end(&mut self, number: u64, is_answer: bool) -> bool {
        if is_answer {
            self.is_silent = false;
        }
        self.under_way.remove(&number).is_some_and(|listing| listing.is_waited_for)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::Receiver;

    use commander_core::EntryKind;

    use super::*;

    const GUARD: Duration = Duration::from_secs(10);
    const LIMIT: Duration = Duration::from_secs(5);

    /// A source whose every listing does what the test says. It never looks at its token, as a hanging system call.
    struct Source(Sender<Asked>);

    /// A listing under way, on the thread that runs it. Dropped, it fails.
    struct Asked {
        cancel: CancelToken,
        steps: Sender<Step>,
        paged: Receiver<()>,
        ended: Receiver<()>,
    }

    enum Step {
        /// One entry read, its page not full yet.
        Entry,
        Page(Vec<Entry>),
        End(Result<(), SourceError>),
        Panic,
    }

    thread_local! {
        /// Goes with the thread: all that its listing led to is done then.
        static LISTING: RefCell<Option<Sender<()>>> = const { RefCell::new(None) };
    }

    impl FolderSource for Source {
        fn capabilities(&self) -> Capabilities {
            Capabilities::all()
        }

        fn list(&self, _: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
            let (steps, said) = channel();
            let ((page, paged), (listing, ended)) = (channel(), channel());
            LISTING.set(Some(listing));
            let _ = self.0.send(Asked { cancel: cancel.clone(), steps, paged, ended });
            loop {
                match said.recv() {
                    Ok(Step::Entry) => {
                        sink.entry_read();
                        let _ = page.send(());
                    }
                    Ok(Step::Page(entries)) => {
                        sink.page(entries);
                        let _ = page.send(());
                    }
                    Ok(Step::End(result)) => return result,
                    Ok(Step::Panic) => std::panic::resume_unwind(Box::new("a source that breaks")),
                    Err(_) => return Err(SourceError::Failed),
                }
            }
        }
    }

    impl Asked {
        /// Brings a page, and waits until the thread did with it all it does.
        #[track_caller]
        fn pages(&self, names: &[&str]) {
            self.steps.send(Step::Page(entries(names))).unwrap();
            self.paged.recv_timeout(GUARD).unwrap();
        }

        /// Reads an entry, and waits until the thread told it.
        #[track_caller]
        fn reads_an_entry(&self) {
            self.steps.send(Step::Entry).unwrap();
            self.paged.recv_timeout(GUARD).unwrap();
        }

        /// Ends, and waits until the thread is gone.
        #[track_caller]
        fn ends(self, result: Result<(), SourceError>) {
            self.ends_by(Step::End(result));
        }

        #[track_caller]
        fn ends_by(self, step: Step) {
            self.steps.send(step).unwrap();
            assert_eq!(self.ended.recv_timeout(GUARD), Err(RecvTimeoutError::Disconnected));
        }
    }

    fn entries(names: &[&str]) -> Vec<Entry> {
        names.iter().map(|name| Entry::new(*name, EntryKind::File, 1)).collect()
    }

    /// What a listing gave: its result and the pages that came.
    type Listed = (Result<(), SourceError>, Vec<Vec<Entry>>);

    struct Pages(Vec<Vec<Entry>>);

    impl ListingSink for Pages {
        fn page(&mut self, entries: Vec<Entry>) {
            self.0.push(entries);
        }
    }

    fn list(source: &LimitedSource, cancel: &CancelToken) -> Listed {
        let mut pages = Pages(Vec::new());
        let result = source.list(Path::new("/share"), cancel, &mut pages);
        (result, pages.0)
    }

    /// One mount, the listings its source was asked for, and how often the watcher was called.
    struct Setup {
        source: Arc<Source>,
        answers: Arc<Answers>,
        asks: Receiver<Asked>,
        told: Arc<AtomicUsize>,
    }

    impl Setup {
        fn new() -> Self {
            let (ask, asks) = channel();
            let (told, count) = (Told::default(), Arc::new(AtomicUsize::new(0)));
            let counted = Arc::clone(&count);
            told.set(Box::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
            }));
            Self { source: Arc::new(Source(ask)), answers: Arc::new(Answers::new(told)), asks, told: count }
        }

        /// A mount that fell silent, and its thread that hangs.
        #[track_caller]
        fn silent() -> (Self, Asked) {
            let setup = Self::new();
            assert_eq!(setup.list(Duration::ZERO), (Err(SourceError::NotAnswering), Vec::new()));
            assert_eq!(setup.seen(), (ZoneState::NotAnswering, 1));
            let hanging = setup.asked();
            (setup, hanging)
        }

        fn limited(&self, limit: Duration) -> LimitedSource {
            LimitedSource::new(Arc::clone(&self.source) as _, Arc::clone(&self.answers), limit)
        }

        fn list(&self, limit: Duration) -> Listed {
            list(&self.limited(limit), &CancelToken::new())
        }

        /// A listing without a limit, waited for on another thread, once its source was asked.
        #[track_caller]
        fn listing(&self, cancel: &CancelToken) -> (Asked, Receiver<Listed>) {
            let (source, cancel) = (self.limited(Duration::MAX), cancel.clone());
            let (send, listed) = channel();
            thread::spawn(move || send.send(list(&source, &cancel)));
            (self.asked(), listed)
        }

        #[track_caller]
        fn asked(&self) -> Asked {
            self.asks.recv_timeout(GUARD).expect("the source is asked within the guard")
        }

        /// The state, and how often the watcher was called.
        fn seen(&self) -> (ZoneState, usize) {
            (self.answers.state(), self.told.load(Ordering::SeqCst))
        }

        /// A new listing is answered: no thread stands in its way.
        #[track_caller]
        fn assert_lists(&self) {
            let (asked, listed) = self.listing(&CancelToken::new());
            asked.ends(Ok(()));
            assert_eq!(listed.recv_timeout(GUARD).unwrap(), (Ok(()), Vec::new()));
            assert_eq!(self.answers.state(), ZoneState::Ready);
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_silent_listing_is_not_answering() {
            let (setup, _hanging) = Setup::silent();

            assert_eq!(setup.answers.state().refusal(), Some(SourceError::NotAnswering));
        }

        #[test]
        fn a_silent_volume_refuses_at_once_and_starts_no_thread() {
            let (setup, _hanging) = Setup::silent();

            for _ in 0..20 {
                // Without a limit, so a listing that began would never come back.
                assert_eq!(setup.list(Duration::MAX), (Err(SourceError::NotAnswering), Vec::new()));
            }

            assert!(setup.asks.try_recv().is_err());
            assert_eq!(setup.seen(), (ZoneState::NotAnswering, 1));
        }

        #[test]
        fn a_late_listing_gives_the_volume_back_and_no_rows() {
            for end in
                [Ok(()), Err(SourceError::NotFound), Err(SourceError::NotAFolder), Err(SourceError::PermissionDenied)]
            {
                let setup = Setup::new();
                let mut rows = Pages(Vec::new());
                let source = setup.limited(Duration::ZERO);
                let result = source.list(Path::new("/share"), &CancelToken::new(), &mut rows);
                assert_eq!(result, Err(SourceError::NotAnswering));

                setup.asked().ends(end);

                assert_eq!(rows.0, Vec::<Vec<Entry>>::new());
                assert_eq!(setup.seen(), (ZoneState::Ready, 2), "{end:?}");
                setup.assert_lists();
            }
        }

        #[test]
        fn a_late_page_gives_the_volume_back_and_cancels_its_thread() {
            let (setup, hanging) = Setup::silent();
            assert!(!hanging.cancel.is_cancelled());

            hanging.pages(&["late"]);

            assert!(hanging.cancel.is_cancelled());
            assert_eq!(setup.seen(), (ZoneState::Ready, 2));
            hanging.ends(Err(SourceError::Cancelled));
            assert_eq!(setup.seen(), (ZoneState::Ready, 2));
            setup.assert_lists();
        }

        #[test]
        fn a_late_entry_gives_the_volume_back_and_cancels_its_thread() {
            let (setup, hanging) = Setup::silent();

            hanging.reads_an_entry();

            assert!(hanging.cancel.is_cancelled());
            assert_eq!(setup.seen(), (ZoneState::Ready, 2));
        }

        #[test]
        fn a_cancelled_listing_that_comes_back_is_no_answer() {
            let setup = Setup::new();
            let cancel = CancelToken::new();
            let (cancelled, listed) = setup.listing(&cancel);
            cancel.cancel();
            assert_eq!(listed.recv_timeout(GUARD).unwrap().0, Err(SourceError::Cancelled));
            assert_eq!(setup.list(Duration::ZERO).0, Err(SourceError::NotAnswering));
            setup.asked().ends(Err(SourceError::Failed));

            // It may have looked at its token alone, and never asked the disk.
            assert!(cancelled.cancel.is_cancelled());
            cancelled.ends(Err(SourceError::Cancelled));

            assert_eq!(setup.seen(), (ZoneState::NotAnswering, 1));
            setup.assert_lists();
        }

        #[test]
        fn a_page_whose_reading_stands_still_is_silent() {
            let (mut heard, start) = (Heard::default(), Instant::now());
            let number = heard.begin(start, LIMIT).unwrap();
            let last = start + Duration::from_secs(4);
            assert!(heard.brought(number, last));

            assert!(!heard.give_up(number, start + LIMIT));
            assert!(heard.give_up(number, last + LIMIT));
            assert!(heard.is_silent);
        }

        #[test]
        fn a_late_failure_leaves_it_silent_and_asks_anew() {
            for end in [
                Step::End(Err(SourceError::Failed)),
                Step::End(Err(SourceError::Gone)),
                Step::End(Err(SourceError::Cancelled)),
                Step::Panic,
            ] {
                let (setup, hanging) = Setup::silent();

                hanging.ends_by(end);

                assert_eq!(setup.seen(), (ZoneState::NotAnswering, 1));
                setup.assert_lists();
                assert_eq!(setup.seen(), (ZoneState::Ready, 2));
            }
        }

        #[test]
        fn a_cancel_ends_a_listing_that_hangs() {
            let setup = Setup::new();
            let cancel = CancelToken::new();
            let (hanging, listed) = setup.listing(&cancel);
            hanging.pages(&["early"]);

            cancel.cancel();

            assert_eq!(listed.recv_timeout(GUARD).unwrap().0, Err(SourceError::Cancelled));
            assert!(hanging.cancel.is_cancelled(), "the thread ends as soon as it can");
            setup.assert_lists();
            hanging.ends(Err(SourceError::Cancelled));
            assert_eq!(setup.seen(), (ZoneState::Ready, 0));
        }

        #[test]
        fn a_listing_cancelled_before_it_begins_starts_no_thread() {
            let setup = Setup::new();
            let cancel = CancelToken::new();
            cancel.cancel();

            let listed = list(&setup.limited(Duration::MAX), &cancel);

            assert_eq!(listed, (Err(SourceError::Cancelled), Vec::new()));
            assert!(setup.asks.try_recv().is_err());
        }

        #[test]
        fn a_panic_is_a_failed_listing() {
            let setup = Setup::new();
            let (asked, listed) = setup.listing(&CancelToken::new());

            asked.ends_by(Step::Panic);

            assert_eq!(listed.recv_timeout(GUARD).unwrap(), (Err(SourceError::Failed), Vec::new()));
            assert_eq!(setup.seen(), (ZoneState::Ready, 0));
            setup.assert_lists();
        }

        #[test]
        fn a_cancelled_listing_over_its_limit_refuses_the_next() {
            let (mut heard, start) = (Heard::default(), Instant::now());
            let cancelled = heard.begin(start, LIMIT).unwrap();
            heard.leave(cancelled);
            let second = heard.begin(start + Duration::from_secs(4), LIMIT).expect("it is not over its limit yet");
            heard.end(second, true);
            assert!(!heard.is_silent);

            assert_eq!(heard.begin(start + LIMIT, LIMIT), None);
            assert!(heard.is_silent);

            assert!(!heard.brought(cancelled, start + LIMIT), "nobody gets its page");
            assert!(!heard.is_silent);
            assert!(heard.begin(start + LIMIT, LIMIT).is_some());
        }

        #[test]
        fn a_listing_that_ended_as_it_was_given_up_is_taken() {
            let start = Instant::now();
            let begun = || {
                let mut heard = Heard::default();
                let number = heard.begin(start, LIMIT).unwrap();
                (heard, number)
            };

            let (mut heard, number) = begun();
            assert!(heard.end(number, true), "ended first: its waiter takes the end");
            assert!(!heard.give_up(number, start + LIMIT));
            assert!(!heard.is_silent);

            let (mut heard, number) = begun();
            assert!(heard.brought(number, start + LIMIT), "a page first: its waiter goes on");
            assert!(!heard.give_up(number, start + LIMIT));
            assert!(!heard.is_silent);

            let (mut heard, number) = begun();
            assert!(heard.give_up(number, start + LIMIT));
            assert!(heard.is_silent);
            assert!(!heard.end(number, true), "given up first: nobody takes the end");
            assert!(!heard.is_silent, "but the volume answers");
        }

        #[test]
        fn the_watcher_may_list_the_zones() {
            let setup = Setup::new();
            let (send, states) = channel();
            let answers = Arc::downgrade(&setup.answers);
            setup.answers.told.set(Box::new(move || {
                let state = answers.upgrade().map(|answers| answers.state());
                send.send(state).unwrap_or_default();
            }));

            assert_eq!(setup.list(Duration::ZERO).0, Err(SourceError::NotAnswering));
            setup.asked().ends(Ok(()));

            let states: Vec<_> = states.try_iter().collect();
            assert_eq!(states, [Some(ZoneState::NotAnswering), Some(ZoneState::Ready)]);
        }

        #[test]
        fn a_thread_that_hangs_keeps_nothing_of_the_mount() {
            let (Setup { source: _, answers, asks: _, told }, hanging) = Setup::silent();
            let dropped = Arc::downgrade(&answers);

            drop(answers);

            assert!(dropped.upgrade().is_none());
            hanging.pages(&["late"]);
            assert!(hanging.cancel.is_cancelled());
            hanging.ends(Ok(()));
            assert_eq!(told.load(Ordering::SeqCst), 1);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_listing_in_pages_comes_whole_and_in_order() {
            let setup = Setup::new();
            let (asked, listed) = setup.listing(&CancelToken::new());

            asked.pages(&["b", "a"]);
            asked.pages(&["c"]);
            asked.ends(Ok(()));

            let whole = (Ok(()), vec![entries(&["b", "a"]), entries(&["c"])]);
            assert_eq!(listed.recv_timeout(GUARD).unwrap(), whole);
            assert_eq!(setup.seen(), (ZoneState::Ready, 0));
        }

        #[test]
        fn an_error_of_the_source_is_the_listings() {
            for error in [SourceError::NotFound, SourceError::PermissionDenied, SourceError::Failed] {
                let setup = Setup::new();
                let (asked, listed) = setup.listing(&CancelToken::new());

                asked.ends(Err(error));

                assert_eq!(listed.recv_timeout(GUARD).unwrap(), (Err(error), Vec::new()));
                assert_eq!(setup.seen(), (ZoneState::Ready, 0));
            }
        }

        #[test]
        fn a_later_listing_makes_it_ready() {
            let setup = Setup::new();
            let (slow, listed) = setup.listing(&CancelToken::new());
            assert_eq!(setup.list(Duration::ZERO).0, Err(SourceError::NotAnswering));
            let _hanging = setup.asked();
            assert_eq!(setup.seen(), (ZoneState::NotAnswering, 1));

            slow.pages(&["a"]);

            assert_eq!(setup.seen(), (ZoneState::Ready, 2));
            slow.ends(Ok(()));
            assert_eq!(listed.recv_timeout(GUARD).unwrap(), (Ok(()), vec![entries(&["a"])]));
        }

        #[test]
        fn a_page_begins_the_limit_anew() {
            let (mut heard, start) = (Heard::default(), Instant::now());
            let second = Duration::from_secs(1);
            let number = heard.begin(start, LIMIT).unwrap();
            assert_eq!(heard.left(number, start + second), Some(4 * second));

            assert!(heard.brought(number, start + 3 * second));

            assert_eq!(heard.left(number, start + 4 * second), Some(4 * second));
            assert!(!heard.give_up(number, start + 7 * second));
            assert_eq!(heard.left(number, start + 8 * second), Some(Duration::ZERO));
            assert!(heard.give_up(number, start + 8 * second));
        }

        #[test]
        fn a_page_that_fills_slowly_is_never_silent() {
            let (mut heard, start) = (Heard::default(), Instant::now());
            let number = heard.begin(start, LIMIT).unwrap();

            // 32 entries, 4 s each: more than two minutes without a page.
            for entry in 1..=32 {
                let read = start + entry * Duration::from_secs(4);
                assert!(!heard.give_up(number, read));
                assert!(heard.brought(number, read));
                let other = heard.begin(read, LIMIT).expect("and another listing may begin");
                heard.end(other, true);
            }

            assert!(!heard.is_silent);
        }

        #[test]
        fn the_entries_of_a_listing_waited_for_do_not_cancel_it() {
            let setup = Setup::new();
            let (asked, listed) = setup.listing(&CancelToken::new());

            asked.reads_an_entry();
            assert!(!asked.cancel.is_cancelled());
            asked.pages(&["a"]);
            asked.ends(Ok(()));

            assert_eq!(listed.recv_timeout(GUARD).unwrap(), (Ok(()), vec![entries(&["a"])]));
        }

        #[test]
        fn a_listing_without_a_limit_is_never_over_it() {
            let (mut heard, start) = (Heard::default(), Instant::now());
            let number = heard.begin(start, Duration::MAX).unwrap();
            let late = start + Duration::from_hours(24);

            assert!(heard.left(number, late).is_some_and(|left| left > SLICE));
            assert!(!heard.give_up(number, late));
            assert!(heard.begin(late, Duration::MAX).is_some());
        }
    }
}
