//! Whole runs with a Replace on a disk without a swap (`Plain::fat()`, `Plain::hfs()`, and `Plain::ntfs()`, which is
//! asked for one and refuses it): after every stop the old bytes are at their name or where the report says, and no old
//! file goes before its new one is on the disk.

use commander_core::{
    CancelToken, OPERATION_STOPPED, REPORT_FAILED_BEING_WRITTEN, REPORT_KEPT_REPLACED_UNKNOWN,
    REPORT_KEPT_REPLACED_UNKNOWN_UNLOCKED, REPORT_LEFT_ASIDE, REPORT_LEFT_EMPTY, core_text,
};

use super::*;
use crate::deletion::plain::Call;
use crate::disk_copier::io_error;

/// Every operation with a Replace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    Copied,
    /// A copy within the volume.
    Cloned,
    /// A move from another volume.
    Moved,
    /// A move within the volume.
    Within,
    /// A saved list.
    List,
}

use How::{Cloned, Copied, List, Moved, Within};

const HOW: [How; 5] = [Copied, Cloned, Moved, Within, List];

/// A disk without a swap: its double, and how many calls one rename onto a free name takes.
type Double = (&'static str, fn() -> Plain, usize);

const FAT: Double = ("fat", Plain::fat, 3);
const HFS: Double = ("hfs", Plain::hfs, 1);
const EXFAT: Double = ("exfat", || Plain::named("exfat"), 3);
const DISKS: [Double; 3] = [FAT, EXFAT, HFS];
/// Asked for a swap first, which it refuses: not in `DISKS`, whose calls are counted without it.
const NTFS: Double = ("ntfs", Plain::ntfs, 3);

const TARGET: &str = "dst/a.txt";
const VISIBLE: &str = "dst/a (2).txt";
const TEMPORARY: &str = "dst/.a.txt.ccpart-1-1";
const ASIDE: &str = "dst/.a.txt.ccold-1-1";

/// The first call of the `nth` rename, from 1; its last one is right before the next's first.
fn first((_, _, calls): Double, nth: usize) -> usize {
    1 + calls * (nth - 1)
}

impl How {
    /// The disk of it: the new `a.txt` beside `dst` and the old one in it.
    fn disk(self, old: &str) -> Disk {
        self.disk_of(&[("a.txt", "new\n"), (TARGET, old)])
    }

    fn disk_of(self, files: &[(&str, &str)]) -> Disk {
        Disk { same_volume: matches!(self, Cloned | Within), ..disk(files) }
    }

    fn operation(self, disk: &Disk) -> Operation {
        match self {
            Copied | Cloned => disk.copy(&["a.txt"]),
            Moved | Within => disk.moving(&["a.txt"]),
            List => {
                let lines = fs::read_to_string(disk.path("a.txt")).unwrap();
                let lines = lines.lines().map(str::to_owned).collect();
                Operation::WriteText { parent: disk.at("dst"), name: "a.txt".to_owned(), lines }
            }
        }
    }

    /// Its questions answered by `replies`.
    fn questions(self, replies: &[ScriptedReply]) -> ScriptedQuestions {
        if self == List { ScriptedQuestions::new(replies.to_vec()) } else { answers(replies) }
    }

    /// Where the new file comes from, by its last rename.
    fn came_from(self) -> &'static str {
        if self == Within { "a.txt" } else { TEMPORARY }
    }

    fn is_move(self) -> bool {
        matches!(self, Moved | Within)
    }

    /// The run over `plain`, and its report however it ended.
    fn run(self, disk: Disk, plain: Plain, replies: &[ScriptedReply]) -> (Disk, OperationReport, usize) {
        self.run_answering(disk, plain, replies, well())
    }

    fn run_answering(
        self,
        disk: Disk,
        plain: Plain,
        replies: &[ScriptedReply],
        answer: crate::system::watched::Answer,
    ) -> (Disk, OperationReport, usize) {
        let disk = over(disk, plain).0;
        let questions = self.questions(replies);
        let ran = disk.run(&self.operation(&disk), &questions, answer);
        let report = report_of(ran.result);
        (disk, report, questions.questions().len() - usize::from(self != List))
    }

    /// The tree: `rest`, and the source where it has to be.
    fn tree(self, rest: &[&str], is_done: bool) -> Vec<String> {
        let source = if self.is_move() && is_done { None } else { Some("a.txt=new\n") };
        let mut files: Vec<String> = source.into_iter().chain(rest.iter().copied()).map(str::to_owned).collect();
        files.sort();
        files
    }
}

/// The report of a run; why one failed is its last line.
fn report_of(result: Result<OperationReport, OperationError>) -> OperationReport {
    match result {
        Ok(report) => report,
        Err(OperationError::Failed { reason, report }) => {
            let mut report = *report;
            report.lines.push(failed(reason));
            report
        }
        other => unreachable!("{other:?}"),
    }
}

/// The old `a.txt` lies at `at`, as a Replace stopped.
fn left_aside(disk: &Disk, at: &str) -> ReportLine {
    let at = TextArg::Path(disk.path(at).to_string_lossy().into_owned());
    failed(said(REPORT_LEFT_ASIDE, Path::new("a.txt")).with("old", at))
}

