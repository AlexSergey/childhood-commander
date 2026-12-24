//! The breakdown: where the space of a folder goes. One folder's children are listed, then each child folder is
//! walked on a worker of its own; the view is published as lines are counted.

use std::ffi::OsString;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{
    BreakdownItem, BreakdownRequest, BreakdownView, ByteSize, CancelToken, CommandError, Entry, EntryKind, Event,
    LevelState, PanelId, SizeView, SourceError, Tally, ZoneId, ZoneKey, breakdown_view,
};

use crate::engine::Inner;
use crate::sizes::Throttle;
use crate::state::State;
use crate::walk::{Stopped, walk};
use crate::zones::ZoneTable;

/// The name of every breakdown thread.
const THREAD_NAME: &str = "commander-breakdown";

/// The breakdown open now: the panel it was opened from, its zone, its folders from the first down, and the token of
/// the one walk running for the last of them.
#[derive(Debug)]
pub(crate) struct Breakdown {
    panel: PanelId,
    zone: ZoneId,
    levels: Vec<Level>,
    cancel: CancelToken,
}

/// One folder of the breakdown: its path, its name, its children and how far it was read.
#[derive(Debug)]
struct Level {
    folder: PathBuf,
    segment: String,
    lines: Vec<LineState>,
    state: LevelState,
}

/// One child of a level and the system's exact name to walk it by.
#[derive(Debug)]
struct LineState {
    item: BreakdownItem,
    exact: OsString,
}

impl Breakdown {
    /// The panel it was opened from, which it is drawn over.
    pub(crate) fn panel(&self) -> PanelId {
        self.panel
    }

    /// The view of the last level (`breakdown_view`).
    pub(crate) fn view(&self) -> BreakdownView {
        let segments = self.levels.iter().map(|level| level.segment.clone()).collect();
        let Some(last) = self.levels.last() else {
            return breakdown_view(self.panel, segments, &[], LevelState::Listing);
        };
        let items: Vec<BreakdownItem> = last.lines.iter().map(|line| line.item.clone()).collect();
        breakdown_view(self.panel, segments, &items, last.state)
    }

    /// Cancels the running walk.
    pub(crate) fn cancel(&self) {
        self.cancel.cancel();
    }
}

impl Level {
    fn new(folder: PathBuf, segment: String) -> Self {
        Self { folder, segment, lines: Vec::new(), state: LevelState::Listing }
    }

    /// Listed (or unreadable) and no line `Counting`: nothing left to walk.
    fn done(&self) -> bool {
        self.state != LevelState::Listing && !self.lines.iter().any(|line| line.item.size == SizeView::Counting)
    }

    /// Nothing more of it can be read: a level not listed becomes unreadable and every line still `Counting` is counted
    /// as nothing, partial.
    fn give_up(&mut self) {
        if self.state == LevelState::Listing {
            self.state = LevelState::Unreadable;
        }
        for line in &mut self.lines {
            if line.item.size == SizeView::Counting {
                line.item.size = SizeView::Counted { bytes: ByteSize::new(0), partial: true };
            }
        }
    }
}

/// What one walk needs: the zone's source key, the folder of the level it works for and its token.
struct Job {
    /// `None` once the zone is gone, though another one may have its key: the level is then unreadable.
    key: Option<ZoneKey>,
    folder: PathBuf,
    cancel: CancelToken,
}

