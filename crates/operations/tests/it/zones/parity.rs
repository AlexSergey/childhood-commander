//! One operation on the disk, run by the disk's executor and by the one of the zones with its sides on the disk: the
//! same answers have to end the same way, ask the same questions and leave the same tree. Two volumes, as a phone and
//! the Mac are: the disk's executor copies the bytes then too. Each row states how the disk's ends it and answers every
//! question there is, so two runs that fail alike are no agreement.
//!
//! **What differs by design.** Each has a row in the tables `differing…`, which states every fact that is not the same;
//! but the last five, which a table of one disk cannot show:
//! - a link is refused, as no zone off the disk has one, where the disk copies it as itself;
//! - of a file's metadata the date alone is kept, to the second, and a lock is not given to the copy; a folder keeps
//!   not even its date;
//! - Resume is never offered: no zone off the disk appends;
//! - within one volume nothing is cloned, so the bytes of the copy count against the free space;
//! - the rename of the existing item is made right before the copy takes its name, not before it is written, so a copy
//!   that fails has renamed nothing; and when that rename fails the user is asked, where the disk fails the item;
//! - an existing item that this run renamed is never replaced by it, also after Replace for all, where the disk
//!   replaces it (`docs/known-issues/operations-replace-for-all-reaches-a-renamed-item.md`);
//! - so is an existing item that is another name of one it renamed (a hard link): on the disk an item is told by its
//!   inode, and the copy that lands there fails without a question (safe, and no row: the disk's asks);
//! - a numbered name that is there in another Unicode form is passed over, where the disk asks about that name as well,
//!   unless the answer was for all;
//! - a Retry begins again at the source, so a conflict that was not answered for all is asked again;
//! - a delete tells its progress entry by entry, as a phone takes long for each, where the disk's tells it by item;
//! - a source that a move could not remove is said as copied and kept, with the reason, where the disk's says that it
//!   could not be written;
//! - a folder that a move left, as something came into it meanwhile, has its line, where the disk's says nothing;
//! - an entry that may not be deleted is said in the words of a refused permission, where the disk's says its kind;
//! - the second name of a file that is deleted or moved with the first (two hard links) is skipped as changed: on the disk the
//!   status change of a file is part of what makes it itself;
//! - an item that cannot be read is not renamed, as nothing would prove its rename: a phone may change its list alone; a
//!   link is such an item, as nothing off the disk is one;
//! - a saved list tells its bytes as they go, under its own name, where the disk's writes it in one go;
//! - a file written to while its rename is asked is another one, where the disk tells it by its inode;
//! - the date of a source that may not be read is said in the question, where the disk does not know it;
//! - a source that is written over while it is read, its size the same, is seen: it is looked at once more after;
//! - a source that went away while the destination was typed is said as missing itself, where the disk says it of the
//!   destination;
//! - a source written to while a move copies it is not copied, where the disk keeps it beside its copy;
//! - a refusal of the reach after the first act ends the run failed, with its report (`copy.rs`,
//!   `a_refusal_after_an_act_ends_failed_with_its_report`), where the disk ends it refused, without one;
//! - a move from a read-only volume is refused before its question (`move_across.rs`), where the disk copies the items and
//!   then cannot remove them;
//! - a read-only destination is said before the destination is admitted (`plan.rs`);
//! - a lock that could not be set back after a failed swap is said (`copy.rs`);
//! - an existing item renamed for a copy that then did not take its name is said with its new name (`copy.rs`).

mod facts;
mod row;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use commander_core::{
    AnswerKey, ByteSize, CopyError, CopyOptions, Destination, FieldValue, LineKind, Location, Operation,
    OperationProgress, OperationReport, Phase, REPORT_FAILED_NO_SPACE, REPORT_FAILED_VERIFY, VolumeFacts, ZoneError,
};
use commander_operations::DiskPorts;
use commander_testing::{LeftBehind, MemoryZoneFiles, Node, ScriptedReply, ZoneCallKind, apfs_volume};

use super::support::{copy_of, copy_to_server, fat, file, move_of, server, sides, typed};
use crate::copying::{disk, exists, key, line, set_flags, temporary_names};
use crate::support::{Meanwhile, Ran, Sandbox, confirm, run_cancelling};
use row::{Change, Does, Files, Row, conflict, date, dated, deletion, for_all, judged, mode, row, then, write};

const MIB: usize = 1024 * 1024;

const ONE: Files = &[("a.txt", "new")];

const TREE: Files =
    &[("src/a.txt", "a"), ("src/empty", ""), ("src/in/b.txt", "bb"), ("src/in/deep/c.txt", "ccc"), ("d.txt", "d")];

const TWO: Files = &[("a.txt", "new"), ("b.txt", "new b"), ("src/c.txt", "c")];

fn lock(sandbox: &Sandbox, path: &str) {
    set_flags(&sandbox.home(path), commander_macos::UF_IMMUTABLE);
}

/// The report of a run that failed its one item with `line`, its one question answered.
#[track_caller]
fn failed_alone(ran: Ran, questions: &Meanwhile<fn()>, key: commander_core::CoreKey) {
    assert_eq!((questions.questions().len(), questions.refused()), (1, Vec::new()));
    let lines = vec![line(LineKind::Failed, key, "a.txt")];
    assert_eq!(ran.result.unwrap(), OperationReport { lines, ..OperationReport::default() });
}

/// The disk's executor copies `a.txt` with these ports and fails it with the line `key`.
#[track_caller]
fn fails_on_the_disk(
    ports: impl FnOnce(DiskPorts) -> DiskPorts,
    confirmed: ScriptedReply,
    key: commander_core::CoreKey,
) {
    let sides = sides(&[Node::Folder("dst")], MemoryZoneFiles::new(&[])).on_volume("dst", apfs_volume(2));
    write(&sides.sandbox, "a.txt", "abc");
    let executor = sides.sandbox.executor(ports(sides.ports()));
    let questions = Meanwhile::<fn()>::new(vec![confirmed], 0, || {});
    failed_alone(run_cancelling(&executor, &copy(&sides.sandbox), &questions, |_| false), &questions, key);
    assert!(!exists(&sides.sandbox.home("dst/a.txt")));
    assert_eq!(temporary_names(&sides.sandbox), Vec::<PathBuf>::new());
}

