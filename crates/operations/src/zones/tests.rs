use std::path::PathBuf;

use commander_core::{AnswerKey, CopyOptions, LineKind, ZoneError, ZoneId, ZoneKey, ZoneKind};
use commander_testing::{
    FakeCopier, FakeFolderSource, FakeTrash, FakeVolumes, FakeZones, MemoryZoneFiles, ScriptedQuestions, ScriptedReply,
    ZoneCallKind, apfs_volume,
};

use super::*;
use crate::system::watched::{Watched, broken, well};
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{DiskCopier, ZoneRule};

const KEY: &str = "phone:test:1";
/// Where the old `a.jpg` hides.
const OLD: &str = ".a.jpg.ccpart-1-1";

fn at(zone: u32, path: impl Into<PathBuf>) -> Location {
    Location { zone: ZoneId::new(zone), path: path.into() }
}

/// What the run of `operation` ends with, the Mac being zone 1 and `phone` zone 2, the Mac over `system`.
fn run_over(
    sandbox: &TestSandbox,
    phone: &Arc<MemoryZoneFiles>,
    operation: &Operation,
    system: Arc<dyn System>,
    questions: &ScriptedQuestions,
) -> Result<OperationReport, OperationError> {
    let info = commander_core::ZoneInfo {
        key: ZoneKey::new(KEY),
        kind: ZoneKind::Phone,
        name: "phone".to_owned(),
        root: PathBuf::from("/"),
        space: None,
        state: commander_core::ZoneState::Ready,
        parts: None,
    };
    let source = FakeFolderSource::new(Path::new("/"), &[]).unwrap();
    let zones =
        FakeZones::new().with_files(&info.key, Arc::<MemoryZoneFiles>::clone(phone)).with(info, Arc::new(source));
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
        volumes: Arc::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1))),
    };
    let reach = ZoneReach::new(Reach::Sandbox(sandbox.root.clone()), ZoneRule::Only(Arc::new(|_| true)));
    let place = |key: &str, kind| ZonePlace { key: ZoneKey::new(key), kind, name: key.to_owned() };
    let places = [(ZoneId::new(1), place("/", ZoneKind::StartupDisk)), (ZoneId::new(2), place(KEY, ZoneKind::Phone))];
    let executor = ZoneExecutor::new(reach, Arc::new(zones), ports).over(system);
    executor.run(operation, &ZonePlaces::new(places.into()), &CancelToken::new(), &mut Vec::new(), questions)
}

/// `run_over` the Mac's own system; no question is answered.
fn run(
    sandbox: &TestSandbox,
    phone: &Arc<MemoryZoneFiles>,
    operation: &Operation,
) -> Result<OperationReport, OperationError> {
    let questions = ScriptedQuestions::new(Vec::new());
    let ended = run_over(sandbox, phone, operation, Arc::new(MacSystem), &questions);
    assert_eq!(questions.questions(), []);
    ended
}

fn phone() -> Arc<MemoryZoneFiles> {
    Arc::new(MemoryZoneFiles::new(&[("/DCIM/a.jpg", b"a")]))
}

/// `/DCIM/a.jpg`, copied over an old one of `home/docs`.
fn replacing(sandbox: &TestSandbox) -> Operation {
    std::fs::write(sandbox.path("home/docs/a.jpg"), "old").unwrap();
    let to = Destination::Into(at(1, sandbox.path("home/docs")));
    Operation::Copy { items: vec![at(2, "/DCIM/a.jpg")], to, options: CopyOptions::default() }
}

fn confirmed_and_replaced() -> ScriptedQuestions {
    ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm), ScriptedReply::key(AnswerKey::Replace)])
}

mod negative {
    use super::*;

    #[test]
    fn an_old_file_stays_when_the_folder_of_its_new_one_is_not_synced() {
        let sandbox = test_sandbox();
        let copy = replacing(&sandbox);
        let system = Watched::new(sandbox.path("home"), broken("full docs"));

        let report = run_over(&sandbox, &phone(), &copy, system, &confirmed_and_replaced()).unwrap();

        assert_eq!(report.lines.iter().filter(|line| line.kind == LineKind::Failed).count(), 1);
        let text = |path| std::fs::read_to_string(sandbox.path(path)).unwrap();
        assert_eq!((text("home/docs/a.jpg"), text("home/docs/a (2).jpg")), ("a".to_owned(), "old".to_owned()));
    }

