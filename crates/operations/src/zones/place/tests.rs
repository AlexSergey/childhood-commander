//! What is at the hidden name at the end of a Replace, and after a failure, on the disk: there the id of a file changes
//! with every act on it, which the zone in memory does not show.

use std::fs::{self, File, FileTimes, Permissions};
use std::io;
use std::os::fd::AsFd;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use commander_core::{
    NullTrace, OperationReport, REPORT_LEFT_ASIDE, REPORT_LEFT_EITHER, REPORT_LEFT_EMPTY, REPORT_ONE_OF_TWO,
    ReportLine, RunPolicies, RunTrace, ZoneKey, ZoneKind, ZonePlace,
};
use commander_testing::{FakeCopier, FakeTrash, FakeVolumes, ScriptedQuestions, apfs_volume, swap_items};
use rustix::io::Errno;

use super::*;
use crate::deletion::Renames;
use crate::deletion::plain::Plain;
use crate::executor::walk::Itself;
use crate::system::{MacSystem, System};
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
    let before = before_the_swap("old", Renames::System, Arc::new(MacSystem));
    let new = item(&before.side, &before.sandbox, HIDDEN);
    swap_items(before.side.files(), &new, &before.answered).unwrap();
    before
}

/// `home` right before that swap, the old file of the text `old`.
fn before_the_swap(old: &str, renames: Renames, system: Arc<dyn System>) -> Swapped {
    let sandbox = test_sandbox();
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
        volumes: Arc::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1))),
        trace: Arc::new(NullTrace),
    };
    let files = DiskFiles::new(Reach::Sandbox(sandbox.root.clone()), Arc::new(ports), sandbox.path("home"));
    let files = files.over(system).renaming(renames);
    let place = ZonePlace { key: ZoneKey::new("/"), kind: ZoneKind::StartupDisk, name: "Mac".to_owned() };
    write(&sandbox, HIDDEN, "new", 2);
    write(&sandbox, "home/c.txt", old, 1);
    let side = Side::on_disk(place, files);
    let answered = item(&side, &sandbox, "home/c.txt");
    Swapped { sandbox, side, answered }
}

fn item(side: &Side, sandbox: &TestSandbox, relative: &str) -> ZoneItem {
    side.files().look(&sandbox.path(relative), &CancelToken::new()).unwrap().unwrap()
}

/// No folder of this disk can be synced.
struct Unsynced;

impl System for Unsynced {
    fn full_sync(&self, _file: &File) -> io::Result<()> {
        Err(Errno::IO.into())
    }

    fn plain_sync(&self, _file: &File) -> io::Result<()> {
        Err(Errno::IO.into())
    }

    fn clear_lock(&self, path: &Path, was: &Itself) -> io::Result<Option<u32>> {
        MacSystem.clear_lock(path, was)
    }

    fn restore_flags(&self, path: &Path, flags: u32) -> io::Result<()> {
        MacSystem.restore_flags(path, flags)
    }
}

