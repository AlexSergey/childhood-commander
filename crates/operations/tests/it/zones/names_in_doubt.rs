//! The names a run gave, or tried to give, and could not prove: a file may lie there that no list shows, and a phone
//! replaces it in silence. Nothing of the run lands on one any more, whatever way leads there.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AnswerKey, CancelToken, LineKind, Location, OperationReport, REPORT_FAILED_CHANGED, REPORT_FAILED_EXISTS,
    REPORT_FAILED_STILL_LISTED, REPORT_SKIPPED_NOT_ITS_NAME, REPORT_SKIPPED_NOT_ITS_NAME_FOLDER,
    REPORT_SKIPPED_ONE_FOLDER, ReportLine, TextArg, ZoneError, ZoneFiles, core_text,
};
use commander_testing::{
    LeftBehind, LeftoverActs, MemoryNode, MemoryZoneFiles, ScriptedReply, ZoneCall, ZoneCallKind, remove_item,
};

use super::support::{
    SERVER_NAME, copy_of, copy_to_server, direct, file, on_phone, on_the_server, renaming, server, sides,
};
use super::to_phone::{answers, bytes_at, either, for_all, left, listed, watched};
use crate::copying::{key, line};
use crate::support::{Meanwhile, confirm};

const TARGET: &str = "/dst/a.jpg";
const VISIBLE: &str = "/dst/a (2).jpg";

/// One name in two Unicode forms.
const FORMS: [&str; 2] = ["r\u{e9}.jpg", "re\u{301}.jpg"];

/// `items` of a phone copied to `zone`, each a file of its own name, or a folder of one file `x` when it ends with `/`.
fn copied(zone: &Arc<MemoryZoneFiles>, items: &[&str], replies: Vec<ScriptedReply>) -> OperationReport {
    let phone = items.iter().fold(MemoryZoneFiles::new(&[]), |phone, item| {
        let path = if item.ends_with('/') { format!("/DCIM/{item}x") } else { format!("/DCIM/{item}") };
        phone.with_node(&path, file(item.as_bytes()))
    });
    let both = sides(&[], phone).with_server(zone);
    let paths: Vec<String> = items.iter().map(|item| format!("/DCIM/{}", item.trim_end_matches('/'))).collect();
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    let questions = answers(replies);
    let report = both.run(&copy_to_server(&paths), &questions).result.unwrap();
    assert_eq!(questions.refused(), []);
    both.the_phone_is_untouched();
    report
}

#[track_caller]
fn holds(zone: &MemoryZoneFiles, path: &str, bytes: &[u8]) {
    assert_eq!(bytes_at(zone, path).as_deref(), Some(bytes), "{path}: {:?}", zone.files());
}

/// Nothing was sent to `path`, nor to a name of its own for what was to land there.
#[track_caller]
fn nothing_for(zone: &MemoryZoneFiles, name: &str) {
    let of_it = |path: &Path| path.file_name().is_some_and(|last| last.to_string_lossy().contains(name));
    let sent = |act: &ZoneCall| match act {
        ZoneCall::WriteNew { path, .. } | ZoneCall::MakeFolder(path) => of_it(path),
        _ => false,
    };
    assert!(!zone.acts().iter().any(sent), "{:?}", zone.acts());
}

fn changed(item: &str) -> ReportLine {
    line(LineKind::Failed, REPORT_FAILED_CHANGED, item)
}

fn exists(item: &str) -> ReportLine {
    line(LineKind::Failed, REPORT_FAILED_EXISTS, item)
}

/// The old `a.jpg`, whose rename to make room changes the disk alone: it lies at `VISIBLE`, listed nowhere.
fn unlisted() -> MemoryZoneFiles {
    renaming(&[(TARGET, b"old")]).changing_the_disk_alone(ZoneCallKind::Rename, 1)
}

