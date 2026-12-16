//! Loading a selection from a list file: the file is read on a worker, and the panel's selection is replaced by the
//! entries its lines name; every problem is said in the status line. Saving one: the engine's own form, and the
//! `WriteText` its answer requests.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    CancelToken, CommandError, ContentError, EntryId, EntryKind, Event, Head, LIST_LIMIT, ListForm, Location,
    Operation, PANEL_LIST_LOADED, PANEL_LIST_LOADED_ALL, PANEL_LIST_NOT_A_FILE, PANEL_LIST_NOT_APPLIED,
    PANEL_LIST_NOT_TEXT, PANEL_LIST_TOO_LARGE, PANEL_LIST_UNREADABLE, PANEL_SAVE_UNLISTABLE, PanelId, QuestionId,
    Reply, Text, TextArg, ZoneId, ZoneKey, core_text, match_list, save_question, saved_list, zone_head,
};

use crate::engine::Inner;
use crate::operations::{self, Launch, Requester};
use crate::questions::{Asker, Pending};
use crate::state::State;

/// The name of the list reader's thread.
const THREAD_NAME: &str = "commander-list";

/// Where a list is read from, resolved under the lock.
#[derive(Debug)]
enum ListPlace {
    /// The Mac's file system.
    Disk,
    /// The zone's own files.
    Zone(ZoneKey),
}

/// What a load reads: the panel, the folder it showed, the file, and its zone, whose key it reads it as.
#[derive(Debug)]
pub(crate) struct ListRead {
    panel: PanelId,
    folder: Location,
    path: PathBuf,
    place: ListPlace,
    key: ZoneKey,
    cancel: CancelToken,
}

/// What a read brought.
#[derive(Debug)]
pub(crate) struct ListResult {
    read: Arc<ListRead>,
    head: Result<Head, ContentError>,
}

/// Under the lock: refuses a stale entry; a row that is not a file says `not-a-file`, a panel whose zone is gone or
/// leaving says `unreadable` (its path is never tried on the disk), and the panel is queued. Else cancels the panel's running read,
/// drops a result that waits, registers this one and returns it, to start once the lock is released; off the disk the
/// panel says meanwhile that it reads.
pub(crate) fn load_list(state: &mut State, panel: PanelId, entry: EntryId) -> Result<Option<ListRead>, CommandError> {
    let shown = state.panels.get_mut(panel);
    let (view, path) =
        shown.listed_rows().iter().find(|(view, _)| view.id == entry).ok_or(CommandError::UnknownEntry { entry })?;
    if view.kind != EntryKind::File {
        shown.say(core_text(PANEL_LIST_NOT_A_FILE));
        state.queue_panel(panel);
        return Ok(None);
    }
    let (folder, path) = (shown.location().clone(), path.clone());
    let Some(info) = state.zones.info(folder.zone).filter(|_| state.zones.closed(folder.zone).is_none()) else {
        shown.say(core_text(PANEL_LIST_UNREADABLE));
        state.queue_panel(panel);
        return Ok(None);
    };
    let key = info.key.clone();
    let place = if info.kind.is_on_disk() { ListPlace::Disk } else { ListPlace::Zone(key.clone()) };
    let cancel = CancelToken::new();
    if let Some((_, running)) = state.list_reads.insert(panel, (folder.zone, cancel.clone())) {
        running.cancel();
    }
    state.list_results.remove(&panel);
    if matches!(place, ListPlace::Zone(_)) {
        // It may take its time: a phone answers one question after another.
        state.panels.get_mut(panel).set_reading(true);
        state.queue_panel(panel);
    }
    Ok(Some(ListRead { panel, folder, path, place, key, cancel }))
}

/// Under the lock, as the zones are leaving: each read in one of them is cancelled and dropped, with a result that waits
/// for it, and its panel says that the list was not read. The panels are queued.
pub(crate) fn let_go_reads(state: &mut State, zones: &[ZoneId]) {
    let reads: Vec<PanelId> =
        state.list_reads.iter().filter(|(_, (zone, _))| zones.contains(zone)).map(|(panel, _)| *panel).collect();
    let waiting = state.list_results.iter().filter(|(_, result)| zones.contains(&result.read.folder.zone));
    let waiting: Vec<PanelId> = waiting.map(|(panel, _)| *panel).collect();
    for panel in reads.iter().chain(&waiting) {
        if let Some((_, running)) = state.list_reads.remove(panel) {
            running.cancel();
        }
        state.list_results.remove(panel);
        let shown = state.panels.get_mut(*panel);
        shown.set_reading(false);
        shown.say(core_text(PANEL_LIST_UNREADABLE));
        state.queue_panel(*panel);
    }
}

