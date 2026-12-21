//! Moves between the Mac and a phone and between two phones: a source goes last, once its copy was read in its place,
//! and whatever stops the run before leaves it.

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AnswerKey, CancelToken, CoreKey, FieldValue, LineKind, OPERATION_REFUSED_DEVELOPMENT,
    OPERATION_REFUSED_READ_ONLY_ZONE, OPERATION_ZONE_GONE, Operation, OperationError, OperationReport, QuestionBody,
    QuestionId, REPORT_DELETED_FIRST_UNKNOWN, REPORT_FAILED_CHANGED, REPORT_FAILED_LOCKED, REPORT_FAILED_VERIFY,
    REPORT_KEPT_FOLDER_NOT_REMOVED, REPORT_KEPT_NEW_ITEMS, REPORT_KEPT_ONE_FOLDER, REPORT_KEPT_REPLACED,
    REPORT_KEPT_SOURCE_CHANGED, REPORT_KEPT_SOURCE_NOT_REMOVED, REPORT_KEPT_SOURCE_STOPPED, REPORT_ONE_FILE_TAKEN,
    REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_CHANGED, REPORT_SKIPPED_ONE_FOLDER, REPORT_WHY_FAILED, REPORT_WHY_GONE,
    REPORT_WHY_NOT_SETTLED, REPORT_WHY_PERMISSION_DENIED, REPORT_WHY_SILENT, REPORT_WHY_UNSUPPORTED, ReportLine, Text,
    TextArg, Transfer, VolumeFacts, ZoneError, ZoneFiles, core_text, one_file_note,
};
use commander_testing::{
    LeftBehind, LeftoverActs, MemoryNode, MemoryZoneFiles, Node, ScriptedQuestions, ScriptedReply, ZoneCall,
    ZoneCallKind, apfs_volume, remove_item, rename_item,
};

use super::support::{
    PHONE_NAME, SERVER_NAME, Sides, dated, direct, failed, failed_with, fat, file, kept, move_of, on_phone,
    on_the_server, renaming, sides, the_phone, the_server, typed,
};
use super::to_phone::{answers, bytes_at, either, for_all, left, pictures, removed, rename, sent, watched};
use crate::copying::{Unlock, cancelled, key, line, set_flags, temporary_names};
use crate::support::{Ran, confirm};

const A: &str = "/DCIM/a.jpg";
const B: &str = "/DCIM/b.jpg";
const T: &str = "/dst/a.jpg";
const HIDDEN: &str = "/dst/.a.jpg.ccpart-1-1";
const OLD: &str = "/dst/.a.jpg.ccold-1-1";

/// A zone as `renaming` or `direct` build it.
type Build = fn(&[(&str, &[u8])]) -> MemoryZoneFiles;

const PLACINGS: [Build; 2] = [renaming, direct];

/// What an app does to a zone.
type Change = fn(&MemoryZoneFiles);

/// The move of the phone's `items` into `/dst` of the server.
fn to_server(items: &[&str]) -> Operation {
    move_of(items.iter().map(|item| on_phone(item)).collect(), on_the_server())
}

/// The move of the phone's `items` into `dst` of the Mac's home.
fn to_mac(sides: &Sides, items: &[&str]) -> Operation {
    move_of(items.iter().map(|item| on_phone(item)).collect(), sides.sandbox.at("dst"))
}

/// The move of the Mac's `items` into `/dst` of the server.
fn from_mac(sides: &Sides, items: &[&str]) -> Operation {
    move_of(items.iter().map(|item| sides.sandbox.at(item)).collect(), on_the_server())
}

/// The phone `phone` beside `zone`, and the Mac with an empty `dst`.
fn beside(phone: impl Into<Arc<MemoryZoneFiles>>, zone: &Arc<MemoryZoneFiles>) -> Sides {
    sides(&[Node::Folder("dst")], phone).with_server(zone)
}

fn beside_the_mac(phone: impl Into<Arc<MemoryZoneFiles>>) -> Sides {
    sides(&[Node::Folder("dst")], phone)
}

/// `pictures`, where `change` happens right before call number `nth` of `kind`.
fn pictures_changing(kind: ZoneCallKind, nth: usize, change: Change) -> Arc<MemoryZoneFiles> {
    watched(kind, nth, pictures, change)
}

/// How many calls of `kind` came to `zone`.
fn came(zone: &MemoryZoneFiles, kind: ZoneCallKind) -> usize {
    let is_one = |call: &&ZoneCall| match kind {
        ZoneCallKind::Look => matches!(call, ZoneCall::Look(_)),
        ZoneCallKind::Open => matches!(call, ZoneCall::Open(_)),
        other => unreachable!("{other:?}"),
    };
    zone.calls().iter().filter(is_one).count()
}

/// The number of the last call of `kind` that comes to a zone of `build` in a whole move of `a.jpg` to it, which is the
/// read of the copy in its place: nothing is asked of the zone after it.
#[track_caller]
fn last_at_the_destination(
    build: impl Fn() -> MemoryZoneFiles,
    kind: ZoneCallKind,
    replies: &[ScriptedReply],
) -> usize {
    let zone = Arc::new(build());
    let sides = beside(pictures(), &zone);
    let report = sides.run(&to_server(&[A]), &answers(replies.to_vec())).result.unwrap();
    assert_eq!((report.items_done, report.lines), (1, Vec::new()));
    let last = zone.calls().into_iter().rev().take(2).collect::<Vec<_>>();
    assert_eq!(last, [ZoneCall::Open(T.into()), ZoneCall::Look(T.into())]);
    came(&zone, kind)
}

/// The number of the look at `a.jpg` right before its removal, in a whole move of `items`, it the first, to the Mac.
fn last_look_at_the_source(items: &[&str]) -> usize {
    let sides = beside_the_mac(pictures());
    sides.run(&to_mac(&sides, items), &answers(Vec::new())).result.unwrap();
    let calls = sides.phone.calls();
    let at = calls.iter().position(|call| *call == removed(A)).unwrap();
    assert_eq!(calls[at - 1], ZoneCall::Look(A.into()), "nothing between the look and the removal");
    calls[..at].iter().filter(|call| matches!(call, ZoneCall::Look(_))).count()
}

fn on_the_mac(sides: &Sides, name: &str) -> Option<Vec<u8>> {
    fs::read(sides.sandbox.home("dst").join(name)).ok()
}

/// Nothing but `kept` was done, nothing hidden is left, and every cue happened.
#[track_caller]
fn nothing_moved(report: &OperationReport) {
    assert_eq!((report.items_done, &report.done), (0, &Vec::new()));
}

fn gone() -> Text {
    core_text(OPERATION_ZONE_GONE)
}

/// The line of `name`, moved, that may have been one file with `other`.
fn taken(name: &str, other: &str, zone: &str) -> ReportLine {
    let text = |value: &str| TextArg::Text(value.to_owned());
    let said = core_text(REPORT_ONE_FILE_TAKEN).with("name", text(name)).with("other", text(other));
    ReportLine { kind: LineKind::Note, text: said.with("zone", text(zone)) }
}

/// The line of `name`, copied whole, whose original was kept; `zone` is named where the reason names one.
fn not_removed(name: &str, why: CoreKey, args: &[(&str, &str)]) -> ReportLine {
    kept_for(REPORT_KEPT_SOURCE_NOT_REMOVED, name, why, args)
}

fn kept_for(key: CoreKey, name: &str, why: CoreKey, args: &[(&str, &str)]) -> ReportLine {
    let why = args.iter().fold(core_text(why), |why, (name, value)| why.with(name, TextArg::Text((*value).to_owned())));
    let text = core_text(key).with("name", TextArg::Text(name.to_owned())).with("why", TextArg::List(vec![why]));
    ReportLine { kind: LineKind::Failed, text }
}

fn source_changed(name: &str) -> ReportLine {
    line(LineKind::Failed, REPORT_KEPT_SOURCE_CHANGED, name)
}

mod negative {
    use super::*;

    /// Cancelled as the first bytes were sent.
    fn cancelling(sides: &Sides, operation: &Operation, replies: Vec<ScriptedReply>) -> OperationReport {
        let ran = sides.run_told(operation, &answers(replies), |told, token| {
            if told.bytes_done.get() > 0 {
                token.cancel();
            }
        });
        cancelled(ran.result)
    }