/// The one file of `zone` that another had exactly the name `a.jpg` of, so it is listed as `a (2).jpg`; the other is gone
/// by now and the number stays.
fn numbered(zone: MemoryZoneFiles) -> MemoryZoneFiles {
    let zone = zone.with_node(TARGET, file(b"gone")).with_twin(TARGET, "a (2).jpg", file(b"old"));
    take(&zone, TARGET);
    zone
}

/// An app takes the entry at `path` away.
fn take(zone: &MemoryZoneFiles, path: &str) {
    let there = zone.look(Path::new(path), &CancelToken::new()).unwrap().unwrap();
    remove_item(zone, &there).unwrap();
}

/// The line of an item that is listed as `item` and is called otherwise on the zone.
fn not_its_name(item: &str) -> ReportLine {
    let text = core_text(REPORT_SKIPPED_NOT_ITS_NAME)
        .with("name", TextArg::Text(item.to_owned()))
        .with("zone", TextArg::Text(SERVER_NAME.to_owned()));
    ReportLine { kind: LineKind::Skipped, text }
}

mod negative {
    use super::*;

    #[test]
    fn an_item_listed_under_a_number_is_never_renamed_for_another_nor_deleted_first() {
        // Renamed in the list alone it would lie at `a.jpg`, which nothing in the run knows, and the next would land on it.
        let touching =
            [AnswerKey::Replace, AnswerKey::RenameExisting, AnswerKey::ReplaceIfOlder, AnswerKey::ReplaceIfSizeDiffers];
        let alone = || numbered(renaming(&[]).changing_the_list_alone(ZoneCallKind::Rename, 1));
        let first = || numbered(direct(&[]));
        for answer in touching {
            for is_direct in [false, true] {
                if is_direct && answer == AnswerKey::RenameExisting {
                    // Not offered there.
                    continue;
                }
                for replies in [vec![for_all(answer)], vec![key(answer), key(answer)]] {
                    let zone = Arc::new(if is_direct { first() } else { alone() });

                    let report = copied(&zone, &["a (2).jpg", "a.jpg"], replies);

                    // The same one by each name: its file has the size and date of none of them.
                    let line = not_its_name("a (2).jpg");
                    let is_by_rule = answer == AnswerKey::ReplaceIfOlder;
                    assert_eq!((report.items_done, report.lines.len()), (0, 2), "{answer:?}");
                    assert!(is_by_rule || report.lines == [line.clone(), line], "{answer:?} {:?}", report.lines);
                    // The one of the test itself.
                    assert_eq!(zone.acts(), [ZoneCall::Remove(TARGET.into())], "{answer:?}");
                    holds(&zone, VISIBLE, b"old");
                    zone.forget_cues();
                }
            }
        }
    }

    #[test]
    fn keep_both_beside_an_item_listed_under_a_number_takes_a_name_that_is_free_on_the_zone() {
        for zone in [numbered(renaming(&[])), numbered(direct(&[]))] {
            let zone = Arc::new(zone);

            let report = copied(&zone, &["a (2).jpg", "a.jpg"], vec![for_all(AnswerKey::KeepBoth)]);

            assert_eq!((report.items_done, report.lines), (2, Vec::new()));
            holds(&zone, VISIBLE, b"old");
            assert_eq!(listed(&zone), ["a (2).jpg", "a (3).jpg", "a (4).jpg"]);
            zone.assert_kept();
        }
    }

    /// `zone` with a folder that is called `sub` there and is listed as `sub (2)`; it holds the file `x`.
    fn with_a_numbered_folder(zone: MemoryZoneFiles) -> MemoryZoneFiles {
        let zone = zone.with_node("/dst/sub", MemoryNode::Folder).with_twin("/dst/sub", "sub (2)", MemoryNode::Folder);
        take(&zone, "/dst/sub");
        zone.with_node("/dst/sub (2)/x", file(b"an old one"))
    }

