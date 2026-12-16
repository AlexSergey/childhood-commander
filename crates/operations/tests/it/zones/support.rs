//! A sandbox on the disk beside a phone in memory, the executor over both, and what a test checks at its end. A second
//! zone in memory stands where a destination has to fail: the disk cannot be told to.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use commander_core::{
    AnswerKey, CoreKey, FieldProblem, LineKind, OPERATION_REFUSED_MISSING, QuestionId, ReportLine, VolumeFacts,
    ZoneError,
};
use commander_core::{
    CancelToken, CopyOptions, Destination, FieldAnswer, FieldId, FieldValue, FolderSource, Location, Operation,
    OperationError, OperationProgress, OperationReport, ProgressSink, Question, Questions, Text, TextArg, Timestamp,
    Volumes, ZoneFiles, ZoneId, ZoneInfo, ZoneKey, ZoneKind, ZoneOperations, ZonePlace, ZonePlaces, ZoneState, Zones,
    ZonesWatcher, core_text,
};
use commander_operations::{DiskPorts, Reach, ZoneExecutor, ZoneReach, ZoneRule};
use commander_testing::{
    FakeFolderSource, FakeVolumes, FakeZones, MemoryNode, MemoryZoneFiles, Node, ScriptedReply, TreeSnapshot,
    apfs_volume, fat_volume,
};

use crate::support::{Ran, Sandbox, fakes, sandbox};

pub(crate) fn mac() -> ZoneId {
    ZoneId::new(1)
}

pub(crate) fn the_phone() -> ZoneId {
    ZoneId::new(2)
}

/// A second volume of the Mac's.
pub(crate) fn volume() -> ZoneId {
    ZoneId::new(3)
}

/// The zone in memory that is a destination, a phone; it places as its files say: by a swap, as the disk does, by a
/// rename, or only by writing under the real name.
pub(crate) fn the_server() -> ZoneId {
    ZoneId::new(4)
}

/// The name of `the_server`.
pub(crate) const SERVER_NAME: &str = "My server";

/// The phone's name, as the user sees it.
pub(crate) const PHONE_NAME: &str = "My phone — Internal";

/// The zones' places, as the engine resolves them.
fn places() -> BTreeMap<ZoneId, ZonePlace> {
    let place = |key: &str, kind, name: &str| ZonePlace { key: ZoneKey::new(key), kind, name: name.to_owned() };
    BTreeMap::from([
        (mac(), place("/", ZoneKind::StartupDisk, "Mac")),
        (the_phone(), place("phone:test:1", ZoneKind::Phone, PHONE_NAME)),
        (volume(), place("/Volumes/usb", ZoneKind::Volume, "usb")),
        (the_server(), place("phone:test:2", ZoneKind::Phone, SERVER_NAME)),
    ])
}

/// The key of `zone`.
pub(crate) fn key_of(zone: ZoneId) -> ZoneKey {
    places()[&zone].key.clone()
}

/// The zones of a run, and each time one of them was asked for its files.
struct Asked(FakeZones, Arc<Mutex<Vec<ZoneKey>>>);

impl Zones for Asked {
    fn list(&self) -> Vec<ZoneInfo> {
        self.0.list()
    }

    fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
        self.0.source(zone)
    }

    fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> {
        self.1.lock().unwrap().push(zone.clone());
        self.0.files(zone)
    }

    fn watch(&self, watcher: ZonesWatcher) {
        self.0.watch(watcher);
    }
}

/// The two sides of a run.
pub(crate) struct Sides {
    pub(crate) sandbox: Sandbox,
    pub(crate) phone: Arc<MemoryZoneFiles>,
    /// What the executor is given for the phone; `None` once it is gone.
    files: Option<Arc<dyn ZoneFiles>>,
    server: Option<Arc<dyn ZoneFiles>>,
    files_asked_for: Arc<Mutex<Vec<ZoneKey>>>,
    volumes: Vec<(PathBuf, VolumeFacts)>,
    rule: ZoneRule,
    places: ZonePlaces,
    phone_before: BTreeMap<PathBuf, MemoryNode>,
    disk_before: TreeSnapshot,
}