/// The same copy between two zones in memory.
#[track_caller]
fn fails_in_memory(
    phone: MemoryZoneFiles,
    server: MemoryZoneFiles,
    confirmed: ScriptedReply,
    key: commander_core::CoreKey,
) {
    let server = Arc::new(server);
    let sides = sides(&[], phone).with_server(&server);
    let questions = Meanwhile::<fn()>::new(vec![confirmed], 0, || {});
    failed_alone(sides.run(&copy_to_server(&["/a.txt"]), &questions), &questions, key);
    assert_eq!(server.files().into_keys().collect::<Vec<_>>(), [Path::new("/dst")]);
    sides.phone.assert_kept();
    server.assert_kept();
}

/// The one item under another name in its own folder, its name asked and answered with `answers`.
fn renaming(
    name: &'static str,
    files: Files,
    items: &'static [&'static str],
    answers: &[&str],
    end: &'static str,
) -> Row {
    let does: Does = |items, _| {
        let folder = Location { zone: items[0].zone, path: items[0].path.parent().unwrap().to_path_buf() };
        let to = Destination::As { folder, name: items[0].path.file_name().unwrap().to_owned() };
        Operation::Move { items, to, options: CopyOptions::default() }
    };
    Row { does, answers: answers.iter().map(|name| named(name)).collect(), ..row(name, files, items, end) }
}

/// The one item copied under another name in its own folder, its name asked and answered with `answers`.
fn copying_as(
    name: &'static str,
    files: Files,
    items: &'static [&'static str],
    answers: &[&str],
    end: &'static str,
) -> Row {
    let does: Does = |items, _| {
        let folder = Location { zone: items[0].zone, path: items[0].path.parent().unwrap().to_path_buf() };
        let to = Destination::As { folder, name: items[0].path.file_name().unwrap().to_owned() };
        Operation::Copy { items, to, options: CopyOptions::default() }
    };
    Row { does, ..renaming(name, files, items, answers, end) }
}

/// The items moved into a new folder of `dst`, which is on another volume.
fn into_a_new_folder(
    name: &'static str,
    files: Files,
    items: &'static [&'static str],
    answers: &[&str],
    end: &'static str,
) -> Row {
    let does: Does = |items, parent| Operation::MoveToNewFolder { items, parent, name: "New".to_owned() };
    Row { does, ..renaming(name, files, items, answers, end) }
}