/// The old `a.txt` is at `TARGET` or where the new one came from.
fn either(disk: &Disk, how: How) -> ReportLine {
    left_either(disk, "a.txt", (TARGET, how.came_from()))
}

fn broke(errno: Errno) -> ReportLine {
    failed(io_error(&errno.into()).text("a.txt"))
}

fn key(answer: AnswerKey) -> ScriptedReply {
    ScriptedReply::key(answer)
}

fn lock(disk: &Disk, path: &str) {
    set_lock(&disk.path(path), commander_macos::UF_IMMUTABLE);
}

/// Whether what is at `path` was locked; it is not any more, so that the tree can go.
fn unlocked(disk: &Disk, path: &str) -> bool {
    let was = is_locked(&disk.path(path));
    set_lock(&disk.path(path), 0);
    was
}

mod negative {
    use super::*;

    #[test]
    fn an_old_file_left_aside_gets_a_visible_name_and_its_line() {
        for double in DISKS {
            for how in HOW {
                // The second rename and the way back fail, or the third one alone.
                let (disk, report, asked) = how.run(
                    how.disk("old"),
                    double.1().failing(2, Errno::IO).failing(3, Errno::IO),
                    &[replace(), key(AnswerKey::Retry)],
                );
                assert_eq!(report.lines, [left_aside(&disk, VISIBLE), broke(Errno::IO)], "{} {how:?}", double.0);
                assert_eq!((report.items_done, asked), (0, 1));
                assert_eq!(disk.files(), how.tree(&["dst/a (2).txt=old"], false));

                let (disk, report, asked) = how.run(how.disk("old"), double.1().failing(3, Errno::IO), &[replace()]);
                assert_eq!(report.lines, [left_aside(&disk, VISIBLE)], "{} {how:?}", double.0);
                assert_eq!((report.items_done, asked), (1, 1));
                assert_eq!(disk.files(), how.tree(&["dst/a (2).txt=old", "dst/a.txt=new\n"], true));
            }
        }
    }

    #[test]
    fn one_that_gets_none_is_said_where_it_hides() {
        for double in DISKS {
            for how in HOW {
                let stopped = || double.1().failing(3, Errno::IO).failing(4, Errno::IO);
                let (disk, report, _) = how.run(how.disk("old"), stopped(), &[replace()]);
                assert_eq!(report.lines, [left_aside(&disk, ASIDE)], "{} {how:?}", double.0);
                assert_eq!(disk.files(), how.tree(&["dst/.a.txt.ccold-1-1=old", "dst/a.txt=new\n"], true));

                // No more acts on a disk that is gone; what is not seen any more is named all the same.
                let gone = double.1().gone_from(first(double, 2));
                let (disk, report, _) = how.run(how.disk("old"), gone, &[replace()]);
                assert_eq!(report.lines, [left_aside(&disk, ASIDE), broke(Errno::NXIO)], "{} {how:?}", double.0);
                assert_eq!(disk.files(), how.tree(&["dst/.a.txt.ccold-1-1=old"], false));
            }
        }
    }

    #[test]
    fn an_empty_file_that_stays_beside_the_old_one_has_its_line() {
        let empty = |name: &str| failed(said(REPORT_LEFT_EMPTY, Path::new(name)));
        for how in HOW {
            let (disk, report, asked) =
                how.run(how.disk("old"), Plain::fat().failing(2, Errno::IO).no_removal(), &[replace()]);
            assert_eq!(report.lines, [empty("a.txt"), left_aside(&disk, VISIBLE), broke(Errno::IO)], "{how:?}");
            assert_eq!((report.items_done, asked), (0, 1));
            assert_eq!(disk.files(), how.tree(&["dst/a (2).txt=old", "dst/a.txt="], false));

            // One for the old file itself: nothing was renamed, and no other try is asked for.
            let (disk, report, asked) =
                how.run(how.disk("old"), Plain::fat().failing(1, Errno::IO).no_removal(), &[replace()]);
            assert_eq!(report.lines, [empty(".a.txt.ccold-1-1"), broke(Errno::IO)], "{how:?}");
            assert_eq!((report.items_done, asked), (0, 1));
            assert_eq!(disk.files(), how.tree(&["dst/.a.txt.ccold-1-1=", "dst/a.txt=old"], false));
        }
    }

