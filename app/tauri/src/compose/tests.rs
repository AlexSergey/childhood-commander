use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use commander_core::{
    CancelToken, ListingState, Location, Operation, OperationError, OperationProgress, OperationReport, SANDBOX_MARKER,
    SandboxMarker, Snapshot, Timestamp, ZoneId,
};
use commander_testing::{FixtureTree, Node, ScriptedQuestions, tree_report};

use super::{Composition, Places, compose_choice, test_host};
use crate::mode::Choice;

/// One fixture tree per test: a sandbox with its marker, a folder outside it, a disk and an empty volumes folder.
struct Fixture {
    _tree: FixtureTree,
    root: PathBuf,
}

fn fixture() -> Fixture {
    let tree = FixtureTree::build(&[
        Node::File("sandbox/home/left/a.txt", 3),
        Node::Folder("sandbox/home/right"),
        Node::File("outside/b.txt", 1),
        Node::File("disk/a.txt", 1),
        Node::Folder("disk/b"),
        Node::Folder("Volumes"),
    ])
    .unwrap();
    let root = fs::canonicalize(tree.root()).unwrap();
    let marker = SandboxMarker::new(Timestamp::from_secs(1_700_000_000), ["panels".to_owned()]).unwrap().render();
    fs::write(root.join("sandbox").join(SANDBOX_MARKER), marker).unwrap();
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
    Operation::MakeFolder { parent: at(parent), name: "new".to_owned() }
}

fn run(composition: &Composition, operation: &Operation) -> Result<OperationReport, OperationError> {
    let mut progress: Vec<OperationProgress> = Vec::new();
    composition.operations.run(operation, &CancelToken::new(), &mut progress, &ScriptedQuestions::new(Vec::new()))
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
        events.recv_timeout(Duration::from_secs(5)).unwrap();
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
        let copy = Operation::Copy { items: vec![at(fixture.path("disk/a.txt"))], to: at(fixture.path("disk/b")) };

        let result = run(&composition, &copy).unwrap();

        assert!(result.dry_run);
        assert_eq!(result.items_done, 0);
        assert_eq!(report(&fixture.path("disk")), before);
        let logs: Vec<PathBuf> =
            fs::read_dir(fixture.path("runs")).unwrap().map(|entry| entry.unwrap().path()).collect();
        assert_eq!(logs, [fixture.path(&format!("runs/run-1700000000-{}.jsonl", std::process::id()))]);
        let text = fs::read_to_string(&logs[0]).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with(r#"{"seq":1,"operation":"copy""#), "{}", lines[0]);
    }

    #[test]
    fn a_dry_run_log_that_cannot_be_made_does_not_stop_the_start() {
        let fixture = fixture();
        let composition = fixture.compose(Choice::DryRun, Some(fixture.path("disk/a.txt")));
        let before = report(&fixture.root);

        let result = run(&composition, &make_folder(fixture.path("disk"))).unwrap();

        assert!(result.dry_run);
        assert_eq!(report(&fixture.root), before);
    }

    #[test]
    fn the_sandbox_composition_refuses_a_path_outside() {
        let fixture = fixture();
        let composition = fixture.sandbox();
        let before = report(&fixture.path("outside"));

        let result = run(&composition, &make_folder(fixture.path("outside")));

        assert_eq!(refusal_key(result).as_deref(), Some("core.operation.refused.outside-sandbox"));
        assert_eq!(report(&fixture.path("outside")), before);
    }

    #[test]
    fn a_damaged_marker_refuses_every_act_after() {
        let fixture = fixture();
        let composition = fixture.sandbox();
        fs::write(fixture.path("sandbox").join(SANDBOX_MARKER), "broken").unwrap();

        let first = run(&composition, &make_folder(fixture.path("sandbox/home/left")));
        let second = run(&composition, &make_folder(fixture.path("sandbox/home/left")));

        assert_eq!(refusal_key(first).as_deref(), Some("core.operation.refused.sandbox-marker"));
        assert_eq!(refusal_key(second).as_deref(), Some("core.operation.refused.sandbox-marker"));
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
    fn an_admitted_act_reaches_the_executor() {
        let fixture = fixture();
        let composition = fixture.sandbox();
        let before = report(&fixture.root);

        let result = run(&composition, &make_folder(fixture.path("sandbox/home/left")));

        assert_eq!(result, Err(OperationError::Unavailable));
        assert_eq!(report(&fixture.root), before);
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

    #[cfg(debug_assertions)]
    #[test]
    fn module_ids_lists_demo_in_a_debug_build() {
        use commander_core::ModuleId;

        use crate::compose::module_ids;

        assert_eq!(module_ids().unwrap(), [ModuleId::new("demo").unwrap()]);
    }
}