/// A list of one line saved in `dst`.
const SAVES: Does = |_, parent| Operation::WriteText { parent, name: "a.txt".to_owned(), lines: vec!["b".to_owned()] };
/// A move into `dst`, on another volume, its question confirmed.
fn moving(name: &'static str, files: Files, items: &'static [&'static str], end: &'static str) -> Row {
    Row { does: move_of, ..row(name, files, items, end) }
}

fn named(name: &str) -> ScriptedReply {
    confirm(&[("name", FieldValue::Text(name.to_owned()))])
}

fn copy(sandbox: &Sandbox) -> Operation {
    copy_of(vec![sandbox.at("a.txt")], sandbox.at("dst"))
}

mod negative {
    use super::*;

    /// A row whose two runs differ by design.
    struct Differs {
        row: Row,
        /// What the zones' is answered where its questions are others.
        to_the_zones: Option<Vec<ScriptedReply>>,
        /// Every fact that is not the same, the disk's with `-`.
        so: &'static [&'static str],
    }

    fn differs(row: Row, so: &'static [&'static str]) -> Differs {
        Differs { row, to_the_zones: None, so }
    }

    /// Of what is kept of an item, and of what is asked.
    fn differing() -> Vec<Differs> {
        vec![
            Differs {
                to_the_zones: Some(Vec::new()),
                ..differs(
                    Row {
                        before: |sandbox| symlink("a.txt", sandbox.home("l")).unwrap(),
                        ..row("a link", ONE, &["l"], "done, 1 items, 0 bytes, whole ~/l")
                    },
                    &[
                        "- end: 1 items, whole ~/l",
                        "+ end: 0 items, Refused report.refused.link l usb",
                        "- last told: Acting None None, 1 of 1 items, 0 of 0 bytes",
                        "+ last told: Planning Some(\"l\") None, 0 of unknown items, 0 of unknown bytes",
                        "- question 0: question.copy.title Count(1), default Confirm, \
                         Copy 1, answer Confirm, answer Cancel, destination, verify",
                        "- ~/dst/l: link to a.txt, mode 755, date now",
                    ],
                )
            },
            differs(
                Row {
                    before: |sandbox| mode(sandbox, "a.txt", 0o600),
                    ..row("a file's permissions", ONE, &["a.txt"], "done, 1 items, 3 bytes, whole ~/a.txt")
                },
                &["- ~/dst/a.txt: mode 600", "+ ~/dst/a.txt: mode 644"],
            ),
            differs(
                Row {
                    before: |sandbox| lock(sandbox, "a.txt"),
                    ..row("a file's lock", ONE, &["a.txt"], "done, 1 items, 3 bytes, whole ~/a.txt")
                },
                &["- ~/dst/a.txt: locked"],
            ),
            differs(
                Row {
                    before: |sandbox| dated(&sandbox.home("a.txt"), Duration::new(1_600_000_000, 500_000_000)),
                    ..row("a date within a second", ONE, &["a.txt"], "done, 1 items, 3 bytes, whole ~/a.txt")
                },
                &["- ~/dst/a.txt: date 1600000000.500000000", "+ ~/dst/a.txt: date 1600000000.000000000"],
            ),
            differs(
                Row {
                    before: |sandbox| date(&sandbox.home("src"), 1_600_000_000),
                    ..row("a folder's date", &[("src/a.txt", "new")], &["src"], "done, 1 items, 3 bytes, whole ~/src")
                },
                &["- ~/dst/src: date 1600000000.000000000", "+ ~/dst/src: date now"],
            ),
            differs(
                Row {
                    answers: then(vec![key(AnswerKey::Skip)]),
                    ..row(
                        "the start of the file",
                        &[("a.txt", "new"), ("dst/a.txt", "ne")],
                        &["a.txt"],
                        "done, 0 items, 0 bytes, Skipped report.skipped.answered a.txt",
                    )
                },
                &["- question 1: answer Resume"],
            ),
            differs(
                Row {
                    volume: || VolumeFacts { free: Some(ByteSize::new(1)), ..apfs_volume(1) },
                    ..row("no space within one volume", ONE, &["a.txt"], "done, 1 items, 3 bytes, whole ~/a.txt")
                },
                &["+ question 0: note question.transfer.space Size(ByteSize(1)) Size(ByteSize(3))"],
            ),
            differs(
                Row {
                    before: |sandbox| mode(sandbox, "a.txt", 0o000),
                    ..conflict(
                        "the date of a source that may not be read",
                        vec![key(AnswerKey::Skip)],
                        "done, 0 items, 0 bytes, Skipped report.skipped.answered a.txt",
                    )
                },
                &[
                    "- question 1: incoming date unknown, newer None",
                    "+ question 1: incoming date 1600000000, newer Some(Incoming), answer ReplaceIfOlder",
                ],
            ),
            differs(
                Row {
                    answers: vec![typed("sub"), key(AnswerKey::Cancel)],
                    meanwhile: (0, |sandbox| {
                        sandbox.tree.rename("sandbox/home/a.txt", "sandbox/home/aside").unwrap();
                    }),
                    ..row(
                        "a source gone while the destination is typed",
                        &[("a.txt", "new"), ("sub/x", "")],
                        &["a.txt"],
                        "cancelled, 0 items, 0 bytes",
                    )
                },
                &[
                    "- question 1: under destination: field.problem.destination.missing",
                    "+ question 1: under destination: operation.refused.missing ~/a.txt",
                ],
            ),
        ]
    }

    /// Of a source that changes.
    fn differing_sources() -> Vec<Differs> {
        vec![differs(
            Row {
                told: |sandbox, told| {
                    if told.bytes_done.get() > 0 && fs::read(sandbox.home("a.txt")).unwrap() != b"NEW" {
                        fs::write(sandbox.home("a.txt"), "NEW").unwrap();
                    }
                    false
                },
                ..row(
                    "a source written over while it is read",
                    ONE,
                    &["a.txt"],
                    "done, 1 items, 3 bytes, whole ~/a.txt",
                )
            },
            &[
                "- end: 1 items, 3 bytes, whole ~/a.txt",
                "+ end: 0 items, 0 bytes, Failed report.failed.changed a.txt",
                "- last told: 1 of 1 items, 3 of 3 bytes",
                "+ last told: 0 of 1 items, 0 of 3 bytes",
                "- ~/dst/a.txt: file \"new\", mode 644, date now",
            ],
        )]
    }

    /// Of a name that is taken.
    fn differing_conflicts() -> Vec<Differs> {
        vec![
            // The question says the folder's date, so it has one that is no moment of the test.
            differs(
                Row {
                    before: |sandbox| date(&sandbox.home("src"), 1_600_000_000),
                    answers: then(vec![key(AnswerKey::KeepBoth)]),
                    ..row(
                        "a folder onto a file",
                        &[("src/a.txt", "a"), ("dst/src", "old one")],
                        &["src"],
                        "done, 1 items, 1 bytes, whole ~/src",
                    )
                },
                &["- ~/dst/src (2): date 1600000000.000000000", "+ ~/dst/src (2): date now"],
            ),
            Differs {
                to_the_zones: Some(then(vec![
                    key(AnswerKey::Replace),
                    key(AnswerKey::RenameExisting),
                    key(AnswerKey::Skip),
                ])),
                ..differs(
                    Row {
                        before: |sandbox| lock(sandbox, "dst/a.txt"),
                        ..conflict(
                            "the existing one cannot be renamed",
                            vec![key(AnswerKey::Replace), key(AnswerKey::RenameExisting)],
                            "done, 0 items, 0 bytes, Failed report.failed.permission-denied a.txt",
                        )
                    },
                    &[
                        "- end: Failed report.failed.permission-denied a.txt",
                        "+ end: Skipped report.failed.permission-denied a.txt",
                        "+ question 3: question.error.title a.txt, default Retry, of ~/a.txt, \
                         report.failed.permission-denied a.txt, answer Retry, answer Skip, answer Cancel",
                    ],
                )
            },
            Differs {
                to_the_zones: Some(then(vec![key(AnswerKey::Replace), key(AnswerKey::Retry), key(AnswerKey::Replace)])),
                ..differs(
                    Row {
                        before: |sandbox| mode(sandbox, "dst", 0o555),
                        // The question after the conflict's.
                        meanwhile: (2, |sandbox| mode(sandbox, "dst", 0o755)),
                        ..conflict(
                            "a retry after a conflict",
                            vec![key(AnswerKey::Replace), key(AnswerKey::Retry)],
                            "done, 1 items, 3 bytes, whole ~/a.txt",
                        )
                    },
                    &["+ question 3: question.conflict.title a.txt, default Skip, \
                     existing date 1500000000, existing a.txt File Some(ByteSize(7)), \
                     incoming date 1600000000, incoming a.txt File Some(ByteSize(3)), newer Some(Incoming), \
                     answer Replace, answer KeepBoth, answer RenameExisting, answer ReplaceIfOlder, \
                     answer ReplaceIfSizeDiffers, answer Skip, answer Cancel"],
                )
            },
            differs(
                Row {
                    answers: then(vec![key(AnswerKey::RenameExisting), for_all(AnswerKey::Replace)]),
                    ..row(
                        "an item that lands on one this run renamed",
                        &[("n", "new"), ("o", "new"), ("n (2)", "new"), ("dst/n", "old n"), ("dst/o", "old o")],
                        &["n", "o", "n (2)"],
                        "done, 3 items, 9 bytes, whole ~/n ~/o ~/n (2)",
                    )
                },
                &[
                    "- end: 3 items, 9 bytes, whole ~/n ~/o ~/n (2)",
                    "+ end: 2 items, 6 bytes, Failed report.failed.exists n (2), whole ~/n ~/o",
                    "- last told: 3 of 3 items, 9 of 9 bytes",
                    "+ last told: 2 of 3 items, 6 of 9 bytes",
                    "- ~/dst/n (2): file \"new\", date 1600000000.000000000",
                    "+ ~/dst/n (2): file \"old n\", date 1500000000.000000000",
                ],
            ),
        ]
    }

    /// Of a move across two volumes.
    fn differing_moves() -> Vec<Differs> {
        vec![
            differs(
                Row {
                    told: |sandbox, told| {
                        if told.bytes_done.get() > 0 && fs::read(sandbox.home("a.txt")).unwrap() != b"NEW" {
                            fs::write(sandbox.home("a.txt"), "NEW").unwrap();
                        }
                        false
                    },
                    ..moving(
                        "a source written since its copy began",
                        ONE,
                        &["a.txt"],
                        "done, 0 items, 3 bytes, Failed report.kept.source-changed a.txt",
                    )
                },
                &[
                    "- end: 3 bytes, Failed report.kept.source-changed a.txt",
                    "+ end: 0 bytes, Failed report.failed.changed a.txt",
                    "- last told: 3 of 3 bytes",
                    "+ last told: 0 of 3 bytes",
                    "- ~/dst/a.txt: file \"new\", mode 644, date now",
                ],
            ),
            differs(
                Row {
                    before: |sandbox| lock(sandbox, "a.txt"),
                    ..moving(
                        "a locked file moved",
                        &[("a.txt", "new"), ("b.txt", "b")],
                        &["a.txt", "b.txt"],
                        "done, 1 items, 4 bytes, Failed report.failed.locked a.txt, whole ~/b.txt",
                    )
                },
                &["- ~/dst/a.txt: locked"],
            ),
            differs(
                Row {
                    told: |sandbox, told| {
                        if told.phase == Phase::Acting && !sandbox.home("src/new.txt").exists() {
                            fs::write(sandbox.home("src/new.txt"), "new").unwrap();
                            date(&sandbox.home("src/new.txt"), 1_600_000_000);
                        }
                        false
                    },
                    ..moving(
                        "a folder that gains something while it moves",
                        &[("src/a.txt", "a")],
                        &["src"],
                        "done, 0 items, 1 bytes",
                    )
                },
                &["+ end: Skipped report.kept.new-items src"],
            ),
            differs(
                Row {
                    before: |sandbox| mode(sandbox, "src", 0o555),
                    // At the end it is as it was, so that the tree can be taken away.
                    told: |sandbox, told| {
                        if told.phase == Phase::Acting && told.current.is_none() {
                            mode(sandbox, "src", 0o755);
                        }
                        false
                    },
                    ..moving(
                        "a file whose folder may not be written in",
                        &[("src/a.txt", "a")],
                        &["src/a.txt"],
                        "done, 0 items, 1 bytes, Failed report.failed.permission-denied a.txt",
                    )
                },
                &[
                    "- end: Failed report.failed.permission-denied a.txt",
                    "+ end: Failed report.kept.source-not-removed a.txt \
                     List([Text { key: TextKey(\"core.report.why.permission-denied\"), args: {} }])",
                ],
            ),
            differs(
                Row {
                    before: |sandbox| fs::hard_link(sandbox.home("src/a.txt"), sandbox.home("src/b.txt")).unwrap(),
                    ..moving(
                        "two names of one file moved",
                        &[("src/a.txt", "a")],
                        &["src"],
                        "done, 1 items, 2 bytes, whole ~/src",
                    )
                },
                &[
                    "- end: 1 items, 2 bytes, whole ~/src",
                    "+ end: 0 items, 1 bytes, Skipped report.skipped.changed b.txt",
                    "- last told: 1 of 1 items, 2 of 2 bytes",
                    "+ last told: 0 of 1 items, 1 of 2 bytes",
                    "- ~/dst/src/b.txt: file \"a\", mode 644, date 1600000000.000000000",
                    "+ ~/src: folder, mode 755, date now",
                    "+ ~/src/b.txt: file \"a\", mode 644, date 1600000000.000000000",
                ],
            ),
        ]
    }

    /// Of a permanent delete.
    fn differing_deletes() -> Vec<Differs> {
        const LINKED: Files = &[("src/a.txt", "a")];
        vec![
            differs(
                Row {
                    before: |sandbox| fs::hard_link(sandbox.home("src/a.txt"), sandbox.home("src/b.txt")).unwrap(),
                    ..deletion("two names of one file", LINKED, &["src"], "done, 1 items, 2 bytes, whole ~/src")
                },
                &[
                    "- end: 1 items, 2 bytes, whole ~/src",
                    "+ end: 0 items, 1 bytes, Skipped report.skipped.changed a.txt",
                    "- last told: Acting Some(\"src\") None, 0 of 2 bytes",
                    "+ last told: Acting Some(\"a.txt\") None, 1 of 2 bytes",
                    "+ ~/src: folder, mode 755, date now",
                    "+ ~/src/a.txt: file \"a\", mode 644, date 1600000000.000000000",
                ],
            ),
            differs(
                Row {
                    meanwhile: (0, |sandbox| write(sandbox, "src/new.txt", "new")),
                    ..deletion(
                        "a folder that gained an item",
                        TWO,
                        &["src"],
                        "done, 0 items, 1 bytes, Skipped report.kept.new-items src",
                    )
                },
                &["- last told: 0 of 1 bytes", "+ last told: 1 of 1 bytes"],
            ),
            differs(
                Row {
                    before: |sandbox| mode(sandbox, "src", 0o555),
                    meanwhile: (1, |sandbox| mode(sandbox, "src", 0o755)),
                    answers: then(vec![key(AnswerKey::Retry)]),
                    ..deletion("a retry of a delete", TWO, &["src/c.txt"], "done, 1 items, 1 bytes, whole ~/src/c.txt")
                },
                &[
                    "- question 1: report.failed.failed permission-denied c.txt",
                    "+ question 1: report.failed.permission-denied c.txt",
                ],
            ),
            differs(
                Row {
                    before: |sandbox| drop(sandbox.tree.fifo("sandbox/home/src/pipe").unwrap()),
                    ..deletion(
                        "a pipe kept",
                        TWO,
                        &["src"],
                        "done, 0 items, 1 bytes, Refused report.failed.special pipe",
                    )
                },
                &["- last told: Acting Some(\"src\") None", "+ last told: Acting Some(\"c.txt\") None"],
            ),
        ]
    }

    /// Of a rename.
    fn differing_renames() -> Vec<Differs> {
        vec![
            differs(
                Row {
                    before: |sandbox| mode(sandbox, "a.txt", 0o000),
                    ..renaming(
                        "a file that cannot be read renamed",
                        TWO,
                        &["a.txt"],
                        &["x"],
                        "done, 1 items, 0 bytes, whole ~/a.txt, dry run false, lands on Some(\"x\")",
                    )
                },
                &[
                    "- end: done, 1 items, whole ~/a.txt, dry run false, lands on Some(\"x\")",
                    "+ end: failed report.failed.permission-denied a.txt, 0 items",
                    "- last told: Acting Some(\"a.txt\") None, 0 of unknown items, 0 of unknown bytes",
                    "- ~/x: file \"new\", mode 0, date 1600000000.000000000",
                    "+ ~/a.txt: file \"new\", mode 0, date 1600000000.000000000",
                ],
            ),
            differs(
                Row {
                    meanwhile: (0, |sandbox| write(sandbox, "a.txt", "longer")),
                    ..renaming(
                        "a file written to before its rename",
                        TWO,
                        &["a.txt"],
                        &["x"],
                        "done, 1 items, 0 bytes, whole ~/a.txt, dry run false, lands on Some(\"x\")",
                    )
                },
                &[
                    "- end: 1 items, whole ~/a.txt, dry run false, lands on Some(\"x\")",
                    "+ end: 0 items, Skipped report.skipped.changed a.txt",
                    "- last told: Acting Some(\"a.txt\") None",
                    "+ last told: Confirming None None",
                    "- ~/x: file \"longer\", mode 644, date 1600000000.000000000",
                    "+ ~/a.txt: file \"longer\", mode 644, date 1600000000.000000000",
                ],
            ),
            differs(
                Row {
                    before: |sandbox| symlink("a.txt", sandbox.home("link")).unwrap(),
                    ..renaming(
                        "a link renamed",
                        TWO,
                        &["link"],
                        &["x"],
                        "done, 1 items, 0 bytes, whole ~/link, dry run false, lands on Some(\"x\")",
                    )
                },
                &[
                    "- end: done, 1 items, whole ~/link, dry run false, lands on Some(\"x\")",
                    "+ end: failed report.failed.unsupported link Mac, 0 items",
                    "- last told: Acting Some(\"link\") None, 0 of unknown items, 0 of unknown bytes",
                    "- ~/x: link to a.txt, mode 755, date now",
                    "+ ~/link: link to a.txt, mode 755, date now",
                ],
            ),
        ]
    }

    /// Of a saved list.
    fn differing_lists() -> Vec<Differs> {
        const SAVED: &str = "done, 1 items, 2 bytes, dry run false, lands on Some(\"a.txt\")";
        const TOLD: &[&str] = &["- last told: 0 of unknown bytes", "+ last told: 2 of unknown bytes"];
        const THERE: Files = &[("dst/a.txt", "old")];
        let list =
            |name, files, answers, end| differs(Row { does: SAVES, answers, ..row(name, files, &[], end) }, TOLD);
        vec![
            list("a new list", ONE, Vec::new(), SAVED),
            list("a list replaced", THERE, vec![key(AnswerKey::Replace)], SAVED),
            list("a list whose old one is renamed", THERE, vec![key(AnswerKey::RenameExisting)], SAVED),
            Differs {
                so: &[
                    "- last told: Acting Some(\"a (2).txt\") None, 0 of unknown bytes",
                    "+ last told: Acting Some(\"a.txt\") None, 2 of unknown bytes",
                ],
                ..list(
                    "a list kept beside the old one",
                    THERE,
                    vec![key(AnswerKey::KeepBoth)],
                    "done, 1 items, 2 bytes, dry run false, lands on Some(\"a (2).txt\")",
                )
            },
        ]
    }

    #[test]
    fn what_differs_by_design_differs_so_and_no_more() {
        let rows = differing().into_iter().chain(differing_sources()).chain(differing_conflicts());
        let rows = rows.chain(differing_deletes()).chain(differing_renames()).chain(differing_lists());
        let rows = rows.chain(differing_moves());
        let wrong: Vec<String> = rows
            .filter_map(|Differs { row, to_the_zones, so }| {
                judged(&row, to_the_zones.as_ref().unwrap_or(&row.answers), so)
            })
            .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    }

    #[test]
    fn a_full_disk_is_said_in_the_same_words() {
        let full = |ports| DiskPorts { copier: Arc::new(disk().failing_at(2, CopyError::NoSpace)), ..ports };
        fails_on_the_disk(full, confirm(&[]), REPORT_FAILED_NO_SPACE);

        let phone = MemoryZoneFiles::new(&[]).with_node("/a.txt", file(b"abc"));
        let server = server(&[]).stopping_after(2, ZoneError::NoSpace, LeftBehind::TheItem);
        fails_in_memory(phone, server, confirm(&[]), REPORT_FAILED_NO_SPACE);
    }

    #[test]
    fn a_failed_verify_is_said_in_the_same_words() {
        let verified = || confirm(&[("verify", FieldValue::Check(true))]);
        let corrupting = |ports| DiskPorts { copier: Arc::new(disk().corrupting_byte(1)), ..ports };
        fails_on_the_disk(corrupting, verified(), REPORT_FAILED_VERIFY);

        // Other bytes at the second read.
        let phone = MemoryZoneFiles::new(&[]).with_node("/a.txt", file(b"abc"));
        let phone = phone.adding_before(ZoneCallKind::Open, 2, "/a.txt", file(b"abX"));
        fails_in_memory(phone, server(&[]), verified(), REPORT_FAILED_VERIFY);
    }
}

