//! The viewer: one file shown over the panels. A request is answered at once under the lock; the file is read by the
//! session's own worker, which publishes what it finds while its session is the one shown. The quick view is a second
//! session that follows the cursor.

mod browse;
#[cfg(test)]
mod busy_tests;
mod channel;
mod copy;
mod decodes;
mod find;
mod hex;
mod info;
mod lines;
mod links;
mod pages;
mod picture;
mod quick;
mod quick_look;
mod reader;
mod rows;
mod session;
mod table;
mod text;
mod tree;
mod wakes;
mod whole;
mod worker;

use std::sync::Arc;

use commander_content::TextEncoding;
use commander_core::{
    BrowseStep, CommandError, CursorMove, EntryRef, Event, PanelId, SelectRequest, VIEWER_AROUND_SETTING, ViewerId,
    ViewerMode, ViewerRequest, ZoneId, read_place,
};

use crate::breakdown::refuse_closed;
use crate::engine::Inner;
use crate::registry::Registry;
use crate::selection;
use crate::state::State;
use crate::zones::ZoneTable;
use browse::Opened;
pub(crate) use channel::serve;
pub(crate) use links::{AddressAsk, begin_opening, open_answered};
pub(crate) use quick::{QUICK_REST, end as end_quick_view, end_of as end_quick_view_of, look};
pub(crate) use quick_look::settle as settle_quick_look;
pub use session::HUNG_VIEWERS;
pub(crate) use session::Viewers;
use session::{Row, Start, begin, spawn};
pub(crate) use wakes::{Rest, VIEWER_PATIENCE};

/// How many rows before a place found, or gone to, are shown with it.
const ROWS_BEFORE: u32 = 96;

/// `Engine::viewer`: changes the state under the lock, the first word of a file queued with it, sends the events after
/// it, then starts the worker and closes the Quick Look panel of a file that is not shown any more.
pub(crate) fn request(inner: &Arc<Inner>, request: &ViewerRequest) -> Result<(), CommandError> {
    if *request == ViewerRequest::ToggleQuickView {
        return quick::toggle(inner);
    }
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    // What was said is of the act before, whatever comes of this one.
    let viewer = viewer_of(request);
    let was_said = viewer
        .and_then(|viewer| state.viewers.current(viewer))
        .is_some_and(|session| session.view.said.take().is_some());
    let start = ask(&mut state, request);
    if let Some(viewer) = viewer.filter(|_| was_said) {
        queue_view_of(&mut state, viewer);
    }
    drop(state);
    inner.send_events();
    if let Some(start) = start? {
        spawn(inner, start);
    }
    settle_quick_look(inner);
    Ok(())
}

/// The viewer that `request` names.
fn viewer_of(request: &ViewerRequest) -> Option<ViewerId> {
    match *request {
        ViewerRequest::Open { .. } | ViewerRequest::Close | ViewerRequest::ToggleQuickView => None,
        ViewerRequest::SetMode { viewer, .. }
        | ViewerRequest::Show { viewer, .. }
        | ViewerRequest::SortTable { viewer, .. }
        | ViewerRequest::Fold { viewer, .. }
        | ViewerRequest::SetEncoding { viewer, .. }
        | ViewerRequest::Find { viewer, .. }
        | ViewerRequest::EndFind { viewer }
        | ViewerRequest::GoTo { viewer, .. }
        | ViewerRequest::Copy { viewer, .. }
        | ViewerRequest::Reload { viewer }
        | ViewerRequest::Browse { viewer, .. }
        | ViewerRequest::Mark { viewer }
        | ViewerRequest::Follow { viewer, .. }
        | ViewerRequest::Back { viewer }
        | ViewerRequest::QuickLook { viewer } => Some(viewer),
    }
}

/// Whether the quick view takes `request`: what a mouse asks of the file shown, and nothing that leads to another one.
fn is_for_the_quick_view(request: &ViewerRequest) -> bool {
    match request {
        ViewerRequest::SetMode { .. }
        | ViewerRequest::Reload { .. }
        | ViewerRequest::Show { .. }
        | ViewerRequest::SetEncoding { .. }
        | ViewerRequest::SortTable { .. }
        | ViewerRequest::Fold { .. } => true,
        ViewerRequest::Open { .. }
        | ViewerRequest::Close
        | ViewerRequest::ToggleQuickView
        | ViewerRequest::Find { .. }
        | ViewerRequest::EndFind { .. }
        | ViewerRequest::GoTo { .. }
        | ViewerRequest::Copy { .. }
        | ViewerRequest::Browse { .. }
        | ViewerRequest::Mark { .. }
        | ViewerRequest::Follow { .. }
        | ViewerRequest::Back { .. }
        | ViewerRequest::QuickLook { .. } => false,
    }
}

