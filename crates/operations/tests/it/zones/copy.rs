//! The acts of a copy from a zone, one file at a time, and what each stop leaves. The destination is the sandbox on the
//! disk, but where the destination itself has to fail: there it is a zone in memory that places by a swap too.

use std::fs::{self, FileTimes, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, UNIX_EPOCH};

use commander_core::{
    AnswerKey, ByteSize, CancelToken, FieldValue, Kept, LineKind, Metadata, OPERATION_STOPPED, OPERATION_ZONE_GONE,
    Operation, OperationError, Phase, QuestionBody, REPORT_FAILED_CHANGED, REPORT_FAILED_LEFT_UNLOCKED,
    REPORT_FAILED_VERIFY, REPORT_KEPT_RENAMED, REPORT_KEPT_REPLACED, REPORT_KEPT_TEMPORARY, REPORT_SKIPPED_CHANGED,
    ReportLine, SANDBOX_MARKER, SourceError, Text, Volumes, ZoneError, ZoneFiles, core_text,
};
use commander_testing::{
    FakeVolumes, LeftBehind, LeftoverActs, MemoryNode, MemoryZoneFiles, Node, ScriptedQuestions, ScriptedReply,
    ZoneCall, ZoneCallKind, apfs_volume, remove_item, rename_item,
};

use super::support::{
    PHONE_NAME, SERVER_NAME, Sides, copy_of, copy_to_server, dated, failed, failed_with, file, hidden_in, kept, server,
    sides,
};
use super::to_phone::either;
use crate::copying::{cancelled, exists, key, line, read, temporary_names};
use crate::support::{Counting, Meanwhile, confirm};

const MIB: usize = 1024 * 1024;

/// The size of `/DCIM/big.bin`: some blocks of the disk's write.
const BIG: usize = 3 * MIB;

/// `/DCIM/a.jpg` (3 bytes), `/DCIM/b.jpg` (2 bytes) and `/DCIM/big.bin`, dated.
fn pictures() -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[])
        .with_node("/DCIM/a.jpg", file(b"abc"))
        .with_node("/DCIM/b.jpg", file(b"de"))
        .with_node("/DCIM/big.bin", file(&vec![7; BIG]))
}

/// `pictures` and `/undated` (1 byte), whose date the phone does not say.
fn undated() -> MemoryZoneFiles {
    let node = MemoryNode::File { bytes: b"u".to_vec(), modified: None, protected: None };
    pictures().with_node("/undated", node)
}

fn dst() -> [Node<'static>; 1] {
    [Node::Folder("dst")]
}

/// `dst/<name>` with `text`.
fn existing(sides: &Sides, name: &str, text: &str) -> PathBuf {
    let path = sides.sandbox.home("dst").join(name);
    fs::write(&path, text).unwrap();
    path
}

fn answers(replies: Vec<ScriptedReply>) -> ScriptedQuestions {
    ScriptedQuestions::new([vec![confirm(&[])], replies].concat())
}

fn verified() -> ScriptedReply {
    confirm(&[("verify", FieldValue::Check(true))])
}

fn gone() -> Text {
    core_text(OPERATION_ZONE_GONE)
}

fn silent() -> Text {
    Text::new(SourceError::Silent.text())
}

fn odd() -> ZoneError {
    ZoneError::Failed { kind: "odd".to_owned() }
}

fn look(path: &str) -> ZoneCall {
    ZoneCall::Look(path.into())
}

fn open(path: &str) -> ZoneCall {
    ZoneCall::Open(path.into())
}

/// No hidden file of a run is left on the disk.
#[track_caller]
fn nothing_hidden(sides: &Sides) {
    assert_eq!(temporary_names(&sides.sandbox), Vec::<PathBuf>::new());
}

/// The names in `dst`.
fn names(sides: &Sides) -> Vec<String> {
    let entries = fs::read_dir(sides.sandbox.home("dst")).unwrap();
    let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// What the app on the phone does with `/DCIM/a.jpg` right before its look number `nth`.
fn changing_at(nth: usize, change: fn(&MemoryZoneFiles)) -> Arc<MemoryZoneFiles> {
    Arc::new_cyclic(|phone: &Weak<MemoryZoneFiles>| {
        let phone = Weak::clone(phone);
        pictures().watching(ZoneCallKind::Look, nth, move || change(&phone.upgrade().unwrap()))
    })
}

fn item_at(zone: &MemoryZoneFiles, path: &str) -> commander_core::ZoneItem {
    zone.children(&zone.look(Path::new("/DCIM"), &CancelToken::new()).unwrap().unwrap(), &CancelToken::new())
        .unwrap()
        .into_iter()
        .find(|item| item.path == Path::new(path))
        .unwrap()
}

/// `src/a.txt` of the Mac's, dated.
fn a_source(sides: &Sides) -> PathBuf {
    fs::create_dir(sides.sandbox.home("src")).unwrap();
    let source = sides.sandbox.home("src/a.txt");
    fs::write(&source, "abc").unwrap();
    date(&source, 1_600_000_000);
    source
}

/// As `a_source`, and nobody may read it.
fn with_an_unreadable_source() -> Sides {
    let sides = sides(&dst(), pictures());
    fs::set_permissions(a_source(&sides), Permissions::from_mode(0o000)).unwrap();
    sides
}

fn allow(path: &Path) {
    fs::set_permissions(path, Permissions::from_mode(0o644)).unwrap();
}

fn date(path: &Path, secs: u64) {
    let times = FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(secs));
    fs::File::open(path).unwrap().set_times(times).unwrap();
}

/// `src/a.txt` into `dst`, both sides on the disk.
fn copy_on_the_mac(sides: &Sides) -> Operation {
    copy_of(vec![sides.sandbox.at("src/a.txt")], sides.sandbox.at("dst"))
}

mod negative {
    use super::*;

