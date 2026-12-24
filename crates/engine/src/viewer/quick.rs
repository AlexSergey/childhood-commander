//! The quick view: what the cursor of the active panel is on, drawn over the other panel. The cursor is looked at in
//! one place, before the events of a change are sent; a thread of its own, the follower, shows the entry once the
//! cursor rests on it.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use commander_core::{
    ByteSize, CommandError, EntryKind, EntryView, Event, Location, PanelId, Timestamp, ViewerBody, ViewerId,
    ViewerView, ZoneId,
};

use super::session::{Session, Start, begin, opening_view, spawn};
use super::under_cursor;
use super::wakes::Wakes;
use crate::engine::Inner;
use crate::menus::menu_bar_of;
use crate::registry::Registry;
use crate::state::State;

/// The rest of the cursor before its file is read.
pub(crate) const QUICK_REST: Duration = Duration::from_millis(80);

/// The largest file of a phone the quick view reads.
pub(crate) const QUICK_PHONE_LIMIT: u64 = 8 * 1024 * 1024;

/// The name of the follower's thread.
const THREAD_NAME: &str = "commander-quick-view";

/// The quick view while it is on.
#[derive(Debug)]
pub(crate) struct Quick {
    /// The panel whose cursor it follows: the active one, always.
    panel: PanelId,
    /// What the cursor was on at the last look; `None`: nothing that can be shown.
    wanted: Option<Subject>,
    /// What `shown` was made for.
    made_for: Option<Subject>,
    shown: QuickShown,
    wakes: Wakes,
}

#[derive(Debug)]
enum QuickShown {
    /// Nothing under the cursor can be shown.
    Nothing(ViewerView),
    /// Too many threads are held to read the file: the next move tries again, and so does the end of one of them. The
    /// view is `Opening`, then says it.
    Waits(ViewerView),
    File(Box<Session>),
}

/// What tells one entry from another across listings: an `EntryId` is new after every listing.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Subject {
    location: Location,
    kind: EntryKind,
    /// A file's; `None` for a folder, whose size comes and goes with a sizing.
    size: Option<u64>,
    modified: Option<Timestamp>,
}

impl Subject {
    fn new(zone: ZoneId, row: &EntryView, path: &Path) -> Self {
        let location = Location { zone, path: path.to_path_buf() };
        Self { location, kind: row.kind, size: size_of(row), modified: row.modified }
    }

    /// Whether it is `row`, without a copy of it.
    fn is(&self, zone: ZoneId, row: &EntryView, path: &Path) -> bool {
        self.location.zone == zone
            && self.location.path == path
            && self.kind == row.kind
            && self.size == size_of(row)
            && self.modified == row.modified
    }
}

fn size_of(row: &EntryView) -> Option<u64> {
    if row.kind == EntryKind::Folder { None } else { row.size.known().map(ByteSize::get) }
}

impl Quick {
    /// The file shown, ended or not.
    pub(super) fn session(&self) -> Option<&Session> {
        match &self.shown {
            QuickShown::File(session) => Some(session),
            QuickShown::Nothing(_) | QuickShown::Waits(_) => None,
        }
    }

    pub(super) fn session_mut(&mut self) -> Option<&mut Session> {
        match &mut self.shown {
            QuickShown::File(session) => Some(session),
            QuickShown::Nothing(_) | QuickShown::Waits(_) => None,
        }
    }

    pub(super) fn viewer(&self) -> ViewerId {
        match &self.shown {
            QuickShown::File(session) => session.view.viewer,
            QuickShown::Nothing(view) | QuickShown::Waits(view) => view.viewer,
        }
    }

    /// What the UI draws.
    pub(super) fn view(&self) -> ViewerView {
        match &self.shown {
            QuickShown::File(session) => session.shown_view(),
            QuickShown::Nothing(view) | QuickShown::Waits(view) => view.clone(),
        }
    }

    /// Takes the file out, its last view left in its place.
    pub(super) fn take_session(&mut self) -> Option<Session> {
        let view = self.session()?.shown_view();
        match std::mem::replace(&mut self.shown, QuickShown::Nothing(view)) {
            QuickShown::File(session) => Some(*session),
            QuickShown::Nothing(_) | QuickShown::Waits(_) => None,
        }
    }

    /// A held thread is back: a file that waits for one is tried again.
    pub(super) fn thread_back(&self) {
        if matches!(self.shown, QuickShown::Waits(_)) {
            self.wakes.wake();
        }
    }
}