/// A sandbox with `nodes` in its `home`, and `phone`, which may be changed.
pub(crate) fn sides(nodes: &[Node<'_>], phone: impl Into<Arc<MemoryZoneFiles>>) -> Sides {
    let sandbox = sandbox(nodes);
    let phone = phone.into();
    let files: Arc<dyn ZoneFiles> = Arc::<MemoryZoneFiles>::clone(&phone);
    Sides {
        volumes: vec![(sandbox.root.path().to_path_buf(), apfs_volume(1))],
        rule: ZoneRule::Only(Arc::new(|key| key.as_str().starts_with("phone:test:"))),
        places: ZonePlaces::new(places()),
        phone_before: phone.files(),
        disk_before: TreeSnapshot::take(sandbox.tree.root()).unwrap(),
        files: Some(files),
        server: None,
        files_asked_for: Arc::default(),
        phone,
        sandbox,
    }
}

impl Sides {
    /// The folder `relative` of `home` is on a volume with `facts`.
    pub(crate) fn on_volume(mut self, relative: &str, facts: VolumeFacts) -> Self {
        self.volumes.push((self.sandbox.home(relative), facts));
        self
    }

    /// No zone off the disk may be changed.
    pub(crate) fn read_only(mut self) -> Self {
        self.rule = ZoneRule::ReadOnly;
        self
    }

    /// Only `zone` of those off the disk may be changed.
    pub(crate) fn naming_only(mut self, zone: ZoneId) -> Self {
        let named = key_of(zone);
        self.rule = ZoneRule::Only(Arc::new(move |key| *key == named));
        self
    }

    /// The zones off the disk may be changed for the first `times` questions about it only: the run's, then each act's.
    pub(crate) fn changeable_for(mut self, times: usize) -> Self {
        let asked = AtomicUsize::new(0);
        self.rule = ZoneRule::Only(Arc::new(move |_| asked.fetch_add(1, Ordering::Relaxed) < times));
        self
    }

    /// This phone in place of the first.
    pub(crate) fn with_phone(mut self, phone: &Arc<MemoryZoneFiles>) -> Self {
        (self.phone, self.phone_before) = (Arc::clone(phone), phone.files());
        self.through(Arc::<MemoryZoneFiles>::clone(phone))
    }

    /// The phone is read through these files.
    pub(crate) fn through(mut self, files: Arc<dyn ZoneFiles>) -> Self {
        self.files = Some(files);
        self
    }

    /// `server` is a zone too.
    pub(crate) fn with_server(self, server: &Arc<MemoryZoneFiles>) -> Self {
        self.server_through(Arc::<MemoryZoneFiles>::clone(server))
    }

    /// `files` are a zone too.
    pub(crate) fn server_through(mut self, files: Arc<dyn ZoneFiles>) -> Self {
        self.server = Some(files);
        self
    }

    /// The phone left its port's list.
    pub(crate) fn without_the_phone(mut self) -> Self {
        self.files = None;
        self
    }

    /// The engine could not say what `zone` is.
    pub(crate) fn without_the_place(mut self, zone: ZoneId) -> Self {
        let mut known = places();
        known.remove(&zone);
        self.places = ZonePlaces::new(known);
        self
    }

    /// The executor on this sandbox's reach.
    pub(crate) fn executor(&self) -> ZoneExecutor {
        self.executor_on(Reach::Sandbox(self.sandbox.root.clone()))
    }

    pub(crate) fn executor_on(&self, reach: Reach) -> ZoneExecutor {
        self.executor_with(reach, self.ports())
    }

    /// The executor on this sandbox's reach, the disk's volumes being `volumes`.
    pub(crate) fn executor_over(&self, volumes: Arc<dyn Volumes>) -> ZoneExecutor {
        self.executor_with(Reach::Sandbox(self.sandbox.root.clone()), DiskPorts { volumes, ..self.ports() })
    }

    fn executor_with(&self, reach: Reach, ports: DiskPorts) -> ZoneExecutor {
        let mut zones = FakeZones::new();
        for (id, files) in [(the_phone(), &self.files), (the_server(), &self.server)] {
            let (Some(files), Some(ZonePlace { key, kind, name })) = (files, places().remove(&id)) else { continue };
            let source = FakeFolderSource::new(Path::new("/"), &[]).unwrap();
            zones = zones.with_files(&key, Arc::clone(files));
            let root = PathBuf::from("/");
            let info = ZoneInfo {
                key,
                kind,
                name,
                root,
                space: None,
                state: ZoneState::Ready,
                parts: None,
                epoch: 0,
                volume: None,
            };
            zones = zones.with(info, Arc::new(source));
        }
        let zones = Asked(zones, Arc::clone(&self.files_asked_for));
        ZoneExecutor::new(ZoneReach::new(reach, self.rule.clone()), Arc::new(zones), ports)
    }

    /// The disk with its volumes, for either executor.
    pub(crate) fn ports(&self) -> DiskPorts {
        let volumes =
            self.volumes.iter().fold(FakeVolumes::new(), |volumes, (at, facts)| volumes.with(at, facts.clone()));
        DiskPorts { volumes: Arc::new(volumes), ..fakes(&self.sandbox).0 }
    }

    /// The zones asked for their files so far, in order.
    pub(crate) fn files_asked_for(&self) -> Vec<ZoneKey> {
        self.files_asked_for.lock().unwrap().clone()
    }

    /// The copy of the phone's `items` into the folder `to` of `home`.
    pub(crate) fn copy(&self, items: &[&str], to: &str) -> Operation {
        copy_of(items.iter().map(|item| on_phone(item)).collect(), self.sandbox.at(to))
    }

    /// Runs `operation` with a fresh token.
    pub(crate) fn run(&self, operation: &Operation, questions: &dyn Questions) -> Ran {
        self.run_told(operation, questions, |_, _| {})
    }

    /// Runs `operation`, whose token is cancelled when its progress number `at` (from 0) is told.
    pub(crate) fn run_cancelled_at(&self, at: usize, operation: &Operation, questions: &dyn Questions) -> Ran {
        let mut told = 0;
        self.run_told(operation, questions, |_, token| {
            if told == at {
                token.cancel();
            }
            told += 1;
        })
    }

    /// Runs `operation`; each progress is handed to `told` with the run's token, in the middle of the run.
    pub(crate) fn run_told(
        &self,
        operation: &Operation,
        questions: &dyn Questions,
        told: impl FnMut(&OperationProgress, &CancelToken),
    ) -> Ran {
        self.run_with(&CancelToken::new(), operation, questions, told)
    }

    /// As `run_told`, with a token the test has too.
    pub(crate) fn run_with(
        &self,
        token: &CancelToken,
        operation: &Operation,
        questions: &dyn Questions,
        told: impl FnMut(&OperationProgress, &CancelToken),
    ) -> Ran {
        struct Telling<'a, T>(&'a CancelToken, T, Vec<OperationProgress>);
        impl<T: FnMut(&OperationProgress, &CancelToken)> ProgressSink for Telling<'_, T> {
            fn progress(&mut self, progress: OperationProgress) {
                (self.1)(&progress, self.0);
                self.2.push(progress);
            }
        }
        let mut sink = Telling(token, told, Vec::new());
        let result = self.executor().run(operation, &self.places, token, &mut sink, questions);
        Ran { result, progress: sink.2 }
    }

    /// Runs `operation` through `executor`, as the engine would.
    pub(crate) fn run_on(
        &self,
        executor: &ZoneExecutor,
        operation: &Operation,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError> {
        executor.run(operation, &self.places, &CancelToken::new(), &mut Vec::new(), questions)
    }

    /// No act reached the phone, it is as it was, and every cue of the test happened.
    #[track_caller]
    pub(crate) fn the_phone_is_untouched(&self) {
        assert_eq!(self.phone.acts(), []);
        assert_eq!(self.phone.files(), self.phone_before);
        self.phone.assert_kept();
    }

    /// As `the_phone_is_untouched`, and the disk is as it was too.
    #[track_caller]
    pub(crate) fn nothing_changed(&self) {
        self.the_phone_is_untouched();
        let now = TreeSnapshot::take(self.sandbox.tree.root()).unwrap();
        assert_eq!(self.disk_before.diff(&now), "");
    }
}