    #[test]
    fn a_cancel_while_reading_leaves_no_half_file() {
        let sides = sides(&dst(), pictures());
        let questions = answers(Vec::new());

        let ran = sides.run_told(&sides.copy(&["/DCIM/a.jpg", "/DCIM/big.bin"], "dst"), &questions, |told, token| {
            if told.bytes_done > ByteSize::new(3) {
                token.cancel();
            }
        });

        // It stopped between two blocks, not after the last.
        let told = ran.progress.iter().map(|told| told.bytes_done.get()).max();
        assert_eq!(told, Some(3 + MIB as u64));
        let report = cancelled(ran.result);
        assert_eq!((report.items_done, report.bytes_done), (1, ByteSize::new(3)));
        assert_eq!(report.done, [PathBuf::from("/DCIM/a.jpg")]);
        assert_eq!(report.lines, []);
        assert_eq!(names(&sides), ["a.jpg"]);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_cancel_in_the_verify_leaves_no_half_file() {
        let sides = sides(&dst(), pictures());
        let questions = ScriptedQuestions::new(vec![verified()]);

        let ran = sides.run_told(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions, |told, token| {
            if told.phase == Phase::Verifying {
                token.cancel();
            }
        });

        let report = cancelled(ran.result);
        assert_eq!((report.items_done, report.bytes_done, report.lines), (0, ByteSize::new(0), Vec::new()));
        // It stopped in the verify's read: the look after the verify was not made.
        let a = "/DCIM/a.jpg";
        assert_eq!(sides.phone.calls(), [look(a), look(a), open(a), open(a)]);
        assert_eq!(names(&sides), Vec::<String>::new());
        sides.the_phone_is_untouched();
    }

    #[test]
    fn an_unplug_while_reading_removes_the_macs_temporary_file() {
        let sides = sides(&dst(), pictures().failing(ZoneCallKind::Facts, ZoneError::Gone));
        let questions = answers(Vec::new());

        let ran = sides.run_told(&sides.copy(&["/DCIM/big.bin", "/DCIM/a.jpg"], "dst"), &questions, |told, _| {
            if told.bytes_done.get() == MIB as u64 {
                assert_eq!(sides.phone.facts(), Err(ZoneError::Gone));
            }
        });

        let (reason, report) = failed(ran.result);
        assert_eq!(reason, gone());
        assert_eq!(report.lines, [failed_with(&ZoneError::Gone, "big.bin", PHONE_NAME)]);
        assert_eq!((report.items_done, report.bytes_done), (0, ByteSize::new(0)));
        assert_eq!(names(&sides), Vec::<String>::new());
        sides.the_phone_is_untouched();
    }

    #[test]
    fn an_unplug_in_the_verify_ends_the_run_as_gone() {
        // The first read is the copy's, the second the verify's.
        let sides = sides(&dst(), pictures().unplugged_at(ZoneCallKind::Open, 2));
        let questions = ScriptedQuestions::new(vec![verified()]);

        let (reason, report) = failed(sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result);

        assert_eq!(reason, gone());
        assert_eq!(report.lines, [failed_with(&ZoneError::Gone, "a.jpg", PHONE_NAME)]);
        assert_eq!(questions.questions().len(), 1);
        assert_eq!(names(&sides), Vec::<String>::new());
        sides.the_phone_is_untouched();
    }

    #[test]
    fn an_unplug_between_two_files_keeps_the_first() {
        // Two looks of the plan, two at the first file, then the second's.
        let sides = sides(&dst(), pictures().unplugged_at(ZoneCallKind::Look, 5));
        let operation = sides.copy(&["/DCIM/a.jpg", "/DCIM/b.jpg"], "dst");

        let (reason, report) = failed(sides.run(&operation, &answers(Vec::new())).result);

        assert_eq!(reason, gone());
        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(names(&sides), ["a.jpg"]);
        assert_eq!(read(&sides.sandbox.home("dst/a.jpg")), "abc");
        sides.the_phone_is_untouched();
    }

    #[test]
    fn an_unplug_before_a_replace_keeps_the_old_file() {
        let sides = sides(&dst(), pictures().unplugged_at(ZoneCallKind::Look, 3));
        let old = existing(&sides, "a.jpg", "old");
        let questions = answers(vec![key(AnswerKey::Replace)]);

        let (reason, report) = failed(sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result);

        assert_eq!(reason, gone());
        assert_eq!(report.lines, [failed_with(&ZoneError::Gone, "a.jpg", PHONE_NAME)]);
        assert_eq!((read(&old).as_str(), names(&sides)), ("old", vec!["a.jpg".to_owned()]));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_silent_phone_ends_the_run_with_its_words() {
        let sides = sides(&dst(), pictures().failing(ZoneCallKind::Open, ZoneError::Silent));
        let operation = sides.copy(&["/DCIM/a.jpg", "/DCIM/b.jpg"], "dst");

        let (reason, report) = failed(sides.run(&operation, &answers(Vec::new())).result);

        assert_eq!(reason, silent());
        assert_eq!(report.lines, [failed_with(&ZoneError::Silent, "a.jpg", PHONE_NAME)]);
        assert_eq!(names(&sides), Vec::<String>::new());
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_source_that_changed_while_it_was_read_never_takes_its_name() {
        let changes: [fn(&MemoryZoneFiles); 2] = [
            |phone| remove_item(phone, &item_at(phone, "/DCIM/a.jpg")).unwrap(),
            |phone| drop(rename_item(phone, &item_at(phone, "/DCIM/a.jpg"), "moved.jpg".as_ref()).unwrap()),
        ];
        let written = |node| Arc::new(pictures().adding_before(ZoneCallKind::Look, 3, "/DCIM/a.jpg", node));
        let mut phones = vec![written(file(b"longer")), written(dated(b"xyz", 1_600_000_001))];
        // The plan's look and act 2's, then act 8's.
        phones.extend(changes.map(|change| changing_at(3, change)));
        for phone in phones {
            let sides = sides(&dst(), phone);
            let old = existing(&sides, "a.jpg", "old");
            let questions = answers(vec![key(AnswerKey::Replace)]);

            let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

            assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg")]);
            assert_eq!((report.items_done, report.bytes_done), (0, ByteSize::new(0)));
            assert_eq!((read(&old).as_str(), names(&sides)), ("old", vec!["a.jpg".to_owned()]));
            assert_eq!(questions.questions().len(), 2, "no Retry");
            sides.phone.assert_kept();
        }
    }

    #[test]
    fn a_source_that_changes_between_two_blocks_stops_the_copy() {
        let shorter = file(&vec![7; MIB]);
        let sides = sides(&dst(), pictures().adding_before(ZoneCallKind::Facts, 1, "/DCIM/big.bin", shorter));
        let questions = answers(Vec::new());

        let ran = sides.run_told(&sides.copy(&["/DCIM/big.bin"], "dst"), &questions, |told, _| {
            if told.bytes_done.get() == MIB as u64 {
                sides.phone.facts().unwrap();
            }
        });

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_CHANGED, "big.bin")]);
        assert_eq!(questions.questions().len(), 1);
        assert_eq!(names(&sides), Vec::<String>::new());
        sides.phone.assert_kept();
    }