/// `ViewerRequest::ToggleQuickView`: off when it is on; else on, over the panel that is not active. The entry under the
/// cursor is shown before this returns: the first one has no rest to wait for.
pub(crate) fn toggle(inner: &Arc<Inner>) -> Result<(), CommandError> {
    let mut guard = inner.state.lock()?;
    let state = &mut *guard;
    if state.shut_down {
        return Ok(());
    }
    if end(&inner.registry, state) {
        drop(guard);
        inner.send_events();
        return Ok(());
    }
    let panel = state.panels.active();
    let shown = QuickShown::Nothing(nothing_to_view(state, panel)?);
    let wakes = Wakes::new();
    state.viewers.quick = Some(Quick { panel, wanted: None, made_for: None, shown, wakes: wakes.clone() });
    // It wakes the follower too, which waits for a held thread in place of this call.
    see(&inner.registry, state);
    let next = show_wanted(state, false).inspect_err(|_| {
        end(&inner.registry, state);
    })?;
    if matches!(next, Next::Nothing) && state.viewers.quick.is_some() {
        queue(state);
    }
    // The first look may have ended it already, which queued the menu without the check.
    if state.viewers.quick.is_some() {
        queue_menu(&inner.registry, state);
    }
    drop(guard);
    let (working, follows) = (Arc::clone(inner), wakes.clone());
    let started = inner.workers.spawn(THREAD_NAME, move || run(&working, &follows, follow));
    if started.is_err() {
        end_own(inner, &wakes);
    }
    inner.send_events();
    if let Next::Start(start) = next {
        spawn(inner, start);
    }
    started.map_err(|_| CommandError::Internal)
}

/// Under the lock, before the events of a change are sent: looks where the cursor is now. It ends the quick view once
/// another panel is active, or a list or a breakdown is open on the covered one: the keyboard's place is never under
/// the cover.
pub(crate) fn look(registry: &Registry, state: &mut State) {
    see(registry, state);
}

/// `look`; whether the cursor is on another entry than at the last look, or the quick view ended.
fn see(registry: &Registry, state: &mut State) -> bool {
    let Some(quick) = &mut state.viewers.quick else { return false };
    let covered = quick.panel.other();
    let is_covered_used = state.navigation.picker.as_ref().is_some_and(|picker| picker.panel() == covered)
        || state.breakdown.as_ref().is_some_and(|breakdown| breakdown.panel() == covered);
    if state.panels.active() != quick.panel || is_covered_used {
        return end(registry, state);
    }
    let shown = state.panels.get(quick.panel);
    let zone = shown.location().zone;
    let row = shown.cursor_row().filter(|_| state.zones.is_ready(zone));
    let is_same = match (&quick.wanted, row) {
        (Some(wanted), Some((row, path))) => wanted.is(zone, row, path),
        (None, None) => true,
        _ => false,
    };
    if !is_same {
        quick.wanted = row.map(|(row, path)| Subject::new(zone, row, path));
        quick.wakes.wake();
    }
    !is_same
}

/// Under the lock: turns it off when it is on; whether it was. It waits for no thread.
pub(crate) fn end(registry: &Registry, state: &mut State) -> bool {
    let Some(mut quick) = state.viewers.quick.take() else { return false };
    quick.wakes.close();
    if let Some(session) = quick.take_session() {
        state.viewers.leave(session);
    }
    queue(state);
    queue_menu(registry, state);
    true
}

/// Under the lock, as nothing of `panel` was being sized or counted when that was cancelled: turns off the quick view
/// that follows it.
pub(crate) fn end_of(registry: &Registry, state: &mut State, panel: PanelId) {
    if state.viewers.quick.as_ref().is_some_and(|quick| quick.panel == panel) {
        end(registry, state);
    }
}

/// The bar with the check of the quick view as it is now.
fn queue_menu(registry: &Registry, state: &mut State) {
    let menu = menu_bar_of(registry, state);
    state.queue(Event::MenuChanged { menu });
}

/// Under the lock, once the zones changed: the file of a zone that `is_gone` is shown no more. Where the panel is by
/// then is for the next look.
pub(super) fn zones_changed(registry: &Registry, state: &mut State) {
    let Some(zone) = state.viewers.quick.as_ref().and_then(Quick::session).map(Session::zone) else { return };
    if !super::is_gone(&state.zones, zone) {
        return;
    }
    let Some(quick) = &mut state.viewers.quick else { return };
    let panel = quick.panel;
    (quick.wanted, quick.made_for) = (None, None);
    let session = quick.take_session();
    if let Some(session) = session {
        state.viewers.leave(session);
    }
    match nothing_to_view(state, panel) {
        Ok(view) => {
            if let Some(quick) = &mut state.viewers.quick {
                quick.shown = QuickShown::Nothing(view);
            }
            queue(state);
        }
        // No number is left for a view.
        Err(_) => drop(end(registry, state)),
    }
}

/// Publishes the quick view as it is.
pub(super) fn queue(state: &mut State) {
    if let Some(session) = state.viewers.quick.as_mut().and_then(Quick::session_mut) {
        session.say_answers();
    }
    let quick_view = state.viewers.quick_view();
    state.queue(Event::QuickViewChanged { quick_view });
}

