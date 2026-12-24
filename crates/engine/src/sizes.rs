//! Folder sizes: a sizing marks its folders `Counting` and walks them one after another on a worker of its own.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{
    ByteSize, CancelToken, CommandError, EntryId, EntryKind, PANEL_COUNTING, PanelId, SizeScope, SizeView, SortKey,
    Tally, Text, TextArg, ZoneKey, core_text,
};

use crate::engine::Inner;
use crate::sorting::{SortJob, prepare_sort, run_sorts, spawn_sorts};
use crate::state::State;
use crate::viewer;
use crate::walk::{Stopped, walk};

/// The name of every sizing thread.
const THREAD_NAME: &str = "commander-sizing";

/// The name of every counting thread.
const COUNTING_THREAD_NAME: &str = "commander-counting";

/// How often a worker publishes, at most, in milliseconds of `Clock::millis` (decision 15).
pub(crate) const PUBLISH_EVERY: u64 = 100;

/// At most one publish every `PUBLISH_EVERY` milliseconds; plan 04's breakdown reuses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Throttle {
    last: u64,
}

impl Throttle {
    /// A throttle whose last publish was at `now` (the command published when it started the work).
    pub(crate) fn new(now: u64) -> Self {
        Self { last: now }
    }

    /// Whether a publish is due at `now`: `PUBLISH_EVERY` or more since the last one; a due publish is counted as made.
    /// A clock that goes back is never due until it passes the last publish again.
    pub(crate) fn due(&mut self, now: u64) -> bool {
        let due = now.checked_sub(self.last).is_some_and(|since| since >= PUBLISH_EVERY);
        if due {
            self.last = now;
        }
        due
    }
}

/// One sizing: the panel, its zone's source key, the folders (row id and path) in order, its token.
#[derive(Debug)]
pub(crate) struct Sizing {
    panel: PanelId,
    key: ZoneKey,
    folders: Vec<(EntryId, PathBuf)>,
    cancel: CancelToken,
}

/// Under the lock: marks `folders` `Counting` (`Panel::set_size`), registers a token in `state.sizings[panel]` and
/// returns the sizing; `None` when `folders` is empty or the panel's zone is unknown or leaving. Queues nothing.
pub(crate) fn prepare_sizing(state: &mut State, panel: PanelId, folders: Vec<(EntryId, PathBuf)>) -> Option<Sizing> {
    let zone = state.panels.get(panel).location().zone;
    if folders.is_empty() || state.zones.closed(zone).is_some() {
        return None;
    }
    let key = state.zones.info(zone)?.key.clone();
    let shown = state.panels.get_mut(panel);
    for (entry, _) in &folders {
        shown.set_size(*entry, SizeView::Counting);
    }
    let cancel = CancelToken::new();
    state.sizings.entry(panel).or_default().push(cancel.clone());
    Some(Sizing { panel, key, folders, cancel })
}

/// Starts the worker `commander-sizing`; when the thread cannot start, the folders go back to `Unknown` and the panel
/// is published.
pub(crate) fn spawn_sizing(inner: &Arc<Inner>, sizing: Sizing) {
    let sizing = Arc::new(sizing);
    let (worker, job) = (Arc::clone(inner), Arc::clone(&sizing));
    let spawned = inner.workers.spawn(THREAD_NAME, move || {
        let mut done = 0;
        // A walk that panics ends its sizing: the folders not sized go back to `Unknown`, never stuck `Counting`.
        let _ = catch_unwind(AssertUnwindSafe(|| size_each(&worker, &job, &mut done)));
        end(&worker, &job, done);
    });
    if spawned.is_err() {
        end(inner, &sizing, 0);
    }
}

/// Walks the folders in order; each size is stored while the token holds, and the panel published when the throttle
/// says so. `done` counts the folders stored. No source, or one that is lost: nothing more is stored.
fn size_each(inner: &Arc<Inner>, sizing: &Sizing, done: &mut usize) {
    let Some(source) = inner.ports.zones.source(&sizing.key) else {
        return;
    };
    let mut throttle = Throttle::new(inner.ports.clock.millis());
    for (entry, path) in &sizing.folders {
        let mut tally = Tally::default();
        let reader = (&inner.readers, &sizing.key);
        if walk(source.as_ref(), reader, path, &sizing.cancel, &mut tally, &mut |_| {}).is_err() {
            return;
        }
        let mut state = inner.state.lock_lenient();
        if sizing.cancel.is_cancelled() {
            return;
        }
        let size = SizeView::Counted { bytes: tally.bytes, partial: tally.unreadable > 0 };
        state.panels.get_mut(sizing.panel).set_size(*entry, size);
        *done += 1;
        if throttle.due(inner.ports.clock.millis()) {
            state.queue_panel(sizing.panel);
        }
        drop(state);
        inner.send_events();
    }
}