    #[test]
    fn an_old_file_left_aside_is_never_replaced_by_a_later_item() {
        for double in DISKS {
            for how in [Copied, Moved, Within] {
                for is_locked in [false, true] {
                    // Its lock, once it is set back, gives an empty file another inode on FAT.
                    let old = if is_locked { "" } else { "old" };
                    let disk = how.disk_of(&[("a.txt", "new\n"), ("a (2).txt", "second"), (TARGET, old)]);
                    set_lock(&disk.path(TARGET), if is_locked { commander_macos::UF_IMMUTABLE } else { 0 });
                    let disk = over(disk, double.1().failing(3, Errno::IO)).0;
                    let items = ["a.txt", "a (2).txt"];
                    let operation = if how.is_move() { disk.moving(&items) } else { disk.copy(&items) };
                    let questions = answers(&[replace_all(), replace_all()]);

                    let ran = disk.run(&operation, &questions, well());

                    let exists = failed(said(REPORT_FAILED_EXISTS, Path::new("a (2).txt")));
                    let lines = &ran.report().lines;
                    let is_still_locked = unlocked(&disk, VISIBLE);
                    assert_eq!(lines, &[left_aside(&disk, VISIBLE), exists], "{} {how:?} {is_locked}", double.0);
                    assert_eq!(is_still_locked, is_locked);
                    let files = disk.files();
                    assert!(files.contains(&format!("{VISIBLE}={old}")), "{files:?}");
                    assert!(files.contains(&"a (2).txt=second".to_owned()), "{files:?}");
                }
            }
        }
    }

    #[test]
    fn a_replace_left_aside_is_never_tried_again() {
        for double in DISKS {
            for how in HOW {
                for plain in [
                    double.1().failing(2, Errno::IO).failing(3, Errno::IO),
                    double.1().failing(3, Errno::IO),
                    double.1().gone_once_done(first(double, 2) - 1),
                ] {
                    let (_, _, asked) = how.run(how.disk("old"), plain, &[replace(), key(AnswerKey::Retry)]);
                    assert_eq!(asked, 1, "{} {how:?}", double.0);
                }
            }
        }
    }

    #[test]
    fn it_never_ends_the_run_refused() {
        for double in DISKS {
            for how in [Copied, Moved, Within] {
                // The next item finds a link in place of the destination, where the reach refuses.
                let files = [("a.txt", "new\n"), ("b.txt", "b"), (TARGET, "old"), ("elsewhere/x", "x")];
                let disk = how.disk_of(&files);
                let aside = renamed(&disk, "dst", "aside");
                let (dst, elsewhere) = (disk.path("dst"), disk.path("elsewhere"));
                let linked = move || {
                    aside();
                    symlink(&elsewhere, &dst).unwrap();
                };
                let plain = double.1().failing(2, Errno::IO).failing(3, Errno::IO);
                let disk = over(disk, plain.after(first(double, 4) - 1, linked)).0;
                let items = ["a.txt", "b.txt"];
                let operation = if how.is_move() { disk.moving(&items) } else { disk.copy(&items) };

                let ran = disk.run(&operation, &answers(&[replace()]), well());

                let Err(OperationError::Failed { reason, report }) = ran.result else {
                    unreachable!("{how:?} {:?}", ran.result)
                };
                assert_eq!(reason.key(), core_text(OPERATION_STOPPED).key());
                assert!(report.lines.contains(&left_aside(&disk, ASIDE)), "{:?}", report.lines);
                assert_eq!(fs::read_to_string(disk.path("aside/.a.txt.ccold-1-1")).unwrap(), "old");
            }
        }
    }

    #[test]
    fn a_source_stays_when_the_new_one_was_not_placed() {
        for double in DISKS {
            for how in [Moved, Within] {
                // The name is taken by another program, so the old one cannot go back.
                let disk = how.disk_of(&[("a.txt", "new\n"), ("his", "his"), (TARGET, "old")]);
                let his = renamed(&disk, "his", TARGET);

                let (disk, report, _) = how.run(disk, double.1().before(first(double, 2), his), &[replace()]);

                assert_eq!(report.lines, [left_aside(&disk, VISIBLE), broke(Errno::EXIST)], "{} {how:?}", double.0);
                assert_eq!(report.items_done, 0);
                assert_eq!(disk.files(), ["a.txt=new\n", "dst/a (2).txt=old", "dst/a.txt=his"]);
            }
        }
    }

    #[test]
    fn an_item_counts_when_the_new_one_was_placed() {
        for double in DISKS {
            for how in [Copied, Moved, Within] {
                let (disk, report, _) = how.run(how.disk("old"), double.1().failing(3, Errno::IO), &[replace()]);

                assert_eq!(report.done, [disk.path("a.txt")], "{} {how:?}", double.0);
                assert_eq!(disk.path("a.txt").exists(), !how.is_move());
            }
        }
    }

    #[test]
    fn a_file_put_at_the_temporary_name_is_never_removed() {
        for double in DISKS {
            for how in [Copied, Cloned, Moved, List] {
                let disk = how.disk_of(&[("a.txt", "new\n"), ("his", "his"), (TARGET, "old")]);
                let his = renamed(&disk, "his", TEMPORARY);

                let (disk, report, _) = how.run(disk, double.1().before(first(double, 3), his), &[replace()]);

                assert_eq!(report.lines, [left_aside(&disk, VISIBLE)], "{} {how:?}", double.0);
                let files = ["dst/.a.txt.ccpart-1-1=his", "dst/a (2).txt=old", "dst/a.txt=new\n"];
                assert_eq!(disk.files(), how.tree(&files, true));
            }
        }
    }

