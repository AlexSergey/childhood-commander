use std::path::PathBuf;

use commander_core::{CopyOptions, ZoneError, ZoneId, ZoneKey, ZoneKind};
use commander_testing::{
    FakeCopier, FakeFolderSource, FakeTrash, FakeVolumes, FakeZones, MemoryZoneFiles, ScriptedQuestions, ZoneCallKind,
    apfs_volume,
};

use super::*;
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{DiskCopier, ZoneRule};

const KEY: &str = "phone:test:1";

fn at(zone: u32, path: impl Into<PathBuf>) -> Location {
    Location { zone: ZoneId::new(zone), path: path.into() }
}

/// What the run of `operation` ends with, the Mac being zone 1 and `phone` zone 2; no question is answered.
fn run(
    sandbox: &TestSandbox,
    phone: &Arc<MemoryZoneFiles>,
    operation: &Operation,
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
    let questions = ScriptedQuestions::new(Vec::new());
    let executor = ZoneExecutor::new(reach, Arc::new(zones), ports);
    let ended =
        executor.run(operation, &ZonePlaces::new(places.into()), &CancelToken::new(), &mut Vec::new(), &questions);
    assert_eq!(questions.questions(), []);
    ended
}

fn phone() -> Arc<MemoryZoneFiles> {
    Arc::new(MemoryZoneFiles::new(&[("/DCIM/a.jpg", b"a")]))
}

mod negative {
    use super::*;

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
