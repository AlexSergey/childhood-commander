//! The app composed in a sandbox with phones in memory.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use commander_app::{Composition, Host, HostDisks, Mode, Paths, Usb, compose};
use commander_core::{
    ActionId, AnswerKey, CursorMove, EntryId, Event, FunctionKeys, ListingState, LocalTime, ModuleId, OperationOutcome,
    PanelId, PanelView, PreviewError, QuestionView, SANDBOX_MARKER, SandboxMarker, Snapshot, Text, Timestamp, ZoneKind,
    ZoneView,
};
use commander_engine::Engine;
use commander_mtp::HostRules;
use commander_operations::SandboxRoot;
use commander_store::DataFolder;
use commander_system::LocalVolumes;
use commander_testing::{
    FakeClock, FakeDesktop, FakeDisks, FakePhone, FakePreviews, FakePrograms, FakeUsbBus, FixedKeyboard, FixtureTree,
    Node, PhoneCall, PhoneOperation, TreeSnapshot, startup_volume,
};

use crate::support::{GUARD, NO_LIMIT, settle_with_space, spaces, view_of};

/// The bus `bus` as the app's host has it. No test here ever reaches the Mac's own.
pub(crate) fn simulated(bus: &FakeUsbBus) -> Usb {
    Usb::Simulated(Arc::new(bus.clone()))
}

/// Rules that never wait and take the local time for UTC, so nothing depends on the Mac it runs on.
pub(crate) fn phone_rules() -> HostRules {
    HostRules {
        composed: str::to_owned,
        utc_of: LocalTime::as_utc,
        wait_event: |events, _limit| events.next(Duration::ZERO),
    }
}

/// What came to `phone`, without the questions about its storages: those are asked after a write or a delete whenever
/// the thread of the phones gets its turn.
pub(crate) fn file_calls(phone: &FakePhone) -> Vec<PhoneCall> {
    let of_storages = [PhoneOperation::GetStorageIds, PhoneOperation::GetStorageInfo];
    phone.calls().into_iter().filter(|call| !of_storages.contains(&call.operation)).collect()
}

/// The app with its events, every one of them kept.
pub(crate) struct App {
    pub(crate) bus: FakeUsbBus,
    composition: Composition,
    events: Receiver<Event>,
    /// Every event so far.
    pub(crate) seen: Vec<Event>,
    /// Both panels as they were at the start.
    pub(crate) start: Snapshot,
    pub(crate) programs: Arc<FakePrograms>,
    /// The sandbox's home on this Mac.
    pub(crate) home: PathBuf,
    /// The sandbox's data folder, relative to the tree's root.
    data: PathBuf,
    tree: FixtureTree,
}

impl App {
    /// Started without a phone; both panels show the sandbox's home.
    pub(crate) fn start() -> Self {
        Self::with(&[Node::File("sandbox/home/a.txt", 3)])
    }

