//! Helpers of the engine's integration tests, on its public API and the fakes; `src/testing.rs` holds the same
//! engine helpers for the unit tests.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use commander_core::{
    ActionDescriptor, ActionId, Applies, CancelToken, Capabilities, ContextPlace, DeleteMode, Desktop, Event,
    FolderSource, FunctionKeys, KeyBinding, KeyChord, KeyCommand, KeyContext, Keymap, Keymaps, ListingSink,
    ListingState, Locales, MenuId, MenuPlace, Modifier, Module, ModuleContext, ModuleDescriptor, ModuleError, ModuleId,
    ModuleView, NoZoneOperations, NullTrace, Operation, Outcomes, PanelId, Preset, PreviewError, Previews, Question,
    Reply, SettingDescriptor, SettingKey, SettingKind, SettingValue, Shape, SourceError, StoredSettings, Structured,
    Target, Text, TextArg, TextKey, UserCommand, UserCommands, ViewBody, ZoneId, ZoneInfo, ZoneKey, ZoneKind,
    ZoneOperations, ZoneState, ZoneView, Zones, default_viewer_keymap, encode_commands, encode_trusted,
};
use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_testing::{
    FakeClock, FakeContent, FakeDesktop, FakeFolderSource, FakePreviews, FakePrograms, FakeZones, FixedKeyboard, Gate,
    MemoryNavigation, MemoryRecent, MemorySelectionList, MemorySettingsStore, Node, RecordingOperations, startup_disk,
};

/// How long `next_event` waits before the test fails: a guard, never a timing assumption.
pub(crate) const GUARD: Duration = Duration::from_secs(10);

/// The startup disk's root in the fakes.
pub(crate) fn root() -> PathBuf {
    PathBuf::from("/disk")
}

/// The home folder both panels start in: `home` under the root.
pub(crate) fn home() -> PathBuf {
    root().join("home")
}

/// The Applications folder of the fake disk: `Applications` under the root.
pub(crate) fn applications() -> PathBuf {
    root().join("Applications")
}

/// An engine and the fakes it runs on.
pub(crate) struct Setup {
    pub(crate) engine: Engine,
    /// Subscribed before the first listings could end, so their `PanelChanged` are in it.
    pub(crate) events: Receiver<Event>,
    pub(crate) zones: Arc<FakeZones>,
    /// The startup disk's source.
    pub(crate) source: Arc<FakeFolderSource>,
    /// The settings file the engine runs on.
    pub(crate) store: Arc<MemorySettingsStore>,
    /// The programs the user commands run.
    pub(crate) programs: Arc<FakePrograms>,
    /// The selection list file.
    pub(crate) list: Arc<MemorySelectionList>,
    /// The remembered lists.
    pub(crate) recent: Arc<MemoryRecent>,
    /// The session kept between launches.
    pub(crate) navigation: Arc<MemoryNavigation>,
    /// The content of the files lists are loaded from.
    pub(crate) content: Arc<FakeContent>,
}

/// The ports over `zones`, with a `FakeClock`, `RecordingOperations`, an empty `MemorySettingsStore` and the
/// function keys `Standard`.
pub(crate) fn ports(zones: &Arc<FakeZones>) -> Ports {
    ports_with(zones, Arc::new(MemorySettingsStore::new()))
}

/// `ports` over the given settings store.
pub(crate) fn ports_with(zones: &Arc<FakeZones>, store: Arc<MemorySettingsStore>) -> Ports {
    ports_over(zones, store, Arc::new(RecordingOperations::new()))
}

fn ports_over(zones: &Arc<FakeZones>, store: Arc<MemorySettingsStore>, operations: Arc<RecordingOperations>) -> Ports {
    Ports {
        zones: Arc::clone(zones) as Arc<dyn Zones>,
        clock: Arc::new(FakeClock::at(0)),
        operations,
        zone_operations: Arc::new(NoZoneOperations),
        settings: store,
        programs: Arc::new(FakePrograms::new()),
        selection_list: Arc::new(MemorySelectionList::new()),
        keyboard: Arc::new(FixedKeyboard::new(FunctionKeys::Standard)),
        recent: Arc::new(MemoryRecent::new()),
        navigation: Arc::new(MemoryNavigation::new()),
        content: Arc::new(FakeContent::new()),
        previews: refusing(),
        desktop: Arc::new(FakeDesktop::new()),
        journal: Arc::new(NullTrace),
    }
}