/// Under the lock: does what is asked, or has the worker do it; a worker to start when the session has none.
fn ask(state: &mut State, request: &ViewerRequest) -> Result<Option<Start>, CommandError> {
    if viewer_of(request).is_some_and(|viewer| state.viewers.is_quick(viewer)) && !is_for_the_quick_view(request) {
        return Err(CommandError::UnknownViewer);
    }
    let start = match *request {
        // Asked of `quick::toggle`, which starts a thread of its own.
        ViewerRequest::ToggleQuickView => None,
        ViewerRequest::Open { panel } => Some(open(state, panel)?),
        ViewerRequest::Close => {
            close(state);
            None
        }
        ViewerRequest::SetMode { viewer, mode } => {
            set_mode(state, viewer, mode)?;
            None
        }
        ViewerRequest::Show { viewer, at, before, fills, asked } => {
            let session = state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?;
            let is_taken = if fills { session.fill_at(asked, at, before) } else { session.show_at(asked, at, before) };
            if !is_taken {
                answer_dropped(state, viewer);
            }
            None
        }
        ViewerRequest::SortTable { viewer, column, asked } => {
            if state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?.sort_table(asked, column)? {
                queue_view_of(state, viewer);
            }
            None
        }
        ViewerRequest::Fold { viewer, node, open, asked } => {
            state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?.fold(asked, node, open)?;
            None
        }
        ViewerRequest::SetEncoding { viewer, ref encoding } => {
            set_encoding(state, viewer, encoding.as_deref())?;
            None
        }
        ViewerRequest::Find { viewer, ref query, back, asked } => {
            state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?.find(asked, query, back);
            None
        }
        ViewerRequest::EndFind { viewer } => {
            if state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?.end_find() {
                queue_view(state);
            }
            None
        }
        ViewerRequest::GoTo { viewer, ref text, asked } => {
            go_to(state, viewer, text, asked)?;
            None
        }
        ViewerRequest::Copy { viewer, what, read } => {
            if state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?.copy(what, read) {
                queue_view(state);
            }
            None
        }
        ViewerRequest::Reload { viewer } => reload(state, viewer)?,
        ViewerRequest::Browse { viewer, step } => browse(state, viewer, step)?,
        ViewerRequest::Mark { viewer } => {
            mark(state, viewer)?;
            None
        }
        ViewerRequest::Follow { viewer, link } => {
            links::follow(state, viewer, link)?;
            None
        }
        ViewerRequest::Back { viewer } => links::back(state, viewer)?,
        ViewerRequest::QuickLook { viewer } => {
            quick_look::ask(state, viewer)?;
            None
        }
    };
    Ok(start)
}

/// Under the lock: the entry under the cursor of `panel` in place of what is shown. The row and its zone are both of
/// the folder shown, also while another one is being opened. A refusal leaves what is shown. With `HUNG_VIEWERS` away
/// the file waits at `Opening`, on its own thread: `wait_for_a_place`.
fn open(state: &mut State, panel: PanelId) -> Result<Start, CommandError> {
    refuse_closed(&state.zones, state.panels.get(panel).location().zone)?;
    let (entry, row, opened) = under_cursor(state, panel)?;
    let (mut session, start) = begin(state, panel, entry.location, entry.name)?;
    session.file.row = Some(row);
    session.opened = Some(opened);
    state.viewers.show(session);
    queue_view(state);
    Ok(start)
}

/// The entry under the cursor of `panel`, and what the panel says of it.
fn under_cursor(state: &State, panel: PanelId) -> Result<(EntryRef, Row, Opened), CommandError> {
    let shown = state.panels.get(panel);
    let entry = shown.cursor_ref().ok_or(CommandError::NothingToView)?;
    let row = Row { kind: entry.kind, size: entry.size, modified: shown.cursor_entry().and_then(|row| row.modified) };
    let opened = Opened::new(shown.location().clone(), &entry);
    Ok((entry, row, opened))
}