/// `Engine::breakdown`: changes the state under the lock, sends the events after it, then starts the walk.
pub(crate) fn request(inner: &Arc<Inner>, request: &BreakdownRequest) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let job = match *request {
        BreakdownRequest::Show { panel } => {
            let shown = state.panels.get(panel);
            let entry = shown.cursor_entry().ok_or(CommandError::NotAFolder)?;
            let (id, name) = (entry.id, entry.name.clone());
            let location = shown.folder_of(id)?;
            let key = key_of(&state.zones, location.zone).ok_or(CommandError::UnknownZone { zone: location.zone })?;
            refuse_closed(&state.zones, location.zone)?;
            if let Some(open) = &state.breakdown {
                open.cancel();
            }
            let cancel = CancelToken::new();
            let level = Level::new(location.path, name);
            let job = Job { key: Some(key), folder: level.folder.clone(), cancel: cancel.clone() };
            state.breakdown = Some(Breakdown { panel, zone: location.zone, levels: vec![level], cancel });
            Some(job)
        }
        BreakdownRequest::Into { line } => {
            let State { breakdown, zones, .. } = &mut *state;
            let open = breakdown.as_mut().ok_or(CommandError::UnknownLine { line })?;
            refuse_closed(zones, open.zone)?;
            let shown = open.view().lines.into_iter().find(|shown| shown.line == line);
            let shown = shown.ok_or(CommandError::UnknownLine { line })?;
            if shown.kind != EntryKind::Folder {
                return Err(CommandError::NotAFolder);
            }
            let last = open.levels.last().ok_or(CommandError::UnknownLine { line })?;
            let index = usize::try_from(line).map_err(|_| CommandError::UnknownLine { line })?;
            let exact = last.lines.get(index).ok_or(CommandError::UnknownLine { line })?.exact.clone();
            let level = Level::new(last.folder.join(exact), shown.name);
            open.cancel();
            open.cancel = CancelToken::new();
            let job = Job { key: key_of(zones, open.zone), folder: level.folder.clone(), cancel: open.cancel.clone() };
            open.levels.push(level);
            Some(job)
        }
        BreakdownRequest::Back => {
            let State { breakdown, zones, .. } = &mut *state;
            let Some(open) = breakdown.as_mut().filter(|open| open.levels.len() > 1) else {
                return Ok(());
            };
            refuse_closed(zones, open.zone)?;
            open.cancel();
            open.cancel = CancelToken::new();
            open.levels.pop();
            let cancel = open.cancel.clone();
            let key = key_of(zones, open.zone);
            open.levels.last().filter(|level| !level.done()).map(|level| Job {
                key,
                folder: level.folder.clone(),
                cancel,
            })
        }
        BreakdownRequest::Close => {
            let Some(open) = state.breakdown.take() else {
                return Ok(());
            };
            open.cancel();
            state.queue(Event::BreakdownChanged { breakdown: None });
            None
        }
    };
    if !matches!(*request, BreakdownRequest::Close) {
        let view = state.breakdown.as_ref().map(Breakdown::view);
        state.queue(Event::BreakdownChanged { breakdown: view });
    }
    drop(state);
    inner.send_events();
    if let Some(job) = job {
        spawn_walk(inner, job)?;
    }
    Ok(())
}

/// The source key of the zone; `None` when it is gone.
fn key_of(zones: &ZoneTable, zone: ZoneId) -> Option<ZoneKey> {
    zones.info(zone).map(|info| info.key.clone())
}

/// Nothing of a zone that is leaving is walked or shown.
pub(crate) fn refuse_closed(zones: &ZoneTable, zone: ZoneId) -> Result<(), CommandError> {
    zones.closed(zone).map_or(Ok(()), |error| Err(CommandError::Source(error)))
}

/// Starts the worker `commander-breakdown`; refused only after shutdown.
fn spawn_walk(inner: &Arc<Inner>, job: Job) -> Result<(), CommandError> {
    let worker = Arc::clone(inner);
    inner
        .workers
        .spawn(THREAD_NAME, move || {
            // A walk that panics must not leave the breakdown counting for ever.
            if catch_unwind(AssertUnwindSafe(|| work(&worker, &job))).is_err() {
                give_up(&worker, &job);
            }
        })
        .map_err(|_| CommandError::Internal)
}

/// Lists the level when it is not listed, then walks each line still `Counting`, in order.
fn work(inner: &Arc<Inner>, job: &Job) {
    let source = job.key.as_ref().and_then(|key| inner.ports.zones.source(key));
    let mut throttle = Throttle::new(inner.ports.clock.millis());
    if level_state(inner, job) == Some(LevelState::Listing) {
        let mut entries: Vec<Entry> = Vec::new();
        let listed = match (&source, &job.key) {
            (Some(source), Some(key)) => {
                let reading = inner.readers.enter(key);
                if job.cancel.is_cancelled() {
                    return;
                }
                let listed = source.list(&job.folder, &job.cancel, &mut entries);
                drop(reading);
                match listed {
                    Ok(()) => true,
                    Err(SourceError::Cancelled) => return,
                    Err(_) => false,
                }
            }
            _ => false,
        };
        if !listed {
            update(inner, job, |level| {
                level.state = LevelState::Unreadable;
                true
            });
            return;
        }
        update(inner, job, |level| {
            level.lines = entries.iter().map(line_of).collect();
            level.state = LevelState::Listed;
            level.lines.iter().any(|line| line.item.size == SizeView::Counting)
        });
    }
    let (Some(source), Some(key)) = (source, &job.key) else {
        // A level gone back to after its disk went: nothing can walk its lines any more.
        give_up(inner, job);
        return;
    };
    for (index, exact) in counting_lines(inner, job) {
        let mut tally = Tally::default();
        let reader = (&inner.readers, key);
        let walked = walk(source.as_ref(), reader, &job.folder.join(exact), &job.cancel, &mut tally, &mut |_| {});
        if walked == Err(Stopped::Cancelled) {
            return;
        }
        let size = SizeView::Counted { bytes: tally.bytes, partial: tally.unreadable > 0 };
        let due = throttle.due(inner.ports.clock.millis());
        update(inner, job, |level| {
            if let Some(line) = level.lines.get_mut(index) {
                line.item.size = size;
            }
            due
        });
        if walked == Err(Stopped::SourceLost) {
            // Each line left would ask for it again, and a phone would be opened for each.
            give_up(inner, job);
            return;
        }
    }
    update(inner, job, |_| true);
}

