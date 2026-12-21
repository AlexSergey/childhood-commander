//! A network volume that does not answer, through the engine's public API. Its state is what the test says
//! (`FakeZones::set_state`), so no limit is in play.

use std::sync::Arc;

use crate::support::{
    Requesting, Setup, engine_denying, engine_on, engine_with_operations, events_until, next_event, root,
    wait_both_ready, zones_where,
};
use commander_core::{
    AnswerKey, ByteSize, CommandError, CopyOptions, CursorMove, DeleteMode, Destination, EntryId, Event, ListingState,
    Location, Operation, OperationOutcome, OperationReport, PanelId, PanelView, SelectRequest, SizeScope, SizeView,
    SortDirection, SortKey, SourceError, Target, Text, VolumeInfo, VolumeKind, ZoneId, ZoneInfo, ZoneKey, ZoneKind,
    ZoneState, ZoneView, delete_question,
};
use commander_testing::{FakeFolderSource, Gate, MemorySettingsStore, Node, RecordingOperations, startup_disk};
use helpers::*;

#[cfg(test)]
mod helpers {
    use std::collections::VecDeque;
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use commander_core::{CancelToken, Capabilities, Entry, EntryKind, FolderSource, ListingSink};

    use super::*;

    pub(crate) type Build = fn(&Target) -> Operation;

    const NAME: &str = "SHARE";

    fn key() -> ZoneKey {
        ZoneKey::new("/Volumes/SHARE")
    }

    /// The share, its files at the very paths of the startup disk's.
    fn share(read_only: bool) -> ZoneInfo {
        let volume =
            VolumeInfo { kind: VolumeKind::Network, read_only, device: NAME.to_owned(), acts: Vec::new(), uuid: None };
        ZoneInfo { key: key(), kind: ZoneKind::Volume, volume: Some(volume), ..startup_disk(&root(), NAME) }
    }

    /// The engine whose action requests what `build` makes, over `operations`.
    pub(crate) fn engine(build: Build, operations: &Arc<RecordingOperations>) -> Setup {
        let tree = [Node::File("home/a.txt", 1)];
        let modules = vec![Box::new(Requesting::building(build)) as _];
        let setup = engine_with_operations(&tree, modules, MemorySettingsStore::new(), Arc::clone(operations));
        wait_both_ready(&setup);
        // Off the parent's row, onto the file.
        setup.engine.move_cursor(PanelId::Left, CursorMove::Next).unwrap();
        setup
    }

    /// Connects the share, read through `source`.
    pub(crate) fn connect(setup: &Setup, read_only: bool, source: impl FolderSource + 'static) -> ZoneId {
        connect_as(setup, share(read_only), source)
    }

    /// Connects a disk on a cable in the share's place, read through `source`.
    pub(crate) fn connect_a_cable(setup: &Setup, source: impl FolderSource + 'static) -> ZoneId {
        let mut disk = share(false);
        disk.volume = disk.volume.map(|volume| VolumeInfo { kind: VolumeKind::External, ..volume });
        connect_as(setup, disk, source)
    }

