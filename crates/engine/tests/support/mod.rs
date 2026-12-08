//! Helpers of the engine's integration tests, on its public API and the fakes; `src/testing.rs` holds the same
//! engine helpers for the unit tests.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use commander_core::{
    ActionDescriptor, ActionId, Applies, DeleteMode, Event, ListingState, Locales, Module, ModuleContext,
    ModuleDescriptor, ModuleError, ModuleId, ModuleView, Operation, Outcomes, PanelId, Question, Reply, Target, Text,
    TextArg, TextKey, ViewBody, Zones,
};
use commander_engine::{Engine, EngineConfig, Ports, Registry};
use commander_testing::{
    FakeClock, FakeFolderSource, FakeZones, MemorySettingsStore, Node, RecordingOperations, startup_disk,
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

/// An engine and the fakes it runs on.
pub(crate) struct Setup {
    pub(crate) engine: Engine,
    /// Subscribed before the first listings could end, so their `PanelChanged` are in it.
    pub(crate) events: Receiver<Event>,
    pub(crate) zones: Arc<FakeZones>,
    /// The settings file the engine runs on.
    pub(crate) store: Arc<MemorySettingsStore>,
}

/// The ports over `zones`, with a `FakeClock`, `RecordingOperations` and an empty `MemorySettingsStore`.
pub(crate) fn ports(zones: &Arc<FakeZones>) -> Ports {
    ports_with(zones, Arc::new(MemorySettingsStore::new()))
}

/// `ports` over the given settings store.
pub(crate) fn ports_with(zones: &Arc<FakeZones>, store: Arc<MemorySettingsStore>) -> Ports {
    ports_over(zones, store, Arc::new(RecordingOperations::new()))
}

fn ports_over(zones: &Arc<FakeZones>, store: Arc<MemorySettingsStore>, operations: Arc<RecordingOperations>) -> Ports {
    Ports { zones: Arc::clone(zones) as Arc<dyn Zones>, clock: Arc::new(FakeClock::at(0)), operations, settings: store }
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
    engine_over(FakeFolderSource::new(&root(), tree).expect("a fake tree"), modules, store, operations)
}

/// `engine_on` where listing the given folders (relative to the root) is denied.
pub(crate) fn engine_denying(tree: &[Node<'_>], denied: &[&str]) -> Setup {
    let source = FakeFolderSource::new(&root(), tree).expect("a fake tree").with_denied(denied);
    engine_over(source, Vec::new(), MemorySettingsStore::new(), Arc::new(RecordingOperations::new()))
}

fn engine_over(
    source: FakeFolderSource,
    modules: Vec<Box<dyn Module>>,
    store: MemorySettingsStore,
    operations: Arc<RecordingOperations>,
) -> Setup {
    let store = Arc::new(store);
    let (source, gate) = source.held();
    let source = Arc::new(source);
    let zones = Arc::new(FakeZones::new().with(startup_disk(&root(), "Disk"), Arc::clone(&source) as _));
    let mut registry = Registry::new().expect("a registry");
    for module in modules {
        registry.register(module).expect("a registrable module");
    }
    let ports = ports_over(&zones, Arc::clone(&store), operations);
    let engine = Engine::new(registry, ports, EngineConfig { home: home() }).expect("an engine");
    let events = engine.subscribe();
    gate.open();
    Setup { engine, events, zones, store }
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

/// A command that did nothing sent no event: a harmless command's own event is the next one (commands publish in
/// order, so anything the earlier command sent would come first).
pub(crate) fn assert_no_event_before_the_barrier(setup: &Setup) {
    setup.engine.activate_panel(PanelId::Right).unwrap();
    let next = setup.events.recv_timeout(GUARD).unwrap();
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

/// A module whose action `request.go` requests a delete to the Trash of the entry under the cursor (a listed entry,
/// so the engine accepts it), and nothing else.
pub(crate) struct Requesting {
    descriptor: ModuleDescriptor,
}

impl Requesting {
    pub(crate) fn new() -> Self {
        let module = ModuleId::new("request").expect("a module id");
        let go = ActionDescriptor {
            id: ActionId::new(&module, "go").expect("an action id"),
            applies: Applies::Anywhere,
            default_keys: Vec::new(),
        };
        let english = r#"{"request.action.go.name": "Go", "request.action.go.description": "Go"}"#;
        let descriptor = ModuleDescriptor::new(module, vec![go], vec![], &[], Locales::new(english))
            .expect("the requesting module's descriptor");
        Self { descriptor }
    }

    /// The action that requests the delete.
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
        let items = target.cursor.iter().map(|entry| entry.location.clone()).collect();
        out.request(Operation::Delete { items, mode: DeleteMode::Trash });
        Ok(())
    }
}