/// The worker's end: unless its token was cancelled, the folders from `done` on go back to `Unknown` (none when every
/// folder was stored) and the panel is queued or, by size, sorted; the token is cancelled and dropped from
/// `state.sizings`; then the events are sent.
fn end(inner: &Arc<Inner>, sizing: &Sizing, done: usize) {
    let mut state = inner.state.lock_lenient();
    let mut sort = None;
    if !sizing.cancel.is_cancelled() {
        let shown = state.panels.get_mut(sizing.panel);
        for (entry, _) in sizing.folders.iter().skip(done) {
            shown.set_size(*entry, SizeView::Unknown);
        }
        sort = queue_or_sort(&mut state, sizing.panel);
    }
    finish_token(&mut state, sizing.panel, &sizing.cancel);
    drop(state);
    inner.send_events();
    run_sorts(inner, sort.as_slice());
}

/// Under the lock, once the sizes of the rows are final: the sort of a panel asked by size, which publishes it in one
/// event with its rows in place; any other panel is queued as it is.
fn queue_or_sort(state: &mut State, panel: PanelId) -> Option<SortJob> {
    let sort = sort_by_size(state, panel);
    if sort.is_none() {
        state.queue_panel(panel);
    }
    sort
}

/// Under the lock: the sort that takes the sizes of `panel`'s folders in; `None` when it is not asked by size.
fn sort_by_size(state: &mut State, panel: PanelId) -> Option<SortJob> {
    (state.panels.get(panel).asked().sort.key == SortKey::Size).then(|| prepare_sort(state, panel))
}

/// Under the lock: a worker's own token is done; it is cancelled and `state.sizings[panel]` keeps only the tokens not
/// cancelled.
fn finish_token(state: &mut State, panel: PanelId, own: &CancelToken) {
    own.cancel();
    if let Some(tokens) = state.sizings.get_mut(&panel) {
        tokens.retain(|token| !token.is_cancelled());
        if tokens.is_empty() {
            state.sizings.remove(&panel);
        }
    }
}

/// Under the lock: cancels every sizing and counting of `panel` (the tokens are taken out of `state.sizings`) and sets
/// its `Counting` rows `Unknown`; when a token was cancelled or a row changed, a listed panel says its summary again
/// and `true` is returned.
pub(crate) fn cancel_sizings(state: &mut State, panel: PanelId) -> bool {
    let tokens = state.sizings.remove(&panel).unwrap_or_default();
    for token in &tokens {
        token.cancel();
    }
    let shown = state.panels.get_mut(panel);
    let cancelled = shown.forget_counting() || !tokens.is_empty();
    if cancelled && shown.is_ready() {
        shown.refresh_status();
    }
    cancelled
}

/// `Engine::size_folders`.
pub(crate) fn size_folders(inner: &Arc<Inner>, panel: PanelId, which: SizeScope) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let folders = state.panels.get(panel).folders_to_size(which);
    let sizing = prepare_sizing(&mut state, panel, folders);
    state.queue_panel(panel);
    drop(state);
    inner.send_events();
    if let Some(sizing) = sizing {
        spawn_sizing(inner, sizing);
    }
    Ok(())
}

/// `Engine::cancel_sizing`: the folders already sized then take their places in a panel sorted by size. With nothing to
/// cancel it turns off the quick view that follows the panel.
pub(crate) fn cancel_sizing(inner: &Arc<Inner>, panel: PanelId) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    let sort = if cancel_sizings(&mut state, panel) {
        after_cancel(&mut state, panel)
    } else {
        viewer::end_quick_view_of(&inner.registry, &mut state, panel);
        None
    };
    drop(state);
    inner.send_events();
    spawn_sorts(inner, sort.into_iter().collect());
    Ok(())
}