    /// These files of a phone, each of its own path, copied to `zone` by the folders `items`, as `replies` say.
    fn merged(
        zone: &Arc<MemoryZoneFiles>,
        files: &[&str],
        items: &[&str],
        replies: Vec<ScriptedReply>,
    ) -> OperationReport {
        let phone = files.iter().fold(MemoryZoneFiles::new(&[]), |phone, path| {
            phone.with_node(&format!("/DCIM/{path}"), file(path.as_bytes()))
        });
        let both = sides(&[], phone).with_server(zone);
        let paths: Vec<String> = items.iter().map(|item| format!("/DCIM/{item}")).collect();
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        both.run(&copy_to_server(&paths), &answers(replies)).result.unwrap()
    }

    /// The line of a folder that is listed as `sub (2)` and is called otherwise.
    fn left_out() -> ReportLine {
        let text = core_text(REPORT_SKIPPED_NOT_ITS_NAME_FOLDER)
            .with("name", TextArg::Text("sub (2)".to_owned()))
            .with("zone", TextArg::Text(SERVER_NAME.to_owned()));
        ReportLine { kind: LineKind::Skipped, text }
    }

    /// Nothing was sent into `/dst/sub (2)`, and no folder was made there.
    #[track_caller]
    fn nothing_below_the_numbered(zone: &MemoryZoneFiles) {
        let below = |path: &Path| path.starts_with("/dst/sub (2)");
        let sent = |act: &ZoneCall| match act {
            ZoneCall::WriteNew { path, .. } | ZoneCall::MakeFolder(path) | ZoneCall::Remove(path) => below(path),
            ZoneCall::Rename { from, to } | ZoneCall::MoveTo { from, to } => below(from) || below(to),
            _ => false,
        };
        assert!(!zone.acts().iter().any(sent), "{:?}", zone.acts());
    }

    /// `zone` with two folders of exactly the name `sub`, which a true disk has as one; the second is listed as `sub (2)`.
    fn with_two_folders(zone: MemoryZoneFiles) -> MemoryZoneFiles {
        let zone = zone.with_node("/dst/sub/a.jpg", file(b"old"));
        zone.with_twin("/dst/sub", "sub (2)", MemoryNode::Folder)
    }

    /// The line of the folder `folder`, which has a twin listed as `other`.
    fn has_twin(folder: &str, other: &str) -> ReportLine {
        has_company(folder, other)
    }

    /// The line of the folder `folder`, which may be one with the entry listed as `other`.
    fn has_company(folder: &str, other: &str) -> ReportLine {
        let text = |text: &str| TextArg::Text(text.to_owned());
        let said = core_text(REPORT_SKIPPED_ONE_FOLDER).with("name", text(folder)).with("other", text(other));
        ReportLine { kind: LineKind::Skipped, text: said.with("zone", text(SERVER_NAME)) }
    }

    #[test]
    fn nothing_is_merged_into_a_folder_that_has_a_twin() {
        for zone in [renaming(&[]), direct(&[]), server(&[])] {
            let zone = Arc::new(with_two_folders(zone));
            let before = zone.files();

            let report = merged(&zone, &["sub/b.jpg", "sub (2)/in/c.jpg"], &["sub", "sub (2)"], Vec::new());

            // Each is left out whole, with one line: what one lists may lie in the other.
            let lines = vec![has_twin("sub", "sub (2)"), has_twin("sub (2)", "sub")];
            assert_eq!((report.items_done, report.lines), (0, lines));
            assert_eq!((zone.acts(), zone.files()), (Vec::new(), before));
            zone.assert_kept();
        }
    }

    #[test]
    fn nothing_is_merged_into_a_folder_that_has_a_second_entry() {
        for zone in [renaming(&[]), direct(&[]), server(&[])] {
            let zone = zone.with_node("/dst/sub/a.jpg", file(b"old")).with_second_entry("/dst/sub", "SUB");
            let (zone, before) = (Arc::new(zone), ["/dst/sub", "/dst/sub/a.jpg"]);

            let report = merged(&zone, &["sub/b.jpg", "c.jpg"], &["sub", "c.jpg"], Vec::new());

            // The next item goes all the same.
            assert_eq!((report.items_done, report.lines), (1, vec![has_company("sub", "SUB")]));
            let in_sub = zone.files().into_keys().filter(|path| path.starts_with("/dst/sub")).collect::<Vec<_>>();
            assert_eq!(in_sub, before.map(PathBuf::from));
            zone.assert_kept();
        }
    }

