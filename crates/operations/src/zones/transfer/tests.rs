//! The last check before the source goes, with the Mac as the destination: what is at the copy's name by then is changed
//! between the placing and the removal, which no test from outside can do there.

use std::fs::{self, File, FileTimes};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use commander_core::{
    AnswerKey, NullTrace, OperationProgress, REPORT_FAILED_CHANGED, REPORT_REFUSED_MOUNT_POINT, ReportLine,
    RunPolicies, RunTrace, Timestamp, ZoneKey, ZoneKind, ZonePlace,
};
use commander_testing::{
    FakeCopier, FakeTrash, FakeVolumes, MemoryNode, MemoryZoneFiles, ScriptedQuestions, ScriptedReply, ZoneCall,
    ZoneCallKind, apfs_volume,
};

use super::*;
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::zones::copy::{Acting, Incoming};
use crate::zones::disk_files::DiskFiles;
use crate::zones::place::copy_file;
use crate::zones::shut::Shut;
use crate::{DiskCopier, DiskPorts, Reach, ZoneReach, ZoneRule};

const S: &str = "/DCIM/c.txt";
const DATE: u64 = 1_600_000_000;

fn place(key: &str, kind: ZoneKind) -> ZonePlace {
    ZonePlace { key: ZoneKey::new(key), kind, name: key.to_owned() }
}

fn dated(path: &Path, text: &str, secs: u64) {
    fs::write(path, text).unwrap();
    let times = FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
    File::options().write(true).open(path).unwrap().set_times(times).unwrap();
}

/// The folder `docs` of `home` on the Mac.
fn mac(sandbox: &TestSandbox) -> Side {
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
        volumes: Arc::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1))),
        trace: Arc::new(NullTrace),
    };
    let files = DiskFiles::new(Reach::Sandbox(sandbox.root.clone()), Arc::new(ports), sandbox.path("home/docs"));
    Side::on_disk(place("/", ZoneKind::StartupDisk), files)
}

/// Every zone of the sandbox may be changed.
fn reach(sandbox: &TestSandbox) -> ZoneReach {
    ZoneReach::new(Reach::Sandbox(sandbox.root.clone()), ZoneRule::Only(Arc::new(|_| true)))
}

fn zone_run<'a>(
    reach: &'a ZoneReach,
    cancel: &'a CancelToken,
    progress: &'a mut Vec<OperationProgress>,
    questions: &'a ScriptedQuestions,
) -> ZoneRun<'a> {
    ZoneRun {
        number: 1,
        reach,
        cancel,
        progress,
        questions,
        report: OperationReport::default(),
        policies: RunPolicies::default(),
        items_total: None,
        bytes_total: None,
        deleted_first: None,
        acted: false,
        shut: Shut::default(),
        has_failed: false,
        trace: RunTrace::off(),
    }
}

/// What a test makes of the device of the folder of the items at hand.
type Above = fn(Option<u64>) -> Option<u64>;

/// The Mac's `home/docs/c.txt`, copied to the folder `/DCIM` of a phone, and the Mac's empty folder `home/docs/f`, of a
/// move to the phone whose own items they are; `above` changes what the move knows of the device of their folder. How
/// the removal of each ended, the lines, and the sandbox.
fn moved_from_the_mac(above: Above) -> (Result<(), ItemEnd>, Result<bool, ItemEnd>, Vec<ReportLine>, TestSandbox) {
    let sandbox = test_sandbox();
    let from = mac(&sandbox);
    fs::write(sandbox.path("home/docs/c.txt"), "new").unwrap();
    fs::create_dir(sandbox.path("home/docs/f")).unwrap();
    let phone = Arc::new(MemoryZoneFiles::new(&[]).with_node("/DCIM", MemoryNode::Folder));
    let to = Side::off_disk(place("phone", ZoneKind::Phone), phone);
    let reach = reach(&sandbox);
    let (cancel, mut progress, questions) = (CancelToken::new(), Vec::new(), ScriptedQuestions::new(Vec::new()));
    let mut run = zone_run(&reach, &cancel, &mut progress, &questions);
    let source = from.files().look(&sandbox.path("home/docs/c.txt"), &cancel).unwrap().unwrap();
    let folder = from.files().look(&sandbox.path("home/docs/f"), &cancel).unwrap().unwrap();
    let facts = to.files().facts().unwrap();
    let mut acting = Acting::new(&from, &to, &facts, false);
    let item = Incoming { source: &source, target: PathBuf::from("/DCIM/c.txt"), more: true };
    let placed = copy_file(&mut run, &mut acting, &item).unwrap();
    let mut moving = Moving::new((&from, &to), Path::new("/DCIM"), vec![&source, &folder]);

    moving.top_met(&source.path);
    moving.above = above(moving.above);
    let file = moving.remove_source(&mut run, &placed);
    moving.top_met(&folder.path);
    moving.above = above(moving.above);
    let emptied = moving.remove_folder(&mut run, &folder, Path::new("/DCIM/f"));

    (file, emptied, run.report.lines, sandbox)
}

