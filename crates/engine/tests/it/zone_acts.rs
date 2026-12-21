//! An eject, an unmount and a mount through the engine's public API: refused at once or accepted, our own readers let
//! go of the disk before the system is asked, and what its answer does. The disks are `FakeZones`: nothing real is ever
//! ejected.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::support::{
    GUARD, Requesting, Setup, commands_provider, connect_phone, engine_with_both, next_event, store_with_commands,
    until_listed_again, wait_both_ready, zones_where,
};
use commander_core::{
    BreakdownRequest, ByteSize, CancelToken, Capabilities, CommandError, CopyOptions, CursorMove, Destination,
    DiskError, Event, FolderArg, FolderSource, ListingSink, ListingState, MenuItem, Module, OPERATION_ZONE_GONE,
    Operation, OperationOutcome, OperationProgress, Output, PANEL_LIST_UNREADABLE, PANEL_ZONE_GONE, PanelId, PanelView,
    Phase, SizeScope, SizeView, SourceError, Target, Text, UserCommand, UserCommandId, VolumeInfo, VolumeKind, ZoneAct,
    ZoneId, ZoneInfo, ZoneKey, ZoneKind, ZoneState, ZoneView, core_text, delete_question,
};
use commander_testing::{FakeFolderSource, Node, RecordingOperations};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[Node::File("home/a.txt", 1), Node::Folder("home/docs")];

    /// The one user command: a program with no argument, run in the active folder.
    pub(crate) fn command() -> UserCommand {
        UserCommand {
            id: UserCommandId::new(1),
            name: "Echo".to_owned(),
            program: PathBuf::from("/disk/home/echo"),
            args: Vec::new(),
            folder: FolderArg::ActiveFolder,
            output: Output::Hidden,
            group: None,
        }
    }

    pub(crate) fn recording() -> Arc<RecordingOperations> {
        Arc::new(RecordingOperations::new())
    }

    /// The engine whose action requests what `build` makes, with the user command, its runs on the disk on `on_disk`
    /// and elsewhere on `on_zones`; both panels listed in the home folder.
    pub(crate) fn engine(
        build: impl Fn(&Target) -> Operation + Send + Sync + 'static,
        on_disk: Arc<RecordingOperations>,
        on_zones: Arc<RecordingOperations>,
    ) -> Setup {
        let modules: Vec<Box<dyn Module>> = vec![Box::new(Requesting::building(build)), Box::new(commands_provider())];
        let store = store_with_commands(&[command()], &[command().definition()]);
        let setup = engine_with_both(TREE, modules, store, on_disk, on_zones);
        wait_both_ready(&setup);
        setup
    }

    /// `engine` whose action copies the cursor's item into the other panel's folder, every run done at once.
    pub(crate) fn idle() -> Setup {
        engine(copy_to_the_other, recording(), recording())
    }

    pub(crate) fn copy_to_the_other(target: &Target) -> Operation {
        Operation::Copy {
            items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
            to: Destination::Into(target.other_folder.clone()),
            options: CopyOptions::default(),
        }
    }

    pub(crate) fn root_of(name: &str) -> PathBuf {
        Path::new("/Volumes").join(name)
    }

    pub(crate) fn key(name: &str) -> ZoneKey {
        ZoneKey::new(root_of(name).to_string_lossy())
    }

    /// A removable volume `name` of the disk `device`, which can be ejected and unmounted.
    pub(crate) fn volume(name: &str, device: &str) -> ZoneInfo {
        let acts = VolumeKind::Removable.acts().to_vec();
        let volume =
            VolumeInfo { kind: VolumeKind::Removable, read_only: false, device: device.to_owned(), acts, uuid: None };
        ZoneInfo {
            key: key(name),
            kind: ZoneKind::Volume,
            name: name.to_owned(),
            root: root_of(name),
            space: None,
            state: ZoneState::Ready,
            parts: None,
            epoch: 1,
            volume: Some(volume),
        }
    }

    /// What a volume holds: a file, a list and a folder with a folder in it.
    pub(crate) fn files(name: &str) -> FakeFolderSource {
        let nodes = [Node::File("photo.jpg", 9), Node::File("list.txt", 1), Node::Folder("docs/inner")];
        FakeFolderSource::new(&root_of(name), &nodes).unwrap()
    }

    /// Plugs in the volume `name` of `device`, read through `source`; its zone once the engine has it.
    pub(crate) fn plug(setup: &Setup, name: &str, device: &str, source: Arc<dyn FolderSource>) -> ZoneId {
        plug_info(setup, volume(name, device), source)
    }

    /// Plugs in the volume `name` of `device` that offers `acts` alone; its zone once the engine has it.
    pub(crate) fn plug_offering(setup: &Setup, name: &str, device: &str, acts: &[ZoneAct]) -> ZoneId {
        let mut info = volume(name, device);
        if let Some(volume) = info.volume.as_mut() {
            volume.acts = acts.to_vec();
        }
        plug_info(setup, info, Arc::new(files(name)))
    }

    fn plug_info(setup: &Setup, info: ZoneInfo, source: Arc<dyn FolderSource>) -> ZoneId {
        let name = info.name.clone();
        setup.zones.add(info, source);
        id_of_zone(&zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.name == name)), &name)
    }

    /// Plugs in the volume `name` of `device` as one that is not mounted; its zone once the engine has it.
    pub(crate) fn plug_not_mounted(setup: &Setup, name: &str, device: &str) -> ZoneId {
        setup.zones.add_not_mounted(volume(name, device), Arc::new(files(name)));
        let zones = zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.name == name));
        id_of_zone(&zones, name)
    }

    pub(crate) fn unmounted_key(name: &str) -> ZoneKey {
        ZoneKey::new(format!("unmounted:{}", key(name).as_str()))
    }

    /// The notice of a zone not mounted, as a view holds it.
    #[expect(clippy::unnecessary_wraps, reason = "compared with a view's notice, which is an `Option`")]
    pub(crate) fn not_mounted() -> Option<Text> {
        Some(Text::new(SourceError::NotMounted.text()))
    }

    /// The zones once `name` is listed as `wanted` says.
    pub(crate) fn zones_once(setup: &Setup, name: &str, wanted: impl Fn(&ZoneView) -> bool) -> Vec<ZoneView> {
        zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.name == name && wanted(zone)))
    }

    /// The cursor's item copied into the root of the zone `into` holds when the action runs.
    pub(crate) fn copy_into_the_zone(into: &Arc<AtomicU32>) -> impl Fn(&Target) -> Operation + Send + Sync + 'static {
        let into = Arc::clone(into);
        move |target| {
            let zone = ZoneId::new(into.load(Ordering::SeqCst));
            Operation::Copy {
                items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
                to: Destination::Into(commander_core::Location { zone, path: PathBuf::new() }),
                options: CopyOptions::default(),
            }
        }
    }

    pub(crate) fn id_of_zone(zones: &[ZoneView], name: &str) -> ZoneId {
        zones.iter().find(|zone| zone.name == name).unwrap().id
    }

    pub(crate) fn startup(setup: &Setup) -> ZoneId {
        let zones = setup.engine.snapshot().unwrap().zones;
        zones.iter().find(|zone| zone.kind == ZoneKind::StartupDisk).unwrap().id
    }

    pub(crate) fn view(setup: &Setup, panel: PanelId) -> PanelView {
        let snapshot = setup.engine.snapshot().unwrap();
        if panel == PanelId::Left { snapshot.left } else { snapshot.right }
    }

    fn is_ready_in(event: &Event, panel: PanelId, zone: ZoneId) -> bool {
        matches!(event, Event::PanelChanged { panel: at, view } if *at == panel && view.zone == zone
            && view.listing == ListingState::Ready)
    }

    /// Opens the root of `zone` in `panel`.
    pub(crate) fn open(setup: &Setup, panel: PanelId, zone: ZoneId) {
        setup.engine.open_zone(panel, zone).unwrap();
        next_event(&setup.events, |event| is_ready_in(event, panel, zone));
    }

    pub(crate) fn cursor_on(setup: &Setup, panel: PanelId, name: &str) {
        let entry = view(setup, panel).rows.entries.iter().find(|entry| entry.name == name).unwrap().id;
        setup.engine.move_cursor(panel, CursorMove::To { entry }).unwrap();
    }

    /// Opens the folder `docs` of the one `panel` shows.
    pub(crate) fn open_docs(setup: &Setup, panel: PanelId) {
        let docs = view(setup, panel).rows.entries.iter().find(|entry| entry.name == "docs").unwrap().id;
        setup.engine.open_entry(panel, docs).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: at, view } if *at == panel
                && view.listing == ListingState::Ready && view.folder.segments.last().map(String::as_str) == Some("docs"))
        });
    }

    /// Runs the action from `panel`; the title of the operation it starts.
    pub(crate) fn run_from(setup: &Setup, panel: PanelId) -> Text {
        setup.engine.run_action(&Requesting::action(), panel).unwrap();
        let event = next_event(&setup.events, |event| matches!(event, Event::OperationStarted { .. }));
        let Event::OperationStarted { title, .. } = event else { unreachable!("only a start is awaited") };
        title
    }

    pub(crate) fn finished(setup: &Setup) -> OperationOutcome {
        let event = next_event(&setup.events, |event| matches!(event, Event::OperationFinished { .. }));
        let Event::OperationFinished { outcome, .. } = event else { unreachable!("only an end is awaited") };
        outcome
    }

    /// A progress of the acting phase that tells `typed` as the folder typed in the question.
    pub(crate) fn typed(typed: &Path) -> OperationProgress {
        OperationProgress {
            phase: Phase::Acting,
            items_done: 0,
            items_total: Some(1),
            bytes_done: ByteSize::new(0),
            bytes_total: None,
            current: None,
            seconds_left: None,
            written_to: Some(typed.to_path_buf()),
        }
    }

    /// Operations that tell `typed` and wait at their gate.
    pub(crate) fn telling(typed_folder: &Path) -> (Arc<RecordingOperations>, Arc<commander_testing::Gate>) {
        let (operations, gate) = RecordingOperations::new().with_progress(vec![typed(typed_folder)]).held();
        (Arc::new(operations), gate)
    }

    pub(crate) fn progress_told(setup: &Setup) {
        next_event(&setup.events, |event| matches!(event, Event::OperationProgress { .. }));
    }

    /// The question of a run that only asks: nothing is written before its answer.
    pub(crate) fn trash_question() -> commander_core::Question {
        delete_question(commander_core::DeleteMode::Trash, 1, None, vec!["a.txt".to_owned()])
    }

    /// Operations that ask `trash_question` before anything is done.
    pub(crate) fn only_asking() -> RecordingOperations {
        RecordingOperations::new().asking(vec![trash_question()])
    }

    /// Operations that tell the acting phase, then ask `trash_question`.
    pub(crate) fn acted_then_asking() -> RecordingOperations {
        let acting = OperationProgress { written_to: None, ..typed(Path::new("/")) };
        RecordingOperations::new().with_progress(vec![acting]).asking(vec![trash_question()])
    }

    /// The end of a run that only asked: cancelled before any item, its question closed.
    pub(crate) fn ended_without_a_word(setup: &Setup) {
        let outcome = finished(setup);
        assert!(matches!(&outcome, OperationOutcome::Cancelled { report } if report.items_done == 0), "{outcome:?}");
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }

    pub(crate) fn leaving() -> Text {
        Text::new(SourceError::Leaving.text())
    }

    pub(crate) fn in_use(name: &str, operation: Text) -> Result<(), CommandError> {
        Err(CommandError::ZoneInUse { zone: name.to_owned(), operation })
    }

    pub(crate) fn busy(name: &str) -> Result<(), CommandError> {
        Err(CommandError::DiskBusy { zone: name.to_owned() })
    }

    /// The zones once `name` is gone.
    pub(crate) fn zones_without(setup: &Setup, name: &str) -> Vec<ZoneView> {
        zones_where(&setup.events, |zones| !zones.iter().any(|zone| zone.name == name))
    }

    /// A source that counts the listings inside it and tells each start.
    pub(crate) struct Counting {
        pub(crate) source: FakeFolderSource,
        pub(crate) inside: Mutex<(usize, usize)>,
        pub(crate) changed: Condvar,
    }

    impl Counting {
        pub(crate) fn new(source: FakeFolderSource) -> Arc<Self> {
            Arc::new(Self { source, inside: Mutex::new((0, 0)), changed: Condvar::new() })
        }

        /// Waits until `count` listings are inside at once.
        pub(crate) fn wait_inside(&self, count: usize) {
            let inside = self.inside.lock().unwrap();
            let (inside, _) = self.changed.wait_timeout_while(inside, GUARD, |(now, _)| *now < count).unwrap();
            assert_eq!(inside.0, count, "the listings within the guard");
        }

        /// How many are inside now, and how many came in all.
        pub(crate) fn counted(&self) -> (usize, usize) {
            *self.inside.lock().unwrap()
        }

        fn change(&self, by: impl FnOnce(&mut (usize, usize))) {
            by(&mut self.inside.lock().unwrap());
            self.changed.notify_all();
        }
    }

    impl FolderSource for Counting {
        fn capabilities(&self) -> Capabilities {
            self.source.capabilities()
        }

        fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
            self.change(|(inside, all)| {
                *inside += 1;
                *all += 1;
            });
            let listed = self.source.list(folder, cancel, sink);
            self.change(|(inside, _)| *inside -= 1);
            listed
        }
    }
}