/// A zone that places by a swap, with these files.
pub(crate) fn server(files: &[(&str, &[u8])]) -> MemoryZoneFiles {
    MemoryZoneFiles::new(files)
        .with_node("/dst", MemoryNode::Folder)
        .with_facts(|facts| facts.placing = commander_core::Placing::Swap)
}

/// A zone that places by a rename onto a free name, as a phone does, with these files.
pub(crate) fn renaming(files: &[(&str, &[u8])]) -> MemoryZoneFiles {
    MemoryZoneFiles::new(files).with_node("/dst", MemoryNode::Folder)
}

/// As `renaming`, of a zone that cannot rename: a file is written there under its real name.
pub(crate) fn direct(files: &[(&str, &[u8])]) -> MemoryZoneFiles {
    renaming(files).with_facts(|facts| facts.placing = commander_core::Placing::Direct)
}

/// The copy of the phone's `items` into `/dst` of the server.
pub(crate) fn copy_to_server(items: &[&str]) -> Operation {
    copy_of(items.iter().map(|item| on_phone(item)).collect(), on_the_server())
}

/// The folder `/dst` of the server.
pub(crate) fn on_the_server() -> Location {
    Location { zone: the_server(), path: PathBuf::from("/dst") }
}

pub(crate) fn on_phone(path: &str) -> Location {
    Location { zone: the_phone(), path: PathBuf::from(path) }
}