impl Swapped {
    /// The same, on a disk that renames as `renames` says.
    fn renaming(self, renames: Renames) -> Swapped {
        let disk = self.side.disk.as_ref().unwrap().at(&self.sandbox.path("home")).renaming(renames);
        Swapped { side: Side::on_disk(self.side.zone.place.clone(), disk), ..self }
    }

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
            trace: RunTrace::off(),
        };
        act(&mut run);
        run.report.lines
    }

    fn put_away(&self) -> Vec<ReportLine> {
        self.put_away_as(Some(&self.answered))
    }

    /// `was`: what was seen at the hidden name right after the swap.
    fn put_away_as(&self, was: Option<&ZoneItem>) -> Vec<ReportLine> {
        let (hidden, new) = (self.sandbox.path(HIDDEN), item(&self.side, &self.sandbox, "home/c.txt"));
        let facts = self.side.files().facts().unwrap();
        let mut acting = Acting::new(&self.side, &self.side, &facts, false);
        let lines = self.lines(|run| assert_eq!(put_away(run, &mut acting, &hidden, was, &new), None));
        // What was given a visible name is never replaced by this run, though its id changed with the rename.
        let visible = self.side.files().look(&self.sandbox.path("home/c (2).txt"), &CancelToken::new()).unwrap();
        assert!(visible.is_none_or(|visible| acting.placed_here(&visible)));
        lines
    }

    /// The swap and all that follows it, as a run does it. No later item of it replaces what it placed or showed.
    fn swap(&self) -> Vec<ReportLine> {
        let (target, new) = (self.sandbox.path("home/c.txt"), item(&self.side, &self.sandbox, HIDDEN));
        let facts = self.side.files().facts().unwrap();
        let mut acting = Acting::new(&self.side, &self.side, &facts, false);
        let lines = self.lines(|run| {
            let Ok(named) = swap_names(run, &mut acting, &new, &new, (&target, &self.answered)) else {
                unreachable!("the swap")
            };
            assert_eq!(finish(run, &mut acting, &new, &new, &target, named), None);
        });
        for path in ["home/c.txt", "home/c (2).txt"] {
            let there = self.side.files().look(&self.sandbox.path(path), &CancelToken::new()).unwrap();
            assert!(there.is_none_or(|there| acting.placed_here(&there)), "{path}");
        }
        lines
    }

    /// The swap, which stops: the lines, and the end.
    fn stopped(&self) -> (Vec<ReportLine>, Unplaced) {
        let (target, new) = (self.sandbox.path("home/c.txt"), item(&self.side, &self.sandbox, HIDDEN));
        let facts = self.side.files().facts().unwrap();
        let mut acting = Acting::new(&self.side, &self.side, &facts, false);
        let mut end = None;
        let lines = self.lines(|run| {
            end = swap_names(run, &mut acting, &new, &new, (&target, &self.answered)).err();
        });
        (lines, end.unwrap())
    }

    /// The line of the old file, which lies at `relative`.
    fn left_aside(&self, relative: &str) -> ReportLine {
        let at = TextArg::Path(self.sandbox.path(relative).to_string_lossy().into_owned());
        ReportLine { kind: LineKind::Failed, text: said(REPORT_LEFT_ASIDE, Path::new("c.txt")).with("old", at) }
    }

    /// The line of the old file, which is at one of the two.
    fn left_either(&self, (one, other): (&str, &str)) -> ReportLine {
        let at = |path: &str| TextArg::Path(self.sandbox.path(path).to_string_lossy().into_owned());
        let text = said(REPORT_LEFT_EITHER, Path::new("c.txt")).with("one", at(one)).with("other", at(other));
        ReportLine { kind: LineKind::Failed, text }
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

fn another_inode() -> Renames {
    Renames::Plain(Arc::new(Plain::another_inode()))
}

mod negative {
    use super::*;

    #[test]
    fn an_empty_old_file_made_visible_is_never_replaced_by_a_later_item() {
        // The folder is not synced, so the old one stays.
        let swapped = before_the_swap("", another_inode(), Arc::new(Unsynced));

        assert_eq!(swapped.swap(), [swapped.kept(REPORT_KEPT_REPLACED, "home/c (2).txt")]);

        assert_eq!(swapped.text("home/c (2).txt").as_deref(), Some(""));
        assert_eq!(swapped.text("home/c.txt").as_deref(), Some("new"));
    }

    #[test]
    fn an_empty_file_left_by_the_name_for_an_old_one_is_said() {
        let plain = Arc::new(Plain::fat().failing(1, Errno::IO).no_removal());
        let swapped = swapped().renaming(Renames::Plain(Arc::clone(&plain)));

        let lines = swapped.put_away_as(None);

        let left = ReportLine { kind: LineKind::Failed, text: said(REPORT_LEFT_EMPTY, Path::new("c (2).txt")) };
        assert_eq!(lines, [left, swapped.kept(REPORT_KEPT_REPLACED, HIDDEN)]);
        assert_eq!(plain.calls().len(), 3);
        assert_eq!(swapped.text(HIDDEN).as_deref(), Some("old"));
        assert_eq!(swapped.text("home/c (2).txt").as_deref(), Some(""));
    }

    /// It is remembered too (`put_away_as`), so no later item takes its place.
    #[test]
    fn an_old_file_made_visible_by_a_call_that_answers_an_error_is_said_at_both_names() {
        for plain in [Plain::fat().failing_once_done(1, Errno::IO), Plain::as_the_mac().denying(1)] {
            let swapped = swapped().renaming(Renames::Plain(Arc::new(plain)));

            let lines = swapped.put_away_as(None);

            let at = |path: &str| TextArg::Path(swapped.sandbox.path(path).to_string_lossy().into_owned());
            let text = said(REPORT_ONE_OF_TWO, Path::new("c.txt"))
                .with("zone", TextArg::Text("Mac".to_owned()))
                .with("one", at(HIDDEN))
                .with("other", at("home/c (2).txt"));
            assert_eq!(lines, [ReportLine { kind: LineKind::Failed, text }]);
            assert_eq!(swapped.text("home/c (2).txt").as_deref(), Some("old"));
        }
    }

    #[test]
    fn another_file_where_the_old_one_was_put_is_made_visible() {
        // Right before the swap it comes to the name, or right after it to where the old one is.
        for (nth, text, secs) in [("before", "his", 1), ("after", "his", 1), ("before", "", 7), ("after", "", 7)] {
            let old = if text.is_empty() { "" } else { "old" };
            let made = before_the_swap(old, Renames::System, Arc::new(MacSystem));
            write(&made.sandbox, "home/his", text, secs);
            let to = if nth == "before" { "home/c.txt" } else { HIDDEN };
            let (from, to) = (made.sandbox.path("home/his"), made.sandbox.path(to));
            let his = move || assert!(Command::new("/bin/mv").arg(&from).arg(&to).status().unwrap().success());
            let plain = Plain::another_inode();
            let plain = if nth == "before" { plain.before(1, his) } else { plain.after(1, his) };
            let swapped = made.renaming(Renames::Plain(Arc::new(plain)));

            assert_eq!(swapped.swap(), [swapped.kept(REPORT_KEPT_REPLACED, "home/c (2).txt")], "{nth} {text:?}");

            assert_eq!(swapped.text("home/c (2).txt").as_deref(), Some(text));
            assert_eq!(swapped.text("home/c.txt").as_deref(), Some("new"));
        }
    }

    #[test]
    fn a_file_put_at_the_name_right_before_the_renames_is_asked_about() {
        for plain in [Plain::fat(), Plain::hfs()] {
            let made = before_the_swap("old", Renames::System, Arc::new(MacSystem));
            write(&made.sandbox, "home/his", "his", 9);
            let (from, to) = (made.sandbox.path("home/his"), made.sandbox.path("home/c.txt"));
            let his = move || assert!(Command::new("/bin/mv").arg(&from).arg(&to).status().unwrap().success());
            let swapped = made.renaming(Renames::Plain(Arc::new(plain.before(1, his))));
            let (target, new) = (swapped.sandbox.path("home/c.txt"), item(&swapped.side, &swapped.sandbox, HIDDEN));
            let facts = swapped.side.files().facts().unwrap();
            let mut acting = Acting::new(&swapped.side, &swapped.side, &facts, false);

            let lines = swapped.lines(|run| {
                let named = swap_names(run, &mut acting, &new, &new, (&target, &swapped.answered));
                assert!(matches!(named, Ok(Named::Taken)));
            });

            assert_eq!(lines, []);
            assert_eq!(swapped.text("home/c.txt").as_deref(), Some("his"));
        }
    }

    /// The third rename fails: the new file has its name, and the old one lies aside.
    #[test]
    fn a_file_at_the_hidden_name_is_not_touched_after_a_swap_that_was_left_aside() {
        // Three calls for each of the first two renames on FAT, one on HFS+.
        for (plain, nth) in [(Plain::fat(), 7), (Plain::hfs(), 3)] {
            let made = before_the_swap("old", Renames::System, Arc::new(MacSystem));
            write(&made.sandbox, "home/his", "his", 9);
            let (from, to) = (made.sandbox.path("home/his"), made.sandbox.path(HIDDEN));
            let his = move || assert!(Command::new("/bin/mv").arg(&from).arg(&to).status().unwrap().success());
            let swapped = made.renaming(Renames::Plain(Arc::new(plain.before(nth, his))));

            assert_eq!(swapped.swap(), [swapped.left_aside("home/c (2).txt")]);

            assert_eq!(swapped.text(HIDDEN).as_deref(), Some("his"));
            assert_eq!(swapped.text("home/c (2).txt").as_deref(), Some("old"));
            assert_eq!(swapped.text("home/c.txt").as_deref(), Some("new"));
        }
    }

    #[test]
    fn an_old_file_left_aside_is_said_and_never_tried_again() {
        for double in [Plain::fat as fn() -> Plain, Plain::hfs] {
            // With a visible name, and without one.
            let aside = "home/.c.txt.ccold-0-1";
            for (plain, at, is_sure) in [
                (double().failing(2, Errno::IO).failing(3, Errno::IO), "home/c (2).txt", true),
                (double().failing(2, Errno::IO).failing(3, Errno::IO).failing(4, Errno::IO), aside, true),
                // It got it, and the disk said that it did not: both places are named.
                (
                    double().failing(2, Errno::IO).failing(3, Errno::IO).failing_once_done(4, Errno::IO),
                    "home/c (2).txt",
                    false,
                ),
            ] {
                let made = before_the_swap("old", Renames::System, Arc::new(MacSystem));
                let swapped = made.renaming(Renames::Plain(Arc::new(plain)));

                let (lines, unplaced) = swapped.stopped();

                // Our new file is of no use where it is: the caller removes it.
                let Unplaced::Ours(Stop::End(ItemEnd::Fail(text))) = unplaced else { unreachable!("another end") };
                let line =
                    if is_sure { swapped.left_aside(at) } else { swapped.left_either((aside, "home/c (2).txt")) };
                assert_eq!((lines, text), (Vec::new(), line.text));
                assert_eq!(swapped.text(at).as_deref(), Some("old"));
                assert_eq!(swapped.text(HIDDEN).as_deref(), Some("new"));
                assert_eq!(swapped.text("home/c.txt"), None);
            }
        }
    }

    #[test]
    fn an_old_file_that_may_be_at_the_hidden_name_is_neither_touched_nor_called_a_copy() {
        let made = before_the_swap("old", Renames::System, Arc::new(MacSystem));
        let home = made.sandbox.path("home");
        let allow = |path: &Path, mode| fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
        let shut = move || allow(&home, 0o000);
        let plain = Plain::as_the_mac().denying(1).after(1, shut);
        let swapped = made.renaming(Renames::Plain(Arc::new(plain)));

        let (lines, unplaced) = swapped.stopped();

        allow(&swapped.sandbox.path("home"), 0o755);
        let Unplaced::Unknown(ItemEnd::Fail(text)) = unplaced else { unreachable!("another end") };
        assert_eq!((lines, text), (Vec::new(), swapped.left_either(("home/c.txt", HIDDEN)).text));
        assert_eq!(swapped.text(HIDDEN).as_deref(), Some("old"));
    }

    #[test]
    fn an_old_file_that_could_not_be_looked_at_after_the_swap_is_shown_and_never_removed() {
        let swapped = swapped();

        let lines = swapped.put_away_as(None);

        assert_eq!(lines, [swapped.kept(REPORT_KEPT_REPLACED, "home/c (2).txt")]);
        assert_eq!(swapped.text("home/c (2).txt").as_deref(), Some("old"));
    }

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
            let end = put_away(run, &mut acting, &hidden, Some(&swapped.answered), &new);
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
    fn an_empty_old_file_is_removed_after_the_swap() {
        let swapped = before_the_swap("", another_inode(), Arc::new(MacSystem));

        assert_eq!(swapped.swap(), []);

        assert_eq!(swapped.text(HIDDEN), None);
        assert_eq!(swapped.text("home/c.txt").as_deref(), Some("new"));
        assert_eq!(swapped.text("home/c (2).txt"), None);
    }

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