/// Under the lock: the picture `step` leads to, counted from the one asked for last, whether it was read by now or not.
/// The panel's cursor is on it at once, so it is there however the viewer ends. At an end nothing changes. A worker to
/// start when the session has none that takes the work.
fn browse(state: &mut State, viewer: ViewerId, step: BrowseStep) -> Result<Option<Start>, CommandError> {
    let around = state.settings.is_on(VIEWER_AROUND_SETTING);
    let session = state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?;
    let panel = session.view.panel;
    let shown = state.panels.get(panel);
    let among = session.among(shown).ok_or(CommandError::UnknownViewer)?;
    refuse_closed(&state.zones, shown.location().zone)?;
    let Some((row, _)) = among.neighbour(step, around) else { return Ok(None) };
    let to = CursorMove::To { entry: row.id };
    let next = ViewerId::new(state.viewer_ids.next()?);
    state.panels.get_mut(panel).move_cursor(&to)?;
    let (entry, row, opened) = under_cursor(state, panel)?;
    let start = state.viewers.go_to(next, step, entry, row, opened);
    queue_view(state);
    state.queue_panel(panel);
    Ok(start)
}

/// Under the lock: selects the row of the picture shown, or unselects it; the cursor stays.
fn mark(state: &mut State, viewer: ViewerId) -> Result<(), CommandError> {
    let session = state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?;
    let panel = session.view.panel;
    let entry = session.among(state.panels.get(panel)).and_then(|among| among.shown().map(|row| row.id));
    let request = SelectRequest::Toggle { entry: entry.ok_or(CommandError::UnknownViewer)? };
    // A toggle by its id sizes nothing.
    selection::select(state, panel, &request).map(drop)
}

/// Under the lock: shows the file in `mode`, one of its modes; the mode shown changes nothing.
fn set_mode(state: &mut State, viewer: ViewerId, mode: ViewerMode) -> Result<(), CommandError> {
    let session = state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?;
    if !session.view.modes.contains(&mode) {
        return Err(CommandError::UnknownViewer);
    }
    if session.view.mode != mode {
        session.show_mode(mode);
        queue_view_of(state, viewer);
    }
    Ok(())
}

/// Under the lock: shows the place typed. `GoToRefused`, in the words of the mode, for what is none, and in a mode
/// without lines or offsets.
fn go_to(state: &mut State, viewer: ViewerId, text: &str, asked: u32) -> Result<(), CommandError> {
    let session = state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?;
    let mode = session.view.mode;
    let at = read_place(text, mode == ViewerMode::Hex).filter(|_| session.has_typed_places());
    if !session.go_to_place(asked, at.ok_or(CommandError::GoToRefused { mode })?, ROWS_BEFORE) {
        answer_dropped(state, viewer);
    }
    Ok(())
}

/// Under the lock: a request for a place was dropped, and is answered now when no rows are waited for that would.
fn answer_dropped(state: &mut State, viewer: ViewerId) {
    if state.viewers.current(viewer).is_some_and(|session| session.owes_an_answer()) {
        queue_view_of(state, viewer);
    }
}

/// Under the lock: reads the text in the encoding `name`, or in the one that is guessed. A name that is not offered,
/// and the encoding it is read in, change nothing.
fn set_encoding(state: &mut State, viewer: ViewerId, name: Option<&str>) -> Result<(), CommandError> {
    let session = state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?;
    let encoding = name.map(TextEncoding::named);
    if encoding != Some(None) && session.set_encoding(encoding.flatten()) {
        queue_view_of(state, viewer);
    }
    Ok(())
}

/// Under the lock: the file is looked at again from the start. A worker to start when the session has none.
fn reload(state: &mut State, viewer: ViewerId) -> Result<Option<Start>, CommandError> {
    let start = state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?.read_again();
    queue_view_of(state, viewer);
    Ok(start)
}

/// `Engine::page_navigates`: the lock is held for a moment, as this is asked on the main thread.
pub(crate) fn page_navigates(inner: &Inner, address: &str) -> bool {
    links::navigate(&mut inner.state.lock_lenient(), address)
}

/// The threads of the session started as `viewer` are back, however each ended; takes the lock.
fn threads_back(inner: &Inner, viewer: ViewerId) {
    inner.state.lock_lenient().viewers.threads_back(viewer);
}

/// Under the lock: closes the viewer at once, whatever its worker does; nothing when none is open.
fn close(state: &mut State) {
    if state.viewers.close() {
        queue_view(state);
    }
}

/// Publishes the view of the session that shows `viewer`, the full viewer's or the quick one's.
fn queue_view_of(state: &mut State, viewer: ViewerId) {
    if state.viewers.is_quick(viewer) { quick::queue(state) } else { queue_view(state) }
}

/// Publishes what the full viewer shows: its place among the pictures as the panel lists them now, and the request its
/// rows answer. What was asked for another file is asked no more.
fn queue_view(state: &mut State) {
    links::end_old_question(state);
    find_place(state);
    if let Some(session) = state.viewers.open() {
        session.say_answers();
    }
    let viewer = state.viewers.view();
    state.queue(Event::ViewerChanged { viewer });
}

