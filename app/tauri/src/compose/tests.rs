use std::fs;
use std::path::{Path, PathBuf};

use commander_core::{
    AnswerKey, CancelToken, CopyOptions, DeleteMode, Destination, FieldAnswer, FieldValue, ListingState, Location,
    Operation, OperationError, OperationProgress, OperationReport, Question, Questions, Reply, SANDBOX_MARKER,
    SandboxMarker, Snapshot, Timestamp, Unanswered, ZoneId, name_field,
};
use commander_testing::{FixtureTree, Node, ScriptedQuestions, ScriptedReply, tree_report};

use super::{Composition, Places, compose_choice, test_host};
use crate::mode::Choice;
use crate::test_support::GUARD;

/// One fixture tree per test: a sandbox with its marker, a folder outside it, a disk and an empty volumes folder.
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
        Node::Folder("Volumes"),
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

    /// The places of a start over the tree, so no test reads `/Volumes` or `/`.
    fn places(&self, dev_runs: Option<PathBuf>) -> Places {
        Places {
            data_folder: self.path("data"),
            home: self.path("disk"),
            volumes: self.path("Volumes"),
            startup_root: self.root.clone(),
            dev_runs,
        }
    }

    fn compose(&self, choice: Choice, dev_runs: Option<PathBuf>) -> Composition {
        compose_choice(choice, self.places(dev_runs), test_host()).unwrap()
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
    use commander_operations::SandboxError;

    use super::*;
    use crate::compose::ComposeError;

    #[test]
    fn a_folder_without_a_marker_is_not_composed_as_a_sandbox() {
        let fixture = fixture();

        let result = compose_choice(Choice::Sandbox(fixture.path("disk")), fixture.places(None), test_host());

        assert!(matches!(result, Err(ComposeError::Sandbox(SandboxError::NoMarker { .. }))));
        assert!(!fixture.path("data").exists());
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_release_choice_is_refused_by_a_debug_build() {
        let fixture = fixture();

        let result = compose_choice(Choice::Release, fixture.places(None), test_host());

        assert!(matches!(result, Err(ComposeError::ReleaseInDebug)));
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
        let before = report(&fixture.path("sandbox"));
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Cancel)]);

        let result = run(
            &composition,
            &copy_into(fixture.path("sandbox/home/a.txt"), fixture.path("sandbox/home/b")),
            &questions,
        );

        assert_eq!(result, Err(OperationError::Cancelled { report: OperationReport::default() }));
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
            let merged = merge_keymap(base, &[], &registry.default_keys(), &|command| registry.knows(command));

            assert_eq!(merged.dropped, [], "{}", preset.id);
            assert_eq!(merged.bindings, base, "{} loses or gains a binding", preset.id);
        }
    }
}

mod positive {
    use commander_core::{BuildMode, LOCALE_SETTING, SettingUpdate, SettingValue};

    use super::*;

    #[test]
    fn the_sandbox_composition_starts_both_panels_in_its_home() {
        let fixture = fixture();
        let composition = fixture.sandbox();

        let snapshot = ready_snapshot(&composition);

        assert_eq!(snapshot.left.folder.segments, ["sandbox", "home"]);
        assert_eq!(snapshot.right.folder.segments, ["sandbox", "home"]);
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
