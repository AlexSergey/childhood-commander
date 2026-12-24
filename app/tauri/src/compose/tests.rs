use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AgentPlace, AnswerKey, CancelToken, CopyOptions, CursorMove, DeleteMode, Destination, Event, FieldAnswer,
    FieldValue, ListingState, Location, Operation, OperationError, OperationProgress, OperationReport, PanelId,
    Question, Questions, Reply, SANDBOX_MARKER, SandboxMarker, Snapshot, Timestamp, Unanswered, VIEWER_LINK_FAILED,
    ViewerBody, ViewerRequest, ViewerView, ZoneId, ZoneKey, name_field,
};
use commander_operations::{DiskRule, SandboxRoot, ZoneRule};
use commander_testing::{
    FakeDesktop, FakeDisks, FakeUsbBus, FixtureTree, Node, ScriptedQuestions, ScriptedReply, tree_report,
};

use super::{
    Composition, Host, HostDisks, Mode, Places, Usb, compose_choice, disk_rule, disk_rule_of, test_host, zone_rule,
};
use crate::mode::Choice;
use crate::test_support::GUARD;

/// One fixture tree per test: a sandbox with its marker, a folder outside it and a disk.
struct Fixture {
    _tree: FixtureTree,
    root: PathBuf,
}

fn fixture() -> Fixture {
    let tree = FixtureTree::build(&[
        Node::File("sandbox/home/a.txt", 0),
        Node::Folder("sandbox/home/b"),
        Node::File("outside/b.txt", 1),
        Node::File("disk/a.txt", 1),
        Node::Folder("disk/b"),
    ])
    .unwrap();
    let root = fs::canonicalize(tree.root()).unwrap();
    let marker = SandboxMarker::new(Timestamp::from_secs(1_700_000_000), ["panels".to_owned()]).unwrap().render();
    fs::write(root.join("sandbox").join(SANDBOX_MARKER), marker).unwrap();
    fs::write(root.join("sandbox/home/a.txt"), "abc").unwrap();
    Fixture { _tree: tree, root }
}

impl Fixture {
    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    /// The places of a start over the tree.
    fn places(&self, dev_runs: Option<PathBuf>) -> Places {
        Places { data_folder: self.path("data"), home: self.path("disk"), dev_runs }
    }

    /// The host whose startup disk is the tree, so no test reads `/` or lists the Mac's disks.
    fn host(&self) -> Host {
        test_host(&self.root)
    }

    fn compose(&self, choice: Choice, dev_runs: Option<PathBuf>) -> Composition {
        compose_choice(choice, self.places(dev_runs), self.host()).unwrap()
    }

    fn sandbox(&self) -> Composition {
        self.compose(Choice::Sandbox(self.path("sandbox")), None)
    }
}

fn at(path: PathBuf) -> Location {
    Location { zone: ZoneId::new(1), path }
}

fn make_folder(parent: PathBuf) -> Operation {
    Operation::MakeFolder { parent: at(parent), name: "New folder".to_owned() }
}

fn copy_into(item: PathBuf, folder: PathBuf) -> Operation {
    Operation::Copy { items: vec![at(item)], to: Destination::Into(at(folder)), options: CopyOptions::default() }
}

/// The name question's answer: `name` confirmed.
fn named(name: &str) -> ScriptedReply {
    let values = vec![FieldAnswer { field: name_field(), value: FieldValue::Text(name.to_owned()) }];
    ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
}

fn run(
    composition: &Composition,
    operation: &Operation,
    questions: &dyn Questions,
) -> Result<OperationReport, OperationError> {
    let mut progress: Vec<OperationProgress> = Vec::new();
    composition.operations.run(operation, &CancelToken::new(), &mut progress, questions)
}

/// No answer at all: a run that asks is cancelled.
fn unanswered() -> ScriptedQuestions {
    ScriptedQuestions::new(Vec::new())
}

/// Damages the sandbox's marker when asked, then answers as `then` does: the act after the question meets the damage.
struct DamagingQuestions {
    marker: PathBuf,
    then: ScriptedQuestions,
}

