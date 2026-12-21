//! Helpers of the unit tests of this crate; `tests/it/support/mod.rs` holds the same engine helpers for the
//! integration tests.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use commander_core::{
    ActionDescriptor, ActionId, Applies, Clock, Entry, EntryKind, Event, FunctionKeys, KeyChord, Keymaps, Locales,
    Location, Module, ModuleContext, ModuleDescriptor, ModuleError, ModuleId, NoZoneOperations, NullTrace, Operations,
    Order, Outcome, Outcomes, Preset, SettingDescriptor, SettingKey, SettingKind, SettingValue, SettingsSchema, Shape,
    Structured, Target, UserCommands, ZoneId, ZoneInfo, ZoneKey, ZoneKind, ZoneOperations, ZoneState, Zones,
};
use commander_testing::{
    FakeClock, FakeContent, FakeFolderSource, FakePrograms, FakeZones, FixedKeyboard, Gate, MemoryNavigation,
    MemoryRecent, MemorySelectionList, MemorySettingsStore, Node, RecordingOperations, startup_disk,
};

use crate::engine::{LIMITS, Limits};
use crate::ids::IdCounter;
use crate::keys::Keys;
use crate::panels::{Panel, Panels, SortedListing};
use crate::settings::SettingsState;
use crate::state::State;
use crate::zones::ZoneTable;
use crate::{Engine, EngineConfig, Ports, Registry};

/// How long `next_event` waits before the test fails: a guard, never a timing assumption.
const EVENT_GUARD: Duration = Duration::from_secs(10);

/// The startup disk's root in the fakes.
pub(crate) fn root() -> PathBuf {
    PathBuf::from("/disk")
}

/// The home folder both panels start in: `home` under the root.
pub(crate) fn home() -> PathBuf {
    root().join("home")
}

/// The Applications folder: `Applications` under the root.
pub(crate) fn applications() -> PathBuf {
    root().join("Applications")
}

/// The folder both panels of `listed_state` show, below the zone's root.
pub(crate) fn listed_folder() -> Location {
    Location { zone: ZoneId::new(1), path: "/root/a".into() }
}

/// A state with no engine, both panels listing `listed_folder` by name: `..`, the folders `docs` and `pics`, `a.jpg`
/// (2), `b.jpg` (3) and `c.jpg` (1).
pub(crate) fn listed_state() -> State {
    let panel = || {
        let entries = vec![
            Entry::new("a.jpg", EntryKind::File, 2),
            Entry::new("b.jpg", EntryKind::File, 3),
            Entry::new("c.jpg", EntryKind::File, 1),
            Entry::new("docs", EntryKind::Folder, 0),
            Entry::new("pics", EntryKind::Folder, 0),
        ];
        let mut panel = Panel::loading(listed_folder(), "/root".into());
        let listing = SortedListing::new(entries, Order::default());
        panel.listed(listing, &mut IdCounter::new(), None).expect("a listed panel");
        panel
    };
    let schema = SettingsSchema::new(&[]).expect("the core's settings");
    State::new(
        ZoneTable::default(),
        IdCounter::new(),
        Panels::new(panel(), panel()),
        "/Users/me".into(),
        SettingsState::load(&schema, &MemorySettingsStore::new()),
        Keys::default(),
        FunctionKeys::Standard,
    )
}

/// Every event queued in `state` since the last call, taken as one batch.
pub(crate) fn queued(state: &mut State) -> Vec<Event> {
    let events = state.take_outbox().unwrap_or_default();
    assert_eq!(state.next_outbox(), None);
    events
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
}