/// An engine over `FakeZones` with one startup disk at `root()` holding `tree` (paths relative to the root),
/// a `FakeClock`, `RecordingOperations` and `modules` registered.
pub(crate) fn engine_on(tree: &[Node<'_>], modules: Vec<Box<dyn Module>>) -> Setup {
    engine_with_settings(tree, modules, MemorySettingsStore::new())
}

/// `engine_on` over the given settings store.
pub(crate) fn engine_with_settings(
    tree: &[Node<'_>],
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
) -> Setup {
    engine_with_operations(tree, modules, store, Arc::new(RecordingOperations::new()))
}

/// `engine_with_settings` whose operations run on `operations`.
pub(crate) fn engine_with_operations(
    tree: &[Node<'_>],
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
    operations: Arc<RecordingOperations>,
) -> Setup {
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    engine_over(FakeFolderSource::new(&root(), tree).expect("a fake tree"), modules, store, operations, keyboard)
}

/// An engine with the `commands` module (`commands_provider`) and the key owner (`KeyOwner`) registered, over
/// `store`, whose user commands run on `programs` and write their list to `list`.
pub(crate) fn engine_running(
    tree: &[Node<'_>],
    store: MemorySettingsStore,
    programs: FakePrograms,
    list: MemorySelectionList,
) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    let modules: Vec<Box<dyn Module>> = vec![Box::new(KeyOwner::new()), Box::new(commands_provider())];
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    let runs = Runs { programs: Arc::new(programs), list: Arc::new(list), ..default_runs() };
    engine_with_programs(
        source,
        modules,
        store,
        (Arc::new(RecordingOperations::new()), keyboard),
        (runs, FakeContent::new()),
    )
}

/// `engine_on` without a module over `content`, the content of the files lists are loaded from.
pub(crate) fn engine_with_content(tree: &[Node<'_>], content: FakeContent) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    let runs = default_runs();
    let operations = Arc::new(RecordingOperations::new());
    engine_with_programs(source, Vec::new(), MemorySettingsStore::new(), (operations, keyboard), (runs, content))
}

/// `engine_with_content` whose pictures `previews` decodes; every other engine here has none decoded.
pub(crate) fn engine_with_previews(tree: &[Node<'_>], content: FakeContent, previews: Arc<dyn Previews>) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    let runs = Runs { previews, ..default_runs() };
    let operations = Arc::new(RecordingOperations::new());
    engine_with_programs(source, Vec::new(), MemorySettingsStore::new(), (operations, keyboard), (runs, content))
}

/// `engine_with_content` whose viewer copies to `desktop`.
pub(crate) fn engine_with_desktop(tree: &[Node<'_>], content: FakeContent, desktop: Arc<dyn Desktop>) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    let runs = Runs { desktop, ..default_runs() };
    let operations = Arc::new(RecordingOperations::new());
    engine_with_programs(source, Vec::new(), MemorySettingsStore::new(), (operations, keyboard), (runs, content))
}

/// `engine_with_content` whose viewer has what macOS makes and says of a file by `previews` and `desktop`.
pub(crate) fn engine_with_mac(
    tree: &[Node<'_>],
    content: FakeContent,
    previews: Arc<dyn Previews>,
    desktop: Arc<dyn Desktop>,
) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    let runs = Runs { previews, desktop, ..default_runs() };
    let operations = Arc::new(RecordingOperations::new());
    engine_with_programs(source, Vec::new(), MemorySettingsStore::new(), (operations, keyboard), (runs, content))
}

/// `engine_with_content` on `clock`.
pub(crate) fn engine_with_clock(tree: &[Node<'_>], content: FakeContent, clock: Arc<FakeClock>) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    let runs = Runs { clock, ..default_runs() };
    let operations = Arc::new(RecordingOperations::new());
    engine_with_programs(source, Vec::new(), MemorySettingsStore::new(), (operations, keyboard), (runs, content))
}

/// A decoder that can read no picture.
fn refusing() -> Arc<dyn Previews> {
    Arc::new(FakePreviews::refusing(PreviewError::Unreadable))
}

/// `engine_on` without a module, an empty settings store and `recent` as the remembered lists.
pub(crate) fn engine_with_recent(tree: &[Node<'_>], recent: MemoryRecent) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    let runs = Runs { recent: Arc::new(recent), ..default_runs() };
    let operations = Arc::new(RecordingOperations::new());
    engine_with_programs(
        source,
        Vec::new(),
        MemorySettingsStore::new(),
        (operations, keyboard),
        (runs, FakeContent::new()),
    )
}

/// `engine_on` without a module, an empty settings store and `navigation` as the kept session.
pub(crate) fn engine_with_navigation(tree: &[Node<'_>], navigation: MemoryNavigation) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    let runs = Runs { navigation: Arc::new(navigation), ..default_runs() };
    let operations = Arc::new(RecordingOperations::new());
    engine_with_programs(
        source,
        Vec::new(),
        MemorySettingsStore::new(),
        (operations, keyboard),
        (runs, FakeContent::new()),
    )
}

/// `engine_with_settings` whose function-key preference is read from `keyboard`.
pub(crate) fn engine_with_keyboard(
    tree: &[Node<'_>],
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
    keyboard: Arc<FixedKeyboard>,
) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    engine_over(source, modules, store, Arc::new(RecordingOperations::new()), keyboard)
}

/// `engine_on` where listing the given folders (relative to the root) is denied.
pub(crate) fn engine_denying(tree: &[Node<'_>], denied: &[&str]) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree").with_denied(denied);
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    engine_over(source, Vec::new(), MemorySettingsStore::new(), Arc::new(RecordingOperations::new()), keyboard)
}

/// An engine without a module over `source`, the startup disk's source (built at `root()`).
pub(crate) fn engine_with_source(source: FakeFolderSource) -> Setup {
    engine_with_source_and_settings(source, MemorySettingsStore::new())
}

/// `engine_with_source` over the given settings store.
pub(crate) fn engine_with_source_and_settings(source: FakeFolderSource, store: MemorySettingsStore) -> Setup {
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    engine_over(source, Vec::new(), store, Arc::new(RecordingOperations::new()), keyboard)
}

fn engine_over(
    source: FakeFolderSource,
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
    operations: Arc<RecordingOperations>,
    keyboard: Arc<FixedKeyboard>,
) -> Setup {
    let runs = default_runs();
    engine_with_programs(source, modules, store, (operations, keyboard), (runs, FakeContent::new()))
}

/// `engine_with_settings` whose operations on the disk run on `on_disk` and those that touch another zone on `on_zones`.
pub(crate) fn engine_with_both(
    tree: &[Node<'_>],
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
    on_disk: Arc<RecordingOperations>,
    on_zones: Arc<RecordingOperations>,
) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    let runs = default_runs();
    engine_with_both_ports(source, modules, store, ((on_disk, on_zones as _), keyboard), (runs, FakeContent::new()))
}

/// The programs, the list file, the remembered lists, the kept session, the decoder and the desktop an engine
/// runs on.
struct Runs {
    programs: Arc<FakePrograms>,
    list: Arc<MemorySelectionList>,
    recent: Arc<MemoryRecent>,
    navigation: Arc<MemoryNavigation>,
    previews: Arc<dyn Previews>,
    desktop: Arc<dyn Desktop>,
    clock: Arc<FakeClock>,
}

/// No program, an empty list file, no remembered list, the default session and no picture decoded.
fn default_runs() -> Runs {
    Runs {
        programs: Arc::new(FakePrograms::new()),
        list: Arc::new(MemorySelectionList::new()),
        recent: Arc::new(MemoryRecent::new()),
        navigation: Arc::new(MemoryNavigation::new()),
        previews: refusing(),
        desktop: Arc::new(FakeDesktop::new()),
        clock: Arc::new(FakeClock::at(0)),
    }
}

fn engine_with_programs(
    source: FakeFolderSource,
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
    (operations, keyboard): (Arc<RecordingOperations>, Arc<FixedKeyboard>),
    runs: (Runs, FakeContent),
) -> Setup {
    let ports = (operations, Arc::new(NoZoneOperations) as _);
    engine_with_both_ports(source, modules, store, (ports, keyboard), runs)
}

/// The port of the operations on the disk and that of the others.
type OperationPorts = (Arc<RecordingOperations>, Arc<dyn ZoneOperations>);

fn engine_with_both_ports(
    source: FakeFolderSource,
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
    ((operations, zone_operations), keyboard): (OperationPorts, Arc<FixedKeyboard>),
    (Runs { programs, list, recent, navigation, previews, desktop, clock }, content): (Runs, FakeContent),
) -> Setup {
    let store = Arc::new(store);
    let (source, gate) = source.held();
    let source = Arc::new(source);
    let zones = Arc::new(FakeZones::new().with(startup_disk(&root(), "Disk"), Arc::clone(&source) as _));
    let mut registry = Registry::new().expect("a registry");
    for module in modules {
        registry.register(module).expect("a registrable module");
    }
    let content = Arc::new(content);
    let ports = Ports {
        content: Arc::clone(&content) as _,
        previews,
        desktop,
        clock,
        keyboard,
        programs: Arc::clone(&programs) as _,
        selection_list: Arc::clone(&list) as _,
        recent: Arc::clone(&recent) as _,
        navigation: Arc::clone(&navigation) as _,
        zone_operations,
        ..ports_over(&zones, Arc::clone(&store), operations)
    };
    let engine =
        Engine::new(registry, ports, EngineConfig { home: home(), applications: applications() }).expect("an engine");
    let events = engine.subscribe();
    gate.open();
    Setup { engine, events, zones, source, store, programs, list, recent, navigation, content }
}

/// What `engine_with_favourites` starts on.
pub(crate) struct Favoured<'a> {
    /// The startup disk's tree.
    pub(crate) tree: &'a [Node<'a>],
    /// The kept session and favourites.
    pub(crate) navigation: MemoryNavigation,
    /// The operations on the disk.
    pub(crate) operations: Arc<RecordingOperations>,
    pub(crate) modules: Vec<Box<dyn Module>>,
    /// The zones listed beside the startup disk from the start, each with its source.
    pub(crate) zones: Vec<(ZoneInfo, Arc<dyn FolderSource>)>,
}

/// A source that answers `is_folder` once its gate is open, as the source it wraps does: the gate opens once the test
/// subscribed, so no answer of a look at the start comes before.
struct Gated {
    source: Arc<dyn FolderSource>,
    gate: Arc<Gate>,
}

impl FolderSource for Gated {
    fn capabilities(&self) -> Capabilities {
        self.source.capabilities()
    }

    fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
        self.source.list(folder, cancel, sink)
    }

    fn is_folder(&self, path: &Path) -> Result<bool, SourceError> {
        self.gate.wait_or_cancel(&CancelToken::new());
        self.source.is_folder(path)
    }
}

/// An engine without settings over `favoured`, its zones listed from the start, and the gate of its startup disk's
/// listings, closed: every `is_folder` is answered once the test subscribed, so a look at the start ends before any
/// listing until the test opens the gate.
pub(crate) fn engine_with_favourites(favoured: Favoured<'_>) -> (Setup, Arc<Gate>) {
    let Favoured { tree, navigation, operations, modules, zones: more } = favoured;
    let (source, listings) = FakeFolderSource::new(&root(), tree).expect("a fake tree").held();
    let source = Arc::new(source);
    let looks = Arc::new(Gate::new());
    let gated = |source: Arc<dyn FolderSource>| Arc::new(Gated { source, gate: Arc::clone(&looks) }) as _;
    let mut zones = FakeZones::new().with(startup_disk(&root(), "Disk"), gated(Arc::clone(&source) as _));
    for (info, source) in more {
        zones = zones.with(info, gated(source));
    }
    let zones = Arc::new(zones);
    let mut registry = Registry::new().expect("a registry");
    for module in modules {
        registry.register(module).expect("a registrable module");
    }
    let navigation = Arc::new(navigation);
    let store = Arc::new(MemorySettingsStore::new());
    let Runs { programs, list, recent, .. } = default_runs();
    let content = Arc::new(FakeContent::new());
    let ports =
        Ports { navigation: Arc::clone(&navigation) as _, ..ports_over(&zones, Arc::clone(&store), operations) };
    let engine =
        Engine::new(registry, ports, EngineConfig { home: home(), applications: applications() }).expect("an engine");
    let events = engine.subscribe();
    looks.open();
    (Setup { engine, events, zones, source, store, programs, list, recent, navigation, content }, listings)
}

/// The name of the phone's zone.
pub(crate) const PHONE_NAME: &str = "My phone — Internal";

/// The key of the phone's zone.
pub(crate) fn phone_key() -> ZoneKey {
    ZoneKey::new("phone:00112233aabbccdd:1")
}

/// An engine with a phone beside the startup disk, both with the same root and the same paths: only the zone tells
/// them apart.
pub(crate) struct PhoneSetup {
    pub(crate) setup: Setup,
    pub(crate) phone: ZoneId,
    /// The phone's source.
    pub(crate) phones_source: Arc<FakeFolderSource>,
    /// What the disk's port of the operations got.
    pub(crate) on_disk: Arc<RecordingOperations>,
    /// What the zones' port of the operations got.
    pub(crate) on_zones: Arc<RecordingOperations>,
}

/// The trap: `tree` on the startup disk and on a phone, both panels listed in the disk's home. The disk's content has
/// at `home/list.txt` a list that names `b.txt`; the phone has no files until `set_files`.
pub(crate) fn engine_with_phone(tree: &[Node<'_>], modules: Vec<Box<dyn Module>>) -> PhoneSetup {
    engine_with_phone_and_settings(tree, modules, MemorySettingsStore::new())
}

/// `engine_with_phone` over the given settings store.
pub(crate) fn engine_with_phone_and_settings(
    tree: &[Node<'_>],
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
) -> PhoneSetup {
    let (on_disk, on_zones) = (Arc::new(RecordingOperations::new()), Arc::new(RecordingOperations::new()));
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree");
    let keyboard = Arc::new(FixedKeyboard::new(FunctionKeys::Standard));
    let content = FakeContent::new();
    content.put(&home().join("list.txt"), b"b.txt\n");
    let runs = default_runs();
    let ports = (Arc::clone(&on_disk), Arc::clone(&on_zones) as _);
    let setup = engine_with_both_ports(source, modules, store, (ports, keyboard), (runs, content));
    wait_both_ready(&setup);
    let (phone, phones_source) = connect_phone(&setup, tree);
    PhoneSetup { setup, phone, phones_source, on_disk, on_zones }
}

/// Connects a phone holding `tree` under the disk's own root; returns its zone and its source.
pub(crate) fn connect_phone(setup: &Setup, tree: &[Node<'_>]) -> (ZoneId, Arc<FakeFolderSource>) {
    connect_phone_over(setup, FakeFolderSource::new(&root(), tree).expect("a fake tree"))
}

/// `connect_phone` over `source`, built at `root()`.
pub(crate) fn connect_phone_over(setup: &Setup, source: FakeFolderSource) -> (ZoneId, Arc<FakeFolderSource>) {
    let source = Arc::new(source);
    let info = ZoneInfo {
        key: phone_key(),
        kind: ZoneKind::Phone,
        name: PHONE_NAME.to_owned(),
        root: root(),
        space: None,
        state: ZoneState::Ready,
        parts: None,
        epoch: 0,
        volume: None,
    };
    setup.zones.add(info, Arc::clone(&source) as _);
    let zones = zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.kind == ZoneKind::Phone));
    (zones.iter().find(|zone| zone.kind == ZoneKind::Phone).expect("the phone's zone").id, source)
}

/// The zones once they are as `wanted`: the engine reads them on a worker, several changes perhaps at once.
pub(crate) fn zones_where(events: &Receiver<Event>, wanted: impl Fn(&[ZoneView]) -> bool) -> Vec<ZoneView> {
    let event = next_event(events, |event| matches!(event, Event::ZonesChanged { zones } if wanted(zones)));
    let Event::ZonesChanged { zones } = event else { unreachable!("only zones are awaited") };
    zones
}

/// Waits for the first event that `wanted` accepts, skipping the others; fails the test after `GUARD`.
pub(crate) fn next_event(events: &Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event {
    let deadline = Instant::now() + GUARD;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let event = events.recv_timeout(left).expect("the awaited event within the guard");
        if wanted(&event) {
            return event;
        }
    }
}

/// Asks until `is_so`, for what no event tells; fails the test after `GUARD`, a guard and never a timing assumption.
pub(crate) fn until(what: &str, is_so: impl Fn() -> bool) {
    let deadline = Instant::now() + GUARD;
    while !is_so() {
        assert!(Instant::now() < deadline, "not within {GUARD:?}: {what}");
        std::thread::yield_now();
    }
}

/// Every event up to and including the first that `last` accepts, in order; fails the test after `GUARD`.
pub(crate) fn events_until(events: &Receiver<Event>, last: impl Fn(&Event) -> bool) -> Vec<Event> {
    let mut seen = Vec::new();
    loop {
        let event = next_event(events, |_| true);
        let done = last(&event);
        seen.push(event);
        if done {
            return seen;
        }
    }
}

/// Waits until both panels' first listings are in; they end in either order.
pub(crate) fn wait_both_ready(setup: &Setup) {
    for _ in 0..2 {
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
        );
    }
}

/// Every event until both panels were shown loading and then ready again: the end of a run that did not end
/// quietly.
pub(crate) fn until_listed_again(setup: &Setup) -> Vec<Event> {
    until_these_listed_again(setup, &[PanelId::Left, PanelId::Right])
}

/// The same of `panels` alone.
pub(crate) fn until_these_listed_again(setup: &Setup, panels: &[PanelId]) -> Vec<Event> {
    let mut loading = [false, false];
    let mut ready = [PanelId::Left, PanelId::Right].map(|panel| !panels.contains(&panel));
    let mut seen = Vec::new();
    while ready != [true, true] {
        let event = next_event(&setup.events, |_| true);
        if let Event::PanelChanged { panel, view } = &event {
            let at = usize::from(*panel == PanelId::Right);
            match view.listing {
                ListingState::Loading => loading[at] = true,
                ListingState::Ready if loading[at] => ready[at] = true,
                _ => {}
            }
        }
        seen.push(event);
    }
    seen
}

/// A command that did nothing sent no event: a harmless command's own event is the next one (commands publish in
/// order, so anything the earlier command sent would come first). The menu bar's availability follows the panels and
/// is skipped.
pub(crate) fn assert_no_event_before_the_barrier(setup: &Setup) {
    setup.engine.activate_panel(PanelId::Right).unwrap();
    let next = next_event(&setup.events, |event| !matches!(event, Event::MenuChanged { .. }));
    assert!(matches!(next, Event::ActivePanelChanged { panel: PanelId::Right }), "{next:?}");
}

/// What the `Asking` module's `ask` returned, one report per question.
pub(crate) type Asked = Result<Reply, ModuleError>;

/// The texts of the `Asking` module, every one in its English dictionary.
pub(crate) const ASKING_TEXTS: [&str; 9] = [
    "ask.form.title",
    "ask.form.confirm",
    "ask.form.name",
    "ask.form.kind",
    "ask.form.first",
    "ask.form.second",
    "ask.form.flag",
    "ask.form.password",
    "ask.result.done",
];

/// A module whose action `ask.go` asks its questions in order through `cx.ask`, reports each `ask`'s result on a
/// channel, then shows `ask.result.done` with the last answer's key; a question not answered ends the action as its
/// `ask` said.
pub(crate) struct Asking {
    descriptor: ModuleDescriptor,
    questions: Vec<Question>,
    reports: Sender<Asked>,
}

impl Asking {
    /// The module asking `questions`, and the receiver of its reports.
    pub(crate) fn new(questions: Vec<Question>) -> (Self, Receiver<Asked>) {
        let module = ModuleId::new("ask").expect("a module id");
        let go = ActionDescriptor {
            id: ActionId::new(&module, "go").expect("an action id"),
            applies: Applies::Anywhere,
            default_keys: Vec::new(),
            menu: None,
            context: Vec::new(),
        };
        let keys = ["ask.action.go.name", "ask.action.go.description"].into_iter().chain(ASKING_TEXTS);
        let entries: Vec<String> = keys.map(|key| format!("\"{key}\": \"{{answer}}\"")).collect();
        // The dictionary lives as long as the test process: `Locales` holds `&'static str`.
        let english: &'static str = Box::leak(format!("{{{}}}", entries.join(",")).into_boxed_str());
        let descriptor = ModuleDescriptor::new(module, vec![go], vec![], &ASKING_TEXTS, Locales::new(english))
            .expect("the asking module's descriptor");
        let (reports, received) = channel();
        (Self { descriptor, questions, reports }, received)
    }

    /// The action that asks.
    pub(crate) fn action() -> ActionId {
        ActionId::parse("ask.go").expect("an action id")
    }
}

/// The same error again, to report it and return it.
fn again(error: &ModuleError) -> ModuleError {
    match error {
        ModuleError::Cancelled => ModuleError::Cancelled,
        ModuleError::Failed { reason } => ModuleError::Failed { reason: reason.clone() },
        ModuleError::Source(source) => ModuleError::Source(*source),
    }
}

impl Module for Asking {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    fn run(&self, _: &ActionId, _: &Target, cx: &ModuleContext<'_>, out: &mut dyn Outcomes) -> Result<(), ModuleError> {
        let mut last = None;
        for question in &self.questions {
            match cx.ask(question.clone()) {
                Ok(reply) => {
                    let _ = self.reports.send(Ok(reply.clone()));
                    last = Some(reply.answer);
                }
                Err(error) => {
                    let _ = self.reports.send(Err(again(&error)));
                    return Err(error);
                }
            }
        }
        let text = |key: &str| Text::new(TextKey::new(key).expect("a text key"));
        let answer = TextArg::Text(format!("{last:?}"));
        out.show(ModuleView {
            title: text("ask.form.title"),
            body: ViewBody::Text { text: text("ask.result.done").with("answer", answer) },
        });
        Ok(())
    }
}

/// A module whose action `request.go` requests one operation: what it was built with makes of its target.
pub(crate) struct Requesting {
    descriptor: ModuleDescriptor,
    build: Box<dyn Fn(&Target) -> Operation + Send + Sync>,
}

impl Requesting {
    /// A delete to the Trash of the entry under the cursor (a listed entry, so the engine accepts it).
    pub(crate) fn new() -> Self {
        Self::building(|target| {
            let items = target.cursor.iter().map(|entry| entry.location.clone()).collect();
            Operation::Delete { items, mode: DeleteMode::Trash }
        })
    }

    /// The operation `build` makes.
    pub(crate) fn building(build: impl Fn(&Target) -> Operation + Send + Sync + 'static) -> Self {
        let module = ModuleId::new("request").expect("a module id");
        let go = ActionDescriptor {
            id: ActionId::new(&module, "go").expect("an action id"),
            applies: Applies::Anywhere,
            default_keys: Vec::new(),
            menu: None,
            context: Vec::new(),
        };
        let english = r#"{"request.action.go.name": "Go", "request.action.go.description": "Go"}"#;
        let descriptor = ModuleDescriptor::new(module, vec![go], vec![], &[], Locales::new(english))
            .expect("the requesting module's descriptor");
        Self { descriptor, build: Box::new(build) }
    }

    /// The action that requests it.
    pub(crate) fn action() -> ActionId {
        ActionId::parse("request.go").expect("an action id")
    }
}

impl Module for Requesting {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    fn run(
        &self,
        _: &ActionId,
        target: &Target,
        _: &ModuleContext<'_>,
        out: &mut dyn Outcomes,
    ) -> Result<(), ModuleError> {
        out.request((self.build)(target));
        Ok(())
    }
}

/// A module that owns the keymap: the presets `one` and `two` (each binds one chord to opening the settings), the
/// settings `keys.preset`, `keys.changes` (hidden) and `keys.notice` (hidden), and the action `keys.peek`.
pub(crate) struct KeyOwner {
    descriptor: ModuleDescriptor,
}

impl KeyOwner {
    /// Presets `one` (F3) and `two` (F4), both opening the settings; the action `keys.peek` with the default key F8.
    pub(crate) fn new() -> Self {
        Self::binding(["F3", "F4"], Some("F8"))
    }

    /// Presets `one` (Enter) and `two` (Tab), the action `keys.peek` without a default key: no function key bound.
    pub(crate) fn without_function_keys() -> Self {
        Self::binding(["Enter", "Tab"], None)
    }

    fn binding(presets: [&str; 2], peek_key: Option<&str>) -> Self {
        let key = |name: &str| SettingKey::new(&format!("keys.{name}")).expect("a setting key");
        let setting = |name: &str, kind, default| SettingDescriptor::new(key(name), kind, default).expect("a setting");
        let settings = vec![
            setting(
                "preset",
                SettingKind::Choice { options: vec!["one".to_owned(), "two".to_owned()] },
                SettingValue::Text("one".to_owned()),
            ),
            setting(
                "changes",
                SettingKind::Structured { shape: Shape::KeyChanges },
                SettingValue::Structured(Structured::empty()),
            )
            .hidden(),
            setting("notice", SettingKind::Toggle, SettingValue::Toggle(false)).hidden(),
        ];
        let preset = |id: &'static str, chord: &str| Preset {
            id,
            keymaps: vec![
                Keymap {
                    context: KeyContext::Panels,
                    bindings: vec![KeyBinding {
                        chord: KeyChord::new(chord, &[]).expect("a chord"),
                        command: KeyCommand::OpenSettings,
                    }],
                },
                Keymap { context: KeyContext::Viewer, bindings: default_viewer_keymap() },
            ],
        };
        let keymaps = Keymaps {
            presets: vec![preset("one", presets[0]), preset("two", presets[1])],
            reserved: vec![KeyChord::new("Space", &[Modifier::Command]).expect("a chord")],
            preset_setting: key("preset"),
            changes_setting: key("changes"),
            notice_setting: key("notice"),
        };
        let peek = ActionDescriptor {
            id: ActionId::parse("keys.peek").expect("an action id"),
            applies: Applies::Anywhere,
            default_keys: peek_key.map(|key| KeyChord::new(key, &[]).expect("a chord")).into_iter().collect(),
            menu: None,
            context: Vec::new(),
        };
        let english = r#"{
            "keys.action.peek.name": "Peek", "keys.action.peek.description": "Peek",
            "keys.preset.label": "p", "keys.preset.description": "p",
            "keys.changes.label": "c", "keys.changes.description": "c",
            "keys.notice.label": "n", "keys.notice.description": "n",
            "keys.module.name": "Keys", "keys.module.description": "Keys"
        }"#;
        let descriptor = ModuleDescriptor::new(
            ModuleId::new("keys").expect("a module id"),
            vec![peek],
            settings,
            &[],
            Locales::new(english),
        )
        .expect("the key owner's descriptor")
        .with_keymaps(keymaps)
        .expect("its provision");
        Self { descriptor }
    }
}

impl Module for KeyOwner {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    fn run(&self, _: &ActionId, _: &Target, _: &ModuleContext<'_>, _: &mut dyn Outcomes) -> Result<(), ModuleError> {
        Ok(())
    }
}

/// A module `demo` of three actions with menu and context places: `demo.peek` (an entry, File menu group 2, the
/// context of an entry and of the selection, default key F3), `demo.make` (anywhere, File menu group 1 order 0, the
/// background) and `demo.inspect` (an entry, File menu group 1 order 1, the background: greyed without a cursor).
pub(crate) struct MenuModule {
    descriptor: ModuleDescriptor,
}

/// The module of the context menu's integration tests.
pub(crate) fn menu_module() -> MenuModule {
    let module = ModuleId::new("demo").expect("a module id");
    let action = |name: &str, applies, group, order, context: Vec<ContextPlace>, keys: &[&str]| ActionDescriptor {
        id: ActionId::new(&module, name).expect("an action id"),
        applies,
        default_keys: keys.iter().map(|key| KeyChord::new(key, &[]).expect("a chord")).collect(),
        menu: Some(MenuPlace { menu: MenuId::File, group, order }),
        context,
    };
    let actions = vec![
        action("peek", Applies::Entry, 2, 0, vec![ContextPlace::Entry, ContextPlace::Selection], &["F3"]),
        action("make", Applies::Anywhere, 1, 0, vec![ContextPlace::Background], &[]),
        action("inspect", Applies::Entry, 1, 1, vec![ContextPlace::Background], &[]),
    ];
    let english = r#"{
        "demo.action.peek.name": "Peek", "demo.action.peek.description": "Peek",
        "demo.action.make.name": "Make", "demo.action.make.description": "Make",
        "demo.action.inspect.name": "Inspect", "demo.action.inspect.description": "Inspect"
    }"#;
    let descriptor = ModuleDescriptor::new(module, actions, vec![], &[], Locales::new(english))
        .expect("the menu module's descriptor");
    MenuModule { descriptor }
}

impl Module for MenuModule {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    fn run(&self, _: &ActionId, _: &Target, _: &ModuleContext<'_>, _: &mut dyn Outcomes) -> Result<(), ModuleError> {
        Ok(())
    }
}

/// The module `commands` that owns the user commands: the settings `commands.list`, `commands.buttons`,
/// `commands.trusted` (hidden structured values) and `commands.button-bar` (shown), and no action.
pub(crate) struct Commands {
    descriptor: ModuleDescriptor,
}

/// The module that owns the user commands in the integration tests.
pub(crate) fn commands_provider() -> Commands {
    let key = |name: &str| SettingKey::new(&format!("commands.{name}")).expect("a setting key");
    let structured = |name: &str, shape| {
        let kind = SettingKind::Structured { shape };
        SettingDescriptor::new(key(name), kind, SettingValue::Structured(Structured::empty()))
            .expect("a setting")
            .hidden()
    };
    let settings = vec![
        SettingDescriptor::new(key("button-bar"), SettingKind::Toggle, SettingValue::Toggle(false)).expect("a setting"),
        structured("list", Shape::UserCommands),
        structured("buttons", Shape::Buttons),
        structured("trusted", Shape::Trusted),
    ];
    let english = r#"{
        "commands.module.name": "Commands", "commands.module.description": "Your own commands",
        "commands.button-bar.label": "Show the button bar", "commands.button-bar.description": "A row of buttons",
        "commands.list.label": "User commands", "commands.list.description": "The commands you added",
        "commands.buttons.label": "Buttons", "commands.buttons.description": "The buttons of the button bar",
        "commands.trusted.label": "Trusted commands", "commands.trusted.description": "The commands you allowed"
    }"#;
    let provision = UserCommands {
        list_setting: key("list"),
        buttons_setting: key("buttons"),
        trusted_setting: key("trusted"),
        button_bar_setting: key("button-bar"),
    };
    let descriptor = ModuleDescriptor::new(
        ModuleId::new("commands").expect("a module id"),
        vec![],
        settings,
        &[],
        Locales::new(english),
    )
    .expect("the commands module's descriptor")
    .with_user_commands(provision)
    .expect("its provision");
    Commands { descriptor }
}

impl Module for Commands {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    fn run(&self, _: &ActionId, _: &Target, _: &ModuleContext<'_>, _: &mut dyn Outcomes) -> Result<(), ModuleError> {
        Ok(())
    }
}

/// The stored `commands.list` and `commands.trusted` holding `commands` and `trusted`.
pub(crate) fn stored_commands(commands: &[UserCommand], trusted: &[commander_core::Definition]) -> StoredSettings {
    let list = encode_commands(commands).expect("commands that encode");
    let trusted = encode_trusted(trusted).expect("definitions that encode");
    let values = [
        ("commands.list".to_owned(), SettingValue::Structured(list)),
        ("commands.trusted".to_owned(), SettingValue::Structured(trusted)),
    ];
    StoredSettings { values: values.into() }
}

/// A settings file holding `commands` and the `trusted` definitions.
pub(crate) fn store_with_commands(
    commands: &[UserCommand],
    trusted: &[commander_core::Definition],
) -> MemorySettingsStore {
    MemorySettingsStore::with(stored_commands(commands, trusted))
}