impl Questions for DamagingQuestions {
    fn ask(&self, question: Question) -> Result<Reply, Unanswered> {
        fs::write(&self.marker, "broken").unwrap();
        self.then.ask(question)
    }
}

/// The key of the refusal's reason; `None` when the run was not refused.
fn refusal_key(result: Result<OperationReport, OperationError>) -> Option<String> {
    match result {
        Err(OperationError::Refused { reason }) => Some(reason.key().as_str().to_owned()),
        _ => None,
    }
}

/// The key of a phone's storage, as `commander-mtp` makes it.
const PHONE: &str = "phone:0123456789abcdef:00010001";

/// A bus in memory that the app takes for the Mac's own.
fn real() -> Usb {
    Usb::Real(Arc::new(FakeUsbBus::new()))
}

fn simulated() -> Usb {
    Usb::Simulated(Arc::new(FakeUsbBus::new()))
}

/// Whether `rule` lets the zone of this key be changed.
fn may_change(rule: &ZoneRule, key: &str) -> bool {
    match rule {
        ZoneRule::ReadOnly => false,
        ZoneRule::Only(named) => named(&ZoneKey::new(key)),
        #[cfg(not(debug_assertions))]
        ZoneRule::All => true,
    }
}

fn report(folder: &Path) -> String {
    tree_report(folder).unwrap()
}

/// The snapshot once both panels have listed their folder.
fn ready_snapshot(composition: &Composition) -> Snapshot {
    let events = composition.engine.subscribe();
    loop {
        let snapshot = composition.engine.hello(&["en".to_owned()]).unwrap();
        if snapshot.left.listing == ListingState::Ready && snapshot.right.listing == ListingState::Ready {
            return snapshot;
        }
        events.recv_timeout(GUARD).unwrap();
    }
}

mod negative {
    use commander_engine::EngineError;
    use commander_operations::SandboxError;

    use super::*;
    use crate::compose::ComposeError;

    #[test]
    fn a_dry_run_is_a_real_disk_for_an_agent() {
        let fixture = fixture();

        let dry_run = fixture.compose(Choice::DryRun, None);

        assert_eq!(dry_run.agent_place, AgentPlace::RealDisk);
    }