mod negative {
    use super::*;

    #[test]
    fn an_unknown_zone_is_refused() {
        let setup = idle();
        let zone = ZoneId::new(9_999);

        assert_eq!(setup.engine.act_on_zone(zone, ZoneAct::Eject), Err(CommandError::UnknownZone { zone }));
        assert_eq!(setup.zones.acts(), []);
    }

    #[test]
    fn the_startup_disk_offers_no_act() {
        let setup = idle();

        let acted = setup.engine.act_on_zone(startup(&setup), ZoneAct::Eject);

        assert_eq!(acted, Err(CommandError::ZoneActNotOffered { zone: "Disk".to_owned(), act: ZoneAct::Eject }));
        assert_eq!(setup.zones.acts(), []);
    }

    #[test]
    fn an_operation_on_the_disk_refuses_the_eject_by_its_title() {
        let (on_disk, gate) = RecordingOperations::new().held();
        let setup = engine(copy_to_the_other, Arc::new(on_disk), recording());
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open(&setup, PanelId::Right, stick);
        cursor_on(&setup, PanelId::Left, "a.txt");
        let title = run_from(&setup, PanelId::Left);

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Eject), in_use("STICK", title));
        assert_eq!(setup.zones.acts(), []);
        gate.open();
        assert!(matches!(finished(&setup), OperationOutcome::Done { .. }));
    }

    #[test]
    fn one_that_asks_its_question_after_it_acted_refuses_it_too() {
        let on_disk = Arc::new(acted_then_asking());
        let setup = engine(copy_to_the_other, on_disk, recording());
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open(&setup, PanelId::Right, stick);
        cursor_on(&setup, PanelId::Left, "a.txt");
        let title = run_from(&setup, PanelId::Left);
        next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Eject), in_use("STICK", title));
        assert_eq!(setup.zones.acts(), []);
        assert!(setup.engine.snapshot().unwrap().question.is_some());
    }

    #[test]
    fn a_disk_gone_while_a_run_that_acted_asks_ends_it_as_gone() {
        let on_disk = Arc::new(acted_then_asking());
        let setup = engine(copy_to_the_other, on_disk, recording());
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open(&setup, PanelId::Right, stick);
        cursor_on(&setup, PanelId::Left, "a.txt");
        run_from(&setup, PanelId::Left);
        next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));

        setup.zones.remove(&key("STICK"));

        let OperationOutcome::Failed { reason, .. } = finished(&setup) else { unreachable!("it acted: it failed") };
        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
    }

    #[test]
    fn an_operation_on_the_other_volume_of_the_disk_refuses_it() {
        let (on_disk, gate) = RecordingOperations::new().held();
        let setup = engine(copy_to_the_other, Arc::new(on_disk), recording());
        let first = plug(&setup, "A", "disk4", Arc::new(files("A")));
        let second = plug(&setup, "B", "disk4", Arc::new(files("B")));
        open(&setup, PanelId::Right, second);
        cursor_on(&setup, PanelId::Left, "a.txt");
        let title = run_from(&setup, PanelId::Left);

        assert_eq!(setup.engine.act_on_zone(first, ZoneAct::Eject), in_use("A", title));
        assert_eq!(setup.zones.acts(), []);
        gate.open();
    }

    #[test]
    fn one_on_another_disk_does_not() {
        let (on_disk, gate) = RecordingOperations::new().held();
        let setup = engine(copy_to_the_other, Arc::new(on_disk), recording());
        let stick = plug(&setup, "A", "disk4", Arc::new(files("A")));
        let other = plug(&setup, "C", "disk5", Arc::new(files("C")));
        open(&setup, PanelId::Right, other);
        cursor_on(&setup, PanelId::Left, "a.txt");
        run_from(&setup, PanelId::Left);

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Eject), Ok(()));
        zones_without(&setup, "A");
        assert_eq!(setup.zones.acts(), [(key("A"), ZoneAct::Eject)]);
        gate.open();
        assert!(matches!(finished(&setup), OperationOutcome::Done { .. }));
    }

    #[test]
    fn a_folder_typed_on_the_volume_refuses_its_eject() {
        let (on_disk, gate) = telling(&root_of("STICK").join("typed"));
        let setup = engine(copy_to_the_other, on_disk, recording());
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open_docs(&setup, PanelId::Right);
        cursor_on(&setup, PanelId::Left, "a.txt");
        let title = run_from(&setup, PanelId::Left);
        progress_told(&setup);

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Eject), in_use("STICK", title));
        assert_eq!(setup.zones.acts(), []);
        gate.open();
    }

    #[test]
    fn a_folder_typed_on_a_phone_joins_no_volume() {
        // The phone's path looks like one of the stick's: it is the phone's all the same.
        let (on_zones, gate) = telling(&root_of("STICK").join("typed"));
        let setup = engine(copy_to_the_other, recording(), on_zones);
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        let (phone, _) = connect_phone(&setup, TREE);
        open(&setup, PanelId::Right, phone);
        cursor_on(&setup, PanelId::Left, "a.txt");
        run_from(&setup, PanelId::Left);
        progress_told(&setup);

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Eject), Ok(()));
        zones_without(&setup, "STICK");
        gate.open();
        assert!(matches!(finished(&setup), OperationOutcome::Done { .. }));
    }

    #[test]
    fn a_run_whose_typed_folder_is_leaving_writes_nothing() {
        let (on_disk, gate) = telling(&root_of("STICK").join("typed"));
        let setup = engine(copy_to_the_other, Arc::clone(&on_disk), recording());
        let acts = setup.zones.hold_acts();
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        setup.engine.act_on_zone(stick, ZoneAct::Eject).unwrap();
        assert!(acts.wait_until_reached());
        open_docs(&setup, PanelId::Right);
        cursor_on(&setup, PanelId::Left, "a.txt");
        run_from(&setup, PanelId::Left);

        let outcome = finished(&setup);

        // Its token was set before its gate: it never went on to write.
        let OperationOutcome::Failed { reason, .. } = outcome else { unreachable!("{outcome:?}") };
        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        assert_eq!(on_disk.recorded().len(), 1);
        drop(gate);
        acts.open();
    }

    #[test]
    fn nothing_opens_on_a_leaving_zone() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open(&setup, PanelId::Left, stick);
        setup.engine.act_on_zone(stick, ZoneAct::Eject).unwrap();
        assert!(acts.wait_until_reached());
        let refused = Err(CommandError::Source(SourceError::Leaving));

        assert_eq!(setup.engine.open_zone(PanelId::Right, stick), refused);
        assert_eq!(setup.engine.run_action(&Requesting::action(), PanelId::Left), refused);
        assert_eq!(setup.engine.run_user_command(UserCommandId::new(1), PanelId::Left), refused);
        cursor_on(&setup, PanelId::Left, "docs");
        assert_eq!(setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }), refused);
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        setup.engine.count_entries(PanelId::Left).unwrap();
        let docs = view(&setup, PanelId::Left).rows.entries.into_iter().find(|entry| entry.name == "docs").unwrap();
        assert_eq!(docs.size, SizeView::Unknown, "nothing is sized or counted");

        let list = view(&setup, PanelId::Left).rows.entries.into_iter().find(|entry| entry.name == "list.txt").unwrap();
        setup.engine.load_selection(PanelId::Left, list.id).unwrap();
        assert_eq!(view(&setup, PanelId::Left).status, core_text(PANEL_LIST_UNREADABLE));

        cursor_on(&setup, PanelId::Right, "a.txt");
        setup.engine.run_action(&Requesting::action(), PanelId::Right).unwrap();
        assert_eq!(finished(&setup), OperationOutcome::Refused { reason: leaving() });
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Eject)]);
        acts.open();
    }

    #[test]
    fn a_refused_eject_is_said_and_the_panels_are_listed_again() {
        let setup = idle();
        setup.zones.refuse_acts(&key("STICK"), DiskError::InUse { program: None });
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open(&setup, PanelId::Left, stick);
        open(&setup, PanelId::Right, stick);
        cursor_on(&setup, PanelId::Left, "photo.jpg");

        setup.engine.act_on_zone(stick, ZoneAct::Eject).unwrap();

        let event = next_event(&setup.events, |event| matches!(event, Event::ZoneActFailed { .. }));
        let reason = DiskError::InUse { program: None }.text("STICK", ZoneAct::Eject);
        assert_eq!(event, Event::ZoneActFailed { zone: stick, reason });
        until_listed_again(&setup);
        let snapshot = setup.engine.snapshot().unwrap();
        assert_eq!(snapshot.zones.iter().find(|zone| zone.id == stick).unwrap().notice, None);
        assert_eq!((snapshot.left.zone, snapshot.right.zone), (stick, stick));
        let cursor = snapshot.left.cursor.unwrap().entry;
        let on = snapshot.left.rows.entries.iter().find(|entry| entry.id == cursor).unwrap();
        assert_eq!(on.name, "photo.jpg", "the cursor is kept");
    }

    #[test]
    fn a_second_eject_is_accepted_and_asks_once() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Eject), Ok(()));
        assert!(acts.wait_until_reached());
        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Eject), Ok(()));
        acts.open();

        zones_without(&setup, "STICK");
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Eject)]);
    }

    #[test]
    fn an_eject_while_another_volume_of_the_disk_is_unmounted_is_refused() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let first = plug(&setup, "A", "disk4", Arc::new(files("A")));
        let second = plug(&setup, "B", "disk4", Arc::new(files("B")));
        setup.engine.act_on_zone(first, ZoneAct::Unmount).unwrap();
        assert!(acts.wait_until_reached());

        let refused = setup.engine.act_on_zone(second, ZoneAct::Eject);

        assert_eq!(refused, busy("A"));
        acts.open();
        zones_once(&setup, "A", |zone| zone.notice == not_mounted());
        assert_eq!(setup.zones.acts(), [(key("A"), ZoneAct::Unmount)]);
    }

    #[test]
    fn an_eject_while_another_volume_of_the_disk_is_mounted_is_refused() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let first = plug(&setup, "A", "disk4", Arc::new(files("A")));
        let second = plug_offering(&setup, "B", "disk4", &[ZoneAct::Mount]);
        setup.engine.act_on_zone(second, ZoneAct::Mount).unwrap();
        assert!(acts.wait_until_reached());

        let refused = setup.engine.act_on_zone(first, ZoneAct::Eject);

        assert_eq!(refused, busy("B"));
        acts.open();
        assert_eq!(setup.zones.acts(), [(key("B"), ZoneAct::Mount)]);
    }

    #[test]
    fn an_eject_while_the_volume_itself_is_unmounted_is_refused() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        setup.engine.act_on_zone(stick, ZoneAct::Unmount).unwrap();
        assert!(acts.wait_until_reached());

        let refused = setup.engine.act_on_zone(stick, ZoneAct::Eject);

        assert_eq!(refused, busy("STICK"));
        acts.open();
        zones_once(&setup, "STICK", |zone| zone.notice == not_mounted());
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Unmount)]);
    }

    #[test]
    fn a_mount_while_the_disk_is_ejected_is_refused() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let first = plug(&setup, "A", "disk4", Arc::new(files("A")));
        let second = plug_offering(&setup, "B", "disk4", &[ZoneAct::Mount]);
        setup.engine.act_on_zone(first, ZoneAct::Eject).unwrap();
        assert!(acts.wait_until_reached());

        let refused = setup.engine.act_on_zone(second, ZoneAct::Mount);

        assert_eq!(refused, busy("B"));
        acts.open();
        assert_eq!(setup.zones.acts(), [(key("A"), ZoneAct::Eject)]);
    }

    #[test]
    fn an_unmount_while_the_same_zone_is_mounted_is_refused() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let stick = plug_offering(&setup, "STICK", "disk4", &[ZoneAct::Unmount, ZoneAct::Mount]);
        setup.engine.act_on_zone(stick, ZoneAct::Mount).unwrap();
        assert!(acts.wait_until_reached());

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Unmount), busy("STICK"));

        acts.open();
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Mount)]);
    }

    #[test]
    fn a_mount_while_the_same_zone_is_unmounted_is_refused() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let stick = plug_offering(&setup, "STICK", "disk4", &[ZoneAct::Unmount, ZoneAct::Mount]);
        setup.engine.act_on_zone(stick, ZoneAct::Unmount).unwrap();
        assert!(acts.wait_until_reached());

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Mount), busy("STICK"));

        acts.open();
        zones_once(&setup, "STICK", |zone| zone.notice == not_mounted());
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Unmount)]);
    }

    #[test]
    fn shutdown_ends_a_waiting_act_without_a_word() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        setup.engine.act_on_zone(stick, ZoneAct::Eject).unwrap();
        assert!(acts.wait_until_reached());

        setup.engine.shutdown();

        assert!(acts.wait_until_left(), "the act heard its token");
        assert!(!setup.events.try_iter().any(|event| matches!(event, Event::ZoneActFailed { .. })));
    }

    #[test]
    fn a_press_on_a_zone_not_mounted_says_why_and_keeps_the_panel() {
        let setup = idle();
        let card = plug_not_mounted(&setup, "CARD", "disk4");
        let before = view(&setup, PanelId::Left);

        let refused = setup.engine.open_zone(PanelId::Left, card);

        assert_eq!(refused, Err(CommandError::Source(SourceError::NotMounted)));
        let after = view(&setup, PanelId::Left);
        assert_eq!((after.zone, after.folder, after.listing), (before.zone, before.folder, ListingState::Ready));
        let shown = setup.engine.snapshot().unwrap().zones.into_iter().find(|zone| zone.id == card).unwrap();
        assert_eq!((shown.notice, shown.space), (not_mounted(), None));
        assert_eq!(shown.volume.map(|volume| (volume.mounted, volume.can_eject)), Some((false, false)));
    }

    #[test]
    fn no_operation_takes_a_zone_not_mounted() {
        let on_disk = recording();
        let into = Arc::new(AtomicU32::new(0));
        let setup = engine(copy_into_the_zone(&into), Arc::clone(&on_disk), recording());
        let card = plug_not_mounted(&setup, "CARD", "disk4");
        into.store(card.get(), Ordering::SeqCst);
        cursor_on(&setup, PanelId::Left, "a.txt");

        setup.engine.run_action(&Requesting::action(), PanelId::Left).unwrap();

        assert!(matches!(finished(&setup), OperationOutcome::Refused { .. }));
        assert_eq!(on_disk.recorded(), []);
        let shown = [view(&setup, PanelId::Left).zone, view(&setup, PanelId::Right).zone];
        assert!(!shown.contains(&card), "no panel took the zone");
        assert_eq!(setup.engine.open_zone(PanelId::Right, card), Err(CommandError::Source(SourceError::NotMounted)));
        assert_eq!(setup.zones.acts(), []);
    }

    #[test]
    fn a_second_mount_asks_once() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let card = plug_not_mounted(&setup, "CARD", "disk4");

        assert_eq!(setup.engine.act_on_zone(card, ZoneAct::Mount), Ok(()));
        assert!(acts.wait_until_reached());
        assert_eq!(setup.engine.act_on_zone(card, ZoneAct::Mount), Ok(()));
        let shown = setup.engine.snapshot().unwrap().zones.into_iter().find(|zone| zone.id == card).unwrap();
        assert_eq!(shown.notice, not_mounted(), "it stays as it is while the system works");
        acts.open();

        zones_once(&setup, "CARD", |zone| zone.notice.is_none());
        assert_eq!(setup.zones.acts(), [(unmounted_key("CARD"), ZoneAct::Mount)]);
    }

    #[test]
    fn a_refused_mount_is_said() {
        let setup = idle();
        let refusal = DiskError::Refused { detail: "The disk is locked.".to_owned() };
        setup.zones.refuse_acts(&unmounted_key("CARD"), refusal.clone());
        let card = plug_not_mounted(&setup, "CARD", "disk4");

        setup.engine.act_on_zone(card, ZoneAct::Mount).unwrap();

        let event = next_event(&setup.events, |event| matches!(event, Event::ZoneActFailed { .. }));
        assert_eq!(event, Event::ZoneActFailed { zone: card, reason: refusal.text("CARD", ZoneAct::Mount) });
        let shown = setup.engine.snapshot().unwrap().zones.into_iter().find(|zone| zone.id == card).unwrap();
        assert_eq!(shown.notice, not_mounted());
    }
}