    /// The old file lies at `sub/a (2).jpg`, listed nowhere; the disk's `sub (2)/a (2).jpg` is that very place.
    #[test]
    fn a_file_whose_new_name_is_in_doubt_is_not_reached_by_its_folders_other_entry() {
        // The other entry comes as the old file is renamed: before it nothing is merged into either.
        let build = || renaming(&[("/dst/sub/a.jpg", b"old")]).changing_the_disk_alone(ZoneCallKind::Rename, 1);
        let zone = watched(ZoneCallKind::Rename, 1, build, |zone| {
            zone.add_twin("/dst/sub", "sub (2)", MemoryNode::Folder);
        });

        let report = merged(
            &zone,
            &["sub/a.jpg", "sub (2)/a (2).jpg"],
            &["sub", "sub (2)"],
            vec![for_all(AnswerKey::RenameExisting)],
        );

        assert_eq!(
            (report.items_done, report.lines.last()),
            (0, Some(&has_twin("sub (2)", "sub"))),
            "{:?}",
            report.lines
        );
        nothing_below_the_numbered(&zone);
        holds(&zone, "/dst/sub/a (2).jpg", b"old");
        zone.assert_kept();
    }

    #[test]
    fn nothing_is_merged_into_a_numbered_folder_whose_other_is_gone() {
        // Asked by each name: after another session it may be listed by its own.
        for item in ["sub", "sub (2)"] {
            let zone = Arc::new(with_a_numbered_folder(renaming(&[])));

            let report = merged(&zone, &[&format!("{item}/x")], &[item], Vec::new());

            assert_eq!((report.items_done, report.lines), (0, vec![left_out()]), "{item}");
            nothing_below_the_numbered(&zone);
            holds(&zone, "/dst/sub (2)/x", b"an old one");
            zone.assert_kept();
        }
    }

    /// Opened as the destination, its path is the one that was confirmed, for every item.
    #[test]
    fn a_numbered_folder_that_is_the_destination_has_one_path_also_after_a_replug() {
        let zone = with_a_numbered_folder(renaming(&[]));
        let zone = zone.with_node("/dst/sub (2)/a.jpg", file(b"old")).with_node("/dst/sub (2)/b.jpg", file(b"b"));
        let zone = Arc::new(zone.changing_the_disk_alone(ZoneCallKind::Rename, 1));
        let phone = ["a.jpg", "b.jpg", "a (2).jpg"]
            .iter()
            .fold(MemoryZoneFiles::new(&[]), |phone, name| phone.with_node(&format!("/DCIM/{name}"), file(b"new")));
        let both = sides(&[], phone).with_server(&zone);
        let items = ["/DCIM/a.jpg", "/DCIM/b.jpg", "/DCIM/a (2).jpg"].map(on_phone).to_vec();
        let to = Location { path: "/dst/sub (2)".into(), ..on_the_server() };
        let replies = vec![confirm(&[]), key(AnswerKey::RenameExisting), key(AnswerKey::Skip)];
        // While `b.jpg` is asked about, after `a (2).jpg` came in doubt.
        let questions = Meanwhile::new(replies, 2, || zone.replug());

        let report = both.run(&copy_of(items, to), &questions).result.unwrap();

        assert_eq!(report.lines.last(), Some(&exists("a (2).jpg")), "{:?}", report.lines);
        holds(&zone, "/dst/sub (2)/a (2).jpg", b"old");
        zone.assert_kept();
    }

    #[test]
    fn a_later_file_never_lands_where_the_old_one_was_sent() {
        let zone = Arc::new(unlisted());

        let report = copied(&zone, &["a.jpg", "a (2).jpg"], vec![key(AnswerKey::RenameExisting)]);

        let lines = [either("a.jpg", TARGET, VISIBLE), changed("a.jpg"), exists("a (2).jpg")];
        assert_eq!((report.items_done, &report.lines[..]), (0, &lines[..]));
        holds(&zone, VISIBLE, b"old");
        nothing_for(&zone, "a (2).jpg");
        zone.assert_kept();
    }