mod positive {
    use super::*;

    /// Without the rows of a name that is taken.
    fn copies() -> Vec<Row> {
        vec![
            row("a tree", TREE, &["src", "d.txt"], "done, 2 items, 7 bytes, whole ~/src ~/d.txt"),
            Row {
                answers: vec![confirm(&[("verify", FieldValue::Check(true))])],
                ..row("a verified tree", TREE, &["src"], "done, 1 items, 6 bytes, whole ~/src")
            },
            Row { answers: Vec::new(), ..row("nothing", TREE, &[], "done, 0 items, 0 bytes") },
            Row {
                before: |sandbox| {
                    fs::write(sandbox.home("a.txt"), vec![7; 3 * MIB]).unwrap();
                    date(&sandbox.home("a.txt"), 1_600_000_000);
                },
                told: |_, told| told.bytes_done.get() > MIB as u64,
                ..row(
                    "a cancel in the middle of a file",
                    &[("a.txt", ""), ("0.txt", "0")],
                    &["0.txt", "a.txt"],
                    "cancelled, 1 items, 1 bytes, whole ~/0.txt",
                )
            },
            Row {
                volume: fat,
                ..row(
                    "a name the limits refuse",
                    &[("src/b?/c.txt", "c"), ("src/ok.txt", "ok")],
                    &["src"],
                    "done, 1 items, 2 bytes, Refused report.refused.invalid-character ? b?, whole ~/src",
                )
            },
            row(
                "two names that differ in case",
                &[("one/a.txt", "1"), ("two/A.txt", "2")],
                &["one/a.txt", "two/A.txt"],
                "done, 1 items, 1 bytes, Refused report.refused.case-clash A.txt a.txt, whole ~/one/a.txt",
            ),
            Row {
                before: |sandbox| drop(sandbox.tree.fifo("sandbox/home/src/pipe").unwrap()),
                ..row(
                    "a pipe",
                    &[("src/a.txt", "a")],
                    &["src"],
                    "done, 1 items, 1 bytes, Refused report.failed.special pipe, whole ~/src",
                )
            },
            Row {
                answers: Vec::new(),
                ..row(
                    "an item in its own folder",
                    &[("dst/a.txt", "a")],
                    &["dst/a.txt"],
                    "refused operation.refused.same-folder",
                )
            },
            Row {
                answers: Vec::new(),
                ..row(
                    "a missing item",
                    &[("a.txt", "a")],
                    &["a.txt", "gone.txt"],
                    "refused operation.refused.missing ~/gone.txt",
                )
            },
            Row {
                before: |sandbox| mode(sandbox, "a.txt", 0o000),
                answers: then(vec![key(AnswerKey::Skip)]),
                ..row(
                    "a source that may not be read",
                    &[("a.txt", "a"), ("b.txt", "b")],
                    &["a.txt", "b.txt"],
                    "done, 1 items, 1 bytes, Skipped report.failed.permission-denied a.txt, whole ~/b.txt",
                )
            },
            Row {
                before: |sandbox| mode(sandbox, "a.txt", 0o000),
                meanwhile: (1, |sandbox| mode(sandbox, "a.txt", 0o644)),
                answers: then(vec![key(AnswerKey::Retry)]),
                ..row("a retry once the source may be read", ONE, &["a.txt"], "done, 1 items, 3 bytes, whole ~/a.txt")
            },
            Row {
                before: |sandbox| symlink("far/away", sandbox.home("link")).unwrap(),
                answers: vec![typed("link/../dst"), key(AnswerKey::Cancel)],
                ..row(
                    "a path typed through a link",
                    &[("a.txt", "a"), ("far/away/x", "")],
                    &["a.txt"],
                    "cancelled, 0 items, 0 bytes",
                )
            },
            Row {
                answers: vec![typed("./far/../sub/"), confirm(&[])],
                ..row(
                    "a typed path",
                    &[("a.txt", "a"), ("far/x", ""), ("sub/x", "")],
                    &["a.txt"],
                    "done, 1 items, 1 bytes, written to ~/sub, whole ~/a.txt",
                )
            },
        ]
    }