    /// Connects one more network volume, read through `source`.
    pub(crate) fn connect_another(setup: &Setup, source: impl FolderSource + 'static) -> ZoneId {
        const OTHER: &str = "OTHER";
        setup
            .zones
            .add(ZoneInfo { key: ZoneKey::new(OTHER), name: OTHER.to_owned(), ..share(false) }, Arc::new(source));
        let zones = zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.name == OTHER));
        zones.iter().find(|zone| zone.name == OTHER).unwrap().id
    }

    /// Mounts the share anew at its place, in one step; `was` is its id until now.
    pub(crate) fn mount_anew(setup: &Setup, was: ZoneId, source: impl FolderSource + 'static) -> ZoneId {
        setup.zones.add(ZoneInfo { epoch: 1, ..share(false) }, Arc::new(source));
        let is_new = |zone: &ZoneView| zone.name == NAME && zone.id != was;
        let zones = zones_where(&setup.events, |zones| zones.iter().any(is_new));
        zones.into_iter().find(is_new).unwrap().id
    }

    fn connect_as(setup: &Setup, info: ZoneInfo, source: impl FolderSource + 'static) -> ZoneId {
        setup.zones.add(info, Arc::new(source));
        let zones = zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.name == NAME));
        zones.iter().find(|zone| zone.name == NAME).unwrap().id
    }

    pub(crate) fn files() -> FakeFolderSource {
        FakeFolderSource::new(&root(), &[Node::File("b.txt", 1)]).unwrap()
    }

    /// Opens the share in `panel`.
    pub(crate) fn open(setup: &Setup, panel: PanelId, zone: ZoneId) {
        setup.engine.open_zone(panel, zone).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: at, view } if *at == panel
                && view.zone == zone && view.listing == ListingState::Ready)
        });
    }

    /// Shows the startup disk in `panel`.
    pub(crate) fn open_the_disk(setup: &Setup, panel: PanelId) {
        let zones = setup.engine.snapshot().unwrap().zones;
        open(setup, panel, zones.iter().find(|zone| zone.kind == ZoneKind::StartupDisk).unwrap().id);
    }

    /// The left panel has listed `docs` of the share, with `names` in it, and shows the startup disk; the share is
    /// silent, and its next listing is not answered.
    pub(crate) fn left_in_docs(names: &'static [&'static str]) -> (Setup, Scripted, ZoneId) {
        let (setup, share, zone) = showing_the_share(&[PanelId::Left]);
        share.says([Answer::Names(names), Answer::Fails(SourceError::NotAnswering)]);
        open_docs(&setup, PanelId::Left);
        assert_eq!(next_listed(&setup, PanelId::Left).folder.segments, ["docs"]);
        open_the_disk(&setup, PanelId::Left);
        set_answers(&setup, false);
        (setup, share, zone)
    }

    /// Says whether the share answers, and waits until the engine knows.
    pub(crate) fn set_answers(setup: &Setup, answers: bool) {
        setup.zones.set_state(&key(), if answers { ZoneState::Ready } else { ZoneState::NotAnswering });
        zones_where(&setup.events, |zones| {
            zones.iter().any(|zone| zone.name == NAME && zone.notice.is_none() == answers)
        });
    }

    /// What one listing of `Scripted` gives.
    pub(crate) enum Answer {
        Names(&'static [&'static str]),
        Fails(SourceError),
        /// Once the gate opens, these names; a cancel ends it.
        Held(Arc<Gate>, &'static [&'static str]),
    }

    /// A share whose listings give what the test says, one after another, whatever the folder; with nothing left to
    /// say, `ROWS`. `docs` is a folder, any other name a file.
    #[derive(Clone, Default)]
    pub(crate) struct Scripted(Arc<Script>);

    #[derive(Default)]
    struct Script {
        answers: Mutex<VecDeque<Answer>>,
        listings: AtomicUsize,
    }

    pub(crate) const ROWS: &[&str] = &["docs", "b.txt", "c.txt", "d.txt"];

    impl Scripted {
        pub(crate) fn says(&self, answers: impl IntoIterator<Item = Answer>) {
            self.0.answers.lock().unwrap().extend(answers);
        }

        pub(crate) fn listings(&self) -> usize {
            self.0.listings.load(Ordering::SeqCst)
        }
    }

    impl FolderSource for Scripted {
        fn capabilities(&self) -> Capabilities {
            Capabilities::all()
        }

        fn list(&self, _: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
            self.0.listings.fetch_add(1, Ordering::SeqCst);
            let answer = self.0.answers.lock().unwrap().pop_front();
            let names = match answer {
                None => ROWS,
                Some(Answer::Names(names)) => names,
                Some(Answer::Fails(error)) => return Err(error),
                Some(Answer::Held(gate, names)) => {
                    if !gate.wait_or_cancel(cancel) {
                        return Err(SourceError::Cancelled);
                    }
                    names
                }
            };
            let kind = |name: &str| if name == "docs" { EntryKind::Folder } else { EntryKind::File };
            sink.page(names.iter().map(|name| Entry::new(*name, kind(name), 1)).collect());
            Ok(())
        }
    }

    /// An engine whose `panels` show the share, listed through what is returned; the cursor is on `docs`.
    pub(crate) fn showing_the_share(panels: &[PanelId]) -> (Setup, Scripted, ZoneId) {
        let setup = engine_on(&[Node::File("home/a.txt", 1)], Vec::new());
        wait_both_ready(&setup);
        let share = Scripted::default();
        let zone = connect(&setup, false, share.clone());
        for panel in panels {
            open(&setup, *panel, zone);
        }
        (setup, share, zone)
    }

    pub(crate) fn view(setup: &Setup, panel: PanelId) -> PanelView {
        let snapshot = setup.engine.snapshot().unwrap();
        if panel == PanelId::Left { snapshot.left } else { snapshot.right }
    }

    pub(crate) fn names(view: &PanelView) -> Vec<&str> {
        view.rows.entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    pub(crate) fn id_of(view: &PanelView, name: &str) -> EntryId {
        view.rows.entries.iter().find(|entry| entry.name == name).unwrap().id
    }

    pub(crate) fn open_docs(setup: &Setup, panel: PanelId) {
        setup.engine.open_entry(panel, id_of(&view(setup, panel), "docs")).unwrap();
    }

    /// The next view of `panel` that is not `Loading`.
    pub(crate) fn next_listed(setup: &Setup, panel: PanelId) -> PanelView {
        let event = next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: at, view } if *at == panel
                && view.listing != ListingState::Loading)
        });
        let Event::PanelChanged { view, .. } = event else { unreachable!("only panels are awaited") };
        view
    }

    /// Waits until the reason why the open in `panel` failed is told.
    pub(crate) fn next_failure(setup: &Setup, panel: PanelId) -> Text {
        let event =
            next_event(&setup.events, |event| matches!(event, Event::OpenFailed { panel: at, .. } if *at == panel));
        let Event::OpenFailed { reason, .. } = event else { unreachable!("only failures are awaited") };
        reason
    }

    /// Has the engine look at the zones twice from now on. A listing begun by the first look, or by one before it, is
    /// told before the second one's news, so the events in between say whether the engine listed by itself.
    pub(crate) fn lists_nothing_by_itself(setup: &Setup) {
        let mut seen = Vec::new();
        for name in ["FIRST", "SECOND"] {
            let info = ZoneInfo { key: ZoneKey::new(name), kind: ZoneKind::Volume, ..startup_disk(&root(), name) };
            setup.zones.add(info.clone(), Arc::new(files()));
            let is_there = |event: &Event, there: bool| matches!(event, Event::ZonesChanged { zones } if zones.iter().any(|zone| zone.name == name) == there);
            seen.extend(events_until(&setup.events, |event| is_there(event, true)));
            setup.zones.remove(&info.key);
            seen.extend(events_until(&setup.events, |event| is_there(event, false)));
        }
        let loading =
            |event: &&Event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Loading);
        assert_eq!(seen.iter().find(loading), None);
    }

    pub(crate) fn not_answering() -> Text {
        Text::new(SourceError::NotAnswering.text())
    }

    pub(crate) fn request(setup: &Setup) -> OperationOutcome {
        setup.engine.run_action(&Requesting::action(), PanelId::Left).unwrap();
        finished(setup)
    }

    pub(crate) fn finished(setup: &Setup) -> OperationOutcome {
        let event = next_event(&setup.events, |event| matches!(event, Event::OperationFinished { .. }));
        let Event::OperationFinished { outcome, .. } = event else { unreachable!("only ends are awaited") };
        outcome
    }

    /// Opens `zone` in the left panel, which is refused with `error`: the panel keeps showing the startup disk.
    #[track_caller]
    pub(crate) fn stays_on_the_disk(setup: &Setup, zone: ZoneId, error: SourceError) {
        let before = view(setup, PanelId::Left);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        assert_eq!(next_failure(setup, PanelId::Left), Text::new(error.text()));
        assert_eq!(view(setup, PanelId::Left), before);
        assert_eq!((names(&before), before.stale), (vec!["..", "a.txt"], false));
    }

    fn items(target: &Target) -> Vec<Location> {
        target.cursor.iter().map(|entry| entry.location.clone()).collect()
    }

    pub(crate) fn copy(target: &Target) -> Operation {
        let to = Destination::Into(target.other_folder.clone());
        Operation::Copy { items: items(target), to, options: CopyOptions::default() }
    }

    pub(crate) fn relocate(target: &Target) -> Operation {
        let to = Destination::Into(target.other_folder.clone());
        Operation::Move { items: items(target), to, options: CopyOptions::default() }
    }

    pub(crate) fn delete(target: &Target) -> Operation {
        Operation::Delete { items: items(target), mode: DeleteMode::Trash }
    }

    pub(crate) fn make_folder(target: &Target) -> Operation {
        Operation::MakeFolder { parent: target.folder.clone(), name: "new".to_owned() }
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_panel_keeps_its_rows_and_says_they_are_not_current() {
        let (setup, share, zone) = showing_the_share(&[PanelId::Left]);
        let before = view(&setup, PanelId::Left);
        assert!(!before.stale);
        // The first listing is not answered, nor the one that follows by itself: the share never was silent in the list.
        share.says([Answer::Fails(SourceError::NotAnswering), Answer::Fails(SourceError::NotAnswering)]);

        open_docs(&setup, PanelId::Left);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!(shown, PanelView { stale: true, ..before.clone() }, "the rows, the cursor and the summary stay");
        assert_eq!(next_failure(&setup, PanelId::Left), not_answering());
        assert_eq!((shown.zone, names(&shown)), (zone, ROWS.to_vec()));
    }

    #[test]
    fn a_panel_nobody_listed_again_is_not_current_once_its_volume_is_silent() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        let before = view(&setup, PanelId::Left);

        set_answers(&setup, false);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!(shown, PanelView { stale: true, ..before });
        assert_eq!(share.listings(), 1);
    }

    #[test]
    fn a_panel_without_rows_is_failed_and_not_stale() {
        let setup = engine_denying(&[Node::File("home/a.txt", 1)], &["home"]);
        assert_eq!(next_listed(&setup, PanelId::Left).listing, ListingState::Failed);
        let share = Scripted::default();
        share.says([Answer::Fails(SourceError::NotAnswering)]);
        let zone = connect(&setup, false, share.clone());
        set_answers(&setup, false);

        setup.engine.open_zone(PanelId::Left, zone).unwrap();

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.zone, shown.listing, shown.stale), (zone, ListingState::Failed, false));
        assert_eq!((shown.total, shown.status), (0, not_answering()));
    }

    #[test]
    fn a_panel_on_another_zone_is_not_stale() {
        let (setup, share, zone) = showing_the_share(&[]);
        share.says([Answer::Fails(SourceError::NotAnswering)]);

        // Its open of the silent volume fails, and it stays where it was.
        stays_on_the_disk(&setup, zone, SourceError::NotAnswering);

        open(&setup, PanelId::Right, zone);
        set_answers(&setup, false);
        assert!(view(&setup, PanelId::Right).stale);
        assert!(!view(&setup, PanelId::Left).stale);
        set_answers(&setup, true);
        next_listed(&setup, PanelId::Right);
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 3);
    }

    #[test]
    fn a_volume_that_answers_before_its_panel_failed_is_listed_again() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        // In the list the share is `Ready` all the time: no look ever sees it silent.
        share.says([Answer::Fails(SourceError::NotAnswering), Answer::Names(&["docs", "new.txt"])]);

        open_docs(&setup, PanelId::Left);

        assert!(next_listed(&setup, PanelId::Left).stale);
        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((names(&shown), shown.stale), (vec!["docs", "new.txt"], false));
        assert_eq!(shown.folder.segments, Vec::<String>::new(), "the folder shown, not the one that was opened");
        assert_eq!(share.listings(), 3);
        lists_nothing_by_itself(&setup);
    }

    #[test]
    fn a_panel_not_answered_twice_waits_for_the_user() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        share.says([Answer::Fails(SourceError::NotAnswering), Answer::Fails(SourceError::NotAnswering)]);
        open_docs(&setup, PanelId::Left);
        for _ in 0..2 {
            assert_eq!(next_failure(&setup, PanelId::Left), not_answering());
        }

        // Late answers of a thread given up long ago make it ready again and again.
        for _ in 0..3 {
            set_answers(&setup, false);
            set_answers(&setup, true);
        }
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 3);
        assert!(view(&setup, PanelId::Left).stale);

        // The user opens a folder: it is current, and the one try is there again.
        open_docs(&setup, PanelId::Left);
        assert!(!next_listed(&setup, PanelId::Left).stale);
        set_answers(&setup, false);
        assert!(next_listed(&setup, PanelId::Left).stale);
        set_answers(&setup, true);
        assert!(!next_listed(&setup, PanelId::Left).stale);
        assert_eq!(share.listings(), 5);
    }

    #[test]
    fn a_volume_silent_at_each_listing_and_ready_after_it_is_asked_once_by_each_panel() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left, PanelId::Right]);
        let before = share.listings();
        share.says((0..20).map(|_| Answer::Fails(SourceError::NotAnswering)));

        // A thread hangs, so every listing is refused at once; a page of one begun before it makes the volume ready.
        set_answers(&setup, false);
        set_answers(&setup, true);
        for _ in 0..2 {
            next_event(&setup.events, |event| matches!(event, Event::OpenFailed { .. }));
        }
        for _ in 0..3 {
            set_answers(&setup, false);
            set_answers(&setup, true);
        }

        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), before + 2);
        assert!(view(&setup, PanelId::Left).stale && view(&setup, PanelId::Right).stale);
    }

    #[test]
    fn a_panel_without_rows_is_listed_again_once() {
        let setup = engine_denying(&[Node::File("home/a.txt", 1)], &["home"]);
        assert_eq!(next_listed(&setup, PanelId::Left).listing, ListingState::Failed);
        let share = Scripted::default();
        share.says((0..10).map(|_| Answer::Fails(SourceError::NotAnswering)));
        let zone = connect(&setup, false, share.clone());

        setup.engine.open_zone(PanelId::Left, zone).unwrap();

        for _ in 0..2 {
            assert_eq!(next_listed(&setup, PanelId::Left).listing, ListingState::Failed);
        }
        set_answers(&setup, false);
        set_answers(&setup, true);
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 2);
    }

    #[test]
    fn a_folder_that_is_gone_when_the_volume_answers_is_not_asked_for_again() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        share.says([Answer::Fails(SourceError::NotFound)]);
        set_answers(&setup, false);
        set_answers(&setup, true);

        assert_eq!(next_failure(&setup, PanelId::Left), Text::new(SourceError::NotFound.text()));

        lists_nothing_by_itself(&setup);
        let shown = view(&setup, PanelId::Left);
        assert_eq!((names(&shown), shown.stale), (ROWS.to_vec(), true));
        assert_eq!(share.listings(), 2);
    }

    #[test]
    fn a_stale_panel_the_user_lists_again_in_vain_is_not_listed_by_itself() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        share.says((0..3).map(|_| Answer::Fails(SourceError::NotAnswering)));
        open_docs(&setup, PanelId::Left);
        for _ in 0..2 {
            next_failure(&setup, PanelId::Left);
        }

        setup.engine.open_ancestor(PanelId::Left, 0).unwrap();

        assert_eq!(next_failure(&setup, PanelId::Left), not_answering());
        set_answers(&setup, false);
        set_answers(&setup, true);
        lists_nothing_by_itself(&setup);
        assert_eq!((share.listings(), view(&setup, PanelId::Left).stale), (4, true));
    }

    #[test]
    fn a_stale_panel_under_a_listing_is_not_begun_anew_by_its_path() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        set_answers(&setup, false);
        let gate = Arc::new(Gate::new());
        share.says([Answer::Held(Arc::clone(&gate), ROWS)]);
        set_answers(&setup, true);
        assert!(gate.wait_until_reached());

        setup.engine.open_ancestor(PanelId::Left, 0).unwrap();

        gate.open();
        assert!(!next_listed(&setup, PanelId::Left).stale);
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 2);
    }

    #[test]
    fn a_runs_refresh_that_is_not_answered_is_made_up_for_with_its_item_and_the_selection() {
        // The report's item is not in the rows yet: the refresh that would show it is refused.
        let report =
            OperationReport { written_to: Some(root()), land_on: Some("new".into()), ..OperationReport::default() };
        let operations = Arc::new(RecordingOperations::new().answering(Ok(report)));
        let setup = engine(make_folder, &operations);
        let share = Scripted::default();
        let zone = connect(&setup, false, share.clone());
        open(&setup, PanelId::Left, zone);
        let entry = id_of(&view(&setup, PanelId::Left), "b.txt");
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry }).unwrap();
        share.says([Answer::Fails(SourceError::NotAnswering), Answer::Names(&["docs", "new", "b.txt"])]);

        assert!(matches!(request(&setup), OperationOutcome::Done { .. }));

        assert_eq!(next_failure(&setup, PanelId::Left), not_answering());
        let shown = next_listed(&setup, PanelId::Left);
        let selected: Vec<_> = shown.rows.entries.iter().filter(|entry| entry.selected).collect();
        assert_eq!(selected.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), ["b.txt"]);
        assert_eq!(shown.cursor.map(|at| at.entry), Some(id_of(&shown, "new")));
        assert!(!shown.stale);
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 3);
    }

    #[test]
    fn a_volume_that_answered_while_a_folder_was_opened_is_listed_again_when_that_fails() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        let gate = Arc::new(Gate::new());
        set_answers(&setup, false);
        share.says([Answer::Held(Arc::clone(&gate), ROWS), Answer::Names(&["docs", "new.txt"])]);
        open_docs(&setup, PanelId::Left);
        assert!(gate.wait_until_reached());
        set_answers(&setup, true);

        // The user turns to a folder that cannot be opened: the one try was not made yet.
        let disk = view(&setup, PanelId::Right).zone;
        setup.source.disappear();
        setup.engine.open_zone(PanelId::Left, disk).unwrap();
        next_failure(&setup, PanelId::Left);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((names(&shown), shown.stale), (vec!["docs", "new.txt"], false));
        assert_eq!(share.listings(), 3);
    }

    #[test]
    fn an_operation_on_a_silent_volume_is_refused_also_a_copy_from_it() {
        // What is requested in the left panel, and the panel that shows the share.
        let requests: [(Build, PanelId); 6] = [
            (copy, PanelId::Left),
            (copy, PanelId::Right),
            (relocate, PanelId::Left),
            (relocate, PanelId::Right),
            (delete, PanelId::Left),
            (make_folder, PanelId::Left),
        ];
        // Not answering is looked at before read only.
        for ((build, panel), read_only) in requests.into_iter().flat_map(|row| [(row, false), (row, true)]) {
            let operations = Arc::new(RecordingOperations::new());
            let setup = engine(build, &operations);
            let zone = connect(&setup, read_only, files());
            open(&setup, panel, zone);
            set_answers(&setup, false);

            assert_eq!(request(&setup), OperationOutcome::Refused { reason: not_answering() });
            assert_eq!(operations.recorded(), []);
        }
    }

    #[test]
    fn a_volume_mounted_anew_has_no_last_listing() {
        let (setup, _, was) = showing_the_share(&[PanelId::Left]);
        open_the_disk(&setup, PanelId::Left);
        let share = Scripted::default();
        share.says([Answer::Fails(SourceError::NotAnswering)]);

        let zone = mount_anew(&setup, was, share);

        stays_on_the_disk(&setup, zone, SourceError::NotAnswering);
    }

    #[test]
    fn a_disk_on_a_cable_keeps_no_last_listing() {
        let (setup, _, _) = showing_the_share(&[]);
        let disk = Scripted::default();
        let zone = connect_a_cable(&setup, disk.clone());
        open(&setup, PanelId::Left, zone);
        open_the_disk(&setup, PanelId::Left);
        disk.says([Answer::Fails(SourceError::NotAnswering)]);

        stays_on_the_disk(&setup, zone, SourceError::NotAnswering);
    }

    #[test]
    fn without_a_last_listing_the_panel_stays_where_it_is() {
        let (setup, share, zone) = showing_the_share(&[]);
        share.says([Answer::Fails(SourceError::NotAnswering)]);

        stays_on_the_disk(&setup, zone, SourceError::NotAnswering);
    }

    #[test]
    fn another_failure_shows_no_last_listing() {
        let (setup, share, zone) = showing_the_share(&[PanelId::Left]);
        open_the_disk(&setup, PanelId::Left);
        share.says([Answer::Fails(SourceError::PermissionDenied)]);

        stays_on_the_disk(&setup, zone, SourceError::PermissionDenied);
    }

    #[test]
    fn a_cancelled_listing_is_not_kept() {
        let (setup, share, zone) = showing_the_share(&[PanelId::Left]);
        let gate = Arc::new(Gate::new());
        share.says([Answer::Held(Arc::clone(&gate), &["inner.txt"]), Answer::Fails(SourceError::NotAnswering)]);
        open_docs(&setup, PanelId::Left);
        assert!(gate.wait_until_reached());
        open_the_disk(&setup, PanelId::Left);
        assert!(gate.wait_until_left());

        setup.engine.open_zone(PanelId::Left, zone).unwrap();

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.zone, names(&shown)), (zone, ROWS.to_vec()), "the one before it");
        assert_eq!(shown.folder.segments, Vec::<String>::new());
    }

    #[test]
    fn an_operation_on_a_last_listing_is_refused() {
        for build in [copy, relocate, delete, make_folder] as [Build; 4] {
            let operations = Arc::new(RecordingOperations::new());
            let setup = engine(build, &operations);
            let share = Scripted::default();
            let zone = connect(&setup, false, share.clone());
            open(&setup, PanelId::Left, zone);
            open_the_disk(&setup, PanelId::Left);
            set_answers(&setup, false);
            share.says([Answer::Fails(SourceError::NotAnswering)]);
            setup.engine.open_zone(PanelId::Left, zone).unwrap();
            let shown = next_listed(&setup, PanelId::Left);
            assert_eq!((shown.zone, shown.stale), (zone, true));

            assert_eq!(request(&setup), OperationOutcome::Refused { reason: not_answering() });
            assert_eq!(operations.recorded(), []);
        }
    }

    #[test]
    fn a_folder_opened_in_a_last_listing_leaves_it_shown() {
        let (setup, share, zone) = left_in_docs(&["docs", "inner.txt"]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        let before = next_listed(&setup, PanelId::Left);
        share.says([Answer::Fails(SourceError::NotAnswering)]);

        open_docs(&setup, PanelId::Left);

        assert_eq!(next_listed(&setup, PanelId::Left), before);
        assert_eq!(before.folder.segments, ["docs"]);
    }

    #[test]
    fn a_row_of_the_listing_kept_is_no_row_of_the_one_shown() {
        let (setup, share, zone) = showing_the_share(&[PanelId::Left]);
        let was = id_of(&view(&setup, PanelId::Left), "b.txt");
        open_the_disk(&setup, PanelId::Left);
        share.says([Answer::Fails(SourceError::NotAnswering)]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        assert_ne!(id_of(&next_listed(&setup, PanelId::Left), "b.txt"), was);

        let refused = setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: was });

        assert_eq!(refused, Err(CommandError::UnknownEntry { entry: was }));
    }

    #[test]
    fn an_empty_folder_shown_is_not_left_for_the_last_listing_of_its_volume() {
        let (setup, share, zone) = showing_the_share(&[]);
        share.says([Answer::Names(&[])]);
        open(&setup, PanelId::Left, zone);
        open(&setup, PanelId::Right, zone);
        open_docs(&setup, PanelId::Right);
        next_listed(&setup, PanelId::Right);
        set_answers(&setup, false);
        share.says((0..2).map(|_| Answer::Fails(SourceError::NotAnswering)));

        set_answers(&setup, true);

        next_failure(&setup, PanelId::Left);
        let shown = view(&setup, PanelId::Left);
        assert_eq!((shown.folder.segments, shown.total, shown.stale), (Vec::new(), 0, true));
    }

    #[test]
    fn a_last_listing_not_answered_again_waits_for_the_user() {
        let (setup, share, zone) = left_in_docs(&["inner.txt"]);
        share.says([Answer::Fails(SourceError::NotAnswering)]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        next_failure(&setup, PanelId::Left);

        set_answers(&setup, true);

        next_failure(&setup, PanelId::Left);
        for _ in 0..3 {
            set_answers(&setup, false);
            set_answers(&setup, true);
        }
        lists_nothing_by_itself(&setup);
        assert_eq!((share.listings(), view(&setup, PanelId::Left).stale), (4, true));
    }

    #[test]
    fn a_folder_asked_for_that_is_gone_is_told_and_leaves_the_last_listing_shown() {
        let (setup, share, zone) = left_in_docs(&["inner.txt"]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        let kept = next_listed(&setup, PanelId::Left);
        next_failure(&setup, PanelId::Left);
        share.says([Answer::Fails(SourceError::NotFound)]);

        set_answers(&setup, true);

        assert_eq!(next_failure(&setup, PanelId::Left), Text::new(SourceError::NotFound.text()));
        lists_nothing_by_itself(&setup);
        assert_eq!(view(&setup, PanelId::Left), kept);
        assert_eq!(share.listings(), 4);
    }

    #[test]
    fn an_open_of_another_zone_forgets_the_folder_asked_for() {
        let (setup, share, zone) = left_in_docs(&["inner.txt"]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        next_failure(&setup, PanelId::Left);
        let disk = view(&setup, PanelId::Right).zone;
        setup.source.disappear();
        setup.engine.open_zone(PanelId::Left, disk).unwrap();
        next_failure(&setup, PanelId::Left);
        share.says([Answer::Names(&["new.txt"])]);

        set_answers(&setup, true);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((names(&shown), shown.stale), (vec!["..", "new.txt"], false));
        assert_eq!(shown.folder.segments, ["docs"], "the folder shown");
    }

    #[test]
    fn an_open_of_another_silent_volume_is_not_what_this_one_is_asked_for() {
        let (setup, _, zone) = left_in_docs(&["inner.txt"]);
        let other = Scripted::default();
        other.says([Answer::Fails(SourceError::NotAnswering)]);
        let other = connect_another(&setup, other);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        next_failure(&setup, PanelId::Left);
        setup.engine.open_zone(PanelId::Left, other).unwrap();
        next_failure(&setup, PanelId::Left);

        set_answers(&setup, true);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.zone, shown.folder.segments, shown.stale), (zone, vec!["docs".to_owned()], false));
    }

    #[test]
    fn the_tab_pressed_again_after_an_open_of_another_zone_is_what_the_volume_is_asked_for() {
        // The open of the other zone has failed, or still runs.
        for still_runs in [false, true] {
            let (setup, share, zone) = left_in_docs(&["inner.txt"]);
            let (other, gate) = (Scripted::default(), Arc::new(Gate::new()));
            let held = Answer::Held(Arc::clone(&gate), ROWS);
            other.says([if still_runs { held } else { Answer::Fails(SourceError::PermissionDenied) }]);
            let other = connect_another(&setup, other);
            setup.engine.open_zone(PanelId::Left, zone).unwrap();
            next_failure(&setup, PanelId::Left);
            setup.engine.open_zone(PanelId::Left, other).unwrap();
            if still_runs {
                assert!(gate.wait_until_reached());
            } else {
                next_failure(&setup, PanelId::Left);
            }
            share.says([Answer::Fails(SourceError::NotAnswering)]);
            setup.engine.open_zone(PanelId::Left, zone).unwrap();
            next_failure(&setup, PanelId::Left);

            set_answers(&setup, true);

            let shown = next_listed(&setup, PanelId::Left);
            assert_eq!((shown.zone, shown.folder.segments, shown.stale), (zone, Vec::new(), false), "{still_runs}");
        }
    }

    #[test]
    fn an_open_that_succeeds_forgets_the_folder_asked_for() {
        let (setup, share, zone) = left_in_docs(&["docs", "inner.txt"]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        next_failure(&setup, PanelId::Left);
        share.says([Answer::Names(&["deep.txt"])]);
        open_docs(&setup, PanelId::Left);
        // Listed, then found silent by the look after it.
        assert_eq!(next_listed(&setup, PanelId::Left).folder.segments, ["docs", "docs"]);
        assert!(next_listed(&setup, PanelId::Left).stale);

        set_answers(&setup, true);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.folder.segments, shown.stale), (vec!["docs".to_owned(), "docs".to_owned()], false));
    }

    #[test]
    fn an_open_refused_for_another_reason_does_not_forget_the_folder_asked_for() {
        let (setup, share, zone) = left_in_docs(&["docs", "inner.txt"]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        next_failure(&setup, PanelId::Left);
        share.says([Answer::Fails(SourceError::PermissionDenied)]);
        open_docs(&setup, PanelId::Left);
        next_failure(&setup, PanelId::Left);

        set_answers(&setup, true);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.folder.segments, shown.stale), (Vec::new(), false));
    }

    #[test]
    fn a_panel_without_rows_listed_again_by_itself_shows_no_last_listing() {
        let setup = engine_denying(&[Node::File("home/a.txt", 1)], &["home"]);
        assert_eq!(next_listed(&setup, PanelId::Left).listing, ListingState::Failed);
        let share = Scripted::default();
        let zone = connect(&setup, false, share.clone());
        set_answers(&setup, false);
        share.says([Answer::Fails(SourceError::NotAnswering)]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        assert_eq!(next_listed(&setup, PanelId::Left).listing, ListingState::Failed);
        // The other panel lists the volume, so it has a last listing now; then neither panel is answered.
        open(&setup, PanelId::Right, zone);
        // Its look at the zones finds the volume silent still.
        assert!(next_listed(&setup, PanelId::Right).stale);
        share.says((0..2).map(|_| Answer::Fails(SourceError::NotAnswering)));

        set_answers(&setup, true);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.listing, shown.total, shown.status), (ListingState::Failed, 0, not_answering()));
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 4);
    }

    #[test]
    fn shutdown_does_not_wait_for_a_silent_volume() {
        let setup = engine(copy, &Arc::new(RecordingOperations::new()));
        // Nobody ever opens the gate: only the cancel ends the wait.
        let (source, gate) = files().held();
        let zone = connect(&setup, false, source);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        assert!(gate.wait_until_reached());

        setup.engine.shutdown();

        assert!(gate.wait_until_left());
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_silent_volume_opened_anew_shows_its_last_listing_marked() {
        let (setup, _, zone) = left_in_docs(&["a.txt", "inner.txt"]);
        let entry = id_of(&view(&setup, PanelId::Left), "a.txt");
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry }).unwrap();
        setup.engine.move_cursor(PanelId::Left, CursorMove::Last).unwrap();
        for _ in 0..2 {
            next_listed(&setup, PanelId::Left);
        }

        setup.engine.open_zone(PanelId::Left, zone).unwrap();

        let shown = next_listed(&setup, PanelId::Left);
        // The root was asked for; its path says that it is another folder.
        assert_eq!((shown.zone, shown.folder.segments.as_slice()), (zone, ["docs".to_owned()].as_slice()));
        assert_eq!(names(&shown), ["..", "a.txt", "inner.txt"]);
        assert_eq!((shown.listing, shown.stale), (ListingState::Ready, true));
        assert_eq!((shown.cursor.map(|at| at.index), shown.selected, shown.rows.first), (Some(0), 0, 0));
        assert_eq!(next_failure(&setup, PanelId::Left), not_answering());
    }

    #[test]
    fn the_last_listing_is_in_the_order_of_its_panel() {
        let (setup, share, zone) = showing_the_share(&[PanelId::Left]);
        let entry = id_of(&view(&setup, PanelId::Left), "c.txt");
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry }).unwrap();
        setup.engine.sort_by(PanelId::Right, SortKey::Name).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Right, view }
                if view.sort.direction == SortDirection::Descending)
        });
        set_answers(&setup, false);
        let left = view(&setup, PanelId::Left);
        share.says([Answer::Fails(SourceError::NotAnswering)]);

        setup.engine.open_zone(PanelId::Right, zone).unwrap();

        let shown = next_listed(&setup, PanelId::Right);
        assert_eq!((names(&shown), shown.selected), (vec!["docs", "d.txt", "c.txt", "b.txt"], 0));
        assert_eq!((names(&left), left.selected), (ROWS.to_vec(), 1));
        assert_eq!(view(&setup, PanelId::Left), left);
    }

    #[test]
    fn it_is_listed_again_when_the_volume_answers() {
        let (setup, share, zone) = showing_the_share(&[PanelId::Left]);
        open_the_disk(&setup, PanelId::Left);
        set_answers(&setup, false);
        share.says([Answer::Fails(SourceError::NotAnswering)]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        let entry = id_of(&next_listed(&setup, PanelId::Left), "b.txt");
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry }).unwrap();
        next_listed(&setup, PanelId::Left);
        share.says([Answer::Names(&["b.txt", "new.txt"])]);

        set_answers(&setup, true);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((names(&shown), shown.selected, shown.stale), (vec!["b.txt", "new.txt"], 1, false));
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 3);
    }

    #[test]
    fn the_folder_asked_for_is_listed_when_the_volume_answers() {
        let (setup, share, zone) = left_in_docs(&["a.txt", "inner.txt"]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        let kept = next_listed(&setup, PanelId::Left);
        // Neither a cursor moved in the folder that stands in nor a row selected there says that it is the one wanted.
        let entry = id_of(&kept, "a.txt");
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry }).unwrap();
        setup.engine.move_cursor(PanelId::Left, CursorMove::Last).unwrap();
        for _ in 0..2 {
            assert_eq!(next_listed(&setup, PanelId::Left).folder.segments, ["docs"]);
        }
        share.says([Answer::Names(&["a.txt", "docs", "inner.txt"])]);

        set_answers(&setup, true);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.folder.segments.as_slice(), shown.stale), ([].as_slice(), false));
        assert_eq!(names(&shown), ["docs", "a.txt", "inner.txt"]);
        assert_eq!((shown.cursor.map(|at| at.index), shown.selected), (Some(0), 0));
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 4);
    }

    #[test]
    fn the_newest_folder_asked_for_is_the_one_listed() {
        // The volume's tab pressed again, and a folder opened in the one that stands in; where the panel ends.
        for (presses_the_tab, expected) in [(true, vec![]), (false, vec!["docs", "docs"])] {
            let (setup, share, zone) = left_in_docs(&["docs", "inner.txt"]);
            setup.engine.open_zone(PanelId::Left, zone).unwrap();
            next_failure(&setup, PanelId::Left);
            share.says([Answer::Fails(SourceError::NotAnswering)]);
            if presses_the_tab {
                setup.engine.open_zone(PanelId::Left, zone).unwrap();
            } else {
                open_docs(&setup, PanelId::Left);
            }
            next_failure(&setup, PanelId::Left);

            set_answers(&setup, true);

            let shown = next_listed(&setup, PanelId::Left);
            assert_eq!(
                (shown.folder.segments, shown.stale),
                (expected.into_iter().map(str::to_owned).collect(), false)
            );
            lists_nothing_by_itself(&setup);
            assert_eq!(share.listings(), 5);
        }
    }

    #[test]
    fn a_folder_opened_in_the_last_listing_of_the_folder_asked_for_is_listed() {
        let (setup, share, zone) = showing_the_share(&[PanelId::Left]);
        open_the_disk(&setup, PanelId::Left);
        set_answers(&setup, false);
        share.says((0..2).map(|_| Answer::Fails(SourceError::NotAnswering)));
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        next_failure(&setup, PanelId::Left);
        open_docs(&setup, PanelId::Left);
        next_failure(&setup, PanelId::Left);

        set_answers(&setup, true);

        assert_eq!(next_listed(&setup, PanelId::Left).folder.segments, ["docs"]);
    }

    #[test]
    fn the_last_part_of_the_path_lists_the_folder_that_stands_in() {
        let (setup, share, zone) = left_in_docs(&["inner.txt"]);
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        next_failure(&setup, PanelId::Left);
        // The user chose the folder shown, so that is what the volume is asked for once it answers.
        share.says([Answer::Fails(SourceError::NotAnswering), Answer::Names(&["inner.txt", "new.txt"])]);
        setup.engine.open_ancestor(PanelId::Left, 1).unwrap();
        next_failure(&setup, PanelId::Left);

        set_answers(&setup, true);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((names(&shown), shown.stale), (vec!["..", "inner.txt", "new.txt"], false));
        assert_eq!(shown.folder.segments, ["docs"]);
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 5);
    }

    #[test]
    fn a_panel_without_rows_shows_the_last_listing() {
        let setup = engine_denying(&[Node::File("home/a.txt", 1)], &["home"]);
        for _ in 0..2 {
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Failed),
            );
        }
        let share = Scripted::default();
        let zone = connect(&setup, false, share.clone());
        open(&setup, PanelId::Right, zone);
        set_answers(&setup, false);
        share.says([Answer::Fails(SourceError::NotAnswering)]);

        setup.engine.open_zone(PanelId::Left, zone).unwrap();

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.zone, names(&shown), shown.stale), (zone, ROWS.to_vec(), true));
        assert_eq!(next_failure(&setup, PanelId::Left), not_answering());
    }

    #[test]
    fn a_volume_that_answers_again_lists_its_panels_with_the_selection_kept() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left, PanelId::Right]);
        for panel in [PanelId::Left, PanelId::Right] {
            let shown = view(&setup, panel);
            for name in ["b.txt", "d.txt"] {
                setup.engine.select(panel, SelectRequest::Toggle { entry: id_of(&shown, name) }).unwrap();
            }
            setup.engine.move_cursor(panel, CursorMove::To { entry: id_of(&shown, "c.txt") }).unwrap();
        }
        set_answers(&setup, false);
        // A file came before them, and one of the selected is gone.
        share.says((0..2).map(|_| Answer::Names(&["docs", "a.txt", "b.txt", "c.txt"])));

        set_answers(&setup, true);

        for _ in 0..2 {
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
            );
        }
        for panel in [PanelId::Left, PanelId::Right] {
            let shown = view(&setup, panel);
            let selected: Vec<_> = shown.rows.entries.iter().filter(|entry| entry.selected).collect();
            assert_eq!(selected.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), ["b.txt"]);
            assert_eq!(shown.cursor.map(|at| at.entry), Some(id_of(&shown, "c.txt")));
            assert!(!shown.stale);
        }
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 4);
    }

    #[test]
    fn a_scrolled_panel_listed_again_by_itself_shows_the_rows_it_showed() {
        let (setup, _, _) = showing_the_share(&[PanelId::Left]);
        // The cursor stays on the first row, above the rows shown.
        setup.engine.show_rows(PanelId::Left, 2, 2).unwrap();
        set_answers(&setup, false);

        set_answers(&setup, true);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.rows.first, names(&shown)), (2, vec!["c.txt", "d.txt"]));
        assert_eq!((shown.cursor.map(|at| at.index), shown.stale), (Some(0), false));
    }

    #[test]
    fn the_last_part_of_a_stale_panels_path_lists_it_again_in_place() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        let before = view(&setup, PanelId::Left);
        let chosen = id_of(&before, "b.txt");
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: chosen }).unwrap();
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry: id_of(&before, "d.txt") }).unwrap();
        share.says([Answer::Fails(SourceError::NotAnswering), Answer::Fails(SourceError::NotAnswering)]);
        open_docs(&setup, PanelId::Left);
        for _ in 0..2 {
            next_failure(&setup, PanelId::Left);
        }
        share.says([Answer::Names(&["docs", "a.txt", "b.txt", "d.txt"])]);

        setup.engine.open_ancestor(PanelId::Left, 0).unwrap();

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((names(&shown), shown.stale), (vec!["docs", "a.txt", "b.txt", "d.txt"], false));
        assert_eq!(shown.cursor.map(|at| at.entry), Some(id_of(&shown, "d.txt")));
        assert_eq!((shown.selected, shown.rows.entries[2].selected), (1, true));
        // Current again, the last part of the path does nothing.
        let listings = share.listings();
        setup.engine.open_ancestor(PanelId::Left, 0).unwrap();
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), listings);
    }

    #[test]
    fn a_panel_listed_again_by_itself_keeps_the_sizes_of_its_folders() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        share.says([Answer::Names(&["1.txt", "2.txt", "3.txt"])]);
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        let counted = SizeView::Counted { bytes: ByteSize::new(3), partial: false };
        let is_sized = |view: &PanelView| view.rows.entries.iter().any(|entry| entry.size == counted);
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { view, .. } if is_sized(view)));
        set_answers(&setup, false);

        set_answers(&setup, true);

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.stale, is_sized(&shown)), (false, true));
    }

    #[test]
    fn a_folder_listed_again_stays_marked_until_its_rows_are_in() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        set_answers(&setup, false);
        let gate = Arc::new(Gate::new());
        share.says([Answer::Held(Arc::clone(&gate), &["docs", "new.txt"])]);

        set_answers(&setup, true);

        assert!(gate.wait_until_reached());
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Loading),
        );
        // Looks at the zones meanwhile do not begin it anew.
        lists_nothing_by_itself(&setup);
        let shown = view(&setup, PanelId::Left);
        assert_eq!((shown.listing, shown.stale, names(&shown)), (ListingState::Loading, true, ROWS.to_vec()));
        gate.open();
        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((names(&shown), shown.stale), (vec!["docs", "new.txt"], false));
        assert_eq!(share.listings(), 2);
    }

    #[test]
    fn a_folder_the_user_is_opening_is_not_dropped_when_the_volume_answers() {
        let (setup, share, _) = showing_the_share(&[PanelId::Left]);
        let gate = Arc::new(Gate::new());
        share.says([Answer::Held(Arc::clone(&gate), &["inner.txt"])]);
        open_docs(&setup, PanelId::Left);
        assert!(gate.wait_until_reached());

        set_answers(&setup, false);
        set_answers(&setup, true);
        lists_nothing_by_itself(&setup);
        gate.open();

        let shown = next_listed(&setup, PanelId::Left);
        assert_eq!((shown.folder.segments.as_slice(), shown.stale), (["docs".to_owned()].as_slice(), false));
        assert_eq!(names(&shown), ["..", "inner.txt"]);
        lists_nothing_by_itself(&setup);
        assert_eq!(share.listings(), 2);
    }

    #[test]
    fn a_run_under_way_goes_on() {
        // It waits at its question, which a cancel would close.
        let question = delete_question(DeleteMode::Trash, 1, None, vec!["b.txt".to_owned()]);
        let operations = Arc::new(RecordingOperations::new().asking(vec![question]));
        let setup = engine(copy, &operations);
        let zone = connect(&setup, false, files());
        open(&setup, PanelId::Left, zone);
        setup.engine.run_action(&Requesting::action(), PanelId::Left).unwrap();
        let asked = next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));
        let Event::QuestionAsked { question } = asked else { unreachable!("only questions are awaited") };

        set_answers(&setup, false);

        setup.engine.answer_question(question.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
        assert!(matches!(finished(&setup), OperationOutcome::Done { .. }));
        assert_eq!(operations.replies().len(), 1);
    }

    #[test]
    fn an_operation_on_another_volume_is_accepted() {
        let operations = Arc::new(RecordingOperations::new());
        let setup = engine(copy, &operations);
        connect(&setup, false, files());
        set_answers(&setup, false);

        assert!(matches!(request(&setup), OperationOutcome::Done { .. }));
        assert_eq!(operations.recorded().len(), 1);
    }

    #[test]
    fn an_operation_is_accepted_once_the_volume_answers_again() {
        let operations = Arc::new(RecordingOperations::new());
        let setup = engine(copy, &operations);
        let zone = connect(&setup, false, files());
        open(&setup, PanelId::Left, zone);
        set_answers(&setup, false);
        set_answers(&setup, true);

        assert!(matches!(request(&setup), OperationOutcome::Done { .. }));
        assert_eq!(operations.recorded().len(), 1);
    }
}