    #[test]
    fn an_item_under_another_name_in_another_folder_is_not_plain() {
        let sandbox = test_sandbox();
        let phone = phone();
        let options = CopyOptions::default;
        let elsewhere = || Destination::As { folder: at(2, "/Music"), name: "b.jpg".into() };
        let here = || Destination::As { folder: at(2, "/DCIM"), name: "b.jpg".into() };
        let one = || vec![at(2, "/DCIM/a.jpg")];
        let two = || vec![at(2, "/DCIM/a.jpg"), at(2, "/DCIM/c.jpg")];
        for (operation, folder) in [
            (Operation::Move { items: one(), to: elsewhere(), options: options() }, "/Music"),
            (Operation::Copy { items: one(), to: elsewhere(), options: options() }, "/Music"),
            (Operation::Move { items: two(), to: here(), options: options() }, "/DCIM"),
            (Operation::Copy { items: two(), to: here(), options: options() }, "/DCIM"),
        ] {
            let reason = ReachError::NotPlain { path: folder.into() }.text();
            assert_eq!(run(&sandbox, &phone, &operation), Err(OperationError::Refused { reason }), "{operation:?}");
            assert_eq!(phone.acts(), [], "{operation:?}");
        }
    }

    #[test]
    fn a_phone_that_does_not_tell_what_it_is_gets_no_files() {
        let sandbox = test_sandbox();
        let copy = Operation::Copy {
            items: vec![at(1, sandbox.path("home/a.txt"))],
            to: Destination::Into(at(2, "/DCIM")),
            options: CopyOptions::default(),
        };
        let files = || MemoryZoneFiles::new(&[("/DCIM/a.jpg", b"a")]);

        let gone = Arc::new(files().failing(ZoneCallKind::Facts, ZoneError::Gone));
        let reason = core_text(OPERATION_ZONE_GONE);
        assert_eq!(run(&sandbox, &gone, &copy), Err(OperationError::Failed { reason, report: Box::default() }));
        gone.assert_kept();

        let odd = Arc::new(files().failing(ZoneCallKind::Facts, ZoneError::Unsupported));
        let reason = ReachError::Unreadable { path: "/DCIM".into(), kind: std::io::ErrorKind::Other }.text();
        assert_eq!(run(&sandbox, &odd, &copy), Err(OperationError::Refused { reason }));
        odd.assert_kept();
    }
}

mod positive {
    use super::*;

    #[test]
    fn an_old_file_of_the_mac_goes_after_the_folder_of_its_new_one_is_synced() {
        let sandbox = test_sandbox();
        let copy = replacing(&sandbox);
        let system = Watched::new(sandbox.path("home"), well());

        run_over(&sandbox, &phone(), &copy, Arc::<Watched>::clone(&system), &confirmed_and_replaced()).unwrap();

        let seen = system.seen();
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(seen[0].1.contains(&"docs/a.jpg=old".to_owned()));
        assert_eq!(seen[1].0, "full docs");
        assert!(seen[1].1.contains(&"docs/a.jpg=a".to_owned()) && seen[1].1.contains(&format!("docs/{OLD}=old")));
        assert!(!sandbox.path("home/docs").join(OLD).exists());
    }

    #[test]
    fn a_new_folder_of_the_mac_is_on_the_disk_in_its_own_before_a_source_goes() {
        let sandbox = test_sandbox();
        let phone = phone();
        let parent = at(1, sandbox.path("home/docs"));
        let into = Operation::MoveToNewFolder { items: vec![at(2, "/DCIM/a.jpg")], parent, name: "new".to_owned() };
        let system = Watched::new(sandbox.path("home"), well());
        let questions = ScriptedQuestions::new(vec![ScriptedReply::key(AnswerKey::Confirm)]);

        let report = run_over(&sandbox, &phone, &into, Arc::<Watched>::clone(&system), &questions).unwrap();

        assert_eq!(report.items_done, 1);
        let order: Vec<String> = system.seen().into_iter().map(|(what, _)| what).collect();
        assert_eq!(order, ["full docs/new/.a.jpg.ccpart-1-1", "full docs/new", "full docs"]);
    }

    #[test]
    fn a_copy_of_nothing_is_done() {
        let sandbox = test_sandbox();
        let to = Destination::Into(at(1, sandbox.path("home")));
        let phone = phone();

        let copy = Operation::Copy { items: Vec::new(), to, options: CopyOptions::default() };

        assert_eq!(run(&sandbox, &phone, &copy), Ok(OperationReport::default()));
        assert_eq!(phone.calls(), []);
        phone.assert_kept();
    }
}