    #[test]
    fn a_full_disk_fails_the_item_and_goes_on() {
        let server = Arc::new(server(&[]).stopping_after(2, ZoneError::NoSpace, LeftBehind::TheItem));
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(Vec::new());

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg", "/DCIM/b.jpg"]), &questions).result.unwrap();

        assert_eq!(report.lines, [failed_with(&ZoneError::NoSpace, "a.jpg", SERVER_NAME)]);
        assert_eq!((report.items_done, report.bytes_done), (1, ByteSize::new(2)));
        assert_eq!(questions.questions().len(), 1, "no Retry");
        assert_eq!(server.files().into_keys().collect::<Vec<_>>(), ["/dst", "/dst/b.jpg"].map(PathBuf::from));
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_source_without_its_file_replaces_nothing_on_the_mac() {
        let for_all = |answer| ScriptedReply::Answer { answer, for_all: true, values: Vec::new() };
        let refused = ZoneError::Failed { kind: "no-file".to_owned() };
        for (bytes, acts) in
            [(b"abc".as_slice(), LeftoverActs::Refused), (b"abc", LeftoverActs::Done), (b"", LeftoverActs::Refused)]
        {
            for answer in [AnswerKey::Replace, AnswerKey::RenameExisting] {
                for reply in [key(answer), for_all(answer)] {
                    // The second one only so that "for all" is offered.
                    let phone = pictures().with_leftover("/lost/a.jpg", file(bytes)).with_leftover_acts(acts);
                    let sides = sides(&dst(), phone);
                    let old = existing(&sides, "a.jpg", "old");
                    let replies = match acts {
                        LeftoverActs::Refused => vec![reply, key(AnswerKey::Skip)],
                        LeftoverActs::Done => vec![reply],
                    };
                    let questions = answers(replies);

                    let operation = sides.copy(&["/lost/a.jpg", "/DCIM/b.jpg"], "dst");
                    let report = sides.run(&operation, &questions).result.unwrap();

                    let said = match acts {
                        LeftoverActs::Refused => {
                            ReportLine { kind: LineKind::Skipped, text: refused.text("a.jpg", PHONE_NAME) }
                        }
                        LeftoverActs::Done => line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg"),
                    };
                    assert_eq!(report.lines, [said], "{acts:?} {answer:?}");
                    assert_eq!(read(&old), "old", "{acts:?} {answer:?}");
                    assert_eq!(names(&sides), ["a.jpg", "b.jpg"], "{acts:?} {answer:?}");
                    sides.the_phone_is_untouched();
                }
            }
        }
    }

    #[test]
    fn a_failed_swap_keeps_the_old_file() {
        let server =
            Arc::new(server(&[("/dst/a.jpg", b"old")]).failing(ZoneCallKind::Swap, ZoneError::PermissionDenied));
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(vec![key(AnswerKey::Replace), key(AnswerKey::Skip)]);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        let text = ZoneError::PermissionDenied.text("a.jpg", SERVER_NAME);
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Skipped, text }]);
        assert_eq!(server.files().len(), 2);
        assert!(matches!(&server.files()[Path::new("/dst/a.jpg")], MemoryNode::File { bytes, .. } if bytes == b"old"));
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_lock_that_was_not_set_back_has_words_of_its_own_and_no_retry() {
        let unlocked = ZoneError::Failed { kind: "left-unlocked".to_owned() };
        let server = Arc::new(server(&[("/dst/a.jpg", b"old")]).failing(ZoneCallKind::Swap, unlocked));
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(vec![key(AnswerKey::Replace)]);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_LEFT_UNLOCKED, "a.jpg")]);
        assert_eq!(questions.questions().len(), 2);
        assert_eq!(hidden_in(&server), Vec::<PathBuf>::new());
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn an_old_file_that_stays_gets_a_visible_name() {
        let server =
            Arc::new(server(&[("/dst/a.jpg", b"old")]).failing(ZoneCallKind::Remove, ZoneError::PermissionDenied));
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(vec![key(AnswerKey::Replace)]);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        assert_eq!(report.lines, [kept(REPORT_KEPT_REPLACED, "a.jpg", Path::new("/dst/a (2).jpg"))]);
        assert_eq!(report.items_done, 1);
        let files = server.files();
        assert_eq!(files[Path::new("/dst/a.jpg")], file(b"abc"));
        assert!(matches!(&files[Path::new("/dst/a (2).jpg")], MemoryNode::File { bytes, .. } if bytes == b"old"));
        assert_eq!(files.len(), 3);
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn an_old_file_that_gets_no_name_is_said_where_it_hides() {
        let denied = || ZoneError::PermissionDenied;
        let server = server(&[("/dst/a.jpg", b"old")])
            .failing(ZoneCallKind::Remove, denied())
            .failing(ZoneCallKind::Rename, denied());
        let server = Arc::new(server);
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(vec![key(AnswerKey::Replace)]);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        let hidden = Path::new("/dst/.a.jpg.ccpart-1-1");
        assert_eq!(report.lines, [kept(REPORT_KEPT_REPLACED, "a.jpg", hidden)]);
        assert_eq!(hidden_in(&server), [hidden]);
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn another_file_where_the_old_one_was_put_is_never_removed() {
        // Right after the swap an app writes over what lies at the hidden name. Of the looks at the server three are
        // the plan's (the folder, the one above it, the name), two are at the folders after the answer, then one at the
        // name, one at each of the two before the swap, and the ninth is at what the swap put at the hidden name: an app has written over it by then.
        let hidden = "/dst/.a.jpg.ccpart-1-1";
        let server = server(&[("/dst/a.jpg", b"old")]);
        let server = Arc::new(server.adding_before(ZoneCallKind::Look, 9, hidden, file(b"precious")));
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(vec![key(AnswerKey::Replace)]);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        let visible = Path::new("/dst/a (2).jpg");
        assert_eq!(report.lines, [kept(REPORT_KEPT_REPLACED, "a.jpg", visible)]);
        assert_eq!(server.files()[visible], file(b"precious"));
        assert_eq!(hidden_in(&server), Vec::<PathBuf>::new());
        server.assert_kept();
    }

    #[test]
    fn a_rename_nobody_answered_is_not_repeated_and_is_said() {
        let server = Arc::new(server(&[]).losing_the_answer(ZoneCallKind::Rename, 1));
        let sides = sides(&[], pictures()).with_server(&server);

        let operation = copy_to_server(&["/DCIM/a.jpg", "/DCIM/b.jpg"]);
        let (reason, report) = failed(sides.run(&operation, &answers(Vec::new())).result);

        assert_eq!(reason, silent());
        assert_eq!(report.lines, [either("a.jpg", "/dst/.a.jpg.ccpart-1-1", "/dst/a.jpg")]);
        assert_eq!(report.items_done, 0);
        assert_eq!(server.acts().len(), 2, "the write and the rename");
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_write_nobody_answered_is_not_repeated_and_is_said() {
        let server = Arc::new(server(&[]).losing_the_answer(ZoneCallKind::WriteNew, 1));
        let sides = sides(&[], pictures()).with_server(&server);

        let (reason, report) = failed(sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &answers(Vec::new())).result);

        assert_eq!(reason, silent());
        let hidden = Path::new("/dst/.a.jpg.ccpart-1-1");
        let unknown = failed_with(&ZoneError::Unconfirmed, "a.jpg", SERVER_NAME);
        assert_eq!(report.lines, [kept(REPORT_KEPT_TEMPORARY, "a.jpg", hidden), unknown]);
        assert_eq!(server.acts().len(), 1);
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn an_existing_one_nobody_said_was_renamed_is_said_and_the_copy_not_placed() {
        let server = Arc::new(server(&[("/dst/a.jpg", b"old")]).losing_the_answer(ZoneCallKind::Rename, 1));
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(vec![key(AnswerKey::RenameExisting)]);

        let (reason, report) = failed(sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result);

        assert_eq!(reason, silent());
        let hidden = Path::new("/dst/.a.jpg.ccpart-1-1");
        let old = either("a.jpg", "/dst/a.jpg", "/dst/a (2).jpg");
        assert_eq!(report.lines, [old, kept(REPORT_KEPT_TEMPORARY, "a.jpg", hidden)]);
        assert_eq!(server.acts().len(), 2, "the write and the one rename");
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_swap_nobody_answered_never_calls_the_old_file_an_unfinished_copy() {
        for lost in [
            server(&[("/dst/a.jpg", b"old")]).losing_the_answer(ZoneCallKind::Swap, 1),
            server(&[("/dst/a.jpg", b"old")]).unplugged_at(ZoneCallKind::Swap, 1),
        ] {
            let server = Arc::new(lost);
            let sides = sides(&[], pictures()).with_server(&server);
            let questions = answers(vec![key(AnswerKey::Replace)]);

            let (_, report) = failed(sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result);

            let hidden = "/dst/.a.jpg.ccpart-1-1";
            let unknown = failed_with(&ZoneError::Unconfirmed, "a.jpg", SERVER_NAME);
            assert_eq!(report.lines, [unknown, either("a.jpg", "/dst/a.jpg", hidden)]);
            assert_eq!(server.files().len(), 3, "both files are whole");
            assert_eq!(server.acts().len(), 2, "the write and the swap");
            sides.the_phone_is_untouched();
            server.assert_kept();
        }
    }

    #[test]
    fn what_a_swap_nobody_answered_left_is_called_by_what_it_is() {
        // The zone answers again, and the swap was not done: the copy is at its hidden name. Of the size and date of
        // the old file it could as well be that one.
        let hidden = "/dst/.a.jpg.ccpart-1-1";
        for (old, said) in [
            (file(b"old one"), kept(REPORT_KEPT_TEMPORARY, "a.jpg", Path::new(hidden))),
            (file(b"old"), either("a.jpg", "/dst/a.jpg", hidden)),
        ] {
            let server = server(&[]).with_node("/dst/a.jpg", old.clone());
            let server = Arc::new(server.failing(ZoneCallKind::Swap, ZoneError::Unconfirmed));
            let sides = sides(&[], pictures()).with_server(&server);
            let questions = answers(vec![key(AnswerKey::Replace)]);

            let (_, report) = failed(sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result);

            assert_eq!(report.lines[1], said);
            assert_eq!(server.files()[Path::new("/dst/a.jpg")], old);
            assert_eq!(server.acts().len(), 2, "nothing is repeated and nothing removed");
            sides.the_phone_is_untouched();
            server.assert_kept();
        }
    }

    #[test]
    fn a_removal_nobody_answered_leaves_the_copy_done_and_ends_the_run() {
        let server = Arc::new(server(&[("/dst/a.jpg", b"old")]).losing_the_answer(ZoneCallKind::Remove, 1));
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(vec![key(AnswerKey::Replace)]);

        let operation = copy_to_server(&["/DCIM/a.jpg", "/DCIM/b.jpg"]);
        let (reason, report) = failed(sides.run(&operation, &questions).result);

        assert_eq!(reason, silent());
        assert_eq!((report.items_done, report.done), (1, vec![PathBuf::from("/DCIM/a.jpg")]));
        let hidden = Path::new("/dst/.a.jpg.ccpart-1-1");
        let unknown = failed_with(&ZoneError::Unconfirmed, "a.jpg", SERVER_NAME);
        assert_eq!(report.lines, [unknown, kept(REPORT_KEPT_REPLACED, "a.jpg", hidden)]);
        assert_eq!(server.acts().last(), Some(&ZoneCall::Remove(hidden.into())));
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_folder_nobody_said_was_made_is_said_and_ends_the_run() {
        let server = Arc::new(server(&[]).losing_the_answer(ZoneCallKind::MakeFolder, 1));
        let sides = sides(&[], pictures()).with_server(&server);

        let (reason, report) = failed(sides.run(&copy_to_server(&["/DCIM"]), &answers(Vec::new())).result);

        assert_eq!(reason, silent());
        assert_eq!(report.lines, [failed_with(&ZoneError::Unconfirmed, "DCIM", SERVER_NAME)]);
        assert_eq!(server.acts().len(), 1);
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn what_is_in_a_folder_that_was_not_made_is_left_out() {
        let server = Arc::new(server(&[]).failing(ZoneCallKind::MakeFolder, ZoneError::NoSpace));
        let sides = sides(&[], pictures().with_node("/b.jpg", file(b"1"))).with_server(&server);

        let report = sides.run(&copy_to_server(&["/DCIM", "/b.jpg"]), &answers(Vec::new())).result.unwrap();

        assert_eq!(report.lines, [failed_with(&ZoneError::NoSpace, "DCIM", SERVER_NAME)]);
        assert_eq!(report.done, [PathBuf::from("/b.jpg")]);
        assert_eq!(server.files().into_keys().collect::<Vec<_>>(), ["/dst", "/dst/b.jpg"].map(PathBuf::from));
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_half_file_that_stays_is_said_with_its_path() {
        let denied = ZoneError::PermissionDenied;
        let server = server(&[])
            .stopping_after(2, ZoneError::NoSpace, LeftBehind::TheItem)
            .failing(ZoneCallKind::Remove, denied);
        let server = Arc::new(server);
        let sides = sides(&[], pictures()).with_server(&server);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &answers(Vec::new())).result.unwrap();

        let hidden = Path::new("/dst/.a.jpg.ccpart-1-1");
        let no_space = failed_with(&ZoneError::NoSpace, "a.jpg", SERVER_NAME);
        assert_eq!(report.lines, [kept(REPORT_KEPT_TEMPORARY, "a.jpg", hidden), no_space]);
        assert_eq!(hidden_in(&server), [hidden]);
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_removal_of_a_half_file_nobody_answered_is_unknown_and_ends_the_run() {
        let server = server(&[])
            .stopping_after(2, ZoneError::NoSpace, LeftBehind::TheItem)
            .losing_the_answer(ZoneCallKind::Remove, 1);
        let server = Arc::new(server);
        let sides = sides(&[], pictures()).with_server(&server);

        let operation = copy_to_server(&["/DCIM/a.jpg", "/DCIM/b.jpg"]);
        let (reason, report) = failed(sides.run(&operation, &answers(Vec::new())).result);

        assert_eq!(reason, silent());
        let unknown = failed_with(&ZoneError::Unconfirmed, ".a.jpg.ccpart-1-1", SERVER_NAME);
        assert_eq!(report.lines, [unknown, failed_with(&ZoneError::NoSpace, "a.jpg", SERVER_NAME)]);
        assert_eq!((report.items_done, report.bytes_done), (0, ByteSize::new(0)));
        assert_eq!(server.acts().len(), 2, "the write and the one removal");
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_zone_lost_before_the_removal_of_a_half_file_ends_the_run() {
        // Four looks of the plan, two at the folders after the answer, act 3's, then the one before the removal.
        let server =
            server(&[]).stopping_after(2, ZoneError::NoSpace, LeftBehind::TheItem).unplugged_at(ZoneCallKind::Look, 8);
        let server = Arc::new(server);
        let sides = sides(&[], pictures()).with_server(&server);

        let operation = copy_to_server(&["/DCIM/a.jpg", "/DCIM/b.jpg"]);
        let (reason, report) = failed(sides.run(&operation, &answers(Vec::new())).result);

        assert_eq!(reason, gone());
        let hidden = kept(REPORT_KEPT_TEMPORARY, "a.jpg", Path::new("/dst/.a.jpg.ccpart-1-1"));
        assert_eq!(report.lines, [hidden, failed_with(&ZoneError::NoSpace, "a.jpg", SERVER_NAME)]);
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn an_old_file_gone_by_its_removal_needs_no_line() {
        let server = server(&[("/dst/a.jpg", b"old")]).failing(ZoneCallKind::Remove, ZoneError::NotFound);
        let server = Arc::new(server);
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(vec![key(AnswerKey::Replace)]);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_retry_after_the_existing_one_was_renamed_places_the_copy_and_asks_no_more() {
        // The first rename is the old one's, the second the copy's, the third its second try.
        for (answer, done) in [(AnswerKey::Retry, 1), (AnswerKey::Skip, 0)] {
            let server = server(&[("/dst/a.jpg", b"old")]).failing_at(ZoneCallKind::Rename, 2, odd());
            let server = Arc::new(server);
            let sides = sides(&[], pictures()).with_server(&server);
            let questions = answers(vec![key(AnswerKey::RenameExisting), key(answer)]);

            let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

            assert_eq!(report.items_done, done);
            assert_eq!(questions.questions().len(), 3);
            let aside = Path::new("/dst/a (2).jpg");
            let said = kept(REPORT_KEPT_RENAMED, "a.jpg", aside);
            assert_eq!(report.lines.contains(&said), done == 0, "{answer:?}");
            let files = server.files();
            assert!(matches!(&files[aside], MemoryNode::File { bytes, .. } if bytes == b"old"));
            assert_eq!(files.contains_key(Path::new("/dst/a.jpg")), done == 1);
            assert_eq!(hidden_in(&server), Vec::<PathBuf>::new());
            sides.the_phone_is_untouched();
            server.assert_kept();
        }
    }

    #[test]
    fn nothing_is_written_through_a_merged_folder_that_is_a_link_or_a_file_by_then() {
        for link in [true, false] {
            let nodes = [Node::File("dst/DCIM/own", 1), Node::Folder("elsewhere")];
            let sides = sides(&nodes, pictures().with_node("/first", file(b"1")));
            let (tree, merged) = (&sides.sandbox.tree, sides.sandbox.home("dst/DCIM"));
            let mut turned = false;

            // Merged, and the first of its content is about to be copied.
            let ran = sides.run_told(&sides.copy(&["/first", "/DCIM"], "dst"), &answers(Vec::new()), |told, _| {
                if !turned && told.phase == Phase::Acting && told.current.as_deref() == Some("a.jpg") {
                    tree.rename("sandbox/home/dst/DCIM", "sandbox/home/aside").unwrap();
                    if link {
                        symlink(sides.sandbox.home("elsewhere"), &merged).unwrap();
                    } else {
                        fs::write(&merged, "a file").unwrap();
                    }
                    turned = true;
                }
            });

            let (reason, report) = failed(ran.result);
            assert_eq!(reason.key(), core_text(OPERATION_STOPPED).key(), "link: {link}");
            assert_eq!(report.done, [PathBuf::from("/first")]);
            assert_eq!(fs::read_dir(sides.sandbox.home("elsewhere")).unwrap().count(), 0);
            assert_eq!(fs::read_dir(sides.sandbox.home("aside")).unwrap().count(), 1);
            nothing_hidden(&sides);
            sides.the_phone_is_untouched();
        }
    }

    #[test]
    fn a_half_file_that_was_moved_on_the_mac_is_said_and_nothing_is_removed() {
        let sides = sides(&dst(), pictures());
        let tree = &sides.sandbox.tree;
        let (hidden, moved) = ("sandbox/home/dst/.big.bin.ccpart-1-1", "sandbox/home/dst/mine");
        let questions = answers(vec![key(AnswerKey::Skip)]);

        let ran = sides.run_told(&sides.copy(&["/DCIM/big.bin"], "dst"), &questions, |told, _| {
            if told.bytes_done.get() == MIB as u64 {
                tree.rename(hidden, moved).unwrap();
            }
        });

        let report = ran.result.unwrap();
        let hidden = sides.sandbox.home("dst/.big.bin.ccpart-1-1");
        assert_eq!(report.lines[0], kept(REPORT_KEPT_TEMPORARY, "big.bin", &hidden));
        assert_eq!((report.lines.len(), report.items_done), (2, 0));
        assert_eq!(names(&sides), ["mine"]);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_refusal_after_an_act_ends_failed_with_its_report() {
        let sides = sides(&dst(), pictures());
        let tree = &sides.sandbox.tree;
        let marker = format!("sandbox/{SANDBOX_MARKER}");
        let operation = sides.copy(&["/DCIM/a.jpg", "/DCIM/b.jpg"], "dst");
        let mut lost = false;

        let ran = sides.run_told(&operation, &answers(Vec::new()), |told, _| {
            if !lost && told.items_done == 1 {
                tree.rename(&marker, "marker-aside").unwrap();
                lost = true;
            }
        });

        let (reason, report) = failed(ran.result);
        assert_eq!(reason.key(), core_text(OPERATION_STOPPED).key());
        assert_eq!((report.items_done, report.done), (1, vec![PathBuf::from("/DCIM/a.jpg")]));
        assert_eq!(names(&sides), ["a.jpg"]);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_half_file_that_may_not_be_removed_any_more_is_said() {
        let sides = sides(&dst(), pictures());
        let tree = &sides.sandbox.tree;
        let marker = format!("sandbox/{SANDBOX_MARKER}");
        let mut lost = false;

        let ran = sides.run_told(&sides.copy(&["/DCIM/big.bin"], "dst"), &answers(Vec::new()), |told, token| {
            if !lost && told.bytes_done.get() == MIB as u64 {
                tree.rename(&marker, "marker-aside").unwrap();
                token.cancel();
                lost = true;
            }
        });

        let hidden = sides.sandbox.home("dst/.big.bin.ccpart-1-1");
        assert_eq!(cancelled(ran.result).lines, [kept(REPORT_KEPT_TEMPORARY, "big.bin", &hidden)]);
        assert_eq!(temporary_names(&sides.sandbox).len(), 1);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_changed_source_is_skipped() {
        let sides = sides(&dst(), pictures().adding_before(ZoneCallKind::Look, 2, "/DCIM/a.jpg", file(b"other")));
        let questions = answers(Vec::new());

        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")]);
        assert_eq!(sides.phone.reads(), Vec::<PathBuf>::new());
        assert_eq!(names(&sides), Vec::<String>::new());
        sides.phone.assert_kept();
    }

    #[test]
    fn a_verify_mismatch_never_takes_the_real_name() {
        // The same size and date, other bytes: only the second read can tell.
        let sides = sides(&dst(), pictures().adding_before(ZoneCallKind::Open, 2, "/DCIM/a.jpg", file(b"abX")));
        let old = existing(&sides, "a.jpg", "old");
        let questions = ScriptedQuestions::new(vec![verified(), key(AnswerKey::Replace)]);

        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_VERIFY, "a.jpg")]);
        assert_eq!((read(&old).as_str(), names(&sides)), ("old", vec!["a.jpg".to_owned()]));
        assert_eq!(report.bytes_done, ByteSize::new(0));
        sides.phone.assert_kept();
    }

    #[test]
    fn an_item_already_at_the_temporary_name_is_left_alone() {
        let sides = sides(&dst(), pictures());
        let hidden = existing(&sides, ".a.jpg.ccpart-1-1", "keep");

        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &answers(Vec::new())).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(read(&hidden), "keep");
        assert_eq!(names(&sides), [".a.jpg.ccpart-1-1", "a.jpg"]);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_retry_reads_the_source_again() {
        let sides = sides(&dst(), pictures().failing(ZoneCallKind::Open, odd()));
        let questions = answers(vec![key(AnswerKey::Retry)]);

        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!((report.items_done, report.bytes_done, report.lines), (1, ByteSize::new(3), Vec::new()));
        assert_eq!(read(&sides.sandbox.home("dst/a.jpg")), "abc");
        let a = "/DCIM/a.jpg";
        assert_eq!(sides.phone.calls(), [look(a), look(a), open(a), look(a), open(a), look(a)]);
        nothing_hidden(&sides);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_retry_never_takes_a_source_that_was_written_over_meanwhile() {
        // Its permission is mended too; another size, or only another date.
        for (text, secs) in [("longer", 1_600_000_000), ("abc", 1_600_000_001)] {
            let sides = with_an_unreadable_source();
            let source = sides.sandbox.home("src/a.txt");
            let questions = Meanwhile::new(vec![confirm(&[]), key(AnswerKey::Retry)], 1, || {
                allow(&source);
                fs::write(&source, text).unwrap();
                date(&source, secs);
            });

            let report = sides.run(&copy_on_the_mac(&sides), &questions).result.unwrap();

            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.txt")]);
            assert_eq!(names(&sides), Vec::<String>::new());
        }
    }

    #[test]
    fn a_retry_never_takes_another_file_of_the_same_facts() {
        // On the disk another file is at another place, whatever its size and date.
        let sides = with_an_unreadable_source();
        let source = sides.sandbox.home("src/a.txt");
        let questions = Meanwhile::new(vec![confirm(&[]), key(AnswerKey::Retry)], 1, || {
            sides.sandbox.tree.rename("sandbox/home/src/a.txt", "sandbox/home/src/aside").unwrap();
            fs::write(&source, "his").unwrap();
            date(&source, 1_600_000_000);
        });

        let report = sides.run(&copy_on_the_mac(&sides), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.txt")]);
        assert_eq!(names(&sides), Vec::<String>::new());
    }

    #[test]
    fn a_source_that_a_program_touched_before_the_first_try_is_skipped() {
        // Only a Retry takes a source anew.
        let sides = sides(&dst(), pictures());
        let source = a_source(&sides);
        let questions = Meanwhile::new(vec![confirm(&[])], 0, || {
            fs::set_permissions(&source, Permissions::from_mode(0o600)).unwrap();
        });

        let report = sides.run(&copy_on_the_mac(&sides), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.txt")]);
    }

    #[test]
    fn a_retry_never_takes_a_source_that_changed_on_the_phone_meanwhile() {
        for node in [file(b"longer"), dated(b"abc", 1_600_000_001)] {
            let sides = sides(&dst(), pictures().failing(ZoneCallKind::Open, ZoneError::PermissionDenied));
            let phone = Arc::clone(&sides.phone);
            let questions = Meanwhile::new(vec![confirm(&[]), key(AnswerKey::Retry)], 1, || {
                phone.replug();
                phone.write_over("/DCIM/a.jpg", node.clone());
            });

            let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")]);
            assert_eq!(names(&sides), Vec::<String>::new());
            sides.phone.assert_kept();
        }
    }

    #[test]
    fn nothing_is_made_when_the_source_cannot_be_opened() {
        let server = Arc::new(server(&[]));
        let phone = pictures().failing(ZoneCallKind::Open, odd()).failing(ZoneCallKind::Open, ZoneError::Changed);
        let sides = sides(&[], phone).with_server(&server);
        let questions = answers(vec![key(AnswerKey::Skip)]);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg", "/DCIM/b.jpg"]), &questions).result.unwrap();

        let skipped = ReportLine { kind: LineKind::Skipped, text: odd().text("a.jpg", PHONE_NAME) };
        assert_eq!(report.lines, [skipped, line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "b.jpg")]);
        assert_eq!(questions.questions().len(), 2);
        assert_eq!(server.acts(), []);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn the_existing_one_keeps_its_name_when_the_source_cannot_be_read() {
        let sides = sides(&dst(), pictures().failing(ZoneCallKind::Open, odd()));
        let old = existing(&sides, "a.jpg", "old");
        let questions = answers(vec![key(AnswerKey::RenameExisting), key(AnswerKey::Skip)]);

        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!(report.lines.len(), 1);
        assert_eq!((read(&old).as_str(), names(&sides)), ("old", vec!["a.jpg".to_owned()]));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn another_item_at_the_name_by_the_rename_of_the_existing_is_asked_about() {
        let sides = sides(&dst(), pictures());
        let target = existing(&sides, "big.bin", "old");
        let tree = &sides.sandbox.tree;
        let questions = answers(vec![key(AnswerKey::RenameExisting), key(AnswerKey::Skip)]);

        let ran = sides.run_told(&sides.copy(&["/DCIM/big.bin"], "dst"), &questions, |told, _| {
            if told.bytes_done.get() == MIB as u64 {
                tree.rename("sandbox/home/dst/big.bin", "sandbox/home/dst/aside").unwrap();
                fs::write(&target, "other").unwrap();
            }
        });

        assert_eq!(ran.result.unwrap().items_done, 0);
        let asked = questions.questions();
        assert_eq!(asked.len(), 3);
        assert!(matches!(asked[2].body(), QuestionBody::Conflict { .. }));
        assert_eq!(read(&target), "other");
        assert_eq!(names(&sides), ["aside", "big.bin"]);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn an_existing_one_renamed_for_nothing_is_said_with_its_new_name() {
        // The first rename is the old one's, the second the copy's.
        let server = server(&[("/dst/a.jpg", b"old")]);
        let server = Arc::new(server.adding_before(ZoneCallKind::Rename, 2, "/dst/a.jpg", file(b"other")));
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(vec![key(AnswerKey::RenameExisting), key(AnswerKey::Skip)]);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        assert_eq!(report.lines[0], kept(REPORT_KEPT_RENAMED, "a.jpg", Path::new("/dst/a (2).jpg")));
        assert_eq!(report.lines.len(), 2);
        let files = server.files();
        assert_eq!(files[Path::new("/dst/a.jpg")], file(b"other"));
        assert!(matches!(&files[Path::new("/dst/a (2).jpg")], MemoryNode::File { bytes, .. } if bytes == b"old"));
        assert_eq!(files.len(), 3);
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_write_outside_the_sandbox_is_refused() {
        let sides = sides(&[Node::Folder("dst"), Node::Folder("aside")], pictures());
        let (tree, dst) = (&sides.sandbox.tree, sides.sandbox.home("dst"));
        let outside = tree.root().join("outside");
        fs::create_dir(&outside).unwrap();
        let questions = Meanwhile::new(vec![confirm(&[])], 0, || {
            tree.rename("sandbox/home/dst", "sandbox/home/aside/dst").unwrap();
            symlink(&outside, &dst).unwrap();
        });

        let ended = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result;

        let Err(OperationError::Refused { reason }) = ended else { unreachable!("{ended:?}") };
        assert_eq!(reason.key().as_str(), "core.operation.refused.through-link");
        assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_cancel_once_the_file_takes_its_name_finishes_that_item_alone() {
        let token = CancelToken::new();
        let cancel = token.clone();
        let server = server(&[("/dst/a.jpg", b"old")]).watching(ZoneCallKind::Swap, 1, move || cancel.cancel());
        let server = Arc::new(server);
        let sides = sides(&[], pictures()).with_server(&server);
        let operation = copy_to_server(&["/DCIM/a.jpg", "/DCIM/b.jpg"]);
        let questions = answers(vec![key(AnswerKey::Replace)]);

        let report = cancelled(sides.run_with(&token, &operation, &questions, |_, _| {}).result);

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        let files = server.files();
        assert_eq!(files.len(), 2, "the old one is removed, the second not begun");
        assert_eq!(files[Path::new("/dst/a.jpg")], file(b"abc"));
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_source_renamed_in_its_case_alone_before_its_turn_is_skipped() {
        // It keeps its id, and the phone finds it by its old name: what the plan showed has another name by now.
        let phone = Arc::new_cyclic(|phone: &Weak<MemoryZoneFiles>| {
            let phone = Weak::clone(phone);
            pictures().ignoring_case().watching(ZoneCallKind::Look, 2, move || {
                let phone = phone.upgrade().unwrap();
                rename_item(&*phone, &item_at(&phone, "/DCIM/a.jpg"), "A.JPG".as_ref()).unwrap();
            })
        });
        let sides = sides(&dst(), Arc::clone(&phone));

        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &answers(Vec::new())).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg")]);
        assert_eq!((report.items_done, names(&sides)), (0, Vec::new()));
        phone.assert_kept();
    }

    #[test]
    fn a_retry_never_takes_another_source_without_a_date() {
        // With another id only a date would tell that it is the same file.
        let phone = undated().failing(ZoneCallKind::Open, ZoneError::PermissionDenied);
        let sides = sides(&dst(), phone);
        let phone = Arc::clone(&sides.phone);
        let questions = Meanwhile::new(vec![confirm(&[]), key(AnswerKey::Retry)], 1, || phone.replug());

        let report = sides.run(&sides.copy(&["/undated"], "dst"), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "undated")]);
        assert_eq!((report.items_done, names(&sides)), (0, Vec::new()));
        sides.the_phone_is_untouched();
    }
}

mod positive {
    use super::*;

    #[test]
    fn copies_a_file_with_its_date() {
        let sides = sides(&dst(), pictures());

        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &answers(Vec::new())).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        let copy = sides.sandbox.home("dst/a.jpg");
        assert_eq!(read(&copy), "abc");
        let modified = fs::metadata(&copy).unwrap().modified().unwrap();
        assert_eq!(modified.duration_since(UNIX_EPOCH).unwrap().as_secs(), 1_600_000_000);
        assert_eq!(names(&sides), ["a.jpg"]);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_copy_from_the_phone_reads_the_facts_of_the_disk_once_for_all_its_files() {
        let facts_read = |items: &[&str]| {
            let sides = sides(&dst(), pictures());
            let volumes = Arc::new(Counting::new(FakeVolumes::new().with(sides.sandbox.root.path(), apfs_volume(1))));
            let executor = sides.executor_over(Arc::<Counting>::clone(&volumes) as Arc<dyn Volumes>);

            let report = sides.run_on(&executor, &sides.copy(items, "dst"), &answers(Vec::new())).unwrap();

            assert_eq!((report.items_done, report.lines), (items.len() as u64, Vec::new()));
            volumes.read()
        };

        assert_eq!(facts_read(&["/DCIM/a.jpg", "/DCIM/b.jpg", "/DCIM/big.bin"]), facts_read(&["/DCIM/a.jpg"]));
    }

    #[test]
    fn copies_a_tree() {
        let phone = pictures()
            .with_node("/DCIM/Camera/2026/c.jpg", file(b"c"))
            .with_node("/DCIM/Camera/d.jpg", file(b"dd"))
            .with_node("/DCIM/none", MemoryNode::Folder);
        let sides = sides(&dst(), phone);

        let report = sides.run(&sides.copy(&["/DCIM"], "dst"), &answers(Vec::new())).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        let at = |path: &str| sides.sandbox.home("dst/DCIM").join(path);
        assert_eq!(read(&at("a.jpg")), "abc");
        assert_eq!(read(&at("Camera/2026/c.jpg")), "c");
        assert_eq!(read(&at("Camera/d.jpg")), "dd");
        assert_eq!(fs::read(at("big.bin")).unwrap(), vec![7; BIG]);
        assert!(at("none").is_dir());
        nothing_hidden(&sides);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn copies_an_empty_file() {
        let sides = sides(&dst(), pictures().with_node("/DCIM/empty", file(b"")));

        let report = sides.run(&sides.copy(&["/DCIM/empty"], "dst"), &answers(Vec::new())).result.unwrap();

        assert_eq!(report.items_done, 1);
        assert_eq!(fs::metadata(sides.sandbox.home("dst/empty")).unwrap().len(), 0);
        nothing_hidden(&sides);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn the_order_of_one_file() {
        let watched = sides(&dst(), pictures());
        let target = watched.sandbox.home("dst/a.jpg");
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let watch = || {
            let (target, seen) = (target.clone(), Arc::clone(&seen));
            move || seen.lock().unwrap().push(exists(&target))
        };
        let phone = pictures()
            .watching(ZoneCallKind::Look, 2, watch())
            .watching(ZoneCallKind::Open, 1, watch())
            .watching(ZoneCallKind::Look, 3, watch());
        let phone = Arc::new(phone);
        let sides = watched.with_phone(&phone);

        sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &answers(Vec::new())).result.unwrap();

        let a = "/DCIM/a.jpg";
        // The first look is the plan's.
        assert_eq!(phone.calls(), [look(a), look(a), open(a), look(a)]);
        assert_eq!(*seen.lock().unwrap(), [false; 3]);
        assert!(exists(&target));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_retry_takes_a_source_whose_permission_was_mended() {
        for verify in [false, true] {
            let sides = with_an_unreadable_source();
            let source = sides.sandbox.home("src/a.txt");
            let confirmed = if verify { verified() } else { confirm(&[]) };
            let questions = Meanwhile::new(vec![confirmed, key(AnswerKey::Retry)], 1, || allow(&source));

            let report = sides.run(&copy_on_the_mac(&sides), &questions).result.unwrap();

            assert_eq!((report.items_done, report.lines), (1, Vec::new()));
            assert_eq!(read(&sides.sandbox.home("dst/a.txt")), "abc");
            assert_eq!(names(&sides), ["a.txt"]);
        }
    }

    #[test]
    fn a_retry_takes_a_source_that_has_another_id_by_then() {
        // The phone gives every item a new id, as a disk does to a file whose permission changed.
        let sides = sides(&dst(), pictures().failing(ZoneCallKind::Open, ZoneError::PermissionDenied));
        let phone = Arc::clone(&sides.phone);
        let questions = Meanwhile::new(vec![confirm(&[]), key(AnswerKey::Retry)], 1, || phone.replug());

        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(read(&sides.sandbox.home("dst/a.jpg")), "abc");
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_retry_takes_a_source_without_a_date_that_is_still_itself() {
        let sides = sides(&dst(), undated().failing(ZoneCallKind::Open, ZoneError::PermissionDenied));
        let questions = answers(vec![key(AnswerKey::Retry)]);

        let report = sides.run(&sides.copy(&["/undated"], "dst"), &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(read(&sides.sandbox.home("dst/undated")), "u");
        sides.the_phone_is_untouched();
    }

    #[test]
    fn verify_reads_the_phone_twice() {
        let sides = sides(&dst(), pictures());

        let ran = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &ScriptedQuestions::new(vec![verified()]));

        assert_eq!(ran.result.unwrap().items_done, 1);
        let a = "/DCIM/a.jpg";
        assert_eq!(sides.phone.calls(), [look(a), look(a), open(a), open(a), look(a)]);
        assert!(ran.progress.iter().any(|told| told.phase == Phase::Verifying));
        assert_eq!(names(&sides), ["a.jpg"]);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn the_items_and_bytes_are_told() {
        let sides = sides(&dst(), pictures());

        let ran = sides.run(&sides.copy(&["/DCIM/a.jpg", "/DCIM/big.bin"], "dst"), &answers(Vec::new()));

        let total = ByteSize::new(BIG as u64 + 3);
        assert_eq!(ran.result.unwrap().bytes_done, total);
        let acting: Vec<_> = ran.progress.iter().filter(|told| told.phase == Phase::Acting).collect();
        assert!(acting.iter().all(|told| (told.items_total, told.bytes_total) == (Some(2), Some(total))));
        assert!(acting.windows(2).all(|two| two[0].bytes_done <= two[1].bytes_done));
        assert!(acting.iter().any(|told| told.bytes_done.get() == 3 + MIB as u64 && told.items_done == 1));
        let last = acting.last().unwrap();
        assert_eq!((last.items_done, last.bytes_done, last.current.as_deref()), (2, total, None));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn the_report_names_the_items_copied_whole() {
        // Of the folder one file changes before its turn: the folder is not whole.
        let phone = pictures()
            .with_node("/b.jpg", file(b"b"))
            // The plan's two, the folder's, two at each of the two files.
            .adding_before(ZoneCallKind::Look, 6, "/DCIM/b.jpg", file(b"longer"));
        let sides = sides(&dst(), phone);

        let report = sides.run(&sides.copy(&["/DCIM", "/b.jpg"], "dst"), &answers(Vec::new())).result.unwrap();

        assert_eq!((report.items_done, report.done), (1, vec![PathBuf::from("/b.jpg")]));
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "b.jpg")]);
        sides.phone.assert_kept();
    }

    #[test]
    fn a_date_the_zone_does_not_keep_is_said() {
        let server = Arc::new(server(&[]).dropping_dates());
        let sides = sides(&[], undated()).with_server(&server);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg", "/undated"]), &answers(Vec::new())).result.unwrap();

        let text = Kept::lost(vec![Metadata::Modified]).text("a.jpg").unwrap();
        assert_eq!(report.lines, [ReportLine { kind: LineKind::KeptPartly, text }]);
        assert_eq!(report.items_done, 2);
        sides.the_phone_is_untouched();
    }
}