/// Starts the read on a worker; a worker that cannot start, and a read that panics, say `unreadable`: the read this one
/// replaced is silent by now.
pub(crate) fn spawn_read(inner: &Arc<Inner>, read: ListRead) {
    let read = Arc::new(read);
    let (worker, job) = (Arc::clone(inner), Arc::clone(&read));
    let spawned = inner.workers.spawn(THREAD_NAME, move || {
        let head = catch_unwind(AssertUnwindSafe(|| head_of(&worker, &job))).unwrap_or(Err(ContentError::Failed));
        let _ = catch_unwind(AssertUnwindSafe(|| finish(&worker, &job, head)));
        drop_entry(&worker, &job);
    });
    if spawned.is_err() {
        finish(inner, &read, Err(ContentError::Failed));
        drop_entry(inner, &read);
    }
}

/// Forgets a read that ended. One cancelled was replaced by a newer one (or the engine is shut down): that stays.
fn drop_entry(inner: &Inner, read: &ListRead) {
    let mut state = inner.state.lock_lenient();
    if !read.cancel.is_cancelled() {
        state.list_reads.remove(&read.panel);
    }
}

/// The start of the list, from its own zone; nothing once the read is cancelled, which is looked at once its zone counts
/// it as a reader.
fn head_of(inner: &Inner, read: &ListRead) -> Result<Head, ContentError> {
    let limit = LIST_LIMIT + 1;
    let _reading = inner.readers.enter(&read.key);
    if read.cancel.is_cancelled() {
        return Err(ContentError::Failed);
    }
    match &read.place {
        ListPlace::Disk => inner.ports.content.read_head(&read.path, limit),
        ListPlace::Zone(key) => match inner.ports.zones.files(key) {
            Some(files) => zone_head(&*files, &read.path, limit, &read.cancel),
            None => Err(ContentError::Failed),
        },
    }
}

/// Under the lock: applies what the read brought and returns the status that says so.
fn outcome_of(state: &mut State, read: &ListRead, head: Result<Head, ContentError>) -> Text {
    match head {
        Err(ContentError::NotAFile) => core_text(PANEL_LIST_NOT_A_FILE),
        Err(_) => core_text(PANEL_LIST_UNREADABLE),
        Ok(head) if u64::try_from(head.bytes.len()).is_ok_and(|len| len > LIST_LIMIT) => {
            core_text(PANEL_LIST_TOO_LARGE)
        }
        Ok(head) => match String::from_utf8(head.bytes) {
            Err(_) => core_text(PANEL_LIST_NOT_TEXT),
            Ok(text) => select_listed(state, read, &text),
        },
    }
}

/// Under the lock: selects the entries `text` names and returns the status that says so.
fn select_listed(state: &mut State, read: &ListRead, text: &str) -> Text {
    let shown = state.panels.get_mut(read.panel);
    let (ids, unmatched) = match_list(text, &read.folder.path, shown.listed_rows());
    let selected = TextArg::Count(u64::try_from(ids.len()).unwrap_or(u64::MAX));
    let status = if unmatched == 0 {
        core_text(PANEL_LIST_LOADED_ALL).with("selected", selected)
    } else {
        core_text(PANEL_LIST_LOADED).with("count", TextArg::Count(unmatched)).with("selected", selected)
    };
    shown.select_only(&ids, status.clone());
    status
}

/// What a save question was asked for: the panel and the folder it showed then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SaveAsk {
    pub(crate) panel: PanelId,
    pub(crate) folder: Location,
}

/// Queues the save form when `panel` has something to save (the selection, or the cursor's entry); after shutdown, or
/// with nothing to save, asks nothing.
pub(crate) fn ask_save(state: &mut State, panel: PanelId) -> Result<(), CommandError> {
    let shown = state.panels.get(panel);
    if state.shut_down || shown.acted_on().is_empty() {
        return Ok(());
    }
    let ask = SaveAsk { panel, folder: shown.location().clone() };
    let id = QuestionId::new(state.question_ids.next()?);
    if let Some(asked) = state.questions.push(Pending::own(id, Asker::SaveList(ask), save_question())) {
        state.queue(asked);
    }
    Ok(())
}

