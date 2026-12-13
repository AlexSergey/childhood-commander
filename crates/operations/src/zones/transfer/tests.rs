//! The last check before the source goes, with the Mac as the destination: what is at the copy's name by then is changed
//! between the placing and the removal, which no test from outside can do there.

use std::fs::{self, File, FileTimes};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use commander_core::{
    AnswerKey, REPORT_FAILED_CHANGED, ReportLine, RunPolicies, Timestamp, ZoneKey, ZoneKind, ZonePlace,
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
    };
    let files = DiskFiles::new(Reach::Sandbox(sandbox.root.clone()), Arc::new(ports), sandbox.path("home/docs"));
    Side::on_disk(place("/", ZoneKind::StartupDisk), files)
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
    let reach = ZoneReach::new(Reach::Sandbox(sandbox.root.clone()), ZoneRule::Only(Arc::new(|_| true)));
    let replies = if over { vec![ScriptedReply::key(AnswerKey::Replace)] } else { Vec::new() };
    let mut run = ZoneRun {
        number: 1,
        reach: &reach,
        cancel: &CancelToken::new(),
        progress: &mut Vec::new(),
        questions: &ScriptedQuestions::new(replies),
        report: OperationReport::default(),
        policies: RunPolicies::default(),
        items_total: None,
        bytes_total: None,
        deleted_first: None,
        acted: false,
        shut: Shut::default(),
        has_failed: false,
    };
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
}