    fn conflicts() -> Vec<Row> {
        const TWO: Files = &[("a.txt", "new a"), ("b.txt", "new b"), ("dst/a.txt", "old a"), ("dst/b.txt", "later b")];
        const MERGED: Files =
            &[("src/a.txt", "new"), ("src/in/b.txt", "b"), ("dst/src/a.txt", "old one"), ("dst/src/in/own.txt", "own")];
        let taken: fn(&Sandbox, &OperationProgress) -> bool = |sandbox, told| {
            if told.bytes_done.get() > 0 && !exists(&sandbox.home("dst/a.txt")) {
                write(sandbox, "dst/a.txt", "came");
            }
            false
        };
        vec![
            conflict(
                "skip",
                vec![key(AnswerKey::Skip)],
                "done, 0 items, 0 bytes, Skipped report.skipped.answered a.txt",
            ),
            conflict("cancel", vec![key(AnswerKey::Cancel)], "cancelled, 0 items, 0 bytes"),
            conflict("replace", vec![key(AnswerKey::Replace)], "done, 1 items, 3 bytes, whole ~/a.txt"),
            Row {
                before: |sandbox| date(&sandbox.home("dst/b.txt"), 1_700_000_000),
                answers: then(vec![for_all(AnswerKey::ReplaceIfOlder)]),
                ..row(
                    "replace if older, for all",
                    TWO,
                    &["a.txt", "b.txt"],
                    "done, 1 items, 5 bytes, Skipped report.skipped.not-older b.txt, whole ~/a.txt",
                )
            },
            conflict("keep both", vec![key(AnswerKey::KeepBoth)], "done, 1 items, 3 bytes, whole ~/a.txt"),
            conflict(
                "rename the existing",
                vec![key(AnswerKey::RenameExisting)],
                "done, 1 items, 3 bytes, whole ~/a.txt",
            ),
            Row {
                answers: then(vec![key(AnswerKey::Replace)]),
                ..row("merge", MERGED, &["src"], "done, 1 items, 4 bytes, whole ~/src")
            },
            Row {
                before: |sandbox| date(&sandbox.home("dst/a.txt"), 1_500_000_000),
                answers: then(vec![key(AnswerKey::RenameExisting)]),
                ..row(
                    "a file onto a folder",
                    &[("a.txt", "a"), ("dst/a.txt/x", "x")],
                    &["a.txt"],
                    "done, 1 items, 1 bytes, whole ~/a.txt",
                )
            },
            Row {
                meanwhile: (0, |sandbox| write(sandbox, "dst/a.txt", "came")),
                answers: then(vec![key(AnswerKey::KeepBoth)]),
                ..row(
                    "a name taken before the write",
                    &[("a.txt", "a")],
                    &["a.txt"],
                    "done, 1 items, 1 bytes, whole ~/a.txt",
                )
            },
            Row {
                told: taken,
                answers: then(vec![key(AnswerKey::Replace)]),
                ..row(
                    "a name taken during the write",
                    &[("a.txt", "a")],
                    &["a.txt"],
                    "done, 1 items, 1 bytes, whole ~/a.txt",
                )
            },
        ]
    }