    #[test]
    fn a_cancelled_move_keeps_its_source() {
        for build in PLACINGS {
            let zone = Arc::new(build(&[]));
            let sides = beside(pictures(), &zone);
            nothing_moved(&cancelling(&sides, &to_server(&["/DCIM/big.bin"]), Vec::new()));
            sides.the_phone_is_untouched();
            assert_eq!(zone.files().len(), 1, "the folder alone");
        }
        // The file is larger than one block of the disk's write.
        let phone = pictures().with_node("/DCIM/film", file(&vec![7; 3 * 1024 * 1024]));
        let sides = beside_the_mac(phone);
        nothing_moved(&cancelling(&sides, &to_mac(&sides, &["/DCIM/film"]), Vec::new()));
        sides.the_phone_is_untouched();
        assert_eq!(fs::read_dir(sides.sandbox.home("dst")).unwrap().count(), 0);
    }

    #[test]
    fn a_cancel_after_the_copy_is_placed_finishes_that_item_alone() {
        // As the copy takes its name, as it is read there, as the source is looked at, and as it goes.
        let rows = [
            (the_server(), ZoneCallKind::Rename, 1),
            (the_server(), ZoneCallKind::Open, 2),
            (the_phone(), ZoneCallKind::Look, last_look_at_the_source(&[A, B])),
            (the_phone(), ZoneCallKind::Remove, 1),
        ];
        for (at, kind, nth) in rows {
            let token = CancelToken::new();
            let pressed = token.clone();
            let (phone, zone) = if at == the_phone() {
                (pictures().watching(kind, nth, move || pressed.cancel()), renaming(&[]))
            } else {
                (pictures(), renaming(&[]).watching(kind, nth, move || pressed.cancel()))
            };
            let what = format!("{at:?} {kind:?}");
            let zone = Arc::new(zone);
            let sides = beside(phone, &zone);

            let ran = sides.run_with(&token, &to_server(&[A, B]), &answers(Vec::new()), |_, _| {});

            let report = cancelled(ran.result);
            assert_eq!((report.items_done, &report.done[..]), (1, &[PathBuf::from(A)][..]), "{what}");
            assert_eq!(report.lines, [], "{what}");
            assert_eq!(bytes_at(&zone, T), Some(b"abc".to_vec()), "{what}");
            assert_eq!((bytes_at(&sides.phone, A), bytes_at(&sides.phone, B)), (None, Some(b"de".to_vec())), "{what}");
            assert_eq!(bytes_at(&zone, "/dst/b.jpg"), None, "{what}");
            sides.phone.assert_kept();
            zone.assert_kept();
        }
    }

    #[test]
    fn a_copy_that_fails_its_check_keeps_the_source() {
        let verified = || confirm(&[("verify", FieldValue::Check(true))]);
        // Other bytes at the second read of the source.
        let phone = || pictures().adding_before(ZoneCallKind::Open, 2, A, file(b"abX"));
        let failed = [line(LineKind::Failed, REPORT_FAILED_VERIFY, "a.jpg")];
        for build in PLACINGS {
            let zone = Arc::new(build(&[]));
            let sides = beside(phone(), &zone);
            let report = sides.run(&to_server(&[A]), &ScriptedQuestions::new(vec![verified()])).result.unwrap();
            nothing_moved(&report);
            assert_eq!(report.lines, failed);
            assert_eq!((sides.phone.acts(), zone.files().len()), (Vec::new(), 1));
            sides.phone.assert_kept();

            // And fewer bytes than there are.
            let odd = ZoneError::Failed { kind: "odd".to_owned() };
            let zone = Arc::new(build(&[]).stopping_after(2, odd.clone(), LeftBehind::TheItem));
            let sides = beside(pictures(), &zone);
            let report = sides.run(&to_server(&[A]), &answers(vec![key(AnswerKey::Skip)])).result.unwrap();
            nothing_moved(&report);
            assert_eq!(report.lines, [ReportLine { kind: LineKind::Skipped, text: odd.text("a.jpg", SERVER_NAME) }]);
            assert_eq!(zone.files().len(), 1);
            sides.the_phone_is_untouched();
            zone.assert_kept();
        }
        let sides = beside_the_mac(phone());
        let report = sides.run(&to_mac(&sides, &[A]), &ScriptedQuestions::new(vec![verified()])).result.unwrap();
        nothing_moved(&report);
        assert_eq!((report.lines, on_the_mac(&sides, "a.jpg")), (failed.to_vec(), None));
        assert_eq!(sides.phone.acts(), []);
        sides.phone.assert_kept();
    }

    #[test]
    fn a_skipped_item_keeps_its_source_and_its_folder() {
        for build in PLACINGS {
            let zone = Arc::new(build(&[("/dst/DCIM/a.jpg", b"old")]));
            let sides = beside(pictures(), &zone);

            let report = sides.run(&to_server(&["/DCIM"]), &answers(vec![key(AnswerKey::Skip)])).result.unwrap();

            nothing_moved(&report);
            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg")]);
            assert_eq!(bytes_at(&zone, "/dst/DCIM/a.jpg"), Some(b"old".to_vec()));
            assert_eq!(bytes_at(&zone, "/dst/DCIM/b.jpg"), Some(b"de".to_vec()));
            // The rest went, the folder was not tried.
            assert_eq!(sides.phone.files().into_keys().collect::<Vec<_>>(), ["/DCIM", A].map(PathBuf::from));
            assert_eq!(sides.phone.acts(), [removed(B), removed("/DCIM/big.bin")]);
        }
    }

    #[test]
    fn a_folder_that_meets_one_listed_under_a_number_keeps_its_source() {
        // Nothing is merged into that one: its name is another's too, so nothing of the folder is copied, and nothing
        // goes.
        for build in PLACINGS {
            let zone = build(&[("/dst/trip/his.jpg", b"his")]).with_twin("/dst/trip", "trip (2)", MemoryNode::Folder);
            let zone = Arc::new(zone);
            let phone = pictures().with_node("/trip (2)/in/c.jpg", file(b"c"));
            let sides = beside(phone, &zone);

            let report = sides.run(&to_server(&["/trip (2)", B]), &answers(Vec::new())).result.unwrap();

            let text = core_text(REPORT_SKIPPED_ONE_FOLDER)
                .with("name", TextArg::Text("trip (2)".to_owned()))
                .with("other", TextArg::Text("trip".to_owned()))
                .with("zone", TextArg::Text(SERVER_NAME.to_owned()));
            assert_eq!(report.lines, [ReportLine { kind: LineKind::Skipped, text }]);
            // The next item goes all the same.
            assert_eq!(report.done, [PathBuf::from(B)]);
            assert_eq!(sides.phone.acts(), [removed(B)]);
            assert_eq!(bytes_at(&sides.phone, "/trip (2)/in/c.jpg"), Some(b"c".to_vec()));
            assert_eq!(zone.files().into_keys().filter(|path| path.ends_with("c.jpg")).count(), 0);
        }
    }

    #[test]
    fn an_item_the_plan_left_out_keeps_its_folder() {
        // A name the Mac's volume does not take.
        let sides = beside_the_mac(pictures().with_node("/DCIM/b?", file(b"x"))).on_volume("dst", fat());

        let report = sides.run(&to_mac(&sides, &["/DCIM"]), &answers(Vec::new())).result.unwrap();

        nothing_moved(&report);
        assert_eq!(report.lines.iter().map(|line| line.kind).collect::<Vec<_>>(), [LineKind::Refused]);
        assert_eq!(sides.phone.files().into_keys().collect::<Vec<_>>(), ["/DCIM", "/DCIM/b?"].map(PathBuf::from));
        assert_eq!(on_the_mac(&sides, "DCIM/a.jpg"), Some(b"abc".to_vec()));
    }