/// What is left to do once the lock is released.
enum Next {
    Nothing,
    Start(Start),
    /// To wait for a held thread, then to say that they are too many.
    Wait,
}

/// Under the lock: shows what the cursor is on in place of what is shown, unless that was made for it. With
/// `HUNG_VIEWERS` held the file waits at `Opening`; `is_patience_over`: it waited for long enough, and says why.
fn show_wanted(state: &mut State, is_patience_over: bool) -> Result<Next, CommandError> {
    let Some(quick) = &mut state.viewers.quick else { return Ok(Next::Nothing) };
    let panel = quick.panel;
    let wanted = quick.wanted.clone();
    let is_made = wanted == quick.made_for;
    if is_made && !matches!(quick.shown, QuickShown::Waits(_)) {
        return Ok(Next::Nothing);
    }
    if let Some(session) = quick.take_session() {
        state.viewers.leave(session);
    }
    let too_many = state.viewers.are_too_many_held();
    let (shown, next) = if wanted.is_none() {
        (QuickShown::Nothing(nothing_to_view(state, panel)?), Next::Nothing)
    } else if too_many && is_made {
        return Ok(if say_busy(state, is_patience_over) { Next::Wait } else { Next::Nothing });
    } else {
        let (entry, row, _) = under_cursor(state, panel)?;
        if too_many {
            let view = opening_view(ViewerId::new(state.viewer_ids.next()?), panel, entry.name);
            (QuickShown::Waits(ViewerView { modes: Vec::new(), ..view }), Next::Wait)
        } else {
            let (mut session, start) = begin(state, panel, entry.location, entry.name)?;
            session.quick = true;
            session.file.row = Some(row);
            (QuickShown::File(Box::new(session)), Next::Start(start))
        }
    };
    if let Some(quick) = &mut state.viewers.quick {
        quick.made_for = wanted;
        quick.shown = shown;
    }
    queue(state);
    Ok(next)
}

/// Under the lock, while the file shown waits for a held thread: says that they are too many once it waited for long
/// enough; whether it is to wait on.
fn say_busy(state: &mut State, is_patience_over: bool) -> bool {
    let Some(Quick { shown: QuickShown::Waits(view), .. }) = &mut state.viewers.quick else { return false };
    if view.body != ViewerBody::Opening {
        return false;
    }
    if is_patience_over {
        view.body = ViewerBody::Failed { reason: CommandError::ViewerBusy.text() };
        queue(state);
    }
    !is_patience_over
}

fn nothing_to_view(state: &mut State, panel: PanelId) -> Result<ViewerView, CommandError> {
    let view = opening_view(ViewerId::new(state.viewer_ids.next()?), panel, String::new());
    let reason = CommandError::NothingToView.text();
    Ok(ViewerView { modes: Vec::new(), body: ViewerBody::Failed { reason }, ..view })
}

/// The follower's thread: `follow`, and the end of its quick view, also by a panic.
fn run(inner: &Arc<Inner>, wakes: &Wakes, follow: impl FnOnce(&Arc<Inner>, &Wakes)) {
    let _ended = catch_unwind(AssertUnwindSafe(|| follow(inner, wakes)));
    end_own(inner, wakes);
    inner.send_events();
}

/// Shows what the cursor is on each time it rested, until the quick view ends. No lock is held while it waits.
fn follow(inner: &Arc<Inner>, wakes: &Wakes) {
    while wakes.rested(&inner.limits.quick_rest) {
        wakes.patiently(&inner.limits.patience, |is_patience_over| turn(inner, wakes, is_patience_over));
    }
}

/// Shows what the cursor is on now, whatever the follower was woken for; whether the file waits for a held thread. A
/// change that nobody looked at yet, as of a zone that leaves, is looked at first: what it changes has its own rest.
fn turn(inner: &Arc<Inner>, wakes: &Wakes, is_patience_over: bool) -> bool {
    let next = {
        let mut guard = inner.state.lock_lenient();
        let state = &mut *guard;
        if !is_own(state, wakes) {
            return false;
        }
        if see(&inner.registry, state) {
            Next::Nothing
        } else {
            show_wanted(state, is_patience_over).unwrap_or_else(|_| {
                end(&inner.registry, state);
                Next::Nothing
            })
        }
    };
    inner.send_events();
    match next {
        Next::Nothing => false,
        Next::Wait => true,
        Next::Start(start) => {
            spawn(inner, start);
            false
        }
    }
}

fn is_own(state: &State, wakes: &Wakes) -> bool {
    state.viewers.quick.as_ref().is_some_and(|quick| quick.wakes.is(wakes))
}

/// Ends the quick view of the follower that `wakes` wakes, unless it ended, or another one is on by now.
fn end_own(inner: &Inner, wakes: &Wakes) {
    let mut state = inner.state.lock_lenient();
    if is_own(&state, wakes) {
        end(&inner.registry, &mut state);
    }
}

#[cfg(test)]
mod tests;