    /// Of an existing item that is locked, or under a name in another Unicode form.
    fn conflicts_with_odd_items() -> Vec<Row> {
        let locked: Change = |sandbox| lock(sandbox, "dst/a.txt");
        vec![
            Row {
                answers: then(vec![for_all(AnswerKey::KeepBoth)]),
                ..row(
                    "keep both, for all, past a numbered name in another Unicode form",
                    &[
                        ("\u{439}", "new"),
                        ("b", "b"),
                        ("dst/\u{438}\u{306}", "old"),
                        ("dst/\u{438}\u{306} (2)", "older"),
                    ],
                    &["\u{439}", "b"],
                    "done, 2 items, 4 bytes, whole ~/\u{439} ~/b",
                )
            },
            Row {
                before: locked,
                ..conflict(
                    "a locked existing file",
                    vec![key(AnswerKey::Replace), key(AnswerKey::Replace)],
                    "done, 1 items, 3 bytes, whole ~/a.txt",
                )
            },
            Row {
                before: locked,
                ..conflict(
                    "a locked one, skipped",
                    vec![key(AnswerKey::Skip)],
                    "done, 0 items, 0 bytes, Skipped report.skipped.answered a.txt",
                )
            },
        ]
    }

    /// A new folder in `dst`, or a new file.
    fn making(name: &'static str, does: Does, answers: Vec<ScriptedReply>, end: &'static str) -> Row {
        Row { does, answers, ..row(name, &[("dst/a.txt", "old")], &[], end) }
    }