/// Under the lock: the `WriteText` of the answer, requested by the engine itself, to start once the lock is released;
/// `None` when the panel left the folder, has nothing to save, or a name cannot be a line (then the status says so
/// and the panel is queued).
pub(crate) fn apply_save(state: &mut State, ask: &SaveAsk, reply: &Reply) -> Option<Launch> {
    let shown = state.panels.get(ask.panel);
    if shown.location() != &ask.folder || !shown.is_ready() {
        return None;
    }
    let (name, form) = saved_list(&reply.values)?;
    let rows = shown.acted_on();
    if rows.is_empty() {
        return None;
    }
    let lines: Option<Vec<String>> = rows.iter().map(|(_, path)| line_of(path, form)).collect();
    let Some(lines) = lines.filter(|lines| lines.iter().all(|line| !line.contains(['\n', '\r']))) else {
        state.panels.get_mut(ask.panel).say(core_text(PANEL_SAVE_UNLISTABLE));
        state.queue_panel(ask.panel);
        return None;
    };
    let write = Operation::WriteText { parent: ask.folder.clone(), name, lines };
    operations::request(state, &Requester::Engine, ask.panel, write)
}

/// The line of the entry at `path`: its name or its full path; `None` when that is not UTF-8.
fn line_of(path: &Path, form: ListForm) -> Option<String> {
    match form {
        ListForm::Names => path.file_name()?.to_str().map(str::to_owned),
        ListForm::Paths => path.to_str().map(str::to_owned),
    }
}

/// The worker's end: nothing after shutdown or for a cancelled read, and nothing for a panel that left the folder before.
/// The result of one that is listed anew now waits for the end of that (`apply_waiting`): its rows are about to go.
fn finish(inner: &Arc<Inner>, read: &Arc<ListRead>, head: Result<Head, ContentError>) {
    let mut state = inner.state.lock_lenient();
    if state.shut_down || read.cancel.is_cancelled() {
        return;
    }
    if state.listings.contains_key(&read.panel) {
        state.list_results.insert(read.panel, ListResult { read: Arc::clone(read), head });
        return;
    }
    apply(&mut state, read, head);
    drop(state);
    inner.send_events();
}

/// Under the lock, once a listing of `panel` ended: applies the result that waited for it, or says in the notice line
/// that the panel shows its folder no more. The events are queued.
pub(crate) fn apply_waiting(state: &mut State, panel: PanelId) {
    let Some(ListResult { read, head }) = state.list_results.remove(&panel) else { return };
    if !apply(state, &read, head) {
        state.queue(Event::OpenFailed { panel, reason: core_text(PANEL_LIST_NOT_APPLIED) });
    }
}