    #[test]
    fn an_earlier_file_at_that_name_sends_the_old_one_elsewhere() {
        let zone = Arc::new(renaming(&[(TARGET, b"old")]).changing_the_disk_alone(ZoneCallKind::Rename, 2));

        let report = copied(&zone, &["a (2).jpg", "a.jpg"], vec![key(AnswerKey::RenameExisting)]);

        assert_eq!(report.lines, [either("a.jpg", TARGET, "/dst/a (3).jpg"), changed("a.jpg")]);
        holds(&zone, VISIBLE, b"a (2).jpg");
        holds(&zone, "/dst/a (3).jpg", b"old");
        zone.assert_kept();
    }

    #[test]
    fn another_case_or_form_of_the_name_is_that_name() {
        let zone = Arc::new(unlisted().ignoring_case());
        let report = copied(&zone, &["a.jpg", "A (2).JPG"], vec![key(AnswerKey::RenameExisting)]);
        assert_eq!(report.lines.last(), Some(&exists("A (2).JPG")));
        holds(&zone, VISIBLE, b"old");
        zone.assert_kept();

        for [first, second] in [FORMS, [FORMS[1], FORMS[0]]] {
            // The new file itself, unlisted at the name by act 10, and by the second rename of a Replace.
            let target = format!("/dst/{first}");
            let free = renaming(&[]).changing_the_disk_alone(ZoneCallKind::Rename, 1);
            let taken = renaming(&[(&target, b"old")]).changing_the_disk_alone(ZoneCallKind::Rename, 2);
            for (zone, replies) in [(free, Vec::new()), (taken, vec![for_all(AnswerKey::Replace)])] {
                let zone = Arc::new(zone.ignoring_case());

                let report = copied(&zone, &[first, second], replies);

                assert_eq!((report.items_done, report.lines.last()), (0, Some(&exists(second))));
                holds(&zone, &target, first.as_bytes());
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_name_whose_new_file_does_not_stand_is_not_asked_about() {
        let [first, second] = FORMS;
        let target = format!("/dst/{first}");
        let free = renaming(&[]).changing_the_list_alone(ZoneCallKind::Rename, 1);
        let taken = renaming(&[(&target, b"old")]).changing_the_list_alone(ZoneCallKind::Rename, 2);
        for (zone, replies) in [(free, Vec::new()), (taken, vec![key(AnswerKey::Replace)])] {
            let zone = Arc::new(zone.ignoring_case());

            let report = copied(&zone, &[first, second], replies);

            assert_eq!((report.items_done, report.lines.last()), (0, Some(&exists(second))));
            zone.assert_kept();
        }
    }

    #[test]
    fn a_number_is_never_chosen_where_a_file_may_lie() {
        // `a (1).jpg` numbered is `a (2).jpg`: for the new one, and for the one that makes room for it.
        for (answer, name, bytes) in [
            (AnswerKey::KeepBoth, "/dst/a (3).jpg", &b"a (1).jpg"[..]),
            (AnswerKey::RenameExisting, "/dst/a (3).jpg", b"first"),
        ] {
            let zone = Arc::new(unlisted().with_node("/dst/a (1).jpg", file(b"first")));

            let report = copied(&zone, &["a.jpg", "a (1).jpg"], vec![key(AnswerKey::RenameExisting), key(answer)]);

            assert_eq!(report.done, [PathBuf::from("/DCIM/a (1).jpg")], "{answer:?}");
            holds(&zone, VISIBLE, b"old");
            holds(&zone, name, bytes);
            zone.assert_kept();
        }
    }

    #[test]
    fn a_later_old_file_is_never_shown_where_another_may_lie() {
        // The second one is replaced, stays, and would get the number 2.
        let zone = unlisted().with_node("/dst/a (1).jpg", file(b"first"));
        let zone = Arc::new(zone.failing(ZoneCallKind::Remove, ZoneError::PermissionDenied));
        // The new file of the first item is at its hidden name, which is the first removal.
        let replies = vec![key(AnswerKey::RenameExisting), key(AnswerKey::Replace)];
        let report = copied(&zone, &["a.jpg", "a (1).jpg"], replies);

        holds(&zone, VISIBLE, b"old");
        assert_eq!(report.done, [PathBuf::from("/DCIM/a (1).jpg")]);
        holds(&zone, "/dst/a (1).jpg", b"a (1).jpg");
        zone.assert_kept();

        let zone = unlisted().with_node("/dst/a (1).jpg", file(b"first"));
        let zone = Arc::new(zone.failing_at(ZoneCallKind::Remove, 2, ZoneError::PermissionDenied));
        let replies = vec![key(AnswerKey::RenameExisting), key(AnswerKey::Replace)];
        let report = copied(&zone, &["a.jpg", "a (1).jpg"], replies);
        assert_eq!(report.items_done, 1);
        holds(&zone, VISIBLE, b"old");
        holds(&zone, "/dst/a (3).jpg", b"first");
        zone.assert_kept();
    }

    #[test]
    fn a_folder_is_never_made_where_a_file_may_lie_nor_anything_in_it() {
        let zone = Arc::new(renaming(&[("/dst/a", b"old")]).changing_the_disk_alone(ZoneCallKind::Rename, 1));

        let report = copied(&zone, &["a", "a (2)/"], vec![key(AnswerKey::RenameExisting)]);

        assert_eq!(report.lines, [either("a", "/dst/a", "/dst/a (2)"), changed("a"), exists("a (2)")]);
        holds(&zone, "/dst/a (2)", b"old");
        nothing_for(&zone, "a (2)");
        nothing_for(&zone, "x");
        zone.assert_kept();
    }

    #[test]
    fn a_folder_whose_rename_was_in_doubt_shuts_what_is_below_it() {
        // The user's folder `a`, with its file, lies at `a (2)` unlisted; a later folder would land on it.
        let zone = Arc::new(renaming(&[("/dst/a/x", b"old")]).changing_the_disk_alone(ZoneCallKind::Rename, 1));

        let report = copied(&zone, &["a", "a (2)/"], vec![key(AnswerKey::RenameExisting)]);

        assert_eq!(report.items_done, 0);
        assert_eq!(report.lines.last(), Some(&exists("a (2)")));
        holds(&zone, "/dst/a (2)/x", b"old");
        nothing_for(&zone, "x");
        zone.assert_kept();
    }

    #[test]
    fn a_name_whose_item_went_after_its_rename_is_shut_too() {
        // Called done; then neither name lists it.
        let zone = Arc::new_cyclic(|zone: &std::sync::Weak<MemoryZoneFiles>| {
            let zone = std::sync::Weak::clone(zone);
            renaming(&[(TARGET, b"old")]).watching(ZoneCallKind::Open, 2, move || {
                let zone = zone.upgrade().unwrap();
                let token = CancelToken::new();
                let there = ZoneFiles::look(&*zone, Path::new(VISIBLE), &token).unwrap().unwrap();
                remove_item(&*zone, &there).unwrap();
            })
        });

        let report = copied(&zone, &["a.jpg", "a (2).jpg"], vec![key(AnswerKey::RenameExisting)]);

        let lines = [either("a.jpg", TARGET, VISIBLE), changed("a.jpg"), exists("a (2).jpg")];
        assert_eq!((report.items_done, &report.lines[..]), (0, &lines[..]));
        nothing_for(&zone, "a (2).jpg");
        zone.assert_kept();
    }

    #[test]
    fn the_visible_name_of_an_old_file_is_shut_when_it_was_only_said() {
        let refused = || renaming(&[(TARGET, b"old")]).failing(ZoneCallKind::Remove, ZoneError::PermissionDenied);
        for zone in [
            refused().changing_the_disk_alone(ZoneCallKind::Rename, 3),
            refused().changing_the_list_alone(ZoneCallKind::Rename, 3),
            refused().changing_the_list_alone(ZoneCallKind::Rename, 3).with_leftover_acts(LeftoverActs::Done),
        ] {
            let zone = Arc::new(zone);

            let report = copied(&zone, &["a.jpg", "a (2).jpg"], vec![for_all(AnswerKey::Replace)]);

            assert_eq!(report.done, [PathBuf::from("/DCIM/a.jpg")]);
            assert_eq!(report.lines.last(), Some(&exists("a (2).jpg")));
            nothing_for(&zone, "a (2).jpg");
            let is_old = |node: &MemoryNode| matches!(node, MemoryNode::File { bytes, .. } if bytes == b"old");
            assert!(zone.files().values().any(is_old), "{:?}", zone.files());
            zone.assert_kept();
        }
    }

    #[test]
    fn the_name_and_the_hidden_one_of_an_old_file_are_shut() {
        let [first, second] = FORMS;
        let (target, hidden) = (format!("/dst/{first}"), format!("/dst/.{first}.ccold-1-1"));
        let old = || renaming(&[(&target, b"old")]).ignoring_case();
        for (zone, at) in [
            (old().changing_the_disk_alone(ZoneCallKind::Rename, 1), &hidden),
            (old().changing_the_list_alone(ZoneCallKind::Rename, 1), &target),
        ] {
            let zone = Arc::new(zone);

            let at_the_hidden = format!(".{second}.ccold-1-1");
            let report = copied(&zone, &[first, second, &at_the_hidden], vec![for_all(AnswerKey::Replace)]);

            assert_eq!(report.items_done, 0);
            assert_eq!(
                report.lines,
                [either(first, &target, &hidden), changed(first), exists(second), exists(&at_the_hidden)]
            );
            holds(&zone, at, b"old");
            zone.assert_kept();
        }
    }

    #[test]
    fn an_old_file_whose_delete_is_only_said_shuts_its_name() {
        let [first, second] = FORMS;
        let target = format!("/dst/{first}");
        let zone = direct(&[(&target, b"an old one")]).ignoring_case();
        let zone = Arc::new(zone.failing(ZoneCallKind::Remove, ZoneError::OnlySaid));

        let report = copied(&zone, &[first, second], vec![key(AnswerKey::Replace), key(AnswerKey::Replace)]);

        let still_listed = core_text(REPORT_FAILED_STILL_LISTED)
            .with("name", TextArg::Text(first.to_owned()))
            .with("zone", TextArg::Text(SERVER_NAME.to_owned()));
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Failed, text: still_listed }, exists(second)]);
        assert_eq!(zone.acts(), [ZoneCall::Remove(target.as_str().into())]);
        assert_eq!(listed(&zone), [first]);
        zone.assert_kept();
    }

    #[test]
    fn a_part_that_may_stay_at_the_real_name_shuts_that_name_alone() {
        let [first, second] = FORMS;
        let target = format!("/dst/{first}");
        let zone = || direct(&[]).ignoring_case();
        let cut = |left| zone().stopping_after(2, ZoneError::Changed, left);
        // Nobody says what is left; its removal is refused; it was sent whole and gives nothing back.
        for zone in [
            cut(LeftBehind::Unknown),
            cut(LeftBehind::TheItem).failing(ZoneCallKind::Remove, ZoneError::PermissionDenied),
            zone().failing(ZoneCallKind::Open, ZoneError::PermissionDenied),
        ] {
            let zone = Arc::new(zone);

            let report = copied(&zone, &[first, second, "b.jpg"], Vec::new());

            assert_eq!(report.done, [PathBuf::from("/DCIM/b.jpg")]);
            assert_eq!(report.lines, [left(first, &target), changed(first), exists(second)]);
            assert_eq!(listed(&zone), ["b.jpg", first]);
            zone.assert_kept();
        }
    }
}