    /// What is done in place.
    fn in_place() -> Vec<Row> {
        let folder: Does = |_, parent| Operation::MakeFolder { parent, name: "New".to_owned() };
        let file: Does = |_, parent| Operation::MakeFile { parent, name: "New".to_owned() };
        vec![
            deletion("a tree deleted", TREE, &["src", "d.txt"], "done, 2 items, 7 bytes, whole ~/src ~/d.txt"),
            deletion("two files deleted", TWO, &["a.txt", "b.txt"], "done, 2 items, 8 bytes, whole ~/a.txt ~/b.txt"),
            Row {
                answers: vec![key(AnswerKey::Cancel)],
                ..deletion("a delete cancelled", TWO, &["a.txt", "src"], "cancelled, 0 items, 0 bytes")
            },
            Row {
                meanwhile: (0, |sandbox| {
                    sandbox.tree.rename("sandbox/home/a.txt", "sandbox/home/aside").unwrap();
                    write(sandbox, "a.txt", "another");
                }),
                ..deletion(
                    "an item replaced since",
                    TWO,
                    &["a.txt", "b.txt"],
                    "done, 1 items, 5 bytes, Skipped report.skipped.changed a.txt, whole ~/b.txt",
                )
            },
            Row {
                told: |_, told| told.items_done == 1,
                ..deletion(
                    "a cancel between two items",
                    TWO,
                    &["a.txt", "b.txt"],
                    "cancelled, 1 items, 3 bytes, whole ~/a.txt",
                )
            },
            Row {
                before: |sandbox| lock(sandbox, "a.txt"),
                ..deletion(
                    "a locked file",
                    TWO,
                    &["a.txt", "b.txt"],
                    "done, 1 items, 5 bytes, Failed report.failed.locked a.txt, whole ~/b.txt",
                )
            },
            Row {
                before: |sandbox| symlink("src", sandbox.home("link")).unwrap(),
                ..deletion("a link deleted as itself", TWO, &["link"], "done, 1 items, 0 bytes, whole ~/link")
            },
            making(
                "a new folder",
                folder,
                vec![named("x")],
                "done, 1 items, 0 bytes, dry run false, lands on Some(\"x\")",
            ),
            making("a new file", file, vec![named("x")], "done, 1 items, 0 bytes, dry run false, lands on Some(\"x\")"),
            Row {
                meanwhile: (0, |sandbox| write(sandbox, "dst/x", "his")),
                ..making(
                    "a new folder whose name is taken",
                    folder,
                    vec![named("x"), named("y")],
                    "done, 1 items, 0 bytes, dry run false, lands on Some(\"y\")",
                )
            },
            Row {
                meanwhile: (0, |sandbox| write(sandbox, "dst/x", "his")),
                ..making(
                    "a new file whose name is taken",
                    file,
                    vec![named("x"), named("y")],
                    "done, 1 items, 0 bytes, dry run false, lands on Some(\"y\")",
                )
            },
            Row {
                volume: fat,
                ..making(
                    "a new file of a name the limits refuse",
                    file,
                    vec![named("a:b"), named("ab")],
                    "done, 1 items, 0 bytes, dry run false, lands on Some(\"ab\")",
                )
            },
        ]
    }

    /// The list of one line saved as `dst/a.txt`, beside an old one when `files` says so.
    fn lists() -> Vec<Row> {
        const THERE: Files = &[("dst/a.txt", "old")];
        let list = |name, files, answers, end| Row { does: SAVES, answers, ..row(name, files, &[], end) };
        vec![
            list(
                "a list skipped",
                THERE,
                vec![key(AnswerKey::Skip)],
                "done, 0 items, 0 bytes, Skipped report.skipped.answered a.txt",
            ),
            list("a list cancelled", THERE, vec![key(AnswerKey::Cancel)], "cancelled, 0 items, 0 bytes"),
            list(
                "a list at the name of a folder",
                &[("dst/a.txt/x", "x")],
                Vec::new(),
                "refused operation.refused.not-a-file a.txt",
            ),
        ]
    }

    fn moves() -> Vec<Row> {
        vec![
            moving("a tree moved", TREE, &["src", "d.txt"], "done, 2 items, 7 bytes, whole ~/src ~/d.txt"),
            Row {
                answers: then(vec![key(AnswerKey::Skip)]),
                ..moving(
                    "a folder moved with a skipped child",
                    &[("src/a.txt", "a"), ("src/in/b.txt", "bb"), ("dst/src/in/b.txt", "old one")],
                    &["src"],
                    "done, 0 items, 1 bytes, Skipped report.skipped.answered b.txt",
                )
            },
            Row {
                answers: then(vec![key(AnswerKey::Replace)]),
                ..moving(
                    "a file moved over another",
                    &[("a.txt", "new"), ("dst/a.txt", "old one")],
                    &["a.txt"],
                    "done, 1 items, 3 bytes, whole ~/a.txt",
                )
            },
            Row {
                before: |sandbox| {
                    fs::write(sandbox.home("a.txt"), vec![7; 3 * MIB]).unwrap();
                    date(&sandbox.home("a.txt"), 1_600_000_000);
                },
                told: |_, told| told.bytes_done.get() > MIB as u64,
                ..moving(
                    "a move cancelled in the middle of a file",
                    &[("a.txt", ""), ("0.txt", "0")],
                    &["0.txt", "a.txt"],
                    "cancelled, 1 items, 1 bytes, whole ~/0.txt",
                )
            },
        ]
    }

