//! What is at the hidden name at the end of a Replace, and after a failure, on the disk: there the id of a file changes
//! with every act on it, which the zone in memory does not show.

use std::fs::{self, File, FileTimes, Permissions};
use std::os::fd::AsFd;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use commander_core::{OperationReport, ReportLine, RunPolicies, ZoneKey, ZoneKind, ZonePlace};
use commander_testing::{FakeCopier, FakeTrash, FakeVolumes, ScriptedQuestions, apfs_volume, swap_items};

use super::*;
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::zones::disk_files::DiskFiles;
use crate::zones::shut::Shut;
use crate::{DiskCopier, DiskPorts, Reach, ZoneReach, ZoneRule};

/// `home` as the disk has it after the swap of a Replace: the new file at `c.txt`, the old one at `HIDDEN`.
struct Swapped {
    sandbox: TestSandbox,
    side: Side,
    /// The old one as the question showed it.
    answered: ZoneItem,
}

const HIDDEN: &str = "home/.c.txt.ccpart-1-1";

fn write(sandbox: &TestSandbox, relative: &str, text: &str, secs: u64) {
    fs::write(sandbox.path(relative), text).unwrap();
    let date = FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
    File::options().write(true).open(sandbox.path(relative)).unwrap().set_times(date).unwrap();
}

fn swapped() -> Swapped {
    let sandbox = test_sandbox();
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
        volumes: Arc::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1))),
    };
    let files = DiskFiles::new(Reach::Sandbox(sandbox.root.clone()), Arc::new(ports), sandbox.path("home"));
    let place = ZonePlace { key: ZoneKey::new("/"), kind: ZoneKind::StartupDisk, name: "Mac".to_owned() };
    write(&sandbox, HIDDEN, "new", 2);
    write(&sandbox, "home/c.txt", "old", 1);
    let side = Side::on_disk(place, files);
    let (new, answered) = (item(&side, &sandbox, HIDDEN), item(&side, &sandbox, "home/c.txt"));
    swap_items(side.files(), &new, &answered).unwrap();
    Swapped { sandbox, side, answered }
}

fn item(side: &Side, sandbox: &TestSandbox, relative: &str) -> ZoneItem {
    side.files().look(&sandbox.path(relative), &CancelToken::new()).unwrap().unwrap()
}