/// `S` of `phone` copied to the Mac, over an old file or under a free name; `meanwhile` is done to the copy, then the
/// source is to go. How that ended, and the lines.
fn moved(
    phone: &Arc<MemoryZoneFiles>,
    over: bool,
    meanwhile: impl FnOnce(&TestSandbox, &Path),
) -> (Result<(), ItemEnd>, Vec<ReportLine>) {
    let sandbox = test_sandbox();
    let to = mac(&sandbox);
    let from = Side::off_disk(place("phone", ZoneKind::Phone), Arc::<MemoryZoneFiles>::clone(phone));
    let target = sandbox.path("home/docs/c.txt");
    if over {
        dated(&target, "old", 1);
    }
    let reach = reach(&sandbox);
    let replies = if over { vec![ScriptedReply::key(AnswerKey::Replace)] } else { Vec::new() };
    let (cancel, mut progress, questions) = (CancelToken::new(), Vec::new(), ScriptedQuestions::new(replies));
    let mut run = zone_run(&reach, &cancel, &mut progress, &questions);
    let source = from.files().look(Path::new(S), &CancelToken::new()).unwrap().unwrap();
    let facts = to.files().facts().unwrap();
    let mut acting = Acting::new(&from, &to, &facts, false);
    let item = Incoming { source: &source, target: target.clone(), more: false };
    let placed = copy_file(&mut run, &mut acting, &item).unwrap();
    assert_eq!((fs::read(&target).unwrap(), placed.end.clone()), (b"new".to_vec(), None));

    meanwhile(&sandbox, &target);

    let destination = sandbox.path("home/docs");
    let kept = vec![&source];
    let mut moving = Moving::new((&from, &to), &destination, kept);
    let ended = moving.remove_source(&mut run, &placed);
    (ended, run.report.lines)
}

/// The copy gets another name.
fn put_away(sandbox: &TestSandbox) {
    sandbox.tree.rename("sandbox/home/docs/c.txt", "sandbox/home/docs/away").unwrap();
}

fn phone() -> Arc<MemoryZoneFiles> {
    let modified = Some(Timestamp::from_secs(DATE));
    let node = MemoryNode::File { bytes: b"new".to_vec(), modified, protected: None };
    Arc::new(MemoryZoneFiles::new(&[]).with_node(S, node))
}

mod negative {
    use super::*;

    #[test]
    fn a_copy_on_the_mac_that_is_not_what_was_placed_keeps_the_source() {
        type Change = fn(&TestSandbox, &Path);
        let rows: [(&str, Change); 5] = [
            ("removed", |sandbox, _| put_away(sandbox)),
            // The same bytes, size and date, but another file.
            ("replaced", |sandbox, copy| {
                put_away(sandbox);
                dated(copy, "new", DATE);
            }),
            ("cut", |_, copy| dated(copy, "ne", DATE)),
            ("other first bytes, its date set back", |_, copy| dated(copy, "xyz", DATE)),
            ("written again, its size the same", |_, copy| dated(copy, "new", DATE + 1)),
        ];
        for over in [false, true] {
            for (what, change) in rows {
                let phone = phone();

                let (ended, lines) = moved(&phone, over, change);

                let changed = ItemEnd::Fail(said(REPORT_FAILED_CHANGED, Path::new(S)));
                assert_eq!((ended, lines), (Err(changed), Vec::new()), "{what}, over {over}");
                assert_eq!(phone.acts(), [], "{what}, over {over}");
                assert!(phone.files().contains_key(Path::new(S)), "{what}, over {over}");
            }
        }
    }

    #[test]
    fn a_source_that_the_phone_calls_changed_is_said_so_and_not_as_one_that_was_not_copied() {
        for error in [ZoneError::Changed, ZoneError::NotFound] {
            // The plan's look is the test's own; then the one before the copy, the one after it, and this one.
            let modified = Some(Timestamp::from_secs(DATE));
            let node = MemoryNode::File { bytes: b"new".to_vec(), modified, protected: None };
            let phone = MemoryZoneFiles::new(&[]).with_node(S, node).failing_at(ZoneCallKind::Look, 4, error);
            let phone = Arc::new(phone);

            let (ended, lines) = moved(&phone, false, |_, _| {});

            assert_eq!((ended, lines), (Err(source_changed_at(S)), Vec::new()));
            assert_eq!(phone.acts(), []);
            phone.assert_kept();
        }
    }

    #[test]
    fn a_source_on_another_device_than_its_top_items_folder_is_never_removed() {
        let rows: [(&str, Above); 2] =
            [("another device", |above| above.map(|device| device + 1)), ("a folder not looked at", |_| None)];
        for (what, above) in rows {
            let (file, emptied, lines, sandbox) = moved_from_the_mac(above);

            let refused = |name: &str| ItemEnd::Skip(said(REPORT_REFUSED_MOUNT_POINT, Path::new(name)));
            assert_eq!((file, emptied, lines), (Err(refused("c.txt")), Err(refused("f")), Vec::new()), "{what}");
            assert!(sandbox.path("home/docs/c.txt").is_file(), "{what}");
            assert!(sandbox.path("home/docs/f").is_dir(), "{what}");
        }
    }

    fn source_changed_at(path: &str) -> ItemEnd {
        ItemEnd::Fail(said(REPORT_KEPT_SOURCE_CHANGED, Path::new(path)))
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_source_goes_when_the_copy_on_the_mac_is_what_was_placed() {
        for over in [false, true] {
            let phone = phone();

            assert_eq!(moved(&phone, over, |_, _| {}), (Ok(()), Vec::new()), "over {over}");

            assert_eq!(phone.acts(), [ZoneCall::Remove(S.into())], "over {over}");
        }
    }

    #[test]
    fn a_source_on_the_device_of_its_top_items_folder_goes_to_another_zone() {
        let (file, emptied, lines, sandbox) = moved_from_the_mac(|above| above);

        assert_eq!((file, emptied, lines), (Ok(()), Ok(true), Vec::new()));
        assert!(!sandbox.path("home/docs/c.txt").exists());
        assert!(!sandbox.path("home/docs/f").exists());
    }
}