    fn renames() -> Vec<Row> {
        vec![
            renaming(
                "a rename",
                TWO,
                &["a.txt"],
                &["x"],
                "done, 1 items, 0 bytes, whole ~/a.txt, dry run false, lands on Some(\"x\")",
            ),
            renaming(
                "a folder renamed",
                TREE,
                &["src"],
                &["x"],
                "done, 1 items, 0 bytes, whole ~/src, dry run false, lands on Some(\"x\")",
            ),
            Row {
                before: |sandbox| date(&sandbox.home("src"), 1_600_000_000),
                meanwhile: (0, |sandbox| write(sandbox, "src/new.txt", "new")),
                ..renaming(
                    "a folder that gained an item before its rename",
                    TREE,
                    &["src"],
                    &["x"],
                    "done, 1 items, 0 bytes, whole ~/src, dry run false, lands on Some(\"x\")",
                )
            },
            renaming(
                "a change of case",
                TWO,
                &["a.txt"],
                &["A.TXT"],
                "done, 1 items, 0 bytes, whole ~/a.txt, dry run false, lands on Some(\"A.TXT\")",
            ),
            renaming("its own name", TWO, &["a.txt"], &["a.txt"], "done, 0 items, 0 bytes"),
            Row {
                meanwhile: (0, |sandbox| write(sandbox, "x", "his")),
                ..renaming(
                    "a rename whose name is taken",
                    TWO,
                    &["a.txt"],
                    &["x", "y"],
                    "done, 1 items, 0 bytes, whole ~/a.txt, dry run false, lands on Some(\"y\")",
                )
            },
            Row {
                meanwhile: (0, |sandbox| {
                    sandbox.tree.rename("sandbox/home/a.txt", "sandbox/home/aside").unwrap();
                    write(sandbox, "a.txt", "another");
                }),
                ..renaming(
                    "an item replaced before its rename",
                    TWO,
                    &["a.txt"],
                    &["x"],
                    "done, 0 items, 0 bytes, Skipped report.skipped.changed a.txt",
                )
            },
            Row {
                before: |sandbox| drop(sandbox.tree.fifo("sandbox/home/pipe").unwrap()),
                ..renaming("a pipe renamed", TWO, &["pipe"], &[], "refused report.failed.special pipe")
            },
            Row {
                volume: fat,
                ..renaming(
                    "a rename to a name the limits refuse",
                    &[("dst/a.txt", "old")],
                    &["dst/a.txt"],
                    &["a:b", "ab"],
                    "done, 1 items, 0 bytes, whole ~/dst/a.txt, dry run false, lands on Some(\"ab\")",
                )
            },
        ]
    }

    fn under_a_new_name() -> Vec<Row> {
        vec![
            copying_as(
                "a file copied under a new name",
                TWO,
                &["a.txt"],
                &["x"],
                "done, 1 items, 3 bytes, whole ~/a.txt, dry run false, lands on Some(\"x\")",
            ),
            copying_as(
                "a folder copied under a new name",
                TREE,
                &["src"],
                &["x"],
                "done, 1 items, 6 bytes, whole ~/src, dry run false, lands on Some(\"x\")",
            ),
            copying_as("a copy under its own name", TWO, &["a.txt"], &["a.txt"], "done, 0 items, 0 bytes"),
            Row {
                meanwhile: (0, |sandbox| write(sandbox, "x", "his")),
                ..copying_as(
                    "a copy whose new name is taken",
                    TWO,
                    &["a.txt"],
                    &["x", "y"],
                    "done, 1 items, 3 bytes, whole ~/a.txt, dry run false, lands on Some(\"y\")",
                )
            },
        ]
    }

    fn into_new_folders() -> Vec<Row> {
        vec![
            into_a_new_folder(
                "a tree moved to a new folder across",
                TREE,
                &["src", "d.txt"],
                &["x"],
                "done, 2 items, 7 bytes, whole ~/src ~/d.txt, dry run false, lands on Some(\"x\")",
            ),
            Row {
                meanwhile: (0, |sandbox| write(sandbox, "dst/x", "his")),
                ..into_a_new_folder(
                    "a new folder across whose name is taken",
                    TWO,
                    &["a.txt", "b.txt"],
                    &["x", "y"],
                    "done, 2 items, 8 bytes, whole ~/a.txt ~/b.txt, dry run false, lands on Some(\"y\")",
                )
            },
            Row {
                answers: vec![key(AnswerKey::Cancel)],
                ..into_a_new_folder("a new folder cancelled", TWO, &["a.txt"], &[], "cancelled, 0 items, 0 bytes")
            },
        ]
    }

    #[test]
    fn both_executors_do_the_same_under_a_new_name_and_into_a_new_folder() {
        let rows = under_a_new_name().into_iter().chain(into_new_folders());
        let wrong: Vec<String> = rows.filter_map(|row| judged(&row, &row.answers, &[])).collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    }

    #[test]
    fn both_executors_do_the_same_in_place() {
        let rows = in_place().into_iter().chain(renames()).chain(lists());
        let wrong: Vec<String> = rows.filter_map(|row| judged(&row, &row.answers, &[])).collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    }

    #[test]
    fn both_executors_make_the_same_of_one_move() {
        let wrong: Vec<String> = moves().into_iter().filter_map(|row| judged(&row, &row.answers, &[])).collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    }

    #[test]
    fn both_executors_make_the_same_of_one_copy() {
        let rows = copies().into_iter().chain(conflicts()).chain(conflicts_with_odd_items());
        let wrong: Vec<String> = rows.filter_map(|row| judged(&row, &row.answers, &[])).collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    }
}