/// Under the lock: applies `head` and queues the panel; `false`, and nothing done, unless the panel still shows the folder
/// the load began in and is `Ready`.
fn apply(state: &mut State, read: &ListRead, head: Result<Head, ContentError>) -> bool {
    let shown = state.panels.get_mut(read.panel);
    if shown.location() != &read.folder || !shown.is_ready() {
        return false;
    }
    shown.set_reading(false);
    let status = outcome_of(state, read, head);
    state.panels.get_mut(read.panel).say(status);
    state.queue_panel(read.panel);
    true
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use commander_core::ListingState;
    use commander_testing::{FakeContent, Gate, Node};

    use super::*;
    use crate::listing::{Arrival, Keep, prepare_listing, spawn_listing};
    use crate::testing::{Setup, engine_over_content, next_event, root};
    use crate::zones::ZoneTable;

    /// An engine listed over `home/list.txt` whose reads wait on the gate, and the list's row in the left panel.
    fn listed_held() -> (Setup, Arc<Gate>, EntryId) {
        let (content, gate) = FakeContent::new().held();
        content.put(&root().join("home/list.txt"), b"a.txt\n");
        let setup = engine_over_content(
            &[Node::File("home/list.txt", 1), Node::File("home/a.txt", 1), Node::File("home/docs/a.txt", 1)],
            Arc::new(content),
        );
        assert!(setup.engine.wait_idle(Duration::from_secs(10)));
        let list = list_row(&setup);
        (setup, gate, list)
    }

    /// The row of `list.txt` in the left panel.
    fn list_row(setup: &Setup) -> EntryId {
        let state = setup.engine.inner().state.lock_lenient();
        let rows = state.panels.get(PanelId::Left).listed_rows();
        rows.iter().find(|(view, _)| view.name == "list.txt").map(|(view, _)| view.id).unwrap()
    }

    fn shown(setup: &Setup) -> Location {
        setup.engine.inner().state.lock_lenient().panels.get(PanelId::Left).location().clone()
    }

    /// A listing of the left panel that began and has not run yet.
    struct Begun {
        folder: PathBuf,
        key: ZoneKey,
        cancel: CancelToken,
    }

    fn begin_listing(setup: &Setup, folder: &Location, arrival: Arrival) -> Begun {
        let mut state = setup.engine.inner().state.lock_lenient();
        let (key, cancel) = prepare_listing(&mut state, PanelId::Left, folder, arrival).unwrap();
        Begun { folder: folder.path.clone(), key, cancel }
    }

    impl Begun {
        fn run(self, setup: &Setup) {
            spawn_listing(setup.engine.inner(), PanelId::Left, self.folder, &self.key, &self.cancel).unwrap();
            assert!(setup.engine.wait_idle(GUARD));
        }
    }

    const GUARD: Duration = Duration::from_secs(10);

    mod negative {
        use super::*;

        #[test]
        fn a_list_read_after_the_panel_moved_selects_nothing() {
            let (content, gate) = FakeContent::new().held();
            let content = Arc::new(content);
            content.put(&root().join("home/list.txt"), b"a.txt\n");
            let tree = [Node::File("home/list.txt", 1), Node::File("home/a.txt", 1), Node::File("home/docs/a.txt", 1)];
            let setup = engine_over_content(&tree, Arc::clone(&content));
            for _ in 0..2 {
                next_event(
                    &setup.events,
                    |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
                );
            }
            let id_of = |name: &str| {
                let state = setup.engine.inner().state.lock_lenient();
                let rows = state.panels.get(PanelId::Left).listed_rows();
                rows.iter().find(|(view, _)| view.name == name).map(|(view, _)| view.id).unwrap()
            };
            setup.engine.load_selection(PanelId::Left, id_of("list.txt")).unwrap();
            setup.engine.open_entry(PanelId::Left, id_of("docs")).unwrap();
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.folder.segments.ends_with(&["docs".to_owned()]) && view.listing == ListingState::Ready),
            );

            gate.open();

            // Every worker has ended: the read's own ended too, and it changed nothing.
            assert!(setup.engine.inner().workers.wait(Duration::from_secs(10)));
            let state = setup.engine.inner().state.lock_lenient();
            let shown = state.panels.get(PanelId::Left);
            assert_eq!(shown.selected_names(), Vec::<std::ffi::OsString>::new());
            assert_eq!(shown.location().path, Path::new("/disk/home/docs"));
            assert_eq!(content.reads().len(), 1);
        }

        #[test]
        fn a_cancelled_read_says_nothing() {
            let (setup, _gate, list) = listed_held();
            let inner = setup.engine.inner();
            let before = inner.state.lock_lenient().panel_view(PanelId::Left);
            let read = load_list(&mut inner.state.lock_lenient(), PanelId::Left, list).unwrap().unwrap();
            read.cancel.cancel();

            finish(inner, &Arc::new(read), Err(ContentError::Failed));

            assert_eq!(inner.state.lock_lenient().panel_view(PanelId::Left), before);
        }

        #[test]
        fn a_read_that_ended_forgets_its_own_token_and_never_a_newer_ones() {
            let (setup, gate, list) = listed_held();
            let state = || setup.engine.inner().state.lock_lenient();
            let older = load_list(&mut state(), PanelId::Left, list).unwrap().unwrap();
            let newer = load_list(&mut state(), PanelId::Left, list).unwrap().unwrap();
            assert!(older.cancel.is_cancelled());

            drop_entry(setup.engine.inner(), &older);
            assert!(state().list_reads.get(&PanelId::Left).is_some_and(|(_, running)| !running.is_cancelled()));

            spawn_read(setup.engine.inner(), newer);
            gate.open();
            assert!(setup.engine.wait_idle(Duration::from_secs(10)));
            assert!(state().list_reads.is_empty());
        }

        #[test]
        fn a_read_that_panics_says_unreadable() {
            let content = FakeContent::new().panicking();
            content.put(&root().join("home/list.txt"), b"a.txt\n");
            let setup =
                engine_over_content(&[Node::File("home/list.txt", 1), Node::File("home/a.txt", 1)], Arc::new(content));
            assert!(setup.engine.wait_idle(GUARD));

            setup.engine.load_selection(PanelId::Left, list_row(&setup)).unwrap();
            assert!(setup.engine.wait_idle(GUARD));

            let state = setup.engine.inner().state.lock_lenient();
            assert_eq!(state.panel_view(PanelId::Left).status, core_text(PANEL_LIST_UNREADABLE));
            assert!(state.list_reads.is_empty());
        }

        #[test]
        fn a_result_that_waited_for_another_folder_is_not_applied_and_the_notice_says_so() {
            let (setup, gate, list) = listed_held();
            setup.engine.load_selection(PanelId::Left, list).unwrap();
            let docs = Location { path: root().join("home/docs"), ..shown(&setup) };
            let listing = begin_listing(&setup, &docs, Arrival::Opened);
            gate.open();
            assert!(setup.engine.wait_idle(GUARD));
            setup.events.try_iter().for_each(drop);

            listing.run(&setup);

            let reason = core_text(PANEL_LIST_NOT_APPLIED);
            let said = |event: &Event| *event == Event::OpenFailed { panel: PanelId::Left, reason: reason.clone() };
            assert_eq!(setup.events.try_iter().filter(said).count(), 1);
            let state = setup.engine.inner().state.lock_lenient();
            assert_eq!(state.panels.get(PanelId::Left).selected_names(), Vec::<std::ffi::OsString>::new());
            assert!(state.list_results.is_empty());
        }

        #[test]
        fn a_newer_load_drops_a_result_that_waits() {
            let (setup, gate, list) = listed_held();
            setup.engine.load_selection(PanelId::Left, list).unwrap();
            let listing = begin_listing(&setup, &shown(&setup), Arrival::Refreshed { keep: Keep::None });
            gate.open();
            assert!(setup.engine.wait_idle(GUARD));

            // It ends in silence by its token; nothing but the older result could speak.
            let newer =
                load_list(&mut setup.engine.inner().state.lock_lenient(), PanelId::Left, list).unwrap().unwrap();
            newer.cancel.cancel();
            listing.run(&setup);

            let state = setup.engine.inner().state.lock_lenient();
            assert_eq!(state.panels.get(PanelId::Left).selected_names(), Vec::<std::ffi::OsString>::new());
        }

        #[test]
        fn a_list_of_a_zone_that_is_gone_is_never_tried_on_the_disk() {
            let (setup, gate, list) = listed_held();
            gate.open();
            let mut state = setup.engine.inner().state.lock_lenient();
            state.zones = ZoneTable::default();

            assert!(load_list(&mut state, PanelId::Left, list).unwrap().is_none());

            assert_eq!(state.panel_view(PanelId::Left).status, core_text(PANEL_LIST_UNREADABLE));
            assert!(state.list_reads.is_empty());
        }
    }

    mod positive {
        use super::*;

        /// A list read while the left panel is listed anew, `folder` by `arrival`: what is selected, and the status.
        fn loaded_during(folder: &str, arrival: Arrival) -> (Vec<std::ffi::OsString>, Text) {
            let (setup, gate, list) = listed_held();
            setup.engine.load_selection(PanelId::Left, list).unwrap();
            let folder = Location { path: root().join(folder), ..shown(&setup) };
            let listing = begin_listing(&setup, &folder, arrival);
            gate.open();
            assert!(setup.engine.wait_idle(GUARD));
            let selected = || {
                let state = setup.engine.inner().state.lock_lenient();
                state.panels.get(PanelId::Left).selected_names()
            };
            assert_eq!(selected(), Vec::<std::ffi::OsString>::new(), "the rows are about to be replaced");

            listing.run(&setup);

            (selected(), setup.engine.snapshot().unwrap().left.status)
        }

        #[test]
        fn a_result_waits_for_the_folder_to_be_listed_again() {
            let loaded = core_text(PANEL_LIST_LOADED_ALL).with("selected", TextArg::Count(1));

            let refreshed = loaded_during("home", Arrival::Refreshed { keep: Keep::None });
            assert_eq!(refreshed, (vec!["a.txt".into()], loaded.clone()));

            // The panel stays where it was: the folder it was to open is not there.
            assert_eq!(loaded_during("home/nope", Arrival::Opened), (vec!["a.txt".into()], loaded));
        }
    }
}