/// Under the lock: ends every sizing and counting of `panel` as `cancel_sizing` does, the panel queued when one was
/// cancelled; the sort that puts its folders already sized in their places, to run once the lock is released.
pub(crate) fn end_sizings(state: &mut State, panel: PanelId) -> Option<SortJob> {
    if cancel_sizings(state, panel) { after_cancel(state, panel) } else { None }
}

/// Under the lock, once the sizings of `panel` were cancelled: the rest of `end_sizings`.
fn after_cancel(state: &mut State, panel: PanelId) -> Option<SortJob> {
    state.queue_panel(panel);
    if state.shut_down { None } else { sort_by_size(state, panel) }
}

/// One count: the panel, its zone's source key, the top folders (row id and path) in order, the tally of the top
/// items, its token.
#[derive(Debug)]
struct Counting {
    panel: PanelId,
    key: ZoneKey,
    folders: Vec<(EntryId, PathBuf)>,
    top: Tally,
    cancel: CancelToken,
}

/// `Engine::count_entries`; nothing while an open is pending, as for a sizing (`Panel::is_opening`).
pub(crate) fn count_entries(inner: &Arc<Inner>, panel: PanelId) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down || state.panels.get(panel).is_opening() {
        return Ok(());
    }
    let rows = state.panels.get(panel).acted_on();
    let nothing = rows.is_empty();
    let mut top = Tally::default();
    let mut folders = Vec::new();
    for (view, path) in rows {
        let bytes = if view.kind == EntryKind::Folder { 0 } else { view.size.known().map_or(0, ByteSize::get) };
        top.add(view.kind, bytes);
        if view.kind == EntryKind::Folder {
            folders.push((view.id, path));
        }
    }
    let zone = state.panels.get(panel).location().zone;
    let key = state.zones.info(zone).filter(|_| state.zones.closed(zone).is_none()).map(|info| info.key.clone());
    let has_folders = !folders.is_empty();
    // A zone that is not known or is leaving leaves the status as it is, as `size_folders` does: no tally is said as if
    // final.
    let counting = match key {
        Some(key) if has_folders => {
            let cancel = CancelToken::new();
            state.sizings.entry(panel).or_default().push(cancel.clone());
            Some(Counting { panel, key, folders, top, cancel })
        }
        _ => None,
    };
    let shown = state.panels.get_mut(panel);
    if counting.is_some() {
        shown.say(counting_text(top.bytes));
    } else if !nothing && !has_folders {
        shown.say(top.text());
    }
    state.queue_panel(panel);
    drop(state);
    inner.send_events();
    if let Some(counting) = counting {
        spawn_counting(inner, counting);
    }
    Ok(())
}

fn counting_text(bytes: ByteSize) -> Text {
    core_text(PANEL_COUNTING).with("size", TextArg::Size(bytes))
}

/// Starts the worker `commander-counting`; when the thread cannot start, the count ends without a tally.
fn spawn_counting(inner: &Arc<Inner>, counting: Counting) {
    let counting = Arc::new(counting);
    let (worker, job) = (Arc::clone(inner), Arc::clone(&counting));
    let spawned = inner.workers.spawn(COUNTING_THREAD_NAME, move || {
        let walked = catch_unwind(AssertUnwindSafe(|| count_each(&worker, &job)));
        finish_counting(&worker, &job, walked.ok().flatten());
    });
    if spawned.is_err() {
        finish_counting(inner, &counting, None);
    }
}

/// Walks the top folders in order with one running tally; each folder walked to its end gets its size. The tally of
/// everything, or `None` when the count was cancelled or has no source.
fn count_each(inner: &Arc<Inner>, job: &Counting) -> Option<Tally> {
    let source = inner.ports.zones.source(&job.key)?;
    let mut throttle = Throttle::new(inner.ports.clock.millis());
    let mut running = job.top;
    for (entry, path) in &job.folders {
        let before = running;
        let mut progress = |seen: &Tally| {
            if throttle.due(inner.ports.clock.millis()) {
                let mut state = inner.state.lock_lenient();
                if !job.cancel.is_cancelled() {
                    state.panels.get_mut(job.panel).say(counting_text(seen.bytes));
                    state.queue_panel(job.panel);
                }
                drop(state);
                inner.send_events();
            }
        };
        let walked = walk(source.as_ref(), (&inner.readers, &job.key), path, &job.cancel, &mut running, &mut progress);
        if walked == Err(Stopped::Cancelled) {
            return None;
        }
        let bytes = ByteSize::new(running.bytes.get().saturating_sub(before.bytes.get()));
        let mut state = inner.state.lock_lenient();
        if job.cancel.is_cancelled() {
            return None;
        }
        let shown = state.panels.get_mut(job.panel);
        shown.set_size(*entry, SizeView::Counted { bytes, partial: running.unreadable > before.unreadable });
        shown.say(counting_text(running.bytes));
        if walked == Err(Stopped::SourceLost) {
            // What it counted so far is the tally, partial: each folder left would ask for the source again.
            break;
        }
    }
    Some(running)
}