    /// The question of `link` answered with Open in the window of `composition`; what the window then says.
    fn opened_by_the_user(composition: &Composition) -> Option<String> {
        let engine = &composition.engine;
        let events = engine.subscribe();
        let snapshot = ready_snapshot(composition);
        let entry = snapshot.left.rows.entries.iter().find(|entry| entry.name == "link.md").unwrap().id;
        engine.move_cursor(PanelId::Left, CursorMove::To { entry }).unwrap();
        engine.viewer(ViewerRequest::Open { panel: PanelId::Left }).unwrap();
        let shown = |is_awaited: fn(&ViewerView) -> bool| loop {
            if let Event::ViewerChanged { viewer: Some(view) } = events.recv_timeout(GUARD).unwrap()
                && is_awaited(&view)
            {
                return view;
            }
        };
        let viewer = shown(|view| matches!(view.body, ViewerBody::Markdown { .. })).viewer;
        engine.viewer(ViewerRequest::Follow { viewer, link: 0 }).unwrap();
        let question = engine.snapshot().unwrap().question.unwrap();
        engine.answer_question(question.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
        shown(|view| view.said.is_some()).said.map(|said| said.key().as_str().to_owned())
    }

    /// Opens a web link in the app composed by `choice` on `home`: nothing reaches the desktop.
    fn opens_no_address(fixture: &Fixture, choice: Choice, home: &str) {
        fs::write(fixture.path(home).join("link.md"), "[a](https://ok.example)").unwrap();
        let desktop = Arc::new(FakeDesktop::new());
        let host = Host { desktop: Arc::clone(&desktop) as _, ..fixture.host() };
        let composition = compose_choice(choice, fixture.places(None), host).unwrap();

        assert_eq!(opened_by_the_user(&composition), Some(VIEWER_LINK_FAILED.as_str().to_owned()));
        assert_eq!(desktop.opened(), Vec::<String>::new());
    }

    #[test]
    fn a_sandbox_opens_no_address() {
        let fixture = fixture();
        opens_no_address(&fixture, Choice::Sandbox(fixture.path("sandbox")), "sandbox/home");
    }

    #[test]
    fn a_dry_run_opens_no_address() {
        let fixture = fixture();
        opens_no_address(&fixture, Choice::DryRun, "disk");
    }

    #[test]
    fn a_folder_without_a_marker_is_not_composed_as_a_sandbox() {
        let fixture = fixture();

        let result = compose_choice(Choice::Sandbox(fixture.path("disk")), fixture.places(None), fixture.host());

        assert!(matches!(result, Err(ComposeError::Sandbox(SandboxError::NoMarker { .. }))));
        assert!(!fixture.path("data").exists());
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_release_choice_is_refused_by_a_debug_build() {
        let fixture = fixture();

        let result = compose_choice(Choice::Release, fixture.places(None), fixture.host());

        assert!(matches!(result, Err(ComposeError::ReleaseInDebug)));
    }

    /// The test of plan 023 that may never go: a development build only reads a phone that is plugged into the Mac.
    #[test]
    fn a_development_build_never_changes_a_real_phone() {
        let fixture = fixture();
        let sandbox = || Mode::Sandbox { root: SandboxRoot::open(&fixture.path("sandbox")).unwrap() };
        let dry_run = || Mode::DryRun { log: None };

        for (mode, usb) in [(sandbox(), real()), (dry_run(), real()), (dry_run(), simulated())] {
            let rule = zone_rule(&mode, &usb);

            assert!(matches!(rule, ZoneRule::ReadOnly), "{mode:?} {usb:?}: {rule:?}");
            assert!(!may_change(&rule, PHONE), "{mode:?} {usb:?}");
        }
    }

    /// A development build ejects, unmounts and mounts none of the Mac's disks but its disk images.
    #[test]
    fn a_debug_build_never_acts_on_a_real_stick() {
        let fixture = fixture();
        let sandbox = Mode::Sandbox { root: SandboxRoot::open(&fixture.path("sandbox")).unwrap() };
        let dry_run = Mode::DryRun { log: None };

        assert_eq!(disk_rule_of(&sandbox, true), DiskRule::ImagesOnly);
        assert_eq!(disk_rule_of(&dry_run, true), DiskRule::Nothing);
    }

    #[test]
    fn a_key_that_is_no_phones_is_never_changed() {
        let fixture = fixture();
        let mode = Mode::Sandbox { root: SandboxRoot::open(&fixture.path("sandbox")).unwrap() };
        let rule = zone_rule(&mode, &simulated());

        for key in ["", "/", "/Volumes/phone:1", "phone", "Phone:1", "server:phone:1"] {
            assert!(!may_change(&rule, key), "{key}");
        }
    }

    #[test]
    fn without_a_startup_disk_the_app_does_not_start() {
        let fixture = fixture();
        let disks = HostDisks::Simulated(Arc::new(FakeDisks::new()));
        let host = Host { disks, ..fixture.host() };

        let result = compose_choice(Choice::DryRun, fixture.places(None), host);

        assert!(matches!(result, Err(ComposeError::Engine(EngineError::NoStartupDisk))), "{result:?}");
    }

    #[test]
    fn a_closed_output_stops_nothing() {
        struct Closed;

        impl std::io::Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
        }

        crate::compose::write_warning(&mut Closed, "a warning");
    }

    #[test]
    fn the_dry_run_composition_refuses_to_act_and_logs() {
        let fixture = fixture();
        let composition = fixture.compose(Choice::DryRun, Some(fixture.path("runs")));
        let before = report(&fixture.path("disk"));
        let questions = ScriptedQuestions::new(vec![named("new")]);

        let result = run(&composition, &make_folder(fixture.path("disk")), &questions).unwrap();

        assert!(result.dry_run);
        assert_eq!(result.items_done, 0);
        assert_eq!(questions.questions(), []);
        assert_eq!(report(&fixture.path("disk")), before);
        let logs: Vec<PathBuf> =
            fs::read_dir(fixture.path("runs")).unwrap().map(|entry| entry.unwrap().path()).collect();
        assert_eq!(logs, [fixture.path(&format!("runs/run-1700000000-{}.jsonl", std::process::id()))]);
        let text = fs::read_to_string(&logs[0]).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with(r#"{"seq":1,"operation":"make-folder""#), "{}", lines[0]);
    }

    #[test]
    fn the_dry_run_logs_a_new_file_and_a_rename() {
        let fixture = fixture();
        let composition = fixture.compose(Choice::DryRun, Some(fixture.path("runs")));
        let before = report(&fixture.path("disk"));
        let new_file = Operation::MakeFile { parent: at(fixture.path("disk")), name: "New file".to_owned() };
        let rename = Operation::Move {
            items: vec![at(fixture.path("disk/a.txt"))],
            to: Destination::As { folder: at(fixture.path("disk")), name: "c.txt".into() },
            options: CopyOptions::default(),
        };

        let first = run(&composition, &new_file, &unanswered()).unwrap();
        let second = run(&composition, &rename, &unanswered()).unwrap();

        assert!(first.dry_run && second.dry_run);
        let log = fixture.path(&format!("runs/run-1700000000-{}.jsonl", std::process::id()));
        let text = fs::read_to_string(&log).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with(r#"{"seq":1,"operation":"make-file""#), "{}", lines[0]);
        assert!(lines[1].starts_with(r#"{"seq":2,"operation":"rename""#), "{}", lines[1]);
        assert_eq!(report(&fixture.path("disk")), before);
    }

    #[test]
    fn a_dry_run_log_that_cannot_be_made_does_not_stop_the_start() {
        let fixture = fixture();
        let composition = fixture.compose(Choice::DryRun, Some(fixture.path("disk/a.txt")));
        // The engine's own session file is written before the tree is looked at.
        composition.engine.shutdown();
        let before = report(&fixture.root);

        let result = run(&composition, &make_folder(fixture.path("disk")), &unanswered()).unwrap();

        assert!(result.dry_run);
        assert_eq!(report(&fixture.root), before);
    }

    #[test]
    fn the_sandbox_composition_refuses_a_path_outside() {
        let fixture = fixture();
        let composition = fixture.sandbox();
        let before = report(&fixture.path("outside"));

        let result = run(&composition, &make_folder(fixture.path("outside")), &unanswered());

        assert_eq!(refusal_key(result).as_deref(), Some("core.operation.refused.outside-sandbox"));
        assert_eq!(report(&fixture.path("outside")), before);
    }

    #[test]
    fn a_damaged_marker_refuses_every_act_after() {
        let fixture = fixture();
        let composition = fixture.sandbox();
        let marker = fixture.path("sandbox").join(SANDBOX_MARKER);
        let damaging = DamagingQuestions { marker, then: ScriptedQuestions::new(vec![named("left")]) };

        let first = run(&composition, &make_folder(fixture.path("sandbox/home")), &damaging);
        let second = run(&composition, &make_folder(fixture.path("sandbox/home")), &unanswered());

        assert_eq!(damaging.then.questions().len(), 1);
        assert_eq!(refusal_key(first).as_deref(), Some("core.operation.refused.sandbox-marker"));
        assert_eq!(refusal_key(second).as_deref(), Some("core.operation.refused.sandbox-marker"));
        assert!(!fixture.path("sandbox/home/left").exists());
    }

    #[test]
    fn cancel_on_the_question_changes_nothing_in_the_sandbox() {
        let fixture = fixture();
        let composition = fixture.sandbox();
        // The engine's own session file is written before the tree is looked at.
        composition.engine.shutdown();
        let before = report(&fixture.path("sandbox"));
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Cancel)]);

        let result = run(
            &composition,
            &copy_into(fixture.path("sandbox/home/a.txt"), fixture.path("sandbox/home/b")),
            &questions,
        );

        assert_eq!(result, Err(OperationError::Cancelled { report: Box::default() }));
        assert_eq!(questions.questions().len(), 1);
        assert_eq!(report(&fixture.path("sandbox")), before);
    }

    #[test]
    fn the_release_keymap_drops_no_binding() {
        use commander_core::{KeyContext, merge_keymap};
        use commander_engine::Registry;

        let mut registry = Registry::new().unwrap();
        registry.register(Box::new(commander_module_hotkeys::HotkeysModule::new().unwrap())).unwrap();
        registry.register(Box::new(commander_module_file_operations::FileOperationsModule::new().unwrap())).unwrap();
        let (_, keymaps) = registry.keymaps().unwrap();

        for preset in &keymaps.presets {
            let base = preset.bindings(KeyContext::Panels);
            let merged = merge_keymap(base, &[], &registry.default_keys(), &|command| {
                registry.knows(command, KeyContext::Panels)
            });

            assert_eq!(merged.dropped, [], "{}", preset.id);
            assert_eq!(merged.bindings, base, "{} loses or gains a binding", preset.id);
        }
    }
}

mod positive {
    use commander_core::{BuildMode, LOCALE_SETTING, SettingUpdate, SettingValue};

    use super::*;

    #[test]
    fn the_rule_of_the_disks_follows_the_mode() {
        let fixture = fixture();
        let sandbox = Mode::Sandbox { root: SandboxRoot::open(&fixture.path("sandbox")).unwrap() };
        let dry_run = Mode::DryRun { log: None };
        let simulated = HostDisks::Simulated(Arc::new(FakeDisks::new()));

        assert_eq!(disk_rule(&sandbox, &simulated), DiskRule::Simulated);
        assert_eq!(disk_rule(&dry_run, &simulated), DiskRule::Nothing);
        #[cfg(not(debug_assertions))]
        {
            assert_eq!(disk_rule_of(&Mode::Release, true), DiskRule::All);
            assert_eq!(disk_rule_of(&Mode::Release, false), DiskRule::Simulated);
        }
    }

    #[test]
    fn the_systems_quit_is_an_end_though_it_tells_exit_alone() {
        use tauri::RunEvent;

        use crate::compose::tells_the_end;

        assert!(tells_the_end(&RunEvent::Exit));
        assert!(!tells_the_end(&RunEvent::Ready));
    }

    #[test]
    fn the_sandbox_composition_starts_both_panels_in_its_home() {
        let fixture = fixture();
        let composition = fixture.sandbox();

        let snapshot = ready_snapshot(&composition);

        assert_eq!(snapshot.left.folder.segments, ["sandbox", "home"]);
        assert_eq!(snapshot.right.folder.segments, ["sandbox", "home"]);
    }

    #[test]
    fn a_simulated_volume_is_a_zone() {
        use commander_core::{VolumeKind, ZoneKind};
        use commander_testing::{disk, startup_volume};

        let fixture = fixture();
        let disks = FakeDisks::new()
            .with(disk(&fixture.path("outside"), "USB", VolumeKind::Removable))
            .with(startup_volume(&fixture.root, "Disk"));
        let host = Host { disks: HostDisks::Simulated(Arc::new(disks)), ..fixture.host() };
        let composition = compose_choice(Choice::DryRun, fixture.places(None), host).unwrap();

        let zones = ready_snapshot(&composition).zones;

        let listed: Vec<_> = zones.iter().map(|zone| (zone.kind, zone.name.as_str())).collect();
        assert_eq!(listed, [(ZoneKind::StartupDisk, "Disk"), (ZoneKind::Volume, "USB")]);
    }

    #[test]
    fn the_simulated_disks_have_nothing_to_close() {
        let fixture = fixture();

        assert_eq!(format!("{:?}", fixture.host().disks), "Simulated");
        assert!(fixture.sandbox().disks.is_none());
    }

    #[test]
    fn disks_that_are_not_heard_are_one_line() {
        use crate::compose::{disks_unheard, write_warning};

        let mut out = Vec::new();

        write_warning(&mut out, &disks_unheard(&std::io::Error::other("no session")));

        let line = "the disks are not heard: no session; one plugged in or taken out shows up after the next start\n";
        assert_eq!(String::from_utf8(out).unwrap(), line);
    }

    #[test]
    fn a_simulated_phone_is_a_zone_after_the_disks() {
        use commander_core::ZoneKind;
        use commander_testing::{FakePhone, FakeUsbBus, PhoneOperation};

        use crate::compose::{host_with, shut_down};

        let fixture = fixture();
        let phone = FakePhone::new("My phone").with_storage("Internal", 1, 2, &[]);
        let bus = FakeUsbBus::new();
        let choice = Choice::Sandbox(fixture.path("sandbox"));
        let composition = compose_choice(choice, fixture.places(None), host_with(&fixture.root, &bus)).unwrap();
        ready_snapshot(&composition);
        let events = composition.engine.subscribe();

        bus.plug(&phone);

        // A list without the phone may be told before: that of the disks.
        let zones = loop {
            if let Event::ZonesChanged { zones } = events.recv_timeout(GUARD).unwrap()
                && zones.iter().any(|zone| zone.kind == ZoneKind::Phone)
            {
                break zones;
            }
        };
        assert_eq!(zones[0].kind, ZoneKind::StartupDisk);
        let last = zones.last().unwrap();
        assert_eq!((last.kind, last.name.as_str()), (ZoneKind::Phone, "My phone — Internal"));

        let goodbyes = || phone.calls().iter().filter(|call| call.operation == PhoneOperation::CloseSession).count();
        assert_eq!(goodbyes(), 0);
        // A quit asked of the run loop is told twice, the system's Quit once.
        shut_down(&composition.engine, &composition.phones, composition.disks.as_deref());
        shut_down(&composition.engine, &composition.phones, composition.disks.as_deref());
        assert_eq!(goodbyes(), 1, "a quit says goodbye, once");
        drop(composition);
        phone.assert_kept();
    }

    #[test]
    fn a_simulated_phone_may_be_changed_in_a_sandbox() {
        let fixture = fixture();
        let mode = Mode::Sandbox { root: SandboxRoot::open(&fixture.path("sandbox")).unwrap() };

        assert!(may_change(&zone_rule(&mode, &simulated()), PHONE));
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn a_release_build_changes_every_real_phone_and_of_the_simulated_bus_phones_alone() {
        assert!(matches!(zone_rule(&Mode::Release, &real()), ZoneRule::All));

        let rule = zone_rule(&Mode::Release, &simulated());
        assert!(may_change(&rule, PHONE) && !may_change(&rule, "/"));
    }

    #[test]
    fn a_copy_from_a_simulated_phone_lands_in_the_sandbox() {
        use commander_core::{ActionId, CursorMove, OperationOutcome, PanelId, ZoneKind};
        use commander_testing::FakePhone;

        use crate::compose::host_with;

        let fixture = fixture();
        let nodes = [Node::File("photo.jpg", 5)];
        let phone = FakePhone::new("My phone")
            .with_storage("Internal", 100, 200, &nodes)
            .with_content("Internal/photo.jpg", b"photo");
        let bus = FakeUsbBus::new().with(&phone);
        let choice = Choice::Sandbox(fixture.path("sandbox"));
        let composition = compose_choice(choice, fixture.places(None), host_with(&fixture.root, &bus)).unwrap();
        let events = composition.engine.subscribe();
        let engine = &composition.engine;
        ready_snapshot(&composition);
        let until = |wanted: &dyn Fn(&Snapshot) -> bool| loop {
            let snapshot = engine.snapshot().unwrap();
            if wanted(&snapshot) {
                break snapshot;
            }
            events.recv_timeout(GUARD).unwrap();
        };
        let is_phone = |zone: &commander_core::ZoneView| zone.kind == ZoneKind::Phone;
        let snapshot = until(&|snapshot| snapshot.zones.iter().any(is_phone));
        let zone = snapshot.zones.iter().find(|zone| is_phone(zone)).unwrap().id;
        engine.open_zone(PanelId::Left, zone).unwrap();
        let shown = |snapshot: &Snapshot| snapshot.left.zone == zone && snapshot.left.listing == ListingState::Ready;
        let entry = until(&shown).left.rows.entries[0].id;
        engine.move_cursor(PanelId::Left, CursorMove::To { entry }).unwrap();

        engine.run_action(&ActionId::parse("file-operations.copy").unwrap(), PanelId::Left).unwrap();
        let outcome = loop {
            match events.recv_timeout(GUARD).unwrap() {
                Event::QuestionAsked { question } => {
                    engine.answer_question(question.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
                }
                Event::OperationFinished { outcome, .. } => break outcome,
                _ => {}
            }
        };

        assert!(matches!(&outcome, OperationOutcome::Done { report } if report.lines.is_empty()), "{outcome:?}");
        assert_eq!(fs::read(fixture.path("sandbox/home/photo.jpg")).unwrap(), b"photo");
        assert!(!fixture.path("disk/photo.jpg").exists());
        drop(composition);
        phone.assert_kept();
    }

    #[test]
    fn the_sandbox_composition_keeps_its_data_in_the_sandbox() {
        let fixture = fixture();
        let composition = fixture.sandbox();

        assert!(fixture.path("sandbox/.commander-data").is_dir());
        let update = SettingUpdate { key: LOCALE_SETTING.to_owned(), value: SettingValue::Text("en".to_owned()) };
        composition.engine.update_setting(update).unwrap();

        assert!(fixture.path("sandbox/.commander-data/settings.json").is_file());
        assert!(!fixture.path("data").exists());
    }

    #[test]
    fn an_admitted_new_folder_is_made() {
        let fixture = fixture();
        let composition = fixture.sandbox();
        let questions = ScriptedQuestions::new(vec![named("left")]);

        let result = run(&composition, &make_folder(fixture.path("sandbox/home")), &questions).unwrap();

        assert!(fixture.path("sandbox/home/left").is_dir());
        assert_eq!(result.land_on, Some("left".into()));
    }

    #[test]
    fn a_copy_in_the_sandbox_writes_the_file() {
        let fixture = fixture();
        let composition = fixture.sandbox();
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]);

        let result = run(
            &composition,
            &copy_into(fixture.path("sandbox/home/a.txt"), fixture.path("sandbox/home/b")),
            &questions,
        );

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(fs::read_to_string(fixture.path("sandbox/home/b/a.txt")).unwrap(), "abc");
        assert_eq!(fs::read_to_string(fixture.path("sandbox/home/a.txt")).unwrap(), "abc");
    }

    #[test]
    fn the_sandbox_trash_takes_a_deleted_item() {
        let fixture = fixture();
        let composition = fixture.sandbox();
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]);
        let delete = Operation::Delete { items: vec![at(fixture.path("sandbox/home/a.txt"))], mode: DeleteMode::Trash };

        let result = run(&composition, &delete, &questions);

        assert!(result.is_ok(), "{result:?}");
        assert!(!fixture.path("sandbox/home/a.txt").exists());
        assert_eq!(fs::read_to_string(fixture.path("sandbox/home/.Trash/a.txt")).unwrap(), "abc");
    }

    #[test]
    fn each_mode_names_its_build() {
        let fixture = fixture();

        let dry_run = fixture.compose(Choice::DryRun, None);
        let sandbox = fixture.sandbox();

        assert_eq!(dry_run.build, BuildMode::DryRun);
        let path = fixture.path("sandbox").display().to_string();
        assert_eq!(sandbox.build, BuildMode::Sandbox { path });
    }

    #[test]
    fn a_sandbox_is_the_agents_sandbox() {
        let fixture = fixture();

        let sandbox = fixture.sandbox();

        assert_eq!(sandbox.agent_place, AgentPlace::Sandbox);
    }

    #[test]
    fn hotkeys_is_registered_first() {
        use commander_core::ModuleId;

        use crate::compose::module_ids;

        let id = |id: &str| ModuleId::new(id).unwrap();
        let expected = if cfg!(debug_assertions) {
            vec![id("hotkeys"), id("file-operations"), id("commands"), id("demo")]
        } else {
            vec![id("hotkeys"), id("file-operations"), id("commands")]
        };

        assert_eq!(module_ids().unwrap(), expected);
    }
}