mod positive {
    use super::*;

    #[test]
    fn an_eject_while_a_run_only_asks_its_question_goes_and_closes_the_question() {
        let on_disk = Arc::new(only_asking());
        let setup = engine(copy_to_the_other, Arc::clone(&on_disk), recording());
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open(&setup, PanelId::Right, stick);
        cursor_on(&setup, PanelId::Left, "a.txt");
        run_from(&setup, PanelId::Left);
        next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Eject), Ok(()));

        ended_without_a_word(&setup);
        zones_without(&setup, "STICK");
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Eject)]);
        assert_eq!(on_disk.replies(), []);
    }

    #[test]
    fn a_disk_gone_while_a_run_only_asks_its_question_closes_the_question() {
        let on_disk = Arc::new(only_asking());
        let setup = engine(copy_to_the_other, Arc::clone(&on_disk), recording());
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open(&setup, PanelId::Right, stick);
        cursor_on(&setup, PanelId::Left, "a.txt");
        run_from(&setup, PanelId::Left);
        next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));

        setup.zones.remove(&key("STICK"));

        ended_without_a_word(&setup);
        assert_eq!(on_disk.replies(), []);
    }

    #[test]
    fn an_eject_sends_both_panels_home() {
        let setup = idle();
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open(&setup, PanelId::Left, stick);
        open(&setup, PanelId::Right, stick);
        let disk = startup(&setup);

        setup.engine.act_on_zone(stick, ZoneAct::Eject).unwrap();

        // The two go home in either order.
        let mut home = [false, false];
        while home != [true, true] {
            if let Event::PanelChanged { panel, view } = next_event(&setup.events, |_| true)
                && view.zone == disk
                && view.listing == ListingState::Ready
                && view.status == core_text(PANEL_ZONE_GONE)
            {
                home[usize::from(panel == PanelId::Right)] = true;
            }
        }
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Eject)]);
    }

    #[test]
    fn an_eject_cancels_the_listing_the_sizing_the_count_and_the_breakdown_first() {
        let setup = idle();
        let (held, gate) = files("STICK").with_held("docs");
        let source = Counting::new(held);
        let stick = plug(&setup, "STICK", "disk4", Arc::clone(&source) as _);
        open(&setup, PanelId::Left, stick);
        open(&setup, PanelId::Right, stick);
        cursor_on(&setup, PanelId::Left, "docs");
        setup.engine.size_folders(PanelId::Left, SizeScope::Selection).unwrap();
        setup.engine.count_entries(PanelId::Left).unwrap();
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();
        let docs = view(&setup, PanelId::Right).rows.entries.into_iter().find(|entry| entry.name == "docs").unwrap();
        setup.engine.open_entry(PanelId::Right, docs.id).unwrap();
        source.wait_inside(4);
        let acts = setup.zones.hold_acts();

        setup.engine.act_on_zone(stick, ZoneAct::Eject).unwrap();

        assert!(acts.wait_until_reached());
        assert_eq!(source.counted(), (0, 6), "each one left before the system was asked");
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Eject)]);
        acts.open();
        drop(gate);
    }

    #[test]
    fn a_panel_that_opened_a_folder_there_shows_its_old_one() {
        let setup = idle();
        let (held, gate) = files("STICK").held();
        let stick = plug(&setup, "STICK", "disk4", Arc::new(held));
        setup.engine.open_zone(PanelId::Left, stick).unwrap();
        assert!(gate.wait_until_reached());

        setup.engine.act_on_zone(stick, ZoneAct::Eject).unwrap();

        let event = next_event(&setup.events, |event| matches!(event, Event::OpenFailed { .. }));
        assert_eq!(event, Event::OpenFailed { panel: PanelId::Left, reason: leaving() });
        let left = view(&setup, PanelId::Left);
        assert_eq!(
            (left.zone, left.folder.segments, left.listing),
            (startup(&setup), vec!["home".to_owned()], ListingState::Ready)
        );
    }

    #[test]
    fn an_unmount_while_the_volume_is_ejected_is_accepted_and_asks_once() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        setup.engine.act_on_zone(stick, ZoneAct::Eject).unwrap();
        assert!(acts.wait_until_reached());

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Unmount), Ok(()));
        acts.open();

        zones_without(&setup, "STICK");
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Eject)]);
    }

    #[test]
    fn an_unmount_leaves_the_other_volume_alone() {
        let (on_disk, gate) = RecordingOperations::new().held();
        let setup = engine(copy_to_the_other, Arc::new(on_disk), recording());
        let first = plug(&setup, "A", "disk4", Arc::new(files("A")));
        let second = plug(&setup, "B", "disk4", Arc::new(files("B")));
        open(&setup, PanelId::Right, second);
        cursor_on(&setup, PanelId::Left, "a.txt");
        run_from(&setup, PanelId::Left);

        assert_eq!(setup.engine.act_on_zone(first, ZoneAct::Unmount), Ok(()));

        let zones = zones_once(&setup, "A", |zone| zone.notice == not_mounted());
        assert_eq!(zones.iter().find(|zone| zone.id == second).map(|zone| zone.notice.clone()), Some(None));
        assert_eq!(view(&setup, PanelId::Right).zone, second);
        assert_eq!(setup.zones.acts(), [(key("A"), ZoneAct::Unmount)]);
        gate.open();
        assert!(matches!(finished(&setup), OperationOutcome::Done { .. }));
    }

    #[test]
    fn a_second_unmount_of_the_same_zone_asks_once() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let stick = plug_offering(&setup, "STICK", "disk4", &[ZoneAct::Unmount, ZoneAct::Mount]);
        setup.engine.act_on_zone(stick, ZoneAct::Unmount).unwrap();
        assert!(acts.wait_until_reached());

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Unmount), Ok(()));

        acts.open();
        zones_once(&setup, "STICK", |zone| zone.notice == not_mounted());
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Unmount)]);
    }

    #[test]
    fn a_second_mount_of_a_mounted_zone_asks_once() {
        let setup = idle();
        let acts = setup.zones.hold_acts();
        let stick = plug_offering(&setup, "STICK", "disk4", &[ZoneAct::Unmount, ZoneAct::Mount]);
        setup.engine.act_on_zone(stick, ZoneAct::Mount).unwrap();
        assert!(acts.wait_until_reached());

        assert_eq!(setup.engine.act_on_zone(stick, ZoneAct::Mount), Ok(()));

        acts.open();
        assert_eq!(setup.zones.acts(), [(key("STICK"), ZoneAct::Mount)]);
    }

    #[test]
    fn an_operation_on_a_zone_leaves_its_acts_enabled_in_the_menu() {
        let (on_disk, gate) = RecordingOperations::new().held();
        let setup = engine(copy_to_the_other, Arc::new(on_disk), recording());
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open(&setup, PanelId::Right, stick);
        cursor_on(&setup, PanelId::Left, "a.txt");
        run_from(&setup, PanelId::Left);

        let items = setup.engine.zone_menu(stick).unwrap();

        let enabled: Vec<bool> = items
            .iter()
            .map(|item| match item {
                MenuItem::ZoneAct { enabled, .. } => *enabled,
                other => unreachable!("not in a zone's menu: {other:?}"),
            })
            .collect();
        assert_eq!(enabled, [true; 2]);
        gate.open();
        assert!(matches!(finished(&setup), OperationOutcome::Done { .. }));
    }

    #[test]
    fn the_zone_of_a_typed_folder_has_its_space_asked() {
        let operations = RecordingOperations::new().with_progress(vec![typed(&root_of("STICK").join("typed"))]);
        let setup = engine(copy_to_the_other, Arc::new(operations), recording());
        plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));
        open_docs(&setup, PanelId::Right);
        cursor_on(&setup, PanelId::Left, "a.txt");
        run_from(&setup, PanelId::Left);

        assert!(matches!(finished(&setup), OperationOutcome::Done { .. }));
        // Its thread asks at its end after it said so: shutdown joins it.
        setup.engine.shutdown();

        // Once as it acts, once at its end.
        let asked = setup.zones.looks().into_iter().filter(|zone| *zone == key("STICK")).count();
        assert_eq!(asked, 2);
    }

    #[test]
    fn the_notice_stays_until_the_zones_are_read() {
        let setup = idle();
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));

        setup.engine.act_on_zone(stick, ZoneAct::Eject).unwrap();

        let mut seen = 0;
        loop {
            let Event::ZonesChanged { zones } =
                next_event(&setup.events, |event| matches!(event, Event::ZonesChanged { .. }))
            else {
                unreachable!("only zones are awaited")
            };
            let Some(shown) = zones.iter().find(|zone| zone.id == stick) else { break };
            assert_eq!(shown.notice, Some(leaving()), "never usable in between");
            seen += 1;
        }
        assert!(seen > 0);
    }

    #[test]
    fn a_mounted_volume_is_another_zone_and_no_panel_moves() {
        let setup = idle();
        let card = plug_not_mounted(&setup, "CARD", "disk4");
        let (left, right) = (view(&setup, PanelId::Left), view(&setup, PanelId::Right));

        setup.engine.act_on_zone(card, ZoneAct::Mount).unwrap();

        let zones = zones_once(&setup, "CARD", |zone| zone.notice.is_none());
        let mounted = zones.iter().find(|zone| zone.name == "CARD").unwrap();
        assert_ne!(mounted.id, card);
        assert_eq!(mounted.volume.as_ref().map(|volume| volume.mounted), Some(true));
        assert!(zones.iter().all(|zone| zone.id != card));
        let (now_left, now_right) = (view(&setup, PanelId::Left), view(&setup, PanelId::Right));
        assert_eq!((now_left.zone, now_left.folder), (left.zone, left.folder));
        assert_eq!((now_right.zone, now_right.folder), (right.zone, right.folder));
    }

    #[test]
    fn an_unmounted_volume_can_be_mounted_again() {
        let setup = idle();
        let stick = plug(&setup, "STICK", "disk4", Arc::new(files("STICK")));

        setup.engine.act_on_zone(stick, ZoneAct::Unmount).unwrap();

        let zones = zones_once(&setup, "STICK", |zone| zone.notice == not_mounted());
        let unmounted = id_of_zone(&zones, "STICK");
        assert_ne!(unmounted, stick);
        setup.engine.act_on_zone(unmounted, ZoneAct::Mount).unwrap();
        let zones = zones_once(&setup, "STICK", |zone| zone.notice.is_none());
        let mounted = id_of_zone(&zones, "STICK");
        assert!(![stick, unmounted].contains(&mounted));
        open(&setup, PanelId::Left, mounted);
        let expected = [(key("STICK"), ZoneAct::Unmount), (unmounted_key("STICK"), ZoneAct::Mount)];
        assert_eq!(setup.zones.acts(), expected);
    }
}