    /// `start`, the home's items given by `nodes`, each below `sandbox/home`.
    pub(crate) fn with(nodes: &[Node<'_>]) -> Self {
        Self::on(nodes, simulated)
    }

    /// `with`, its bus given to the app as `usb` says.
    pub(crate) fn on(nodes: &[Node<'_>], usb: impl FnOnce(&FakeUsbBus) -> Usb) -> Self {
        let tree = FixtureTree::build(nodes).unwrap();
        let folder = tree.root().join("sandbox");
        let marker = SandboxMarker::new(Timestamp::from_secs(1), ["phones".to_owned()]).unwrap().render();
        std::fs::write(folder.join(SANDBOX_MARKER), marker).unwrap();
        let root = SandboxRoot::open(&folder).unwrap();
        let home = root.home();
        let data = Path::new("sandbox").join(root.data_folder().strip_prefix(root.path()).unwrap());
        let paths = Paths {
            data_folder: DataFolder::open(root.data_folder()).unwrap(),
            home: home.clone(),
            applications: home.join("Applications"),
        };
        let bus = FakeUsbBus::new();
        let programs = Arc::new(FakePrograms::new());
        let disks = FakeDisks::new().with(startup_volume(root.path(), "Disk"));
        let host = Host {
            disks: HostDisks::Simulated(Arc::new(disks)),
            space: Arc::new(spaces()),
            slow: NO_LIMIT,
            clock: Arc::new(FakeClock::at(1)),
            volumes: Arc::new(LocalVolumes::default()),
            keyboard: Arc::new(FixedKeyboard::new(FunctionKeys::Standard)),
            programs: Arc::<FakePrograms>::clone(&programs),
            previews: Arc::new(FakePreviews::refusing(PreviewError::Unreadable)),
            desktop: Arc::new(FakeDesktop::new()),
            usb: usb(&bus),
            phone_rules: phone_rules(),
        };
        let composition = compose(paths, host, Mode::Sandbox { root }).unwrap();
        let events = composition.engine.subscribe();
        let start = settle_with_space(&composition.engine, &events);
        Self { bus, composition, events, seen: Vec::new(), start, programs, home, data, tree }
    }

    pub(crate) fn snapshot(&self) -> Snapshot {
        self.composition.engine.snapshot().unwrap()
    }

    /// The zones of phones the UI draws now.
    pub(crate) fn phones(&self) -> Vec<ZoneView> {
        self.snapshot().zones.into_iter().filter(|zone| zone.kind == ZoneKind::Phone).collect()
    }

    pub(crate) fn engine(&self) -> &Engine {
        &self.composition.engine
    }

    /// Everything on this Mac that the app could reach.
    pub(crate) fn root(&self) -> &Path {
        self.tree.root()
    }

    /// The tree of `root`, without the app's own data folder: the session it writes after each landing, on a thread of
    /// its own, is no change of the tree.
    pub(crate) fn files(&self) -> TreeSnapshot {
        TreeSnapshot::take_without(self.root(), &self.data).unwrap()
    }

    /// Waits until `panel` shows the folder of these names in `zone`, listed.
    #[track_caller]
    pub(crate) fn until_shown(&mut self, panel: PanelId, zone: &ZoneView, names: &[&str]) -> PanelView {
        self.until_panel(panel, |view| {
            view.zone == zone.id && view.listing == ListingState::Ready && view.folder.segments == names
        })
    }

    /// Waits until `panel` is as `wanted` says.
    #[track_caller]
    pub(crate) fn until_panel(&mut self, panel: PanelId, wanted: impl Fn(&PanelView) -> bool) -> PanelView {
        loop {
            let snapshot = self.snapshot();
            let view = view_of(&snapshot, panel);
            if wanted(view) {
                return view.clone();
            }
            self.next();
        }
    }

    /// The row `name` of `panel`.
    #[track_caller]
    pub(crate) fn row(&self, panel: PanelId, name: &str) -> EntryId {
        let snapshot = self.snapshot();
        let rows = &view_of(&snapshot, panel).rows.entries;
        rows.iter().find(|entry| entry.name == name).map(|entry| entry.id).unwrap()
    }

    /// Opens `zone` in `panel` and goes down to the folder of these names, one after another.
    #[track_caller]
    pub(crate) fn open(&mut self, panel: PanelId, zone: &ZoneView, names: &[&str]) -> PanelView {
        self.engine().open_zone(panel, zone.id).unwrap();
        let mut view = self.until_shown(panel, zone, &[]);
        for depth in 0..names.len() {
            self.engine().open_entry(panel, self.row(panel, names[depth])).unwrap();
            view = self.until_shown(panel, zone, &names[..=depth]);
        }
        view
    }

    /// Answers the next question with its default values.
    pub(crate) fn confirm(&mut self) {
        let question = self.until_question();
        self.answer(&question);
    }

    /// Waits for the next question.
    #[track_caller]
    pub(crate) fn until_question(&mut self) -> Box<QuestionView> {
        loop {
            if let Event::QuestionAsked { question } = self.next() {
                return question;
            }
        }
    }

    /// Confirms `question` with its default values.
    pub(crate) fn answer(&self, question: &QuestionView) {
        self.engine().answer_question(question.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
    }

    /// Puts the cursor of `panel` on `name`.
    #[track_caller]
    pub(crate) fn point_at(&self, panel: PanelId, name: &str) {
        let entry = self.row(panel, name);
        self.engine().move_cursor(panel, CursorMove::To { entry }).unwrap();
    }

    /// Runs the module's action `action` on what is selected in `panel`, else on the item at the cursor.
    pub(crate) fn run(&self, panel: PanelId, action: &str) {
        let module = ModuleId::new("file-operations").unwrap();
        self.engine().activate_panel(panel).unwrap();
        self.engine().run_action(&ActionId::new(&module, action).unwrap(), panel).unwrap();
    }

    /// Waits until the operation is over.
    #[track_caller]
    pub(crate) fn until_finished(&mut self) -> OperationOutcome {
        loop {
            match self.next() {
                Event::OperationFinished { outcome, .. } => return outcome,
                Event::ActionFailed { reason, .. } => unreachable!("the action failed: {reason:?}"),
                _ => {}
            }
        }
    }

    /// The cable of `phone`, the only one, is out and in again as one change: its zone `name` never goes, and a run is
    /// not ended for it. Gives the other phone that kept the thread that lists them busy meanwhile, unplugged again.
    #[track_caller]
    pub(crate) fn replug_unseen(&mut self, phone: &FakePhone, name: &str) -> FakePhone {
        let other = FakePhone::new("Other").with_storage("Internal", 1, 2, &[]);
        let busy = other.hold_at(PhoneOperation::OpenSession);
        self.bus.plug(&other);
        assert!(busy.wait_until_reached());
        let again = phone.hold_at(PhoneOperation::OpenSession);
        self.bus.replug(phone);
        busy.open();
        assert!(again.wait_until_reached());
        again.open();
        // Told after the new session was: once this one is heard of, the list has that session.
        self.until_phones(&[name, "Other — Internal"]);
        self.bus.unplug(&other);
        self.until_phones(&[name]);
        other
    }

    /// The names in the sandbox's home, hidden ones too, but for its Trash.
    pub(crate) fn names_at_home(&self) -> Vec<String> {
        let entries = std::fs::read_dir(&self.home).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.filter(|name| name != ".Trash").collect();
        names.sort();
        names
    }

    pub(crate) fn next(&mut self) -> Event {
        let event = self.events.recv_timeout(GUARD).expect("the awaited event within the guard");
        self.seen.push(event.clone());
        event
    }

    /// Waits until the phones' zones are called so.
    #[track_caller]
    pub(crate) fn until_phones(&mut self, names: &[&str]) -> Vec<ZoneView> {
        loop {
            let phones = self.phones();
            if phones.iter().map(|zone| zone.name.as_str()).eq(names.iter().copied()) {
                return phones;
            }
            self.next();
        }
    }

    /// Opens the zone in the left panel and waits for the refusal.
    pub(crate) fn refused(&mut self, zone: &ZoneView) -> Text {
        self.composition.engine.open_zone(PanelId::Left, zone.id).unwrap();
        loop {
            if let Event::OpenFailed { panel: PanelId::Left, reason } = self.next() {
                return reason;
            }
        }
    }

    /// Whether both panels show what they did at the start.
    pub(crate) fn panels_are_kept(&self) -> bool {
        let shown = |view: &PanelView| (view.zone, view.folder.clone(), view.listing);
        let (now, start) = (self.snapshot(), &self.start);
        shown(&now.left) == shown(&start.left) && shown(&now.right) == shown(&start.right)
    }

    /// Takes in the events up to now, then whether one of them says an error.
    pub(crate) fn no_event_says_an_error(&mut self) -> bool {
        self.composition.engine.activate_panel(PanelId::Right).unwrap();
        while !matches!(self.next(), Event::ActivePanelChanged { panel: PanelId::Right }) {}
        let is_gone = |view: &PanelView| view.status.key().as_str() == "core.panel.zone-gone";
        !self.seen.iter().any(|event| match event {
            Event::OpenFailed { .. } => true,
            Event::PanelChanged { view, .. } => is_gone(view),
            _ => false,
        })
    }

    /// Ends the app and its threads, then asks the phone whether all was kept.
    #[track_caller]
    pub(crate) fn end(self, phone: &FakePhone) {
        self.end_all(&[phone]);
    }

    #[track_caller]
    pub(crate) fn end_all(self, phones: &[&FakePhone]) {
        drop(self.composition);
        for phone in phones {
            phone.assert_kept();
        }
    }
}