    #[test]
    fn a_file_put_at_the_sources_path_is_never_removed() {
        for double in DISKS {
            let disk = || Within.disk_of(&[("a.txt", "new\n"), ("his", "his"), (TARGET, "old")]);
            let before = disk();
            let his = renamed(&before, "his", "a.txt");

            let (left, report, _) = Within.run(before, double.1().before(first(double, 3), his), &[replace()]);

            assert_eq!((report.lines, report.items_done), (vec![left_aside(&left, VISIBLE)], 1), "{}", double.0);
            assert_eq!(left.files(), ["a.txt=his", "dst/a (2).txt=old", "dst/a.txt=new\n"]);

            // At either sync, over the old one: it is where its owner put it, and stays there, with no lock of the old
            // one; the old one is never said to be there.
            for sync in ["plain dst/a.txt", "full dst"] {
                for is_locked in [false, true] {
                    let during = disk();
                    if is_locked {
                        lock(&during, TARGET);
                    }
                    let his = renamed(&during, "his", "a.txt");
                    let replies = if is_locked { vec![replace(), replace()] } else { vec![replace()] };

                    let (left, report, _) = Within.run_answering(during, double.1(), &replies, at(sync, his));

                    // The old one's lock, taken off for the Replace, is not set back where nobody knows it is.
                    let key =
                        if is_locked { REPORT_KEPT_REPLACED_UNKNOWN_UNLOCKED } else { REPORT_KEPT_REPLACED_UNKNOWN };
                    let lost = failed(said(key, &left.path(TARGET)));
                    assert_eq!(report.lines, [lost], "{} {sync} {is_locked}", double.0);
                    assert!(!unlocked(&left, "a.txt"), "{} {sync} {is_locked}", double.0);
                    assert_eq!(left.files(), ["a.txt=his", "dst/a.txt=new\n"]);
                }
            }
        }
    }

    #[test]
    fn an_old_file_put_back_at_its_hidden_name_is_said_there() {
        for double in DISKS {
            // At the sync, another program puts the old one back where the renames hid it, and his at the source's path.
            let disk = Within.disk_of(&[("a.txt", "new\n"), ("his", "his"), (TARGET, "old")]);
            let (back, his) = (renamed(&disk, "a.txt", ASIDE), renamed(&disk, "his", "a.txt"));
            let act = move || {
                back();
                his();
            };

            let (disk, report, _) = Within.run_answering(disk, double.1(), &[replace()], at("full dst", act));

            assert_eq!(report.lines, [old_kept(&disk.path(TARGET), &disk.path(VISIBLE))], "{}", double.0);
            assert_eq!(disk.files(), ["a.txt=his", "dst/a (2).txt=old", "dst/a.txt=new\n"]);
        }
    }

    #[test]
    fn an_old_file_the_last_rename_may_have_moved_is_named_where_it_is() {
        for double in DISKS {
            for how in HOW {
                // The third rename is done, and then nobody can look.
                let gone = double.1().gone_once_done(first(double, 4) - 1);

                let (disk, report, _) = how.run(how.disk("old"), gone, &[replace()]);

                assert_eq!(report.lines.first(), Some(&left_aside(&disk, how.came_from())), "{} {how:?}", double.0);
                assert_eq!(fs::read_to_string(disk.path(how.came_from())).unwrap(), "old");
            }
        }
    }

    #[test]
    fn an_item_put_at_the_name_since_the_answer_is_asked_about() {
        for double in [FAT, HFS, ("apfs", Plain::as_the_mac, 1)] {
            for how in HOW {
                // Right before the old one goes aside.
                let disk = how.disk_of(&[("a.txt", "new\n"), ("his", "his"), (TARGET, "old")]);
                let his = renamed(&disk, "his", TARGET);
                if double.0 != "apfs" {
                    let (disk, report, asked) =
                        how.run(disk, double.1().before(1, his), &[replace(), key(AnswerKey::Skip)]);
                    assert_eq!((report.items_done, asked), (0, if how == List { 1 } else { 2 }), "{how:?}");
                    assert_eq!(disk.files(), how.tree(&["dst/a.txt=his"], false));
                }
            }
            for how in HOW {
                // While the question waits it was written to, as long as before: its date alone tells it.
                let disk = over(how.disk("old"), double.1()).0;
                date(&disk, TARGET, 1000);
                let target = disk.path(TARGET);
                let script = how.questions(&[replace(), key(AnswerKey::Skip)]);
                let write = || fs::write(&target, "his").unwrap();
                let questions = Meanwhile { script, nth: usize::from(how != List), act: write };

                let ran = disk.run(&how.operation(&disk), &questions, well());

                assert_eq!(report_of(ran.result).items_done, 0, "{} {how:?}", double.0);
                assert_eq!(questions.script.questions().len(), if how == List { 1 } else { 3 });
                assert_eq!(disk.files(), how.tree(&["dst/a.txt=his"], false));
            }
        }
    }