impl Swapped {
    /// What `act` says, in a run whose token is set already: no clean-up waits for it.
    fn lines(&self, act: impl FnOnce(&mut ZoneRun<'_>)) -> Vec<ReportLine> {
        let reach = ZoneReach::new(Reach::Sandbox(self.sandbox.root.clone()), ZoneRule::ReadOnly);
        let cancel = CancelToken::new();
        cancel.cancel();
        let mut run = ZoneRun {
            number: 1,
            reach: &reach,
            cancel: &cancel,
            progress: &mut Vec::new(),
            questions: &ScriptedQuestions::new(Vec::new()),
            report: OperationReport::default(),
            policies: RunPolicies::default(),
            items_total: None,
            bytes_total: None,
            deleted_first: None,
            acted: true,
            shut: Shut::default(),
            has_failed: false,
        };
        act(&mut run);
        run.report.lines
    }

    fn put_away(&self) -> Vec<ReportLine> {
        let (hidden, new) = (self.sandbox.path(HIDDEN), item(&self.side, &self.sandbox, "home/c.txt"));
        let facts = self.side.files().facts().unwrap();
        let mut acting = Acting::new(&self.side, &self.side, &facts, false);
        let lines = self.lines(|run| assert_eq!(put_away(run, &mut acting, &hidden, &self.answered, &new), None));
        // What was given a visible name is never replaced by this run, though its id changed with the rename.
        let visible = self.side.files().look(&self.sandbox.path("home/c (2).txt"), &CancelToken::new()).unwrap();
        assert!(visible.is_none_or(|visible| acting.placed_here(&visible)));
        lines
    }

    /// What the clean-up of `half` says; it ends no run.
    fn discard(&self, half: &ZoneItem) -> Vec<ReportLine> {
        self.lines(|run| assert_eq!(discard(run, &self.side, &self.answered, half), None))
    }

    /// The text of the file, if it is there.
    fn text(&self, relative: &str) -> Option<String> {
        fs::read_to_string(self.sandbox.path(relative)).ok()
    }

    fn kept(&self, key: CoreKey, relative: &str) -> ReportLine {
        let at = TextArg::Path(self.sandbox.path(relative).to_string_lossy().into_owned());
        ReportLine { kind: LineKind::Failed, text: said(key, Path::new("c.txt")).with("kept", at) }
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_file_put_where_the_old_one_was_is_shown_and_never_removed() {
        // Even of the same size and date as the old one: it lies at another place of the disk.
        let swapped = swapped();
        swapped.sandbox.tree.rename(&format!("sandbox/{HIDDEN}"), "sandbox/home/taken.txt").unwrap();
        write(&swapped.sandbox, HIDDEN, "his", 1);

        let lines = swapped.put_away();

        assert_eq!(lines, [swapped.kept(REPORT_KEPT_REPLACED, "home/c (2).txt")]);
        assert_eq!(swapped.text("home/c (2).txt").as_deref(), Some("his"));
        assert_eq!(swapped.text("home/taken.txt").as_deref(), Some("old"));
        assert_eq!(swapped.text(HIDDEN), None);
    }

    #[test]
    fn an_old_file_written_to_after_the_answer_is_shown_and_never_removed() {
        for (text, secs) in [("longer", 1), ("old", 7)] {
            let swapped = swapped();
            write(&swapped.sandbox, HIDDEN, text, secs);

            let lines = swapped.put_away();

            assert_eq!(lines, [swapped.kept(REPORT_KEPT_REPLACED, "home/c (2).txt")]);
            assert_eq!(swapped.text("home/c (2).txt").as_deref(), Some(text));
        }
    }

    #[test]
    fn an_old_file_that_can_be_neither_removed_nor_renamed_is_said_where_it_hides() {
        let swapped = swapped();
        let lock = |flags| {
            let file = File::open(swapped.sandbox.path(HIDDEN)).unwrap();
            commander_macos::set_flags(file.as_fd(), flags).unwrap();
        };
        lock(commander_macos::UF_IMMUTABLE);

        let lines = swapped.put_away();

        lock(0);
        assert_eq!(lines, [swapped.kept(REPORT_KEPT_REPLACED, HIDDEN)]);
        assert_eq!(swapped.text(HIDDEN).as_deref(), Some("old"));
    }

    #[test]
    fn an_old_file_that_may_not_be_removed_any_more_is_said_and_ends_the_run() {
        let swapped = swapped();
        let marker = format!("sandbox/{}", commander_core::SANDBOX_MARKER);
        swapped.sandbox.tree.rename(&marker, "marker-aside").unwrap();
        let hidden = swapped.sandbox.path(HIDDEN);
        let new = item(&swapped.side, &swapped.sandbox, "home/c.txt");

        let facts = swapped.side.files().facts().unwrap();
        let mut acting = Acting::new(&swapped.side, &swapped.side, &facts, false);
        let lines = swapped.lines(|run| {
            let end = put_away(run, &mut acting, &hidden, &swapped.answered, &new);
            assert!(matches!(end, Some(ItemEnd::Refused(_))), "{end:?}");
        });

        assert_eq!(lines, [swapped.kept(REPORT_KEPT_REPLACED, HIDDEN)]);
        assert_eq!(swapped.text(HIDDEN).as_deref(), Some("old"));
    }

    #[test]
    fn a_half_file_somebody_wrote_to_stays_and_is_said() {
        let swapped = swapped();
        let half = item(&swapped.side, &swapped.sandbox, HIDDEN);
        write(&swapped.sandbox, HIDDEN, "longer", 1);

        assert_eq!(swapped.discard(&half), [swapped.kept(REPORT_KEPT_TEMPORARY, HIDDEN)]);

        assert_eq!(swapped.text(HIDDEN).as_deref(), Some("longer"));
    }

    #[test]
    fn another_file_at_the_hidden_name_is_never_removed_as_a_half_one() {
        let swapped = swapped();
        // The half file of the run is another one, moved away.
        let half =
            ZoneItem { path: swapped.sandbox.path(HIDDEN), ..item(&swapped.side, &swapped.sandbox, "home/c.txt") };

        // Nor is it called an unfinished copy: its owner would delete it.
        assert_eq!(swapped.discard(&half), []);
        assert_eq!(swapped.text(HIDDEN).as_deref(), Some("old"));
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_old_file_is_removed_though_its_id_changed() {
        let swapped = swapped();
        // The swap changed the id, and so does a program that only touches it.
        fs::set_permissions(swapped.sandbox.path(HIDDEN), Permissions::from_mode(0o600)).unwrap();
        assert_ne!(item(&swapped.side, &swapped.sandbox, HIDDEN).id, swapped.answered.id);

        assert_eq!(swapped.put_away(), []);

        assert_eq!(swapped.text(HIDDEN), None);
        assert_eq!(swapped.text("home/c.txt").as_deref(), Some("new"));
    }

    #[test]
    fn a_half_file_is_removed_though_its_id_changed() {
        let swapped = swapped();
        let half = item(&swapped.side, &swapped.sandbox, HIDDEN);
        fs::set_permissions(&half.path, Permissions::from_mode(0o600)).unwrap();

        assert_eq!(swapped.discard(&half), []);

        assert_eq!(swapped.text(HIDDEN), None);
    }

    #[test]
    fn what_is_gone_already_needs_no_line() {
        let swapped = swapped();
        let half = item(&swapped.side, &swapped.sandbox, HIDDEN);
        swapped.sandbox.tree.rename(&format!("sandbox/{HIDDEN}"), "sandbox/home/taken.txt").unwrap();

        assert_eq!(swapped.put_away(), []);
        assert_eq!(swapped.discard(&half), []);
        assert_eq!(swapped.text("home/taken.txt").as_deref(), Some("old"));
    }
}