    #[test]
    fn an_unplug_before_the_removal_keeps_both() {
        let said = [not_removed("a.jpg", REPORT_WHY_GONE, &[])];
        let phone = pictures().unplugged_at(ZoneCallKind::Look, last_look_at_the_source(&[A, B]));
        let sides = beside_the_mac(phone);
        let (reason, report) = failed(sides.run(&to_mac(&sides, &[A, B]), &answers(Vec::new())).result);
        nothing_moved(&report);
        assert_eq!((reason, &report.lines[..]), (gone(), &said[..]));
        assert_eq!(on_the_mac(&sides, "a.jpg"), Some(b"abc".to_vec()));
        sides.the_phone_is_untouched();

        for build in PLACINGS {
            // The other phone, as the copy is read in its place.
            for kind in [ZoneCallKind::Look, ZoneCallKind::Open] {
                let nth = last_at_the_destination(|| build(&[]), kind, &[]);
                let zone = Arc::new(build(&[]).unplugged_at(kind, nth));
                let sides = beside(pictures(), &zone);
                let (reason, report) = failed(sides.run(&to_server(&[A, B]), &answers(Vec::new())).result);
                nothing_moved(&report);
                let said = failed_with(&ZoneError::Gone, "a.jpg", SERVER_NAME);
                assert_eq!((reason, report.lines), (gone(), vec![said]));
                assert_eq!(bytes_at(&zone, T), Some(b"abc".to_vec()));
                sides.the_phone_is_untouched();
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_zone_that_is_silent_before_the_removal_keeps_both() {
        let silent = not_removed("a.jpg", REPORT_WHY_SILENT, &[("zone", PHONE_NAME)]);
        let gone = || not_removed("a.jpg", REPORT_WHY_GONE, &[]);
        for (error, said) in [(ZoneError::Silent, silent), (ZoneError::Busy, gone()), (ZoneError::Locked, gone())] {
            let phone = pictures().failing_at(ZoneCallKind::Look, last_look_at_the_source(&[A, B]), error);
            let sides = beside_the_mac(phone);
            let (_, report) = failed(sides.run(&to_mac(&sides, &[A, B]), &answers(Vec::new())).result);
            nothing_moved(&report);
            assert_eq!(report.lines, [said]);
            assert_eq!(on_the_mac(&sides, "a.jpg"), Some(b"abc".to_vec()));
            sides.the_phone_is_untouched();
        }
    }

    #[test]
    fn a_folder_not_settled_keeps_the_source() {
        // The last look before the copy takes its name: from then on the folder may be written in, and not be opened.
        let sides = sides(&[Node::Folder("dst")], pictures());
        let dst = sides.sandbox.home("dst");
        let closed = dst.clone();
        let nth = last_look_at_the_source(&[A]) - 1;
        let phone = pictures().watching(ZoneCallKind::Look, nth, move || {
            fs::set_permissions(&closed, Permissions::from_mode(0o300)).unwrap();
        });
        let sides = sides.with_phone(&Arc::new(phone));

        let ran = sides.run(&to_mac(&sides, &[A]), &answers(Vec::new()));

        fs::set_permissions(&dst, Permissions::from_mode(0o755)).unwrap();
        let report = ran.result.unwrap();
        nothing_moved(&report);
        assert_eq!(report.lines, [not_removed("a.jpg", REPORT_WHY_NOT_SETTLED, &[])]);
        assert_eq!(on_the_mac(&sides, "a.jpg"), Some(b"abc".to_vec()));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn the_folder_above_a_new_one_that_is_not_settled_keeps_the_source() {
        // The entry of the new folder itself is in `dst`, which cannot be opened any more.
        let sides = sides(&[Node::Folder("dst")], pictures());
        let dst = sides.sandbox.home("dst");
        let closed = dst.clone();
        let phone = pictures().watching(ZoneCallKind::Open, 1, move || {
            fs::set_permissions(&closed, Permissions::from_mode(0o300)).unwrap();
        });
        let sides = sides.with_phone(&Arc::new(phone));

        let ran = sides.run(&to_mac(&sides, &["/DCIM"]), &answers(Vec::new()));

        fs::set_permissions(&dst, Permissions::from_mode(0o755)).unwrap();
        let report = ran.result.unwrap();
        nothing_moved(&report);
        let kept = |name: &str| not_removed(name, REPORT_WHY_NOT_SETTLED, &[]);
        assert_eq!(report.lines, ["a.jpg", "b.jpg", "big.bin"].map(kept));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_source_written_after_its_copy_is_kept() {
        // The phone's: other bytes, another date alone, another size, gone, and a new connection.
        let rows: [(Change, Option<&[u8]>); 5] = [
            (|phone| phone.write_over(A, dated(b"abX", 1_700_000_000)), Some(b"abX")),
            (|phone| phone.write_over(A, dated(b"abc", 1_600_000_001)), Some(b"abc")),
            (|phone| phone.write_over(A, file(b"abcd")), Some(b"abcd")),
            (
                |phone| {
                    let item = phone.look(Path::new(A), &CancelToken::new()).unwrap().unwrap();
                    remove_item(phone, &item).unwrap();
                },
                None,
            ),
            (MemoryZoneFiles::replug, Some(b"abc")),
        ];
        for (nth, (change, now)) in rows.into_iter().enumerate() {
            let sides = beside_the_mac(pictures_changing(ZoneCallKind::Look, last_look_at_the_source(&[A]), change));

            let report = sides.run(&to_mac(&sides, &[A]), &answers(Vec::new())).result.unwrap();

            nothing_moved(&report);
            assert_eq!(report.lines, [source_changed("a.jpg")], "{nth}");
            assert_eq!(on_the_mac(&sides, "a.jpg"), Some(b"abc".to_vec()), "{nth}");
            assert_eq!(bytes_at(&sides.phone, A).as_deref(), now, "{nth}");
            sides.phone.assert_kept();
        }
    }

    #[test]
    fn a_source_written_right_before_its_removal_is_kept() {
        let sides = beside_the_mac(pictures_changing(ZoneCallKind::Remove, 1, |phone| {
            phone.write_over(A, dated(b"abX", 1_700_000_000));
        }));

        let report = sides.run(&to_mac(&sides, &[A]), &answers(Vec::new())).result.unwrap();

        nothing_moved(&report);
        assert_eq!(report.lines, [source_changed("a.jpg")]);
        assert_eq!(bytes_at(&sides.phone, A), Some(b"abX".to_vec()));
        sides.phone.assert_kept();
    }

    #[test]
    fn a_source_of_the_macs_written_after_its_copy_is_kept() {
        for build in PLACINGS {
            let sides = sides(&[Node::File("a.jpg", 3)], MemoryZoneFiles::new(&[]));
            let path = sides.sandbox.home("a.jpg");
            let before = fs::metadata(&path).unwrap().modified().unwrap();
            let source = path.clone();
            // As the copy is read in its place: the same size and the same date, so its status change alone tells.
            let last = last_at_the_destination(|| build(&[]), ZoneCallKind::Open, &[]);
            let zone = Arc::new(build(&[]).watching(ZoneCallKind::Open, last, move || {
                fs::write(&source, "xyz").unwrap();
                fs::File::open(&source).unwrap().set_modified(before).unwrap();
            }));
            let sides = sides.with_server(&zone);

            let report = sides.run(&from_mac(&sides, &["a.jpg"]), &answers(Vec::new())).result.unwrap();

            nothing_moved(&report);
            assert_eq!(report.lines, [source_changed("a.jpg")]);
            assert_eq!(fs::read(&path).unwrap(), b"xyz");
            assert_eq!(bytes_at(&zone, T).map(|bytes| bytes.len()), Some(3));
            zone.assert_kept();
        }
    }

    #[test]
    fn a_copy_that_is_not_there_any_more_keeps_the_source() {
        let gone: Change = |zone| {
            let item = zone.look(Path::new(T), &CancelToken::new()).unwrap().unwrap();
            remove_item(zone, &item).unwrap();
        };
        let replaced: Change = |zone| zone.write_over(T, file(b"abX"));
        let cut: Change = |zone| zone.write_over(T, file(b"ab"));
        for build in PLACINGS {
            let nth = last_at_the_destination(|| build(&[]), ZoneCallKind::Look, &[]);
            for change in [gone, replaced, cut] {
                let zone = watched(ZoneCallKind::Look, nth, || build(&[]), change);
                let sides = beside(pictures(), &zone);

                let report = sides.run(&to_server(&[A]), &answers(Vec::new())).result.unwrap();

                nothing_moved(&report);
                assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg")]);
                sides.the_phone_is_untouched();
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_copy_that_cannot_be_read_in_its_place_keeps_the_source() {
        let changed = || line(LineKind::Failed, REPORT_FAILED_CHANGED, "a.jpg");
        let replace = [key(AnswerKey::Replace)];
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            // The name was given in the list alone.
            let free = renaming(&[]).changing_the_list_alone(ZoneCallKind::Rename, 1);
            let over = renaming(&[(T, b"old")]).changing_the_list_alone(ZoneCallKind::Rename, 2);
            let said = either("a.jpg", HIDDEN, T);
            let shown = kept(REPORT_KEPT_REPLACED, "a.jpg", Path::new("/dst/a (2).jpg"));
            for (zone, replies, lines) in [
                (free, &[][..], vec![said.clone(), changed()]),
                (over, &replace[..], vec![shown.clone(), said.clone(), changed()]),
            ] {
                let zone = Arc::new(zone.with_leftover_acts(acts));
                let sides = beside(pictures(), &zone);
                let report = sides.run(&to_server(&[A]), &answers(replies.to_vec())).result.unwrap();
                nothing_moved(&report);
                assert_eq!(report.lines, lines, "{acts:?}");
                sides.the_phone_is_untouched();
                zone.assert_kept();
            }

            // Its file goes after it was read there once.
            for build in PLACINGS {
                let with_acts = move || build(&[]).with_leftover_acts(acts);
                let nth = last_at_the_destination(with_acts, ZoneCallKind::Look, &[]);
                let zone = watched(ZoneCallKind::Look, nth, with_acts, |zone| zone.lose_file(T));
                let sides = beside(pictures(), &zone);
                let report = sides.run(&to_server(&[A]), &answers(Vec::new())).result.unwrap();
                nothing_moved(&report);
                assert_eq!(report.lines, [changed()], "{acts:?}");
                sides.the_phone_is_untouched();
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn an_old_file_nobody_said_was_removed_keeps_the_source() {
        let zone = Arc::new(renaming(&[(T, b"old")]).losing_the_answer(ZoneCallKind::Remove, 1));
        let sides = beside(pictures(), &zone);

        let (_, report) = failed(sides.run(&to_server(&[A, B]), &answers(vec![key(AnswerKey::Replace)])).result);

        nothing_moved(&report);
        let of_the_old = failed_with(&ZoneError::Unconfirmed, OLD.trim_start_matches("/dst/"), SERVER_NAME);
        assert_eq!(report.lines, [of_the_old, line(LineKind::Failed, REPORT_KEPT_SOURCE_STOPPED, "a.jpg")]);
        assert_eq!(bytes_at(&zone, T), Some(b"abc".to_vec()));
        sides.the_phone_is_untouched();
        zone.assert_kept();
    }

    #[test]
    fn a_source_that_cannot_be_removed_is_said() {
        let rows = [
            (ZoneError::PermissionDenied, not_removed("a.jpg", REPORT_WHY_PERMISSION_DENIED, &[])),
            (ZoneError::Unsupported, not_removed("a.jpg", REPORT_WHY_UNSUPPORTED, &[("zone", PHONE_NAME)])),
            (ZoneError::Failed { kind: "odd".to_owned() }, not_removed("a.jpg", REPORT_WHY_FAILED, &[("kind", "odd")])),
        ];
        for (error, said) in rows {
            let sides = beside_the_mac(pictures().failing(ZoneCallKind::Remove, error));
            let questions = answers(Vec::new());

            let report = sides.run(&to_mac(&sides, &[A, B]), &questions).result.unwrap();

            // Not asked about, and the next one goes on.
            assert_eq!(questions.questions().len(), 1);
            assert_eq!((report.items_done, report.done), (1, vec![PathBuf::from(B)]));
            assert_eq!(report.lines, [said]);
            assert_eq!(on_the_mac(&sides, "a.jpg"), Some(b"abc".to_vec()));
            assert_eq!((bytes_at(&sides.phone, A), bytes_at(&sides.phone, B)), (Some(b"abc".to_vec()), None));
            sides.phone.assert_kept();
        }
    }

    #[test]
    fn a_folder_that_cannot_be_removed_is_said_and_not_as_one_that_was_copied() {
        // What was in it moved, so its copy and it are no longer one.
        let sides = beside_the_mac(pictures().failing_at(ZoneCallKind::Remove, 4, ZoneError::PermissionDenied));
        let report = sides.run(&to_mac(&sides, &["/DCIM"]), &answers(Vec::new())).result.unwrap();
        nothing_moved(&report);
        let said = kept_for(REPORT_KEPT_FOLDER_NOT_REMOVED, "DCIM", REPORT_WHY_PERMISSION_DENIED, &[]);
        assert_eq!(report.lines, [said]);
        assert_eq!(sides.phone.files().into_keys().collect::<Vec<_>>(), [PathBuf::from("/DCIM")]);
        sides.phone.assert_kept();
    }

    #[test]
    fn a_locked_source_on_the_mac_is_kept_and_said() {
        for build in PLACINGS {
            let zone = Arc::new(build(&[]));
            let sides = sides(&[Node::File("src/a.jpg", 3), Node::File("src/b.jpg", 2)], MemoryZoneFiles::new(&[]));
            let locked = sides.sandbox.home("src/a.jpg");
            let _unlocked = Unlock(vec![locked.clone()]);
            set_flags(&locked, commander_macos::UF_IMMUTABLE);
            let sides = sides.with_server(&zone);

            let report = sides.run(&from_mac(&sides, &["src"]), &answers(Vec::new())).result.unwrap();

            nothing_moved(&report);
            assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_LOCKED, "a.jpg")]);
            assert!(locked.exists() && !sides.sandbox.home("src/b.jpg").exists());
            assert_eq!(bytes_at(&zone, "/dst/src/a.jpg").map(|bytes| bytes.len()), Some(3));
        }
    }

    #[test]
    fn a_lost_removal_is_unknown_and_not_counted() {
        let builds: [fn() -> MemoryZoneFiles; 4] = [
            || pictures().losing_the_answer(ZoneCallKind::Remove, 1),
            || pictures().unplugged_at(ZoneCallKind::Remove, 1),
            || pictures().failing(ZoneCallKind::Remove, ZoneError::Busy),
            || pictures().failing(ZoneCallKind::Remove, ZoneError::Silent),
        ];
        for build in builds {
            let sides = beside_the_mac(build());

            let (_, report) = failed(sides.run(&to_mac(&sides, &[A, B]), &answers(Vec::new())).result);

            nothing_moved(&report);
            assert_eq!(report.lines, [failed_with(&ZoneError::Unconfirmed, "a.jpg", PHONE_NAME)]);
            assert_eq!(sides.phone.acts(), [removed(A)], "never repeated");
            assert_eq!((on_the_mac(&sides, "a.jpg"), on_the_mac(&sides, "b.jpg")), (Some(b"abc".to_vec()), None));
            sides.phone.assert_kept();
        }
    }

    #[test]
    fn a_source_that_is_listed_on_after_its_removal_is_not_counted() {
        // Its file goes right before: its delete is called done, and the entry stays.
        let sides = beside_the_mac(pictures_changing(ZoneCallKind::Remove, 1, |phone| phone.lose_file(A)));

        let report = sides.run(&to_mac(&sides, &["/DCIM"]), &answers(Vec::new())).result.unwrap();

        nothing_moved(&report);
        assert_eq!(report.lines, [failed_with(&ZoneError::Unconfirmed, "a.jpg", PHONE_NAME)]);
        assert_eq!(sides.phone.acts(), [A, B, "/DCIM/big.bin"].map(removed), "its folder is not tried");
        sides.phone.assert_kept();
    }

    #[test]
    fn a_folder_that_still_holds_something_stays() {
        // Added right before the folder is to go.
        let phone = pictures().adding_before(ZoneCallKind::Remove, 4, "/DCIM/new.jpg", file(b"new"));
        let of_the_phone = beside_the_mac(phone);
        let to_mac = to_mac(&of_the_phone, &["/DCIM"]);
        let report = of_the_phone.run(&to_mac, &answers(Vec::new())).result.unwrap();
        nothing_moved(&report);
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "DCIM")]);
        assert_eq!(bytes_at(&of_the_phone.phone, "/DCIM/new.jpg"), Some(b"new".to_vec()));
        of_the_phone.phone.assert_kept();

        // On the Mac by the system's own word; the folder inside went, the one above it stays.
        let sides = sides(&[Node::File("src/a.jpg", 3), Node::File("src/in/b.jpg", 2)], MemoryZoneFiles::new(&[]));
        let added = sides.sandbox.home("src/new.jpg");
        let path = added.clone();
        let zone = Arc::new(renaming(&[]).watching(ZoneCallKind::Rename, 2, move || fs::write(&path, "new").unwrap()));
        let sides = sides.with_server(&zone);
        let report = sides.run(&from_mac(&sides, &["src"]), &answers(Vec::new())).result.unwrap();
        nothing_moved(&report);
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "src")]);
        assert_eq!(fs::read(&added).unwrap(), b"new");
        assert!(!sides.sandbox.home("src/in").exists() && !sides.sandbox.home("src/a.jpg").exists());
        zone.assert_kept();
    }

    #[test]
    fn a_folder_inside_that_gained_something_is_the_one_named() {
        // The three files above it, then its own file, then it. The one it is in stays for it, and is not said too.
        let phone = || pictures().with_node("/DCIM/trip/c.jpg", file(b"c"));
        let sides = beside_the_mac(phone().adding_before(ZoneCallKind::Remove, 5, "/DCIM/trip/new.jpg", file(b"new")));
        let report = sides.run(&to_mac(&sides, &["/DCIM"]), &answers(Vec::new())).result.unwrap();
        nothing_moved(&report);
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_KEPT_NEW_ITEMS, "trip")]);
        assert_eq!(bytes_at(&sides.phone, "/DCIM/trip/new.jpg"), Some(b"new".to_vec()));
        sides.phone.assert_kept();
    }

    #[test]
    fn an_emptied_folder_that_another_entry_may_be_too_stays() {
        // What an app put into the other entry alone would go with the folder of this one.
        let trip = || MemoryZoneFiles::new(&[]).with_node("/DCIM/trip/a", file(b"a"));
        let twin = || trip().with_twin("/DCIM/trip", "trip (2)", MemoryNode::Folder);
        let entry = || trip().with_second_entry("/DCIM/trip", "TRIP");
        for (phone, other) in [(twin(), "trip (2)"), (entry(), "TRIP")] {
            let sides = beside_the_mac(phone);
            let report = sides.run(&to_mac(&sides, &["/DCIM/trip"]), &answers(Vec::new())).result.unwrap();
            let mut kept = line(LineKind::Skipped, REPORT_KEPT_ONE_FOLDER, "trip");
            let text = |text: &str| TextArg::Text(text.to_owned());
            kept.text = kept.text.with("other", text(other)).with("zone", text(PHONE_NAME));
            assert_eq!((report.items_done, report.lines), (0, vec![kept]));
            assert_eq!(sides.phone.acts(), [removed("/DCIM/trip/a")]);
            assert_eq!(on_the_mac(&sides, "trip/a"), Some(b"a".to_vec()));
            sides.phone.assert_kept();
        }
    }

    #[test]
    fn each_item_that_fails_is_counted_once_however_many_lines_it_has() {
        // The first leaves a part and fails, the second fails: a copy and a move.
        for is_move in [false, true] {
            let zone = renaming(&[]).stopping_after(1, ZoneError::NoSpace, LeftBehind::Unknown);
            let zone = Arc::new(zone.stopping_after(1, ZoneError::NoSpace, LeftBehind::Nothing));
            let sides = beside(pictures(), &zone);
            let operation = if is_move { to_server(&[A, B]) } else { super::super::support::copy_to_server(&[A, B]) };

            let report = sides.run(&operation, &answers(Vec::new())).result.unwrap();

            let no_space = |name| failed_with(&ZoneError::NoSpace, name, SERVER_NAME);
            let hidden = "/dst/.a.jpg.ccpart-1-1";
            assert_eq!(report.lines, [left("a.jpg", hidden), no_space("a.jpg"), no_space("b.jpg")]);
            assert_eq!(report.failed_again, 1, "two items of three lines");
            zone.assert_kept();
        }
        // The last file of a folder moves and its old one stays, said; then the folder itself cannot go.
        let zone = Arc::new(renaming(&[("/dst/trip/a", b"old")]).failing(ZoneCallKind::Remove, ZoneError::OnlySaid));
        let phone = MemoryZoneFiles::new(&[]).with_node("/trip/a", file(b"new"));
        let phone = phone.failing_at(ZoneCallKind::Remove, 2, ZoneError::PermissionDenied);
        let sides = beside(phone, &zone);
        let report = sides.run(&to_server(&["/trip"]), &answers(vec![key(AnswerKey::Replace)])).result.unwrap();
        let kinds: Vec<LineKind> = report.lines.iter().map(|line| line.kind).collect();
        assert_eq!((kinds, report.failed_again), (vec![LineKind::Failed; 2], 0), "{:?}", report.lines);
        sides.phone.assert_kept();
        zone.assert_kept();
    }

    #[test]
    fn after_delete_first_a_move_keeps_its_source() {
        let zone = direct(&[(T, b"old")]).stopping_after(2, ZoneError::Gone, LeftBehind::Unknown);
        let zone = Arc::new(zone);
        let sides = beside(pictures(), &zone);
        let replies = vec![key(AnswerKey::Replace), key(AnswerKey::Replace)];

        let (reason, report) = failed(sides.run(&to_server(&[A]), &answers(replies)).result);

        nothing_moved(&report);
        assert_eq!(reason, gone());
        let lines = [
            left("a.jpg", T),
            failed_with(&ZoneError::Gone, "a.jpg", SERVER_NAME),
            line(LineKind::Failed, REPORT_DELETED_FIRST_UNKNOWN, "a.jpg"),
        ];
        assert_eq!(report.lines, lines);
        sides.the_phone_is_untouched();
        zone.assert_kept();
    }

    /// The notes of the question of `operation`, which is then cancelled: nothing is changed.
    #[track_caller]
    fn notes(phone: MemoryZoneFiles, zone: Option<MemoryZoneFiles>, items: &[&str]) -> Vec<Text> {
        let questions = ScriptedQuestions::new(Vec::new());
        let sides = beside_the_mac(phone);
        let (sides, operation) = if let Some(zone) = zone {
            (sides.with_server(&Arc::new(zone)), to_server(items))
        } else {
            let operation = to_mac(&sides, items);
            (sides, operation)
        };
        cancelled(sides.run(&operation, &questions).result);
        sides.nothing_changed();
        match questions.questions().remove(0).body() {
            QuestionBody::Transfer { transfer: Transfer::Move, notes, .. } => notes.clone(),
            other => unreachable!("{other:?}"),
        }
    }

    #[test]
    fn one_of_two_entries_moved_alone_is_said_in_the_question() {
        let two = || pictures().with_second_entry(A, "A.JPG");
        let twins = || pictures().with_twin(A, "a (2).jpg", file(b"twin"));
        let note = |name: &str, other: &str| one_file_note(name, other, PHONE_NAME);
        assert_eq!(notes(two(), None, &[A]), [note("a.jpg", "A.JPG")]);
        assert_eq!(notes(twins(), None, &[A]), [note("a.jpg", "a (2).jpg")]);
        assert!(notes(two(), Some(renaming(&[])), &[A]).contains(&note("a.jpg", "A.JPG")));
        // Both are among the items, and their names are two on that zone.
        let notes_of_both = notes(two(), Some(renaming(&[])), &["/DCIM"]);
        assert!(!notes_of_both.iter().any(|note| note.key().as_str() == "core.question.one-file"));
        assert_eq!(notes(twins(), None, &[A, "/DCIM/a (2).jpg"]), []);
        // Both are chosen, and the plan leaves one out: their names are one on that volume.
        assert_eq!(notes(two(), None, &["/DCIM/A.JPG", A]), [note("A.JPG", "a.jpg")]);
    }

    #[test]
    fn many_such_notes_are_cut() {
        let names: Vec<String> = (0..12).map(|n| format!("{n:02}.jpg")).collect();
        let phone = names.iter().fold(MemoryZoneFiles::new(&[]), |phone, name| {
            let path = format!("/{name}");
            phone.with_node(&path, file(b"x")).with_second_entry(&path, &name.to_uppercase())
        });
        let items: Vec<String> = names.iter().map(|name| format!("/{name}")).collect();

        let notes = notes(phone, None, &items.iter().map(String::as_str).collect::<Vec<_>>());

        assert_eq!(notes.len(), 11);
        assert_eq!(notes[10].key().as_str(), "core.question.more-names");
    }

    #[test]
    fn one_of_two_entries_moved_is_said_in_the_report() {
        let sides = beside_the_mac(pictures().with_second_entry(A, "A.JPG"));
        let report = sides.run(&to_mac(&sides, &[A]), &answers(Vec::new())).result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, vec![taken("a.jpg", "A.JPG", PHONE_NAME)]));

        let sides = beside_the_mac(pictures().with_twin(A, "a (2).jpg", file(b"twin")));
        let report = sides.run(&to_mac(&sides, &[A]), &answers(Vec::new())).result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, vec![taken("a.jpg", "a (2).jpg", PHONE_NAME)]));
        assert_eq!(bytes_at(&sides.phone, "/DCIM/a (2).jpg"), Some(b"twin".to_vec()));

        // Also when the other one came after the question.
        let sides = beside_the_mac(pictures_changing(ZoneCallKind::Open, 1, |phone| {
            phone.add_second_entry(A, "A.JPG");
        }));
        let report = sides.run(&to_mac(&sides, &[A]), &answers(Vec::new())).result.unwrap();
        assert_eq!((report.items_done, report.lines), (1, vec![taken("a.jpg", "A.JPG", PHONE_NAME)]));

        // Not of one whose source stayed.
        let phone = pictures().with_second_entry(A, "A.JPG").failing(ZoneCallKind::Remove, ZoneError::PermissionDenied);
        let sides = beside_the_mac(phone);
        let report = sides.run(&to_mac(&sides, &[A]), &answers(Vec::new())).result.unwrap();
        assert_eq!(report.lines, [not_removed("a.jpg", REPORT_WHY_PERMISSION_DENIED, &[])]);
    }

    #[test]
    fn of_two_entries_moved_both_the_first_is_whole_and_the_second_has_its_line() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            let zone = Arc::new(renaming(&[]));
            let phone = pictures().with_second_entry(A, "A.JPG").with_leftover_acts(acts);
            let sides = beside(phone, &zone);
            let replies = if acts == LeftoverActs::Refused { vec![key(AnswerKey::Skip)] } else { Vec::new() };

            let report = sides.run(&to_server(&["/DCIM/A.JPG", A]), &answers(replies)).result.unwrap();

            // The file went with the first one; no note of the other, which is among the items.
            assert_eq!(report.done, [PathBuf::from("/DCIM/A.JPG")]);
            let name = TextArg::Text("a.jpg".to_owned());
            assert!(!report.lines.is_empty(), "{acts:?}");
            assert!(report.lines.iter().all(|line| line.text.args().get("name") == Some(&name)), "{:?}", report.lines);
            assert_eq!(bytes_at(&zone, "/dst/A.JPG"), Some(b"abc".to_vec()), "{acts:?}");
            assert_eq!(bytes_at(&zone, T), None, "{acts:?}");
        }
    }

    #[test]
    fn an_item_whose_removal_is_unknown_names_its_other_entry() {
        // Its file may be gone from there too.
        let two = || pictures().with_second_entry(A, "A.JPG");
        let unknown = || failed_with(&ZoneError::Unconfirmed, "a.jpg", PHONE_NAME);

        let sides = beside_the_mac(two().losing_the_answer(ZoneCallKind::Remove, 1));
        let (_, report) = failed(sides.run(&to_mac(&sides, &[A]), &answers(Vec::new())).result);
        nothing_moved(&report);
        assert_eq!(report.lines, [unknown(), taken("a.jpg", "A.JPG", PHONE_NAME)]);

        // Called done, and listed on.
        let sides = beside_the_mac(watched(ZoneCallKind::Remove, 1, two, |phone| phone.lose_file(A)));
        let report = sides.run(&to_mac(&sides, &[A]), &answers(Vec::new())).result.unwrap();
        nothing_moved(&report);
        assert_eq!(report.lines, [taken("a.jpg", "A.JPG", PHONE_NAME), unknown()]);
    }

    #[test]
    fn an_item_found_under_another_path_is_skipped_and_is_not_in_the_question() {
        let skipped = || line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, "a.jpg");
        let other = || MemoryZoneFiles::new(&[]).with_node("/DCIM/A.JPG", file(b"his")).ignoring_case();

        // Alone: nothing is asked.
        let sides = beside_the_mac(other());
        let questions = ScriptedQuestions::new(Vec::new());
        let report = sides.run(&to_mac(&sides, &[A]), &questions).result.unwrap();
        nothing_moved(&report);
        assert_eq!((report.lines, questions.questions()), (vec![skipped()], Vec::new()));
        sides.nothing_changed();

        // Beside another, with the destination typed, so that the plan is made twice: one line.
        let sides = beside_the_mac(other().with_node(B, file(b"de")));
        let there = sides.sandbox.home("dst/sub");
        fs::create_dir(&there).unwrap();
        let questions = ScriptedQuestions::new(vec![typed(there.to_str().unwrap()), confirm(&[])]);
        let report = sides.run(&to_mac(&sides, &[A, B]), &questions).result.unwrap();
        assert_eq!((report.done, report.lines), (vec![PathBuf::from(B)], vec![skipped()]));
        assert_eq!(questions.questions().len(), 2);
        for question in questions.questions() {
            match question.body() {
                QuestionBody::Transfer { count: 1, names, refused, .. } => {
                    assert_eq!((names, refused), (&vec!["b.jpg".to_owned()], &Vec::new()));
                }
                other => unreachable!("{other:?}"),
            }
        }
        assert_eq!(bytes_at(&sides.phone, "/DCIM/A.JPG"), Some(b"his".to_vec()));
    }

    #[test]
    fn a_source_that_got_another_case_of_its_name_after_its_copy_is_kept() {
        let build = || pictures().ignoring_case();
        let phone = watched(ZoneCallKind::Look, last_look_at_the_source(&[A]), build, |phone| {
            let item = phone.look(Path::new(A), &CancelToken::new()).unwrap().unwrap();
            rename_item(phone, &item, "A.JPG".as_ref()).unwrap();
        });
        let sides = beside_the_mac(phone);

        let report = sides.run(&to_mac(&sides, &[A]), &answers(Vec::new())).result.unwrap();

        nothing_moved(&report);
        assert_eq!(report.lines, [source_changed("a.jpg")]);
        assert_eq!(bytes_at(&sides.phone, "/DCIM/A.JPG"), Some(b"abc".to_vec()));
        sides.phone.assert_kept();
    }

    /// Each call of `zone`: its kind, and its number among those.
    fn numbered(zone: &MemoryZoneFiles) -> Vec<(ZoneCallKind, usize)> {
        let mut numbered: Vec<(ZoneCallKind, usize)> = Vec::new();
        for call in zone.calls() {
            let kind = match call {
                ZoneCall::Facts => ZoneCallKind::Facts,
                ZoneCall::Look(_) => ZoneCallKind::Look,
                ZoneCall::Children(_) => ZoneCallKind::Children,
                ZoneCall::Open(_) => ZoneCallKind::Open,
                ZoneCall::WriteNew { .. } => ZoneCallKind::WriteNew,
                ZoneCall::Rename { .. } => ZoneCallKind::Rename,
                ZoneCall::Remove(_) => ZoneCallKind::Remove,
                other => unreachable!("{other:?}"),
            };
            let nth = numbered.iter().filter(|(of, _)| *of == kind).count() + 1;
            numbered.push((kind, nth));
        }
        numbered
    }

    #[test]
    fn a_replug_of_the_destination_at_any_call_never_loses_the_file() {
        for (build, over) in PLACINGS.into_iter().flat_map(|build| [(build, false), (build, true)]) {
            let zone = move || if over { build(&[(T, b"old")]) } else { build(&[]) };
            let replace = || answers(vec![key(AnswerKey::Replace); if over { 8 } else { 0 }]);
            let whole = Arc::new(zone());
            let sides = beside(pictures(), &whole);
            assert_eq!(sides.run(&to_server(&[A]), &replace()).result.unwrap().items_done, 1);
            for (kind, nth) in numbered(&whole) {
                let what = format!("over {over}: {kind:?} {nth}");
                let zone = watched(kind, nth, zone, MemoryZoneFiles::replug);
                let sides = beside(pictures(), &zone);

                let report = match sides.run(&to_server(&[A]), &replace()).result {
                    Ok(report) => {
                        assert!(report.items_done == 1 || !report.lines.is_empty(), "{what}: in silence");
                        report
                    }
                    Err(OperationError::Cancelled { report } | OperationError::Failed { report, .. }) => *report,
                    Err(other) => unreachable!("{what}: {other:?}"),
                };

                let (at_the_source, copied) = (bytes_at(&sides.phone, A), bytes_at(&zone, T));
                if report.items_done == 1 {
                    assert_eq!((at_the_source, copied), (None, Some(b"abc".to_vec())), "{what}");
                } else {
                    assert_eq!(at_the_source, Some(b"abc".to_vec()), "{what}");
                }
                zone.assert_kept();
            }
        }
    }

    /// The move of `a.jpg` to the server ends refused, with no question and nothing done on either side.
    #[track_caller]
    fn refused_unasked(sides: &Sides, zone: &MemoryZoneFiles) -> Text {
        let questions = ScriptedQuestions::new(Vec::new());
        let ended = sides.run(&to_server(&[A]), &questions).result;
        assert_eq!((questions.questions(), zone.acts()), (Vec::new(), Vec::new()));
        sides.nothing_changed();
        match ended {
            Err(OperationError::Refused { reason }) => reason,
            other => unreachable!("{other:?}"),
        }
    }

    #[test]
    fn a_move_from_a_read_only_phone_is_refused_before_the_question() {
        let reason = |key: CoreKey, name: &str| core_text(key).with("zone", TextArg::Text(name.to_owned()));
        for build in PLACINGS {
            let zone = Arc::new(build(&[]));
            let read_only = || pictures().with_facts(|facts| facts.read_only = true);
            let said = refused_unasked(&beside(read_only(), &zone), &zone);
            assert_eq!(said, reason(OPERATION_REFUSED_READ_ONLY_ZONE, PHONE_NAME));
        }
        let sides = beside_the_mac(pictures().with_facts(|facts| facts.read_only = true));
        let questions = ScriptedQuestions::new(Vec::new());
        let ended = sides.run(&to_mac(&sides, &[A]), &questions).result;
        let reason = reason(OPERATION_REFUSED_READ_ONLY_ZONE, PHONE_NAME);
        assert_eq!((ended, questions.questions()), (Err(OperationError::Refused { reason }), Vec::new()));
        sides.nothing_changed();

        // A volume of the Mac's.
        let zone = Arc::new(renaming(&[]));
        let read_only = VolumeFacts { read_only: true, ..apfs_volume(2) };
        let sides = super::sides(&[Node::File("card/a.jpg", 3)], MemoryZoneFiles::new(&[]));
        let sides = sides.on_volume("card", read_only).with_server(&zone);
        let ended = sides.run(&from_mac(&sides, &["card/a.jpg"]), &questions).result;
        let reason = core_text(commander_core::OPERATION_REFUSED_READ_ONLY);
        assert_eq!((ended, questions.questions()), (Err(OperationError::Refused { reason }), Vec::new()));
        assert_eq!(zone.acts(), []);
        sides.nothing_changed();
    }

    #[test]
    fn a_phone_that_does_not_tell_what_it_is_is_named_by_its_own_path() {
        let odd = || ZoneError::Failed { kind: "odd".to_owned() };
        let rows = [
            (pictures().failing(ZoneCallKind::Facts, odd()), renaming(&[]), A),
            (pictures(), renaming(&[]).failing(ZoneCallKind::Facts, odd()), "/dst"),
        ];
        for (phone, zone, path) in rows {
            let zone = Arc::new(zone);
            let reason = refused_unasked(&beside(phone, &zone), &zone);
            assert_eq!(reason.args().get("path"), Some(&TextArg::Path(path.to_owned())));
            zone.assert_kept();
        }
    }

    #[test]
    fn a_move_into_the_zone_the_rule_does_not_name_is_refused() {
        let development =
            |name: &str| core_text(OPERATION_REFUSED_DEVELOPMENT).with("zone", TextArg::Text(name.to_owned()));
        // Nor from one: its source could not go.
        for (named, unnamed) in [(the_phone(), SERVER_NAME), (the_server(), PHONE_NAME)] {
            let zone = Arc::new(renaming(&[]));
            let sides = beside(pictures(), &zone).naming_only(named);
            assert_eq!(refused_unasked(&sides, &zone), development(unnamed));
            assert_eq!((zone.calls(), sides.phone.calls()), (Vec::new(), Vec::new()), "nothing is asked");
        }
        let sides = beside_the_mac(pictures()).read_only();
        let ended = sides.run(&to_mac(&sides, &[A]), &ScriptedQuestions::new(Vec::new())).result;
        assert_eq!(ended, Err(OperationError::Refused { reason: development(PHONE_NAME) }));
        sides.nothing_changed();
    }

    #[test]
    fn a_move_never_offers_resume() {
        for build in PLACINGS {
            let zone = Arc::new(build(&[(T, b"ab")]));
            let sides = beside(pictures(), &zone);
            let questions = answers(vec![key(AnswerKey::Skip)]);

            sides.run(&to_server(&[A]), &questions).result.unwrap();

            let asked = questions.questions().remove(1).view(QuestionId::new(1));
            assert!(asked.answers.iter().all(|answer| answer.key != AnswerKey::Resume), "{asked:?}");
            sides.the_phone_is_untouched();
        }
    }
}