/// A line `Counting` for a folder the walk enters; a folder on another volume counts as itself, as the walk counts it.
fn line_of(entry: &Entry) -> LineState {
    let size = match entry.kind {
        EntryKind::Folder if entry.other_volume => SizeView::Counted { bytes: ByteSize::new(0), partial: false },
        EntryKind::Folder => SizeView::Counting,
        EntryKind::File | EntryKind::Link | EntryKind::Parent => SizeView::Bytes { bytes: ByteSize::new(entry.size) },
    };
    LineState {
        item: BreakdownItem { name: entry.name.clone(), kind: entry.kind, size },
        exact: entry.os_name().to_os_string(),
    }
}

/// The state of the level the job works for; none when its token is cancelled or the breakdown is gone.
fn level_state(inner: &Arc<Inner>, job: &Job) -> Option<LevelState> {
    let state = inner.state.lock_lenient();
    if job.cancel.is_cancelled() {
        return None;
    }
    state.breakdown.as_ref()?.levels.last().map(|level| level.state)
}

/// The lines of the level still `Counting`, with the exact names to walk them by.
fn counting_lines(inner: &Arc<Inner>, job: &Job) -> Vec<(usize, OsString)> {
    let state = inner.state.lock_lenient();
    if job.cancel.is_cancelled() {
        return Vec::new();
    }
    let Some(level) = state.breakdown.as_ref().and_then(|open| open.levels.last()) else {
        return Vec::new();
    };
    level
        .lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.item.size == SizeView::Counting)
        .map(|(index, line)| (index, line.exact.clone()))
        .collect()
}

/// Under the lock and only while the job's token holds: applies `change` to the level; when it returns `true` the
/// view is queued; then the events are sent.
fn update(inner: &Arc<Inner>, job: &Job, change: impl FnOnce(&mut Level) -> bool) {
    let mut state = inner.state.lock_lenient();
    if job.cancel.is_cancelled() {
        return;
    }
    let Some(open) = state.breakdown.as_mut() else {
        return;
    };
    let Some(level) = open.levels.last_mut() else {
        return;
    };
    let view = change(level).then(|| open.view());
    if let Some(view) = view {
        state.queue(Event::BreakdownChanged { breakdown: Some(view) });
    }
    drop(state);
    inner.send_events();
}

/// After a panic, or with the source gone or lost: the level ends as it is (`Level::give_up`).
fn give_up(inner: &Arc<Inner>, job: &Job) {
    update(inner, job, |level| {
        level.give_up();
        true
    });
}

/// Under the lock, once the zones changed: an open breakdown whose zone is gone or cannot be used ends as it is.
pub(crate) fn zones_changed(state: &mut State) {
    let Some(open) = state.breakdown.as_mut().filter(|open| !state.zones.is_ready(open.zone)) else { return };
    open.cancel();
    let Some(level) = open.levels.last_mut().filter(|level| !level.done()) else { return };
    level.give_up();
    let view = open.view();
    state.queue(Event::BreakdownChanged { breakdown: Some(view) });
}

#[cfg(test)]
mod tests {
    use commander_core::{ByteSize, EntryKind};

    use super::*;

    fn line(name: &str, size: SizeView) -> LineState {
        LineState {
            item: BreakdownItem { name: name.to_owned(), kind: EntryKind::Folder, size },
            exact: OsString::from(name),
        }
    }

    fn level(state: LevelState, lines: Vec<LineState>) -> Level {
        Level { folder: PathBuf::from("/x"), segment: "x".to_owned(), lines, state }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_level_with_a_counting_line_is_not_done() {
            assert!(!level(LevelState::Listed, vec![line("a", SizeView::Counting)]).done());
        }

        #[test]
        fn a_listing_level_is_not_done() {
            assert!(!level(LevelState::Listing, Vec::new()).done());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_unreadable_level_is_done() {
            assert!(level(LevelState::Unreadable, Vec::new()).done());
        }

        #[test]
        fn the_view_is_the_last_levels() {
            let counted = SizeView::Counted { bytes: ByteSize::new(3), partial: false };
            let open = Breakdown {
                panel: PanelId::Right,
                zone: ZoneId::new(1),
                levels: vec![
                    level(LevelState::Listed, vec![line("outer", counted)]),
                    Level { segment: "inner".to_owned(), ..level(LevelState::Listed, vec![line("deep", counted)]) },
                ],
                cancel: CancelToken::new(),
            };
            let view = open.view();
            assert_eq!(view.segments, ["x", "inner"]);
            assert_eq!(view.lines.len(), 1);
            assert_eq!(view.lines[0].name, "deep");
            assert_eq!(view.panel, PanelId::Right);
        }
    }
}