/// The count's end: unless its token was cancelled, the tally is said (or, without one, the summary comes back) and
/// the panel queued or, by size, sorted; the token is cancelled and dropped from `state.sizings`; then the events are
/// sent.
fn finish_counting(inner: &Arc<Inner>, job: &Counting, tally: Option<Tally>) {
    let mut state = inner.state.lock_lenient();
    let mut sort = None;
    if !job.cancel.is_cancelled() {
        let shown = state.panels.get_mut(job.panel);
        match tally {
            Some(tally) => shown.say(tally.text()),
            None if shown.is_ready() => shown.refresh_status(),
            None => {}
        }
        sort = queue_or_sort(&mut state, job.panel);
    }
    finish_token(&mut state, job.panel, &job.cancel);
    drop(state);
    inner.send_events();
    run_sorts(inner, sort.as_slice());
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use commander_core::{Event, ListingState};
        use commander_testing::{FakeFolderSource, Node};

        use super::*;
        use crate::testing::{engine_over_source, next_event, root};

        #[test]
        fn the_throttle_is_not_due_within_100_ms() {
            let mut throttle = Throttle::new(1000);
            assert!(!throttle.due(1099));
        }

        #[test]
        fn an_unknown_zone_with_folders_says_no_tally_and_starts_no_worker() {
            let tree = [Node::File("home/docs/a.txt", 1)];
            let setup = engine_over_source(FakeFolderSource::new(&root(), &tree).unwrap());
            for _ in 0..2 {
                next_event(
                    &setup.events,
                    |e| matches!(e, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
                );
            }
            let inner = setup.engine.inner();
            let mut state = inner.state.lock_lenient();
            let mut ids = crate::ids::IdCounter::new();
            state.zones.refresh(Vec::new(), &mut ids).unwrap();
            let first = state.panels.get(PanelId::Left).view(None, None).rows.entries[1].id;
            state.panels.get_mut(PanelId::Left).move_cursor(&commander_core::CursorMove::To { entry: first }).unwrap();
            drop(state);

            count_entries(inner, PanelId::Left).unwrap();

            let state = inner.state.lock_lenient();
            assert!(state.sizings.is_empty());
            assert_eq!(state.panels.get(PanelId::Left).view(None, None).status.key().as_str(), "core.panel.summary");
        }

        #[test]
        fn a_clock_going_back_is_not_due() {
            let mut throttle = Throttle::new(1000);
            assert!(!throttle.due(500));
            assert!(!throttle.due(1050));
        }
    }

    mod positive {
        use std::time::Duration;

        use commander_core::{Event, ListingState};
        use commander_testing::{FakeFolderSource, Node};

        use super::*;
        use crate::testing::{engine_over_source, next_event, root};

        #[test]
        fn the_throttle_is_due_every_100_ms() {
            let mut throttle = Throttle::new(1000);
            assert!(throttle.due(1100));
            assert!(!throttle.due(1150));
            assert!(throttle.due(1200));
        }

        #[test]
        fn shutdown_cancels_a_running_sizing() {
            let tree = [Node::File("home/slow/d.txt", 1)];
            let (source, _gate) = FakeFolderSource::new(&root(), &tree).unwrap().with_held("home/slow");
            let setup = engine_over_source(source);
            for _ in 0..2 {
                next_event(
                    &setup.events,
                    |e| matches!(e, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
                );
            }

            setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
            setup.engine.shutdown();

            assert!(setup.engine.wait_idle(Duration::from_secs(10)));
        }
    }
}