    #[test]
    fn a_lock_goes_back_where_the_old_one_lies() {
        for double in DISKS {
            for how in HOW {
                for old in ["old", ""] {
                    for (plain, at) in [
                        (double.1().failing(1, Errno::IO), TARGET),
                        (double.1().failing(2, Errno::IO), TARGET),
                        (double.1().failing(3, Errno::IO).failing(4, Errno::IO), ASIDE),
                        (double.1().failing(3, Errno::IO), VISIBLE),
                    ] {
                        let disk = how.disk(old);
                        lock(&disk, TARGET);

                        let (disk, _, _) = how.run(disk, plain, &[replace(), replace(), key(AnswerKey::Skip)]);

                        assert!(unlocked(&disk, at), "{} {how:?} {old:?} {at}", double.0);
                        assert_eq!(fs::read_to_string(disk.path(at)).unwrap(), old);
                        assert!(at == TARGET || !unlocked(&disk, TARGET));
                    }
                }
            }
        }
    }

    #[test]
    fn a_lock_goes_back_when_the_name_was_taken_for_a_moment() {
        for double in DISKS {
            for how in HOW {
                let disk = how.disk_of(&[("a.txt", "new\n"), ("his", "his"), (TARGET, "old")]);
                lock(&disk, TARGET);
                let (come, go) = (renamed(&disk, "his", TARGET), renamed(&disk, TARGET, "his"));
                let nth = first(double, 2);

                let plain = double.1().before(nth, come).after(nth, go);
                let (disk, report, _) = how.run(disk, plain, &[replace(), replace(), key(AnswerKey::Skip)]);

                assert!(unlocked(&disk, TARGET), "{} {how:?}", double.0);
                assert_eq!(report.items_done, 0);
                assert_eq!(disk.files(), how.tree(&["dst/a.txt=old", "his=his"], false));
            }
        }
    }

    #[test]
    fn a_lock_never_goes_on_another_item() {
        for double in DISKS {
            for how in HOW {
                // Before the old one goes aside, and before the new one takes the name.
                for nth in [1, 2] {
                    let disk = how.disk_of(&[("a.txt", "new\n"), ("his", "his"), (TARGET, "old")]);
                    lock(&disk, TARGET);
                    let his = renamed(&disk, "his", TARGET);
                    let plain = double.1().before(first(double, nth), his);

                    let (disk, _, _) = how.run(disk, plain, &[replace(), replace(), key(AnswerKey::Skip)]);

                    assert!(!unlocked(&disk, TARGET), "{} {how:?} {nth}", double.0);
                    assert_eq!(fs::read_to_string(disk.path(TARGET)).unwrap(), "his");
                    assert!(nth == 1 || unlocked(&disk, VISIBLE));
                }
            }
        }
    }

    #[test]
    fn a_move_within_the_volume_keeps_the_old_one_when_the_disk_does_not_confirm() {
        for double in DISKS {
            for sync in ["plain dst/a.txt", "full dst"] {
                let (disk, report, _) =
                    Within.run_answering(Within.disk("old"), double.1(), &[replace()], broken(sync));

                assert_eq!(report.lines, [old_kept(&disk.path(TARGET), &disk.path(VISIBLE))], "{} {sync}", double.0);
                assert_eq!(report.items_done, 1);
                assert_eq!(disk.files(), ["dst/a (2).txt=old", "dst/a.txt=new\n"]);
            }
            // The new one left its place, or was written to, while it was handed to the disk.
            for to in ["dst/away", TARGET] {
                let disk = Within.disk_of(&[("a.txt", "new\n"), ("his", "his"), (TARGET, "old")]);
                let act =
                    if to == TARGET { renamed_boxed(&disk, "his", TARGET) } else { renamed_boxed(&disk, TARGET, to) };

                let (disk, report, _) = Within.run_answering(disk, double.1(), &[replace()], at("full dst", act));

                assert_eq!(report.lines, [old_kept(&disk.path(TARGET), &disk.path(VISIBLE)), failed(changed("a.txt"))]);
                assert_eq!(report.items_done, 0);
                assert!(disk.files().contains(&"dst/a (2).txt=old".to_owned()));
            }
        }
    }

    #[test]
    fn no_old_file_goes_before_the_new_one_is_on_the_disk() {
        for double in DISKS {
            for how in HOW {
                let disk = over(how.disk("old"), double.1()).0;

                let ran = disk.run(&how.operation(&disk), &how.questions(&[replace()]), well());

                let file = if how == Within { "plain dst/a.txt" } else { "plain dst/.a.txt.ccpart-1-1" };
                let file = if how == List { "full dst/.a.txt.ccpart-1-1" } else { file };
                assert_eq!(ran.order(), [file, "full dst"], "{} {how:?}", double.0);
                let (_, last) = ran.syncs.last().unwrap();
                assert!(
                    last.contains(&format!("{}=old", how.came_from())) && last.contains(&"dst/a.txt=new\n".to_owned())
                );
                assert!(!disk.files().iter().any(|file| file.ends_with("=old")));
            }
        }
    }