mod positive {
    use super::*;

    #[track_caller]
    fn whole(ran: Ran, items: &[&str]) {
        let report = ran.result.unwrap();
        assert_eq!(report.lines, []);
        assert_eq!(report.done, items.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert_eq!(report.items_done, items.len() as u64);
    }

    #[test]
    fn the_source_goes_after_its_copy_is_under_its_name() {
        // To the Mac: as the removal comes the file is at its name, whole, and nothing hidden is beside it.
        let sides = sides(&[Node::Folder("dst")], pictures());
        let dst = sides.sandbox.home("dst");
        let phone = pictures().watching(ZoneCallKind::Remove, 1, move || {
            let names: Vec<_> = fs::read_dir(&dst).unwrap().map(|entry| entry.unwrap().file_name()).collect();
            assert_eq!(names, ["a.jpg"]);
            assert_eq!(fs::read(dst.join("a.jpg")).unwrap(), b"abc");
        });
        let sides = sides.with_phone(&Arc::new(phone));
        whole(sides.run(&to_mac(&sides, &[A]), &answers(Vec::new())), &[A]);
        assert_eq!((sides.phone.acts(), bytes_at(&sides.phone, A)), (vec![removed(A)], None));
        sides.phone.assert_kept();

        // To another phone: everything it is asked for came before.
        for (build, acts) in
            [(renaming as Build, vec![sent(HIDDEN, 3), rename(HIDDEN, T)]), (direct as Build, vec![sent(T, 3)])]
        {
            let zone = Arc::new(build(&[]));
            let other = Arc::clone(&zone);
            let calls = Arc::new(std::sync::Mutex::new(Vec::new()));
            let seen = Arc::clone(&calls);
            let phone = pictures().watching(ZoneCallKind::Remove, 1, move || {
                *seen.lock().unwrap() = other.calls();
                assert_eq!(bytes_at(&other, T), Some(b"abc".to_vec()));
            });
            let sides = beside(phone, &zone);
            whole(sides.run(&to_server(&[A]), &answers(Vec::new())), &[A]);
            assert_eq!(zone.acts(), acts);
            let came = calls.lock().unwrap().clone();
            assert_eq!(zone.calls(), came, "nothing is asked of it after the removal");
            assert_eq!(came[came.len() - 2..], [ZoneCall::Look(T.into()), ZoneCall::Open(T.into())]);
            sides.phone.assert_kept();
        }
    }

    #[test]
    fn a_macs_source_is_there_until_the_phone_gave_its_copy() {
        for build in PLACINGS {
            let sides = sides(&[Node::File("a.jpg", 3)], MemoryZoneFiles::new(&[]));
            let source = sides.sandbox.home("a.jpg");
            let (bytes, path) = (fs::read(&source).unwrap(), source.clone());
            let last = last_at_the_destination(|| build(&[]), ZoneCallKind::Open, &[]);
            let zone = Arc::new(build(&[]).watching(ZoneCallKind::Open, last, move || assert!(path.exists())));
            let sides = sides.with_server(&zone);
            let moved = sides.run(&from_mac(&sides, &["a.jpg"]), &answers(Vec::new()));
            whole(moved, &[source.to_str().unwrap()]);
            assert!(!source.exists());
            assert_eq!(bytes_at(&zone, T), Some(bytes));
            zone.assert_kept();
        }
    }

    #[test]
    fn a_folder_moved_whole_leaves_no_source() {
        let tree = || {
            pictures()
                .with_node("/DCIM/in/deep/c.jpg", file(b"c"))
                .with_node("/DCIM/in/empty", MemoryNode::Folder)
                .with_node("/DCIM/none", file(b""))
                .with_node("/z.jpg", file(b"z"))
        };
        let order = ["a.jpg", "b.jpg", "big.bin", "in/deep/c.jpg", "in/deep", "in/empty", "in", "none"];
        let mut acts: Vec<ZoneCall> = order.iter().map(|path| removed(&format!("/DCIM/{path}"))).collect();
        acts.extend([removed("/DCIM"), removed("/z.jpg")]);
        for build in PLACINGS {
            let zone = Arc::new(build(&[]));
            let sides = beside(tree(), &zone);
            whole(sides.run(&to_server(&["/DCIM", "/z.jpg"]), &answers(Vec::new())), &["/DCIM", "/z.jpg"]);
            assert_eq!(sides.phone.acts(), acts, "what is in a folder before it");
            assert_eq!(sides.phone.files().into_keys().collect::<Vec<_>>(), Vec::<PathBuf>::new());
            assert_eq!(bytes_at(&zone, "/dst/DCIM/in/deep/c.jpg"), Some(b"c".to_vec()));
            assert_eq!(zone.files().len(), 11);
        }
        let sides = beside_the_mac(tree());
        whole(sides.run(&to_mac(&sides, &["/DCIM", "/z.jpg"]), &answers(Vec::new())), &["/DCIM", "/z.jpg"]);
        assert_eq!(sides.phone.files().len(), 0);
        assert_eq!(on_the_mac(&sides, "DCIM/in/deep/c.jpg"), Some(b"c".to_vec()));
        assert!(sides.sandbox.home("dst/DCIM/in/empty").is_dir());
    }

    #[test]
    fn a_folder_moved_whole_inside_one_that_stays_is_named() {
        let zone = Arc::new(renaming(&[("/dst/DCIM/a.jpg", b"old")]));
        let phone = pictures().with_node("/DCIM/in/deep/c.jpg", file(b"c")).with_node("/z/d.jpg", file(b"d"));
        let sides = beside(phone, &zone);

        let ran = sides.run(&to_server(&["/DCIM", "/z"]), &answers(vec![key(AnswerKey::Skip)]));

        let report = ran.result.unwrap();
        assert_eq!(report.done, [PathBuf::from("/z")]);
        assert_eq!(report.moved_inside, [PathBuf::from("/DCIM/in")], "the outermost alone, and none of `z`");
        assert_eq!(bytes_at(&sides.phone, A), Some(b"abc".to_vec()));
        assert_eq!(bytes_at(&zone, "/dst/DCIM/in/deep/c.jpg"), Some(b"c".to_vec()));
    }

    #[test]
    fn a_folder_merged_with_one_that_is_there_leaves_no_source() {
        let zone = Arc::new(renaming(&[("/dst/DCIM/his.jpg", b"his"), ("/dst/DCIM/a.jpg", b"old")]));
        let sides = beside(pictures(), &zone);

        whole(sides.run(&to_server(&["/DCIM"]), &answers(vec![for_all(AnswerKey::Replace)])), &["/DCIM"]);

        assert_eq!(sides.phone.files().len(), 0);
        assert_eq!(bytes_at(&zone, "/dst/DCIM/a.jpg"), Some(b"abc".to_vec()));
        assert_eq!(bytes_at(&zone, "/dst/DCIM/his.jpg"), Some(b"his".to_vec()));
    }

    #[test]
    fn a_move_that_replaces_on_the_mac_removes_its_source() {
        let sides = beside_the_mac(pictures());
        let target = sides.sandbox.home("dst/a.jpg");
        fs::write(&target, "old").unwrap();

        whole(sides.run(&to_mac(&sides, &[A]), &answers(vec![key(AnswerKey::Replace)])), &[A]);

        assert_eq!(fs::read(&target).unwrap(), b"abc");
        assert_eq!(bytes_at(&sides.phone, A), None);
        assert_eq!(temporary_names(&sides.sandbox), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_move_that_replaces_on_a_phone_removes_the_old_one_then_its_source() {
        for (build, replies) in
            [(renaming as Build, vec![key(AnswerKey::Replace)]), (direct, vec![key(AnswerKey::Replace); 2])]
        {
            let zone = Arc::new(build(&[(T, b"old")]));
            let other = Arc::clone(&zone);
            let phone = pictures().watching(ZoneCallKind::Remove, 1, move || {
                assert_eq!(other.files().into_keys().collect::<Vec<_>>(), ["/dst", T].map(PathBuf::from));
                assert_eq!(bytes_at(&other, T), Some(b"abc".to_vec()));
            });
            let sides = beside(phone, &zone);
            whole(sides.run(&to_server(&[A]), &answers(replies)), &[A]);
            assert_eq!(bytes_at(&sides.phone, A), None);
            sides.phone.assert_kept();
        }
    }

    #[test]
    fn keep_both_moves_to_a_numbered_name() {
        let both = || answers(vec![key(AnswerKey::KeepBoth)]);
        for build in PLACINGS {
            let zone = Arc::new(build(&[(T, b"old")]));
            let sides = beside(pictures(), &zone);
            whole(sides.run(&to_server(&[A]), &both()), &[A]);
            assert_eq!(bytes_at(&zone, "/dst/a (2).jpg"), Some(b"abc".to_vec()));
            assert_eq!((bytes_at(&zone, T), bytes_at(&sides.phone, A)), (Some(b"old".to_vec()), None));
        }

        let sides = beside_the_mac(pictures());
        fs::write(sides.sandbox.home("dst/a.jpg"), "old").unwrap();
        whole(sides.run(&to_mac(&sides, &[A]), &both()), &[A]);
        assert_eq!(on_the_mac(&sides, "a (2).jpg"), Some(b"abc".to_vec()));
        assert_eq!((on_the_mac(&sides, "a.jpg"), bytes_at(&sides.phone, A)), (Some(b"old".to_vec()), None));

        // A folder that meets a file: what is in it lands in the folder under its new name.
        let sides = beside_the_mac(pictures());
        fs::write(sides.sandbox.home("dst/DCIM"), "old").unwrap();
        whole(sides.run(&to_mac(&sides, &["/DCIM"]), &both()), &["/DCIM"]);
        assert_eq!(on_the_mac(&sides, "DCIM (2)/a.jpg"), Some(b"abc".to_vec()));
        assert_eq!((on_the_mac(&sides, "DCIM"), sides.phone.files().len()), (Some(b"old".to_vec()), 0));
    }

    #[test]
    fn rename_the_existing_moves_to_the_name_it_left() {
        let renamed = || answers(vec![key(AnswerKey::RenameExisting)]);
        let zone = Arc::new(renaming(&[(T, b"old")]));
        let sides = beside(pictures(), &zone);
        whole(sides.run(&to_server(&[A]), &renamed()), &[A]);
        assert_eq!(bytes_at(&zone, "/dst/a (2).jpg"), Some(b"old".to_vec()));
        assert_eq!((bytes_at(&zone, T), bytes_at(&sides.phone, A)), (Some(b"abc".to_vec()), None));

        let sides = beside_the_mac(pictures());
        fs::write(sides.sandbox.home("dst/a.jpg"), "old").unwrap();
        whole(sides.run(&to_mac(&sides, &[A]), &renamed()), &[A]);
        assert_eq!(on_the_mac(&sides, "a (2).jpg"), Some(b"old".to_vec()));
        assert_eq!((on_the_mac(&sides, "a.jpg"), bytes_at(&sides.phone, A)), (Some(b"abc".to_vec()), None));
    }

    #[test]
    fn an_item_listed_under_a_number_goes_by_its_own_handle() {
        let sides = beside_the_mac(pictures().with_twin(A, "a (2).jpg", file(b"twin")));

        whole(sides.run(&to_mac(&sides, &[A, "/DCIM/a (2).jpg"]), &answers(Vec::new())), &[A, "/DCIM/a (2).jpg"]);

        assert_eq!(on_the_mac(&sides, "a.jpg"), Some(b"abc".to_vec()));
        assert_eq!(on_the_mac(&sides, "a (2).jpg"), Some(b"twin".to_vec()));
        assert_eq!(sides.phone.files().into_keys().filter(|path| path.to_string_lossy().contains('a')).count(), 0);
    }

    #[test]
    fn a_retry_removes_the_source_it_took_anew() {
        // On the disk a file whose permission was mended in the question has another id.
        let zone = Arc::new(renaming(&[]));
        let sides = sides(&[Node::File("a.jpg", 3)], MemoryZoneFiles::new(&[])).with_server(&zone);
        let source = sides.sandbox.home("a.jpg");
        fs::set_permissions(&source, Permissions::from_mode(0o000)).unwrap();
        let path = source.clone();
        let mended = move || fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();
        let questions = crate::support::Meanwhile::new(vec![confirm(&[]), key(AnswerKey::Retry)], 1, mended);

        whole(sides.run(&from_mac(&sides, &["a.jpg"]), &questions), &[source.to_str().unwrap()]);

        assert!(!source.exists());
        assert_eq!(bytes_at(&zone, T).map(|bytes| bytes.len()), Some(3));
    }
}