/// Finds the place of the file shown in its panel again; whether it is another one, or marked otherwise.
fn find_place(state: &mut State) -> bool {
    let Some(session) = state.viewers.open() else { return false };
    session.find_place(state.panels.get(session.view.panel))
}

/// Under the lock, once `panel` changed: a viewer opened from it says its place when that is another one.
pub(crate) fn panel_changed(state: &mut State, panel: PanelId) {
    if state.viewers.open().is_some_and(|session| session.view.panel == panel) && find_place(state) {
        queue_view(state);
    }
}

/// Whether nothing of `zone` is to be read: it is gone or leaving.
fn is_gone(zones: &ZoneTable, zone: ZoneId) -> bool {
    zones.info(zone).is_none() || zones.closed(zone).is_some()
}

/// Under the lock, once the zones changed: a viewer whose zone is gone or leaving is closed, and no way leads back to
/// a file of such a zone. The quick view shows no file of one.
pub(crate) fn zones_changed(registry: &Registry, state: &mut State) {
    quick::zones_changed(registry, state);
    let Some(zone) = state.viewers.zone() else { return };
    let zones = &state.zones;
    if is_gone(zones, zone) {
        close(state);
    } else if state.viewers.open().is_some_and(|session| session.way_back.drop_zones(|zone| is_gone(zones, zone))) {
        queue_view(state);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;

    use commander_core::{
        CancelToken, ContentError, TextArg, VIEWER_FACT_LINES, VIEWER_FAILED_GONE, VIEWER_FAILED_UNREADABLE,
        VIEWER_NOTE_GROWN, VIEWER_NOTE_LINK, ViewerBody, ZoneAct, ZoneInfo, ZoneKey, ZoneKind, core_text,
    };
    use commander_testing::{FakeContent, FakeFolderSource, FakePreviews, Gate, Node, startup_disk};

    use super::*;
    use crate::engine::{LIMITS, Limits};
    use crate::testing::{
        Setup, cursor_on, engine_over_content, engine_over_content_with_limits, engine_with_previews, events_so_far,
        next_event, next_viewer, open_left, open_stick, root,
    };
    use crate::viewer::session::Work;

    const GUARD: Duration = Duration::from_secs(10);

    fn away(setup: &Setup) -> usize {
        setup.engine.inner().state.lock_lenient().viewers.away()
    }

    /// The file shown has the mode `Hex` before its bytes were read, or without any.
    fn has_hex(setup: &Setup, viewer: ViewerId) {
        let mut state = setup.engine.inner().state.lock_lenient();
        state.viewers.current(viewer).unwrap().view.modes.push(ViewerMode::Hex);
    }

    mod negative {
        use super::*;

        #[test]
        fn a_late_answer_changes_nothing_of_the_file_opened_after_it() {
            let setup = engine_over_content(&[Node::Folder("home")], Arc::default());
            assert!(setup.engine.wait_idle(GUARD));
            let inner = setup.engine.inner();
            // No worker is started: the only answer is the one given here.
            let show = |name: &str| {
                let mut state = inner.state.lock_lenient();
                let at = state.panels.get(PanelId::Left).location().clone();
                let (session, start) = begin(&mut state, PanelId::Left, at, name.to_owned()).unwrap();
                state.viewers.show(session);
                start
            };
            let first = show("a.txt");
            let taken = worker::taken(inner, &first, &Work::Look).unwrap();
            show("b.txt");
            let second = setup.engine.snapshot().unwrap().viewer;
            assert_eq!(second.as_ref().map(|view| view.name.as_str()), Some("b.txt"));
            events_so_far(&setup.engine, &setup.events);

            worker::fail(inner, &first, &taken, core_text(VIEWER_FAILED_UNREADABLE));

            assert_eq!(setup.engine.snapshot().unwrap().viewer, second);
            let published = events_so_far(&setup.engine, &setup.events);
            assert!(!published.iter().any(|event| matches!(event, Event::ViewerChanged { .. })));
        }

        #[test]
        fn a_look_that_starts_knows_nothing_of_the_look_before() {
            let setup = engine_over_content(&[Node::Folder("home")], Arc::default());
            assert!(setup.engine.wait_idle(GUARD));
            let inner = setup.engine.inner();
            // No worker is started: a look taken from the mailbox before a reload, then the reload's own.
            let start = {
                let mut state = inner.state.lock_lenient();
                let at = state.panels.get(PanelId::Left).location().clone();
                let (mut session, start) = begin(&mut state, PanelId::Left, at, "a.txt".to_owned()).unwrap();
                session.file.link = Some("link".to_owned());
                state.viewers.show(session);
                start
            };
            let first = worker::taken(inner, &start, &Work::Look).unwrap();
            worker::fail(inner, &start, &first, core_text(VIEWER_FAILED_UNREADABLE));
            let viewer = {
                let mut state = inner.state.lock_lenient();
                let viewer = state.viewers.view().unwrap().viewer;
                let session = state.viewers.current(viewer).unwrap();
                session.view.notes = session.file.first_notes();
                session.view.notes.push(core_text(VIEWER_NOTE_GROWN));
                session.view.modes.push(ViewerMode::Hex);
                viewer
            };

            worker::taken(inner, &start, &Work::Look).unwrap();
            setup.engine.viewer(ViewerRequest::SetMode { viewer, mode: ViewerMode::Hex }).unwrap();

            let view = setup.engine.snapshot().unwrap().viewer.unwrap();
            assert_eq!(view.body, ViewerBody::Opening, "not the failure of the look before");
            let link = core_text(VIEWER_NOTE_LINK).with("name", TextArg::Text("link".to_owned()));
            assert_eq!(view.notes, [link]);
        }

        #[test]
        fn a_worker_that_cannot_start_is_failed() {
            let setup = engine_over_content(&[Node::File("home/a.txt", 1)], Arc::default());
            assert!(setup.engine.wait_idle(GUARD));
            cursor_on(&setup, "a.txt");
            setup.engine.inner().workers.close();

            open_left(&setup);

            assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Opening);
            let reason = core_text(VIEWER_FAILED_UNREADABLE);
            assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Failed { reason });
        }

        #[test]
        fn a_worker_that_could_not_start_says_nothing_once_a_reload_started_another() {
            let setup = engine_over_content(&[Node::Folder("home")], Arc::default());
            assert!(setup.engine.wait_idle(GUARD));
            let inner = setup.engine.inner();
            // No thread is started: the first could not start, and the reload's looks at the file.
            let (first, second) = {
                let mut state = inner.state.lock_lenient();
                let at = state.panels.get(PanelId::Left).location().clone();
                let (session, first) = begin(&mut state, PanelId::Left, at, "a.txt".to_owned()).unwrap();
                let viewer = session.view.viewer;
                state.viewers.show(session);
                state.viewers.threads_back(viewer);
                let second = reload(&mut state, viewer).unwrap().expect("a worker to start");
                (first, second)
            };
            let look = worker::taken(inner, &second, &Work::Look).unwrap();
            let body = || setup.engine.snapshot().unwrap().viewer.unwrap().body;

            worker::not_started(inner, &first, VIEWER_FAILED_UNREADABLE);

            assert_eq!(body(), ViewerBody::Opening);
            // The look goes on: what it finds is still an answer.
            worker::fail(inner, &second, &look, core_text(VIEWER_FAILED_GONE));
            assert_eq!(body(), ViewerBody::Failed { reason: core_text(VIEWER_FAILED_GONE) });
        }

        #[test]
        fn a_viewer_whose_worker_cannot_start_is_not_away_and_can_be_reloaded() {
            let setup = engine_over_content(&[Node::File("home/a.txt", 1)], Arc::default());
            assert!(setup.engine.wait_idle(GUARD));
            cursor_on(&setup, "a.txt");
            setup.engine.inner().workers.close();
            open_left(&setup);
            next_viewer(&setup);
            let failed = next_viewer(&setup).unwrap();

            // A reload starts a worker anew: here none can start again, and that is said again.
            setup.engine.viewer(ViewerRequest::Reload { viewer: failed.viewer }).unwrap();

            assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Opening);
            assert_eq!(next_viewer(&setup), Some(failed));
            setup.engine.viewer(ViewerRequest::Close).unwrap();
            assert_eq!(away(&setup), 0);
        }

        #[test]
        fn every_closed_viewer_is_away_until_its_thread_is_back() {
            let path = root().join("home/a.txt");
            let (content, gate) = FakeContent::new().panicking_at(&root().join("home/b.txt")).held_at(&path);
            content.put(&path, b"a");
            let tree = [Node::File("home/a.txt", 1), Node::File("home/b.txt", 1)];
            let setup = engine_over_content(&tree, Arc::new(content));
            assert!(setup.engine.wait_idle(GUARD));
            cursor_on(&setup, "a.txt");
            open_left(&setup);
            assert!(gate.wait_until_reached());
            cursor_on(&setup, "b.txt");
            open_left(&setup);
            setup.engine.viewer(ViewerRequest::Close).unwrap();
            assert!(away(&setup) >= 1, "the first one's disk does not answer");

            gate.open();

            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(away(&setup), 0);
        }

        #[test]
        fn an_answer_for_a_mode_that_was_left_is_not_published() {
            let gate = Arc::new(Gate::new());
            let held = Arc::clone(&gate);
            let content = FakeContent::new().before_reads(move |_| {
                held.wait_or_cancel(&CancelToken::new());
            });
            content.put(&root().join("home/a.txt"), b"\0");
            let content = Arc::new(content);
            let setup = engine_over_content(&[Node::File("home/a.txt", 1)], Arc::clone(&content));
            assert!(setup.engine.wait_idle(GUARD));
            cursor_on(&setup, "a.txt");
            open_left(&setup);
            assert!(gate.wait_until_reached());
            next_viewer(&setup);
            let viewer = next_viewer(&setup).unwrap().viewer;
            // Its first bytes are being read, which say the modes it has.
            has_hex(&setup, viewer);

            setup.engine.viewer(ViewerRequest::SetMode { viewer, mode: ViewerMode::Hex }).unwrap();

            let opening = next_viewer(&setup).unwrap();
            assert_eq!((opening.mode, &opening.body), (ViewerMode::Hex, &ViewerBody::Opening));
            assert_eq!(setup.engine.snapshot().unwrap().viewer, Some(opening));
            gate.open();
            assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Opening, "what the first bytes say");
            assert!(matches!(next_viewer(&setup).unwrap().body, ViewerBody::Hex(_)));
            setup.engine.shutdown();
            assert!(!setup.events.try_iter().any(|event| matches!(event, Event::ViewerChanged { .. })));
            assert_eq!(content.reads().len(), 3, "the first bytes for each mode, and the rows of one");
        }

        #[test]
        fn a_decoded_picture_that_went_with_a_failure_is_decoded_again() {
            let content = FakeContent::new();
            content.put(&root().join("home/a.heic"), b"\0\0\0\x18ftypheic");
            // Twice as wide and high as what is decoded: the note says it, once.
            let previews = Arc::new(FakePreviews::of(20_000, 10_000));
            let tree = [Node::File("home/a.heic", 12)];
            let given = Arc::<FakePreviews>::clone(&previews);
            let setup = engine_with_previews(&tree, Arc::new(content), given, LIMITS);
            assert!(setup.engine.wait_idle(GUARD));
            cursor_on(&setup, "a.heic");
            open_left(&setup);
            let next = |wanted: fn(&ViewerBody) -> bool| {
                std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| wanted(&view.body)).unwrap()
            };
            let picture = next(|body| matches!(body, ViewerBody::Image { .. }));
            let viewer = picture.viewer;
            setup.engine.viewer(ViewerRequest::SetMode { viewer, mode: ViewerMode::Hex }).unwrap();
            next(|body| matches!(body, ViewerBody::Hex(_)));
            let inner = setup.engine.inner();
            let start = inner.state.lock_lenient().viewers.current(viewer).unwrap().start();
            // The worker itself looks at the picture ahead after the bytes, once, and that ends a work taken before.
            let fails = || {
                let taken = worker::taken(inner, &start, &Work::Show).unwrap();
                worker::fail(inner, &start, &taken, core_text(VIEWER_FAILED_UNREADABLE));
                setup.engine.snapshot().unwrap().viewer.unwrap().body
            };
            std::iter::repeat_with(fails).take(3).find(|body| matches!(body, ViewerBody::Failed { .. })).unwrap();
            next(|body| matches!(body, ViewerBody::Failed { .. }));

            setup.engine.viewer(ViewerRequest::SetMode { viewer, mode: ViewerMode::Image }).unwrap();

            assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Opening);
            let again = next(|body| matches!(body, ViewerBody::Image { .. }));
            assert_eq!((again.notes, again.facts), (picture.notes, picture.facts));
            assert_eq!(previews.asked().len(), 2);
        }

        #[test]
        fn another_mode_of_a_file_that_could_not_be_looked_at_says_why_again() {
            let content = FakeContent::new();
            content.fail(&root().join("home/a.txt"), ContentError::NotFound);
            another_mode_says_the_same(content);
        }

        #[test]
        fn another_mode_of_what_has_no_bytes_says_the_same_again() {
            let content = FakeContent::new();
            content.folder(&root().join("home/a.txt"));
            another_mode_says_the_same(content);
        }

        /// `home/a.txt` of `content` has nothing to read: another mode is never left at `Opening`.
        fn another_mode_says_the_same(content: FakeContent) {
            let setup = engine_over_content(&[Node::File("home/a.txt", 1)], Arc::new(content));
            assert!(setup.engine.wait_idle(GUARD));
            cursor_on(&setup, "a.txt");
            open_left(&setup);
            next_viewer(&setup);
            let looked = next_viewer(&setup).unwrap();
            assert_ne!(looked.body, ViewerBody::Opening);
            has_hex(&setup, looked.viewer);

            for mode in [ViewerMode::Hex, ViewerMode::Info] {
                setup.engine.viewer(ViewerRequest::SetMode { viewer: looked.viewer, mode }).unwrap();

                let view = setup.engine.snapshot().unwrap().viewer.unwrap();
                assert_eq!((view.mode, view.body), (mode, looked.body.clone()));
            }
        }

        #[test]
        fn a_link_is_read_as_its_targets_zone() {
            let stick = ZoneKey::new("/Volumes/STICK");
            let photo = Path::new("/Volumes/STICK/photo.jpg");
            let (content, gate) = FakeContent::new().held_at(photo);
            content.put(photo, b"\xff\xd8\xff");
            content.link(&root().join("home/link"), photo);
            let setup = engine_over_content(&[Node::File("home/link", 1)], Arc::new(content));
            assert!(setup.engine.wait_idle(GUARD));
            let source = FakeFolderSource::new(Path::new("/Volumes/STICK"), &[]).unwrap();
            let info = ZoneInfo {
                key: stick.clone(),
                kind: ZoneKind::Volume,
                ..startup_disk(Path::new("/Volumes/STICK"), "STICK")
            };
            setup.zones.add(info, Arc::new(source));
            next_event(&setup.events, |event| matches!(event, Event::ZonesChanged { zones } if zones.len() == 2));
            cursor_on(&setup, "link");

            open_left(&setup);

            assert!(gate.wait_until_reached());
            let is_free = |zone: &ZoneKey| {
                let readers = &setup.engine.inner().readers;
                readers.wait(std::slice::from_ref(zone), Duration::ZERO, &CancelToken::new())
            };
            assert!(!is_free(&stick));
            gate.open();
        }

        #[test]
        fn an_eject_cancels_the_viewer_and_waits_for_its_read() {
            let stick = ZoneKey::new("/Volumes/STICK");
            let (content, gate) = FakeContent::new().held();
            content.put(Path::new("/Volumes/STICK/photo.jpg"), b"\xff\xd8\xff");
            // The wait for the readers never ends by its limit here.
            let limits = Limits { readers: GUARD, ..LIMITS };
            let setup = engine_over_content_with_limits(&[Node::Folder("home")], Arc::new(content), limits);
            let zone = open_stick(&setup, &[Node::File("photo.jpg", 3)]);
            open_left(&setup);
            assert!(gate.wait_until_reached());
            assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Opening);

            setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

            assert_eq!(next_viewer(&setup), None);
            let readers = &setup.engine.inner().readers;
            assert!(
                !readers.wait(std::slice::from_ref(&stick), Duration::ZERO, &CancelToken::new()),
                "the read is waited for"
            );
            assert_eq!(setup.zones.acts(), []);
            gate.open();
            next_event(
                &setup.events,
                |event| matches!(event, Event::ZonesChanged { zones } if !zones.iter().any(|shown| shown.id == zone)),
            );
            assert_eq!(setup.zones.acts(), [(stick, ZoneAct::Eject)]);
            setup.engine.shutdown();
            assert!(!setup.events.try_iter().any(|event| matches!(event, Event::ViewerChanged { .. })));
        }

        #[test]
        fn what_the_rows_have_told_of_the_lines_is_not_told_again() {
            let content = FakeContent::new();
            content.put(&root().join("home/a.txt"), b"one\ntwo\n");
            let setup = engine_over_content(&[Node::File("home/a.txt", 8)], Arc::new(content));
            assert!(setup.engine.wait_idle(GUARD));
            cursor_on(&setup, "a.txt");
            open_left(&setup);
            while !next_viewer(&setup).unwrap().facts.iter().any(|fact| fact.label == core_text(VIEWER_FACT_LINES)) {}

            // As when the count is done before the rows of another encoding are read: its word comes after them.
            let next =
                setup.engine.inner().state.lock_lenient().viewers.current(ViewerId::new(1)).unwrap().after_count();

            assert!(matches!(next, session::Counted::Nothing));
        }

        #[test]
        fn an_eject_waits_for_one_read_of_the_lines_and_no_more() {
            let stick = ZoneKey::new("/Volumes/STICK");
            let gate = Arc::new(Gate::new());
            let held = Arc::clone(&gate);
            // No window reads as much at once as the count of the lines.
            let content = FakeContent::new().judging(move |_, read| {
                if read.len > 64 * 1024 {
                    held.wait_or_cancel(&CancelToken::new());
                }
                Ok(())
            });
            let content = Arc::new(content);
            content.put(Path::new("/Volumes/STICK/log.txt"), &b"1234567\n".repeat(640 * 1024));
            let limits = Limits { readers: GUARD, ..LIMITS };
            let setup =
                engine_over_content_with_limits(&[Node::Folder("home")], Arc::<FakeContent>::clone(&content), limits);
            let zone = open_stick(&setup, &[Node::File("log.txt", 5 * 1024 * 1024)]);
            open_left(&setup);
            assert!(gate.wait_until_reached());

            setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

            let readers = &setup.engine.inner().readers;
            assert!(!readers.wait(std::slice::from_ref(&stick), Duration::ZERO, &CancelToken::new()));
            assert_eq!((setup.zones.acts(), away(&setup)), (vec![], 1));
            gate.open();
            next_event(
                &setup.events,
                |event| matches!(event, Event::ZonesChanged { zones } if !zones.iter().any(|shown| shown.id == zone)),
            );
            assert_eq!(setup.zones.acts(), [(stick, ZoneAct::Eject)]);
            assert_eq!(content.reads().iter().filter(|read| read.len > 64 * 1024).count(), 1, "of the five there are");
            setup.engine.shutdown();
            assert_eq!(away(&setup), 0, "both threads are back");
        }

        #[test]
        fn an_eject_does_not_wait_for_a_decoder() {
            let stick = ZoneKey::new("/Volumes/STICK");
            let content = FakeContent::new();
            content.put(Path::new("/Volumes/STICK/photo.heic"), b"\0\0\0\x18ftypheic");
            let (previews, gate) = FakePreviews::of(4, 3).held();
            // The wait for the readers never ends by its limit here.
            let limits = Limits { readers: GUARD, ..LIMITS };
            let setup = engine_with_previews(&[Node::Folder("home")], Arc::new(content), Arc::new(previews), limits);
            let zone = open_stick(&setup, &[Node::File("photo.heic", 12)]);
            open_left(&setup);
            assert!(gate.wait_until_reached());
            let readers = &setup.engine.inner().readers;
            assert!(readers.wait(std::slice::from_ref(&stick), Duration::ZERO, &CancelToken::new()), "nobody reads");

            setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

            // The gate stays closed: the disk is ejected and the viewer closed all the same.
            next_event(
                &setup.events,
                |event| matches!(event, Event::ZonesChanged { zones } if !zones.iter().any(|shown| shown.id == zone)),
            );
            assert_eq!(setup.zones.acts(), [(stick, ZoneAct::Eject)]);
            assert_eq!(setup.engine.snapshot().unwrap().viewer, None);
            assert_eq!(away(&setup), 1, "its thread is not back");
            gate.open();
            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(away(&setup), 0);
        }

        #[test]
        fn an_answer_after_shutdown_is_not_published() {
            let (content, gate) = FakeContent::new().held();
            content.put(&root().join("home/a.txt"), b"a");
            let limits = Limits { shutdown: Duration::ZERO, ..LIMITS };
            let setup = engine_over_content_with_limits(&[Node::File("home/a.txt", 1)], Arc::new(content), limits);
            assert!(setup.engine.wait_idle(GUARD));
            cursor_on(&setup, "a.txt");
            open_left(&setup);
            assert!(gate.wait_until_reached());

            setup.engine.shutdown();
            gate.open();

            assert!(setup.engine.wait_idle(GUARD));
            let viewers = setup.events.try_iter().filter(|event| matches!(event, Event::ViewerChanged { .. }));
            assert_eq!(viewers.count(), 1, "the first word alone");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_mode_whose_body_is_at_hand_is_shown_at_once() {
            let content = FakeContent::new();
            content.put(&root().join("home/a.txt"), b"a");
            let content = Arc::new(content);
            let setup = engine_over_content(&[Node::File("home/a.txt", 1)], Arc::clone(&content));
            assert!(setup.engine.wait_idle(GUARD));
            cursor_on(&setup, "a.txt");
            open_left(&setup);
            next_viewer(&setup);
            next_viewer(&setup);
            let viewer = next_viewer(&setup).unwrap().viewer;
            setup.engine.viewer(ViewerRequest::SetMode { viewer, mode: ViewerMode::Hex }).unwrap();

            setup.engine.viewer(ViewerRequest::SetMode { viewer, mode: ViewerMode::Info }).unwrap();

            let view = setup.engine.snapshot().unwrap().viewer.unwrap();
            assert_eq!(view.mode, ViewerMode::Info);
            assert_eq!(view.body, ViewerBody::Info { preview: None, quick_look: true });
        }
    }
}