pub(crate) fn copy_of(items: Vec<Location>, to: Location) -> Operation {
    Operation::Copy { items, to: Destination::Into(to), options: CopyOptions::default() }
}

pub(crate) fn move_of(items: Vec<Location>, to: Location) -> Operation {
    Operation::Move { items, to: Destination::Into(to), options: CopyOptions::default() }
}

/// A file of these bytes, dated.
pub(crate) fn file(bytes: &[u8]) -> MemoryNode {
    MemoryNode::File { bytes: bytes.to_vec(), modified: Some(Timestamp::from_secs(1_600_000_000)), protected: None }
}

/// A FAT32 volume on device 2, as `fat_volume` measured it.
pub(crate) fn fat() -> VolumeFacts {
    fat_volume(2)
}

/// The transfer question answered with `destination` typed.
pub(crate) fn typed(destination: &str) -> ScriptedReply {
    let value = FieldValue::Text(destination.to_owned());
    let values = vec![FieldAnswer { field: FieldId::new("destination").unwrap(), value }];
    ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
}

/// The problems under the fields of `question`, as `field: key`.
pub(crate) fn problems(question: &Question) -> Vec<String> {
    let said = |problem: &FieldProblem| format!("{}: {}", problem.field.as_str(), problem.text.key().as_str());
    question.view(QuestionId::new(1)).problems.iter().map(said).collect()
}

/// The refusal of a path that is not there.
pub(crate) fn missing(path: &str) -> Text {
    core_text(OPERATION_REFUSED_MISSING).with("path", TextArg::Path(path.to_owned()))
}

/// A file of these bytes, its date `secs`.
pub(crate) fn dated(bytes: &[u8], secs: u64) -> MemoryNode {
    MemoryNode::File { bytes: bytes.to_vec(), modified: Some(Timestamp::from_secs(secs)), protected: None }
}

/// `item` named in the line of `key`, `kept` the path it is at.
pub(crate) fn kept(key: CoreKey, item: &str, kept: &Path) -> ReportLine {
    let at = TextArg::Path(kept.to_string_lossy().into_owned());
    let text = core_text(key).with("name", TextArg::Text(item.to_owned())).with("kept", at);
    ReportLine { kind: LineKind::Failed, text }
}

/// The line of `error` for `item`, on the zone named `zone`.
pub(crate) fn failed_with(error: &ZoneError, item: &str, zone: &str) -> ReportLine {
    ReportLine { kind: LineKind::Failed, text: error.text(item, zone) }
}

/// What a run that ended `Failed` says, and its report.
#[track_caller]
pub(crate) fn failed(result: Result<OperationReport, OperationError>) -> (Text, OperationReport) {
    match result {
        Err(OperationError::Failed { reason, report }) => (reason, *report),
        other => unreachable!("{other:?}"),
    }
}

/// The names of `zone` that a run hides its files under.
pub(crate) fn hidden_in(zone: &MemoryZoneFiles) -> Vec<PathBuf> {
    zone.files().into_keys().filter(|path| path.to_string_lossy().contains(".ccpart-")).collect()
}