    #[test]
    fn a_cancel_in_the_middle_of_a_replace_is_looked_at_after_it() {
        for double in DISKS {
            for how in HOW {
                for nth in 1..first(double, 4) {
                    let cancel = CancelToken::new();
                    let pressed = cancel.clone();
                    let disk = over(how.disk("old"), double.1().after(nth, move || pressed.cancel())).0;

                    let questions = how.questions(&[replace()]);
                    disk.run_until(&how.operation(&disk), &questions, well(), &cancel);

                    assert_eq!(disk.files(), how.tree(&["dst/a.txt=new\n"], true), "{} {how:?} {nth}", double.0);
                }
            }
        }
    }

    #[test]
    fn a_retry_after_a_replace_that_was_taken_back_is_done() {
        for double in DISKS {
            for how in [Copied, Cloned, Moved] {
                for (old, is_locked) in [("old", false), ("old", true), ("", false), ("", true)] {
                    let disk = how.disk(old);
                    set_lock(&disk.path(TARGET), if is_locked { commander_macos::UF_IMMUTABLE } else { 0 });
                    // An empty one that was renamed has another inode on FAT, so it is asked about again.
                    let again = [replace(), replace()];
                    let replies = if is_locked { vec![replace(), replace()] } else { vec![replace()] };
                    let replies = [replies, vec![key(AnswerKey::Retry)], again.to_vec()].concat();

                    let (disk, report, asked) = how.run(disk, double.1().failing(2, Errno::IO), &replies);

                    let locks = usize::from(is_locked);
                    let is_asked_again = old.is_empty() && double.0 == "fat";
                    let expected = 2 + locks + if is_asked_again { 1 + locks } else { 0 };
                    assert_eq!((report.items_done, asked), (1, expected), "{} {how:?} {old:?} {is_locked}", double.0);
                    assert_eq!(disk.files(), how.tree(&["dst/a.txt=new\n"], true));
                }
            }
        }
    }

    /// The old file may be at the temporary name: it is named, and never called a part of the copy.
    #[test]
    fn an_old_file_is_never_called_an_unfinished_copy() {
        for how in HOW {
            // The swap answers an error, done or not, and then nobody can look.
            for (is_done, folder) in [(true, ""), (false, ""), (true, "dst")] {
                // From where the source is the old one is seen: that is known.
                if (how, folder) == (Within, "dst") {
                    continue;
                }
                let disk = how.disk("old");
                let shut = disk.path(folder);
                let plain = Plain::as_the_mac();
                let plain = if is_done { plain.denying(1) } else { plain.refusing(Errno::IO) };

                let (disk, report, asked) =
                    how.run(disk, plain.after(1, move || set_mode(&shut, 0o000)), &[replace(), key(AnswerKey::Retry)]);

                set_mode(&disk.path(folder), 0o755);
                assert_eq!(report.lines, [either(&disk, how), broke(Errno::IO)], "{how:?} {is_done} {folder:?}");
                assert_eq!((report.items_done, asked), (0, 1));
                let (target, from) = if is_done { ("new\n", "old") } else { ("old", "new\n") };
                let files = disk.files();
                assert!(files.contains(&format!("{TARGET}={target}")), "{files:?}");
                assert!(files.contains(&format!("{}={from}", how.came_from())), "{files:?}");
            }
        }
    }

    /// The rename to the visible name answers an error, done or not, and then nobody can look.
    #[test]
    fn an_old_file_nobody_can_look_for_is_said_at_both_names() {
        for how in [Copied, Moved, List] {
            let disk = how.disk("old");
            let dst = disk.path("dst");
            // The three renames, the last one failing, then the fourth.
            let plain = Plain::hfs().failing(3, Errno::IO).failing_once_done(4, Errno::IO);

            let (disk, report, _) = how.run(disk, plain.after(4, move || set_mode(&dst, 0o000)), &[replace()]);

            set_mode(&disk.path("dst"), 0o755);
            assert_eq!(report.lines.first(), Some(&left_either(&disk, "a.txt", (ASIDE, VISIBLE))), "{how:?}");
            assert!(disk.files().contains(&"dst/a (2).txt=old".to_owned()));
        }
    }

    /// On FAT a refused swap makes the next one of the same name hang in the kernel for good.
    #[test]
    fn a_disk_without_a_swap_is_never_asked_for_one() {
        for double in DISKS {
            for how in HOW {
                let (disk, plain) = over(how.disk("old"), double.1());
                for _ in 0..2 {
                    disk.write("a.txt", "new\n");

                    let ran = disk.run(&how.operation(&disk), &how.questions(&[replace()]), well());

                    assert_eq!(ran.report().lines, [], "{} {how:?}", double.0);
                    assert_eq!(disk.files(), how.tree(&["dst/a.txt=new\n"], true));
                }
                assert!(!plain.calls().contains(&Call::Swap), "{} {how:?}: {:?}", double.0, plain.calls());
                assert_eq!(plain.calls().len(), 2 * (first(double, 4) - 1));
            }
        }
    }

