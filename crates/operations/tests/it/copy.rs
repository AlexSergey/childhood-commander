//! The copy's acts on a fixture sandbox: each file written under a temporary name, checked, then renamed into place
//! exclusively; a link copied as itself; a folder made `0700` while filled, its own metadata last; a cancel or a failure
//! leaves no temporary name; what a copy could not keep is a report line.

use std::fs::{self, File, FileTimes, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::copying::*;
use crate::support::{Meanwhile, confirm, run, run_cancelling, sandbox};
use commander_core::{
    AnswerKey, CopyError, DestinationLimits, FieldValue, Kept, LineKind, Metadata, OPERATION_REFUSED_THROUGH_LINK,
    OperationError, Phase, QuestionBody, REPORT_FAILED_VERIFY, REPORT_KEPT_ANOTHER, REPORT_SKIPPED_CHANGED, ReportLine,
    VolumeFacts, core_text,
};
use commander_operations::DiskPorts;
use commander_testing::{CopierCall, FakeVolumes, Node, ScriptedQuestions, ScriptedReply, apfs_volume};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) fn verify_on() -> ScriptedReply {
        confirm(&[("verify", FieldValue::Check(true))])
    }

    /// Writes `value` as the extended attribute `name` of `path`, with the system's own tool.
    pub(crate) fn xattr_write(name: &str, value: &str, path: &Path) {
        let status = Command::new("/usr/bin/xattr").args(["-w", name, value]).arg(path).status().unwrap();
        assert!(status.success());
    }

    pub(crate) fn xattr_read(name: &str, path: &Path) -> String {
        let out = Command::new("/usr/bin/xattr").args(["-p", name]).arg(path).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    }

    pub(crate) fn none() -> Vec<PathBuf> {
        Vec::new()
    }
}

mod negative {
    use super::*;