/// An engine over `FakeZones` with one startup disk at `root()` holding `tree` (paths relative to the root),
/// a `FakeClock`, `RecordingOperations` and `modules` registered.
pub(crate) fn engine_on(tree: &[Node<'_>], modules: Vec<Box<dyn Module>>) -> Setup {
    build(tree, modules, LIMITS, Arc::new(FakeClock::at(0)), Arc::new(RecordingOperations::new()))
}

/// `engine_on` over the given settings store.
pub(crate) fn engine_with_settings(
    tree: &[Node<'_>],
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
) -> Setup {
    let clock = Arc::new(FakeClock::at(0));
    assemble(tree_source(tree), modules, LIMITS, clock, recording(), Arc::new(store), None)
}

/// `engine_on` over the given clock and operations port.
pub(crate) fn engine_with_ports(
    tree: &[Node<'_>],
    modules: Vec<Box<dyn Module>>,
    clock: Arc<dyn Clock>,
    operations: Arc<dyn Operations>,
) -> Setup {
    build(tree, modules, LIMITS, clock, operations)
}

/// `engine_on` with no modules and another limit on how long `shutdown` waits.
pub(crate) fn engine_with_shutdown_limit(tree: &[Node<'_>], limit: Duration) -> Setup {
    engine_with_limits(tree, Vec::new(), Limits { shutdown: limit, ..LIMITS })
}

/// `engine_on` with other limits on how long the engine waits for its threads.
pub(crate) fn engine_with_limits(tree: &[Node<'_>], modules: Vec<Box<dyn Module>>, limits: Limits) -> Setup {
    build(tree, modules, limits, Arc::new(FakeClock::at(0)), Arc::new(RecordingOperations::new()))
}

/// `engine_on` with no modules whose list files are read from `content`.
pub(crate) fn engine_over_content(tree: &[Node<'_>], content: Arc<FakeContent>) -> Setup {
    let (clock, store) = (Arc::new(FakeClock::at(0)), Arc::new(MemorySettingsStore::new()));
    assemble(tree_source(tree), Vec::new(), LIMITS, clock, recording(), store, Some(content))
}

/// `engine_on` with no modules over `source`, the startup disk's source (built at `root()`).
pub(crate) fn engine_over_source(source: FakeFolderSource) -> Setup {
    let (clock, store) = (Arc::new(FakeClock::at(0)), Arc::new(MemorySettingsStore::new()));
    assemble(source, Vec::new(), LIMITS, clock, recording(), store, None)
}

/// `engine_on` whose operations on the disk run on `on_disk` and those that touch another zone on `on_zones`.
pub(crate) fn engine_with_both_ports(
    tree: &[Node<'_>],
    modules: Vec<Box<dyn Module>>,
    on_disk: Arc<dyn Operations>,
    on_zones: Arc<dyn ZoneOperations>,
) -> Setup {
    let (clock, store) = (Arc::new(FakeClock::at(0)), Arc::new(MemorySettingsStore::new()));
    assemble(tree_source(tree), modules, LIMITS, clock, (on_disk, on_zones), store, None)
}

/// A zone named by its key, its root at `root`.
pub(crate) fn zone_info(key: &str, kind: ZoneKind, root: PathBuf) -> ZoneInfo {
    ZoneInfo {
        key: ZoneKey::new(key),
        kind,
        name: key.to_owned(),
        root,
        space: None,
        state: ZoneState::Ready,
        parts: None,
        epoch: 0,
        volume: None,
    }
}

/// The port of the operations on the disk and that of the others.
type OperationPorts = (Arc<dyn Operations>, Arc<dyn ZoneOperations>);

/// `RecordingOperations` on the disk, every run elsewhere refused.
fn recording() -> OperationPorts {
    (Arc::new(RecordingOperations::new()), Arc::new(NoZoneOperations))
}

fn build(
    tree: &[Node<'_>],
    modules: Vec<Box<dyn Module>>,
    limits: Limits,
    clock: Arc<dyn Clock>,
    operations: Arc<dyn Operations>,
) -> Setup {
    let ports = (operations, Arc::new(NoZoneOperations) as _);
    assemble(tree_source(tree), modules, limits, clock, ports, Arc::new(MemorySettingsStore::new()), None)
}

fn tree_source(tree: &[Node<'_>]) -> FakeFolderSource {
    FakeFolderSource::new(&root(), tree).expect("a fake tree")
}

fn assemble(
    source: FakeFolderSource,
    modules: Vec<Box<dyn Module>>,
    limits: Limits,
    clock: Arc<dyn Clock>,
    (operations, zone_operations): OperationPorts,
    store: Arc<MemorySettingsStore>,
    content: Option<Arc<FakeContent>>,
) -> Setup {
    let (source, gate) = source.held();
    let source = Arc::new(source);
    let zones = Arc::new(FakeZones::new().with(startup_disk(&root(), "Disk"), Arc::clone(&source) as _));
    let shared = Arc::clone(&zones) as Arc<dyn Zones>;
    let operations = (operations, zone_operations);
    let ports = ports_over(shared, clock, operations, Arc::clone(&store), content.unwrap_or_default());
    let mut registry = Registry::new().expect("a registry");
    for module in modules {
        registry.register(module).expect("a registrable test module");
    }
    let engine =
        Engine::with_limits(registry, ports, EngineConfig { home: home(), applications: applications() }, limits)
            .expect("an engine");
    let events = engine.subscribe();
    gate.open();
    Setup { engine, events, zones, source, store }
}

/// An engine with no modules over `zones`, whose startup disk is at `root()`, and its events from its start on (the
/// first listings' may be lost).
pub(crate) fn engine_over_zones(zones: Arc<dyn Zones>, limit: Duration) -> (Engine, Receiver<Event>) {
    let (clock, store) = (Arc::new(FakeClock::at(0)), Arc::new(MemorySettingsStore::new()));
    let ports = ports_over(zones, clock, recording(), store, Arc::default());
    let registry = Registry::new().expect("a registry");
    let limits = Limits { shutdown: limit, ..LIMITS };
    let engine =
        Engine::with_limits(registry, ports, EngineConfig { home: home(), applications: applications() }, limits)
            .expect("an engine");
    let events = engine.subscribe();
    (engine, events)
}

fn ports_over(
    zones: Arc<dyn Zones>,
    clock: Arc<dyn Clock>,
    (operations, zone_operations): OperationPorts,
    store: Arc<MemorySettingsStore>,
    content: Arc<FakeContent>,
) -> Ports {
    Ports {
        zones,
        clock,
        operations,
        zone_operations,
        settings: store,
        programs: Arc::new(FakePrograms::new()),
        selection_list: Arc::new(MemorySelectionList::new()),
        keyboard: Arc::new(FixedKeyboard::new(FunctionKeys::Standard)),
        recent: Arc::new(MemoryRecent::new()),
        navigation: Arc::new(MemoryNavigation::new()),
        content,
        journal: Arc::new(NullTrace),
    }
}

/// Waits for the first event that `wanted` accepts, skipping the others; fails the test after 10 s.
pub(crate) fn next_event(events: &Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event {
    let deadline = Instant::now() + EVENT_GUARD;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let event = events.recv_timeout(left).expect("the awaited event within the guard");
        if wanted(&event) {
            return event;
        }
    }
}

type Run =
    Box<dyn Fn(&ActionId, &Target, &ModuleContext<'_>, &mut dyn Outcomes) -> Result<(), ModuleError> + Send + Sync>;

/// A module a test builds from a descriptor and a closure run for every action.
pub(crate) struct TestModule {
    descriptor: ModuleDescriptor,
    run: Run,
}

impl TestModule {
    /// A module whose actions all succeed and produce nothing.
    pub(crate) fn new(descriptor: ModuleDescriptor) -> Self {
        Self::scripted(descriptor, Vec::new())
    }

    /// A module that answers every action with `run`.
    pub(crate) fn with_run(
        descriptor: ModuleDescriptor,
        run: impl Fn(&ActionId, &Target, &ModuleContext<'_>, &mut dyn Outcomes) -> Result<(), ModuleError>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self { descriptor, run: Box::new(run) }
    }

    /// A module whose every run produces `outcomes`, in order.
    pub(crate) fn scripted(descriptor: ModuleDescriptor, outcomes: Vec<Outcome>) -> Self {
        Self::with_run(descriptor, move |_, _, _, out| {
            for outcome in outcomes.clone() {
                match outcome {
                    Outcome::Show(view) => out.show(view),
                    Outcome::Request(operation) => out.request(operation),
                    Outcome::Navigate { panel, to } => out.navigate(panel, to),
                }
            }
            Ok(())
        })
    }

    /// A module whose every run waits for the returned gate, or for the run's cancel, and then succeeds.
    pub(crate) fn held(descriptor: ModuleDescriptor) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        let held = Arc::clone(&gate);
        let module = Self::with_run(descriptor, move |_, _, cx, _| {
            held.wait_or_cancel(cx.cancel);
            Ok(())
        });
        (module, gate)
    }

    /// A module whose every run panics (unwinds without the panic hook's report).
    pub(crate) fn panicking(descriptor: ModuleDescriptor) -> Self {
        Self::with_run(descriptor, |_, _, _, _| std::panic::resume_unwind(Box::new("a module fails")))
    }
}

impl Module for TestModule {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    fn run(
        &self,
        action: &ActionId,
        target: &Target,
        cx: &ModuleContext<'_>,
        out: &mut dyn Outcomes,
    ) -> Result<(), ModuleError> {
        (self.run)(action, target, cx, out)
    }
}

/// A descriptor of module `id` with the given actions (`<module>.<name>`, default key) and a complete English
/// dictionary.
pub(crate) fn descriptor(id: &str, actions: &[(&str, Option<&str>)]) -> ModuleDescriptor {
    let module = ModuleId::new(id).expect("a test module id");
    let declared: Vec<ActionDescriptor> = actions
        .iter()
        .map(|(action, key)| ActionDescriptor {
            id: ActionId::parse(action).expect("a test action id"),
            applies: Applies::Anywhere,
            default_keys: key.map(|key| KeyChord::new(key, &[]).expect("a test key")).into_iter().collect(),
            menu: None,
            context: Vec::new(),
        })
        .collect();
    let entries: Vec<String> = declared
        .iter()
        .flat_map(|action| {
            ["name", "description"].map(|part| format!("\"{id}.action.{}.{part}\": \"text\"", action.id.name()))
        })
        .collect();
    let json = format!("{{{}}}", entries.join(","));
    // The dictionary lives as long as the test process: `Locales` holds `&'static str`.
    let english: &'static str = Box::leak(json.into_boxed_str());
    ModuleDescriptor::new(module, declared, vec![], &[], Locales::new(english)).expect("a test descriptor")
}

/// `descriptor` with another English dictionary.
pub(crate) fn with_english(descriptor: &ModuleDescriptor, english: &'static str) -> ModuleDescriptor {
    ModuleDescriptor::new(
        descriptor.id().clone(),
        descriptor.actions().to_vec(),
        descriptor.settings().to_vec(),
        &[],
        Locales::new(english),
    )
    .expect("a test descriptor")
}

/// `descriptor` with every action bound to `keys`, in order.
pub(crate) fn with_keys(descriptor: &ModuleDescriptor, keys: &[&str]) -> ModuleDescriptor {
    let chords: Vec<KeyChord> = keys.iter().map(|key| KeyChord::new(key, &[]).expect("a test key")).collect();
    let actions =
        descriptor.actions().iter().map(|action| ActionDescriptor { default_keys: chords.clone(), ..action.clone() });
    ModuleDescriptor::new(
        descriptor.id().clone(),
        actions.collect(),
        descriptor.settings().to_vec(),
        &[],
        descriptor.locales().clone(),
    )
    .expect("a test descriptor")
}

/// `descriptor` with every action applying `applies`.
pub(crate) fn applying(descriptor: &ModuleDescriptor, applies: Applies) -> ModuleDescriptor {
    let actions = descriptor.actions().iter().map(|action| ActionDescriptor { applies, ..action.clone() }).collect();
    ModuleDescriptor::new(
        descriptor.id().clone(),
        actions,
        descriptor.settings().to_vec(),
        &[],
        descriptor.locales().clone(),
    )
    .expect("a test descriptor")
}

/// A descriptor of module `id` that owns the keymap: the settings `<id>.preset` (a choice of `presets`, the first by
/// default), `<id>.changes` (hidden) and `<id>.notice` (hidden toggle), and no action.
pub(crate) fn keymap_provider(id: &str, presets: Vec<Preset>) -> ModuleDescriptor {
    let key = |name: &str| SettingKey::new(&format!("{id}.{name}")).expect("a test setting key");
    let options = presets.iter().map(|preset| preset.id.to_owned()).collect::<Vec<_>>();
    let first = options.first().cloned().unwrap_or_default();
    let setting = |name: &str, kind, default| SettingDescriptor::new(key(name), kind, default).expect("a setting");
    let settings = vec![
        setting("preset", SettingKind::Choice { options }, SettingValue::Text(first)),
        setting(
            "changes",
            SettingKind::Structured { shape: Shape::KeyChanges },
            SettingValue::Structured(Structured::empty()),
        )
        .hidden(),
        setting("notice", SettingKind::Toggle, SettingValue::Toggle(false)).hidden(),
    ];
    let keymaps = Keymaps {
        presets,
        reserved: Vec::new(),
        preset_setting: key("preset"),
        changes_setting: key("changes"),
        notice_setting: key("notice"),
    };
    let entries: Vec<String> = ["preset", "changes", "notice"]
        .iter()
        .flat_map(|name| ["label", "description"].map(|part| format!("\"{id}.{name}.{part}\": \"text\"")))
        .chain(["name", "description"].map(|part| format!("\"{id}.module.{part}\": \"text\"")))
        .collect();
    // The dictionary lives as long as the test process: `Locales` holds `&'static str`.
    let english: &'static str = Box::leak(format!("{{{}}}", entries.join(",")).into_boxed_str());
    ModuleDescriptor::new(ModuleId::new(id).expect("a test module id"), vec![], settings, &[], Locales::new(english))
        .expect("a test descriptor")
        .with_keymaps(keymaps)
        .expect("a test provision")
}

/// A descriptor of module `id` that owns the user commands: the settings `<id>.list`, `<id>.buttons`,
/// `<id>.trusted` (hidden structured values) and `<id>.button-bar` (a shown toggle), and no action.
pub(crate) fn commands_provider(id: &str) -> ModuleDescriptor {
    let key = |name: &str| SettingKey::new(&format!("{id}.{name}")).expect("a test setting key");
    let structured = |name: &str, shape| {
        let kind = SettingKind::Structured { shape };
        SettingDescriptor::new(key(name), kind, SettingValue::Structured(Structured::empty()))
            .expect("a setting")
            .hidden()
    };
    let settings = vec![
        structured("list", Shape::UserCommands),
        structured("buttons", Shape::Buttons),
        structured("trusted", Shape::Trusted),
        SettingDescriptor::new(key("button-bar"), SettingKind::Toggle, SettingValue::Toggle(false)).expect("a setting"),
    ];
    let entries: Vec<String> = ["list", "buttons", "trusted", "button-bar"]
        .iter()
        .flat_map(|name| ["label", "description"].map(|part| format!("\"{id}.{name}.{part}\": \"text\"")))
        .chain(["name", "description"].map(|part| format!("\"{id}.module.{part}\": \"text\"")))
        .collect();
    // The dictionary lives as long as the test process: `Locales` holds `&'static str`.
    let english: &'static str = Box::leak(format!("{{{}}}", entries.join(",")).into_boxed_str());
    let commands = UserCommands {
        list_setting: key("list"),
        buttons_setting: key("buttons"),
        trusted_setting: key("trusted"),
        button_bar_setting: key("button-bar"),
    };
    ModuleDescriptor::new(ModuleId::new(id).expect("a test module id"), vec![], settings, &[], Locales::new(english))
        .expect("a test descriptor")
        .with_user_commands(commands)
        .expect("a test provision")
}