    /// A disk that refuses the swap is asked again for every item, and each Replace goes the three renames.
    #[test]
    fn a_disk_that_refuses_the_swap_is_asked_for_every_item() {
        for how in HOW {
            let (disk, plain) = over(how.disk("old"), Plain::ntfs());
            for _ in 0..2 {
                disk.write("a.txt", "new\n");

                let ran = disk.run(&how.operation(&disk), &how.questions(&[replace()]), well());

                assert_eq!(ran.report().lines, [], "{how:?}");
                assert_eq!(disk.files(), how.tree(&["dst/a.txt=new\n"], true));
            }
            let swaps = plain.calls().iter().filter(|call| **call == Call::Swap).count();
            assert_eq!(swaps, 2, "{how:?}: {:?}", plain.calls());
        }
    }

    #[test]
    fn a_disk_whose_file_system_cannot_be_told_loses_nothing() {
        for how in HOW {
            let (disk, plain) = over(how.disk("old"), Plain::fat().untold(Errno::IO));

            let questions = how.questions(&[replace(), key(AnswerKey::Skip)]);
            let ran = disk.run(&how.operation(&disk), &questions, well());

            let report = report_of(ran.result);
            assert_eq!(report.items_done, 0);
            assert_eq!(report.lines.iter().map(|line| &line.text).collect::<Vec<_>>(), [&broke(Errno::IO).text]);
            assert_eq!(plain.calls(), [], "{how:?}");
            assert_eq!(disk.files(), how.tree(&["dst/a.txt=old"], false));
        }
    }

    /// At every question the item at the name is another one by then, or the same one, written to.
    #[test]
    fn an_item_that_is_written_to_all_the_time_is_said_so() {
        for double in [FAT, HFS, ("apfs", Plain::as_the_mac, 1)] {
            for how in HOW {
                for is_another in [false, true] {
                    let disk = over(how.disk("old"), double.1()).0;
                    let asked = std::sync::atomic::AtomicUsize::new(0);
                    let act = || {
                        let nth = asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        let text = "x".repeat(10 + nth);
                        if is_another {
                            fs::write(disk.path("his"), &text).unwrap();
                            renamed(&disk, "his", TARGET)();
                        } else {
                            fs::write(disk.path(TARGET), &text).unwrap();
                        }
                    };
                    let questions = EachTime { script: how.questions(&vec![replace(); 9]), act };

                    let ran = disk.run(&how.operation(&disk), &questions, well());

                    let key = if is_another { REPORT_FAILED_EXISTS } else { REPORT_FAILED_BEING_WRITTEN };
                    let report = report_of(ran.result);
                    assert_eq!(report.lines, [failed(said(key, Path::new("a.txt")))], "{} {how:?}", double.0);
                    let count = questions.script.questions().len();
                    assert_eq!(count, if how == List { 1 } else { 4 }, "{} {how:?}", double.0);
                    let last = "x".repeat(9 + count);
                    assert_eq!(disk.files(), how.tree(&[&format!("{TARGET}={last}")], false));
                }
            }
        }
    }

    #[test]
    fn one_old_file_that_was_kept_has_one_line() {
        for how in [Copied, Cloned, Moved, List] {
            // It gets no visible name either.
            let plain = Plain::as_the_mac().denying(1).failing(1, Errno::IO);

            let (disk, report, _) = how.run(how.disk("old"), plain, &[replace()]);

            let kept = old_kept(&disk.path(TARGET), &disk.path(TEMPORARY));
            assert_eq!(report.lines, [kept, broke(Errno::IO)], "{how:?}");
            assert_eq!(disk.files(), how.tree(&["dst/.a.txt.ccpart-1-1=old", "dst/a.txt=new\n"], false));
        }
    }

    /// The rename to the visible name is done and answers an error.
    #[test]
    fn an_old_file_is_said_where_it_is_whatever_its_last_rename_answers() {
        for double in DISKS {
            for how in HOW {
                let plain = double.1().failing(3, Errno::IO).failing_once_done(4, Errno::IO);

                let (disk, report, _) = how.run(how.disk("old"), plain, &[replace()]);

                assert_eq!(report.lines, [left_aside(&disk, VISIBLE)], "{} {how:?}", double.0);
                assert_eq!(disk.files(), how.tree(&["dst/a (2).txt=old", "dst/a.txt=new\n"], true));
            }
        }
    }

    #[test]
    fn into_a_folder_that_cannot_be_read_nothing_is_renamed_where_the_three_renames_are_needed() {
        for double in [FAT, EXFAT, HFS] {
            let (disk, plain) = over(Within.disk("old"), double.1());
            let unreadable = Unreadable::set(disk.path("dst"));

            let ran = disk.run(&Within.operation(&disk), &Within.questions(&[replace()]), well());

            drop(unreadable);
            // The three renames need the folder opened.
            assert_eq!(report_of(ran.result).items_done, 0, "{}", double.0);
            assert_eq!(disk.files(), Within.tree(&["dst/a.txt=old"], false), "{}", double.0);
            assert_eq!(plain.calls(), [], "{}", double.0);
        }
    }
}

/// A folder that can be written but not read; its mode comes back when it is dropped, whatever the test does.
struct Unreadable(std::path::PathBuf);