    #[test]
    fn an_item_skipped_is_not_done() {
        let sandbox = sandbox(&[Node::File("src/a.txt", 1), Node::File("src/b.txt", 2), Node::File("dst/a.txt", 3)]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["src/a.txt", "src/b.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().done, [sandbox.home("src/b.txt")]);
    }

    #[test]
    fn a_cancelled_copy_leaves_no_half_file() {
        let sandbox = sandbox(&[Node::File("big.bin", 3 << 20), Node::Folder("dst")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run_cancelling(&sandbox.executor(ports), &copy(&sandbox, &["big.bin"], "dst"), &questions, |told| {
            told.phase == Phase::Acting && told.bytes_done.get() > 1 << 20
        });

        assert_eq!(cancelled(ran.result).items_done, 0);
        assert!(!exists(&sandbox.home("dst/big.bin")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_cancel_during_the_verify_leaves_no_half_file() {
        let sandbox = sandbox(&[Node::File("a.bin", 20), Node::Folder("dst")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![verify_on()]);

        let ran = run_cancelling(&sandbox.executor(ports), &copy(&sandbox, &["a.bin"], "dst"), &questions, |told| {
            told.phase == Phase::Verifying
        });

        cancelled(ran.result);
        assert!(!exists(&sandbox.home("dst/a.bin")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_verify_mismatch_never_takes_the_real_name() {
        let sandbox = sandbox(&[Node::File("a.bin", 20), Node::Folder("dst")]);
        let (ports, _) = ports(&sandbox, "dst", disk().corrupting_byte(10), false);
        let questions = ScriptedQuestions::new(vec![verify_on()]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.bin"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_VERIFY, "a.bin")]);
        assert_eq!(report.items_done, 0);
        assert!(!exists(&sandbox.home("dst/a.bin")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_failure_mid_file_removes_the_temporary_file() {
        let sandbox = sandbox(&[Node::File("a.bin", 2 << 20), Node::Folder("dst")]);
        let failure = CopyError::Failed { kind: "input-output".to_owned() };
        let (ports, _) = ports(&sandbox, "dst", disk().failing_at(1 << 20, failure.clone()), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.bin"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Skipped, text: failure.text("a.bin") }]);
        assert!(matches!(questions.questions()[1].body(), QuestionBody::Error { .. }));
        assert_eq!(fs::read_dir(sandbox.home("dst")).unwrap().count(), 0);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_full_disk_fails_the_item_and_goes_on() {
        let sandbox = sandbox(&[Node::File("a.bin", 10), Node::Folder("dst")]);
        symlink("a.bin", sandbox.home("l")).unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk().failing_at(4, CopyError::NoSpace), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.bin", "l"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Failed, text: CopyError::NoSpace.text("a.bin") }]);
        assert_eq!(report.items_done, 1);
        assert!(!exists(&sandbox.home("dst/a.bin")));
        assert_eq!(fs::read_link(sandbox.home("dst/l")).unwrap(), Path::new("a.bin"));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_changed_source_is_skipped() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::Folder("dst")]);
        let (ports, copier) = ports(&sandbox, "dst", disk(), false);
        let tree = &sandbox.tree;
        let source = sandbox.home("a.txt");
        let questions = Meanwhile::new(vec![confirm(&[])], 0, || {
            tree.rename("sandbox/home/a.txt", "sandbox/home/aside.txt").unwrap();
            fs::write(&source, "new").unwrap();
        });

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.txt")]);
        assert_eq!(fs::read_dir(sandbox.home("dst")).unwrap().count(), 0);
        assert!(!copier.calls().iter().any(|call| matches!(call, CopierCall::Data(_) | CopierCall::Clone(_))));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_link_on_the_way_refuses_the_act() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::Folder("dst"), Node::Folder("elsewhere")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let tree = &sandbox.tree;
        let (elsewhere, dst) = (sandbox.home("elsewhere"), sandbox.home("dst"));
        let questions = Meanwhile::new(vec![confirm(&[])], 0, || {
            tree.rename("sandbox/home/dst", "sandbox/home/aside").unwrap();
            symlink(&elsewhere, &dst).unwrap();
        });

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        match ran.result {
            Err(OperationError::Refused { reason }) => {
                assert_eq!(reason.key().as_str(), OPERATION_REFUSED_THROUGH_LINK.as_str());
            }
            other => unreachable!("{other:?}"),
        }
        assert_eq!(fs::read_dir(sandbox.home("elsewhere")).unwrap().count(), 0);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_cancel_inside_a_file_never_removes_another_file_at_the_temporary_name() {
        let sandbox = sandbox(&[Node::File("big.bin", 3 << 20), Node::File("his", 5), Node::Folder("dst")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);
        let tree = &sandbox.tree;

        let ran = run_cancelling(&sandbox.executor(ports), &copy(&sandbox, &["big.bin"], "dst"), &questions, |told| {
            let is_inside = told.phase == Phase::Acting && told.bytes_done.get() > 0;
            if is_inside {
                tree.rename("sandbox/home/his", "sandbox/home/dst/.big.bin.ccpart-1-1").unwrap();
            }
            is_inside
        });

        let Err(OperationError::Cancelled { report }) = ran.result else { unreachable!("{:?}", ran.result) };
        let [line] = report.lines.as_slice() else { unreachable!("{:?}", report.lines) };
        assert_eq!(line.text.key(), core_text(REPORT_KEPT_ANOTHER).key());
        assert_eq!(fs::metadata(sandbox.home("dst/.big.bin.ccpart-1-1")).unwrap().len(), 5);
    }

    #[test]
    fn a_failed_source_open_never_removes_an_item_at_the_temporary_name() {
        let sandbox = sandbox(&[Node::Folder("dst")]);
        fs::write(sandbox.home("a.txt"), "new").unwrap();
        fs::set_permissions(sandbox.home("a.txt"), Permissions::from_mode(0o000)).unwrap();
        let hidden = sandbox.home("dst/.a.txt.ccpart-1-1");
        fs::write(&hidden, "keep").unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines.len(), 1);
        assert_eq!(read(&hidden), "keep");
        assert!(!exists(&sandbox.home("dst/a.txt")));
        assert_eq!(temporary_names(&sandbox).len(), 1);
    }

    #[test]
    fn a_refused_act_still_sets_the_made_folders_metadata() {
        let sandbox =
            sandbox(&[Node::File("t/a.txt", 1), Node::File("t/sub/b.txt", 2), Node::Folder("dst"), Node::Folder("x")]);
        fs::set_permissions(sandbox.home("t"), Permissions::from_mode(0o750)).unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);
        let tree = &sandbox.tree;
        let (elsewhere, made) = (sandbox.home("x"), sandbox.home("dst/t/sub"));
        let mut linked = false;

        // Right before `b.txt` is acted, its made folder is put aside and a link takes its name.
        let ran = run_cancelling(&sandbox.executor(ports), &copy(&sandbox, &["t"], "dst"), &questions, |told| {
            if !linked && told.phase == Phase::Acting && told.current.as_deref() == Some("b.txt") {
                tree.rename("sandbox/home/dst/t/sub", "sandbox/home/dst/t/aside").unwrap();
                symlink(&elsewhere, &made).unwrap();
                linked = true;
            }
            false
        });

        // Folders were made by then, so the report comes with it.
        assert!(matches!(ran.result, Err(OperationError::Failed { .. })), "{:?}", ran.result);
        assert_eq!(fs::metadata(sandbox.home("dst/t")).unwrap().permissions().mode() & 0o777, 0o750);
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_link_is_copied_never_followed() {
        let sandbox = sandbox(&[Node::Folder("dst")]);
        let outside = sandbox.tree.root().join("outside/x.txt");
        fs::create_dir(outside.parent().unwrap()).unwrap();
        fs::write(&outside, "outside").unwrap();
        symlink(&outside, sandbox.home("l")).unwrap();
        let (ports, copier) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["l"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, []);
        assert_eq!(fs::read_link(sandbox.home("dst/l")).unwrap(), outside);
        assert!(!copier.calls().iter().any(|call| matches!(call, CopierCall::Data(_) | CopierCall::Clone(_))));
        assert_eq!(read(&outside), "outside");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn lost_metadata_is_reported() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::File("b.txt", 1), Node::Folder("dst")]);
        xattr_write("com.apple.metadata:_kMDItemUserTags", "red", &sandbox.home("a.txt"));
        xattr_write("com.apple.quarantine", "0081;5f000000;Test;", &sandbox.home("b.txt"));
        let copier = disk().losing(Metadata::Tags).losing(Metadata::Quarantine);
        let (ports, _) = ports(&sandbox, "dst", copier, false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt", "b.txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        let tags = Kept::lost(vec![Metadata::Tags]).text("a.txt").unwrap();
        let quarantine = Kept::lost(vec![Metadata::Quarantine]).text("b.txt").unwrap();
        assert_eq!(
            report.lines,
            [
                ReportLine { kind: LineKind::KeptPartly, text: tags },
                ReportLine { kind: LineKind::KeptPartly, text: quarantine }
            ]
        );
        assert_eq!(report.items_done, 2);
        assert!(exists(&sandbox.home("dst/a.txt")) && exists(&sandbox.home("dst/b.txt")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_foreign_owner_is_not_lost_when_unsettable() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::Folder("dst")]);
        let foreign = commander_macos::effective_uid() + 1;
        let (ports, _) = ports(&sandbox, "dst", disk().owned_by(&sandbox.home("a.txt"), foreign), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, []);
        assert!(exists(&sandbox.home("dst/a.txt")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_nested_entry_the_limits_refuse_leaves_its_folder_made_empty() {
        let sandbox = sandbox(&[Node::File("t/a.txt", 1), Node::File("t/bad/x:y.txt", 1), Node::Folder("fat")]);
        let (ports, _) = ports(&sandbox, "fat", disk(), false);
        let fat = VolumeFacts {
            file_system: "msdos".to_owned(),
            clones: false,
            limits: DestinationLimits::of("msdos", Some(255), Some(false), Some(32)),
            ..apfs_volume(2)
        };
        let volumes = FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)).with(&sandbox.home("fat"), fat);
        let ports = DiskPorts { volumes: Arc::new(volumes), ..ports };
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["t"], "fat"), &questions);

        let lines = ran.result.unwrap().lines;
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].kind, LineKind::Refused);
        assert!(exists(&sandbox.home("fat/t/a.txt")));
        assert!(!exists(&sandbox.home("fat/t/bad/x:y.txt")));
        // Today's behaviour, pinned: the folder whose only entry the limits refuse is still made, empty.
        assert_eq!(fs::read_dir(sandbox.home("fat/t/bad")).unwrap().count(), 0);
        assert_eq!(temporary_names(&sandbox), none());
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_report_names_the_items_copied_whole() {
        let sandbox =
            sandbox(&[Node::File("a.txt", 1), Node::File("b.txt", 2), Node::File("d/x.txt", 3), Node::Folder("dst")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt", "b.txt", "d"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.done, [sandbox.home("a.txt"), sandbox.home("b.txt"), sandbox.home("d")]);
        assert_eq!(report.items_done, 3);
    }

    #[test]
    fn copies_a_tree_keeping_metadata() {
        let sandbox = sandbox(&[Node::Folder("t/sub"), Node::Folder("dst")]);
        fs::write(sandbox.home("t/a.txt"), "1").unwrap();
        fs::write(sandbox.home("t/sub/b.txt"), "22").unwrap();
        xattr_write("user.note", "kept", &sandbox.home("t/a.txt"));
        let when = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        File::options()
            .write(true)
            .open(sandbox.home("t/sub/b.txt"))
            .unwrap()
            .set_times(FileTimes::new().set_modified(when))
            .unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["t"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, []);
        assert_eq!(report.items_done, 1);
        assert_eq!(read(&sandbox.home("dst/t/a.txt")), "1");
        assert_eq!(read(&sandbox.home("dst/t/sub/b.txt")), "22");
        assert_eq!(xattr_read("user.note", &sandbox.home("dst/t/a.txt")), "kept\n");
        assert_eq!(fs::metadata(sandbox.home("dst/t/sub/b.txt")).unwrap().modified().unwrap(), when);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn clones_within_apfs() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::Folder("dst")]);
        let (ports, copier) = ports(&sandbox, "dst", disk(), true);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, []);
        let calls = copier.calls();
        assert!(calls.contains(&CopierCall::Clone(sandbox.home("a.txt"))));
        assert!(!calls.iter().any(|call| matches!(call, CopierCall::Data(_))));
        assert_eq!(fs::read(sandbox.home("dst/a.txt")).unwrap(), [0, 0, 0]);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn no_clones_falls_back_to_data() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::Folder("dst")]);
        let (ports, copier) = ports(&sandbox, "dst", disk().no_clones(), true);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, []);
        let calls = copier.calls();
        let clone = calls.iter().position(|call| *call == CopierCall::Clone(sandbox.home("a.txt"))).unwrap();
        let data = calls.iter().position(|call| *call == CopierCall::Data(sandbox.home("a.txt"))).unwrap();
        assert!(clone < data);
        assert!(exists(&sandbox.home("dst/a.txt")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_read_only_folder_is_copied() {
        struct Writable(Vec<PathBuf>);
        impl Drop for Writable {
            fn drop(&mut self) {
                for path in &self.0 {
                    let _ = fs::set_permissions(path, Permissions::from_mode(0o755));
                }
            }
        }
        let sandbox = sandbox(&[Node::File("ro/f.txt", 1), Node::Folder("dst")]);
        let _writable = Writable(vec![sandbox.home("ro"), sandbox.home("dst/ro")]);
        fs::set_permissions(sandbox.home("ro"), Permissions::from_mode(0o555)).unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["ro"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, []);
        assert_eq!(fs::metadata(sandbox.home("dst/ro")).unwrap().permissions().mode() & 0o7777, 0o555);
        assert!(exists(&sandbox.home("dst/ro/f.txt")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_locked_source_makes_a_locked_copy() {
        let sandbox = sandbox(&[Node::File("a.txt", 1), Node::Folder("dst")]);
        let _unlock = Unlock(vec![sandbox.home("a.txt"), sandbox.home("dst/a.txt")]);
        set_flags(&sandbox.home("a.txt"), commander_macos::UF_IMMUTABLE);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, []);
        assert!(commander_macos::is_locked(flags(&sandbox.home("dst/a.txt"))));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn verify_on_passes_an_equal_copy() {
        let sandbox = sandbox(&[Node::File("a.bin", 20), Node::Folder("dst")]);
        let (ports, copier) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![verify_on()]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.bin"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, []);
        assert!(ran.progress.iter().any(|told| told.phase == Phase::Verifying));
        assert!(copier.calls().iter().any(|call| matches!(call, CopierCall::Uncached(_))));
        assert!(exists(&sandbox.home("dst/a.bin")));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn bytes_and_items_are_told() {
        let sandbox = sandbox(&[Node::File("a.txt", 3), Node::File("b.txt", 5), Node::Folder("dst")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt", "b.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().items_done, 2);
        let last = ran.progress.last().unwrap();
        assert_eq!((last.items_done, last.bytes_done.get()), (2, 8));
        assert_eq!(temporary_names(&sandbox), none());
    }
}