impl Unreadable {
    fn set(path: std::path::PathBuf) -> Unreadable {
        set_mode(&path, 0o300);
        Unreadable(path)
    }
}

impl Drop for Unreadable {
    fn drop(&mut self) {
        set_mode(&self.0, 0o700);
    }
}

type Act = Box<dyn Fn() + Send + Sync>;

fn renamed_boxed(disk: &Disk, from: &str, to: &str) -> Act {
    Box::new(renamed(disk, from, to))
}

mod positive {
    use super::*;

    #[test]
    fn into_a_folder_that_cannot_be_read_a_file_is_replaced_where_the_system_swaps() {
        let (disk, plain) = over(Within.disk("old"), Plain::as_the_mac());
        let unreadable = Unreadable::set(disk.path("dst"));

        let ran = disk.run(&Within.operation(&disk), &Within.questions(&[replace()]), well());

        drop(unreadable);
        let report = report_of(ran.result);
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(disk.files(), Within.tree(&["dst/a.txt=new\n"], true));
        assert_eq!(plain.calls(), [Call::Swap]);
    }

    fn is_replaced(old: &str, new: &str) {
        for double in DISKS.into_iter().chain([NTFS]) {
            for how in HOW {
                let disk = how.disk_of(&[("a.txt", new), (TARGET, old)]);
                date(&disk, "a.txt", 2000);

                let (disk, report, asked) = how.run(disk, double.1(), &[replace()]);

                let done = (report.items_done, report.lines, asked);
                assert_eq!(done, (1, Vec::new(), 1), "{} {how:?} {old:?} {new:?}", double.0);
                let source = (!how.is_move()).then(|| format!("a.txt={new}"));
                let files: Vec<String> = source.into_iter().chain([format!("{TARGET}={new}")]).collect();
                assert_eq!(disk.files(), files);
            }
        }
    }

    #[test]
    fn replaces_a_file() {
        is_replaced("old", "new\n");
    }

    #[test]
    fn replaces_an_empty_file() {
        is_replaced("", "new\n");
    }

    #[test]
    fn replaces_by_an_empty_file() {
        is_replaced("old", "");
        is_replaced("", "");
    }

    #[test]
    fn replaces_a_link() {
        for double in DISKS {
            for how in [Copied, Cloned, Moved, Within] {
                let disk = how.disk_of(&[("to", "to"), ("old", "old")]);
                symlink(disk.path("to"), disk.path("a.txt")).unwrap();
                symlink(disk.path("old"), disk.path(TARGET)).unwrap();

                let (disk, report, _) = how.run(disk, double.1(), &[replace()]);

                assert_eq!((report.items_done, report.lines), (1, Vec::new()), "{} {how:?}", double.0);
                assert_eq!(fs::read_link(disk.path(TARGET)).unwrap(), disk.path("to"));
                assert_eq!(fs::read_dir(disk.path("dst")).unwrap().count(), 1);
                assert_eq!(fs::read_to_string(disk.path("old")).unwrap(), "old");
                assert_eq!(fs::symlink_metadata(disk.path("a.txt")).is_ok(), !how.is_move());
            }
        }
    }

    #[test]
    fn replaces_a_locked_file() {
        for double in DISKS {
            for how in HOW {
                for old in ["old", ""] {
                    let disk = how.disk(old);
                    lock(&disk, TARGET);

                    let (disk, report, asked) = how.run(disk, double.1(), &[replace(), replace()]);

                    let done = (report.items_done, report.lines, asked);
                    assert_eq!(done, (1, Vec::new(), 2), "{} {how:?} {old:?}", double.0);
                    assert_eq!(disk.files(), how.tree(&["dst/a.txt=new\n"], true));
                    assert!(!unlocked(&disk, TARGET));
                }
            }
        }
    }

    #[test]
    fn replaces_all_of_a_group() {
        for double in DISKS {
            for how in [Copied, Cloned, Moved, Within] {
                let names = ["a", "b", "c", "d"];
                let mut files: Vec<(String, &str)> = Vec::new();
                for (name, (new, old)) in names.iter().zip([("1", "old"), ("", "old"), ("3", ""), ("", "")]) {
                    files.extend([(format!("t/{name}"), new), (format!("dst/t/{name}"), old)]);
                }
                let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), *text)).collect();
                let disk = over(how.disk_of(&files), double.1()).0;
                let operation = if how.is_move() { disk.moving(&["t"]) } else { disk.copy(&["t"]) };
                let questions = answers(&[replace_all()]);

                let ran = disk.run(&operation, &questions, well());

                let report = ran.report();
                assert_eq!((report.items_done, &report.lines), (1, &Vec::new()), "{} {how:?}", double.0);
                assert_eq!(questions.questions().len(), 2);
                let there = disk.files();
                assert!(there.starts_with(&["dst/t/a=1", "dst/t/b=", "dst/t/c=3", "dst/t/d="].map(str::to_owned)));
                assert_eq!(there.len(), if how.is_move() { 4 } else { 8 });
            }
        }
    }
}
