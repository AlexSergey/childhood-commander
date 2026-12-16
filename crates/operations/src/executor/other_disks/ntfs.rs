//! Whole runs on NTFS through a driver that writes (`Plain::ntfs()`), as it was measured: it refuses the exclusive
//! rename and the swap, answers a change of case done and keeps the old one, and sets the lock without keeping it.

use std::ffi::OsStr;

use commander_core::{
    CopyOptions, Destination, FieldAnswer, FieldValue, Kept, Metadata, REPORT_FAILED_CASE_NOT_TAKEN,
    REPORT_KEPT_CASE_NOT_TAKEN, REPORT_LEFT_EMPTY, VolumeFacts, name_field,
};
use commander_testing::apfs_volume;

use super::*;
use crate::deletion::plain::Call;

/// That disk on `device`: no clone, no Trash, no `._` files, and it keeps permissions and dates.
fn ntfs_volume(device: u64) -> VolumeFacts {
    VolumeFacts { file_system: "ntfs".to_owned(), clones: false, trash: false, ..apfs_volume(device) }
}

/// The new name answered.
fn name(value: &str) -> ScriptedReply {
    let values = vec![FieldAnswer { field: name_field(), value: FieldValue::Text(value.to_owned()) }];
    ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
}

/// `item` gets another name in its folder, on that disk.
fn renamed_on(texts: &[(&str, &str)], plain: Plain, item: &str, to: &str) -> (Disk, Ran) {
    let disk = over(Disk { same_volume: true, ..disk(texts) }, plain).0;
    let to_name = Destination::As { folder: disk.at(""), name: item.into() };
    let operation = Operation::Move { items: vec![disk.at(item)], to: to_name, options: CopyOptions::default() };
    let ran = disk.run(&operation, &ScriptedQuestions::new(vec![name(to)]), well());
    (disk, ran)
}

mod negative {
    use super::*;

    #[test]
    fn a_change_of_case_the_disk_did_not_take_is_said_and_never_done() {
        // The rename onto the new name fails on the way by the hidden one, and the item gets its first name back.
        let (disk, ran) = renamed_on(&[("a.txt", "a")], Plain::ntfs().failing(2, Errno::IO), "a.txt", "A.txt");

        let Err(OperationError::Failed { reason, report }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(reason, said(REPORT_FAILED_CASE_NOT_TAKEN, Path::new("a.txt")));
        assert_eq!((report.items_done, report.lines), (0, Vec::new()));
        assert_eq!(disk.files(), ["a.txt=a"]);
    }

    #[test]
    fn an_item_that_could_not_get_its_name_back_is_said_where_it_is() {
        let plain = Plain::ntfs().failing(2, Errno::IO).failing(3, Errno::IO);

        let (disk, ran) = renamed_on(&[("a.txt", "a")], plain, "a.txt", "A.txt");

        let Err(OperationError::Failed { reason, report }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(reason, said(REPORT_FAILED_CASE_NOT_TAKEN, Path::new("a.txt")));
        let at = TextArg::Path(disk.path(".a.txt.ccold-1-1").to_string_lossy().into_owned());
        assert_eq!(report.lines, [failed(said(REPORT_KEPT_CASE_NOT_TAKEN, Path::new("a.txt")).with("kept", at))]);
        assert_eq!(disk.files(), [".a.txt.ccold-1-1=a"]);
    }

    #[test]
    fn an_empty_file_of_ours_left_on_the_way_is_said() {
        let plain = Plain::ntfs().failing(2, Errno::IO).no_removal();

        let (disk, ran) = renamed_on(&[("a.txt", "a")], plain, "a.txt", "A.txt");

        let Err(OperationError::Failed { reason, report }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(reason, said(REPORT_FAILED_CASE_NOT_TAKEN, Path::new("a.txt")));
        let at = TextArg::Path(disk.path(".a.txt.ccold-1-1").to_string_lossy().into_owned());
        let kept = failed(said(REPORT_KEPT_CASE_NOT_TAKEN, Path::new("a.txt")).with("kept", at));
        assert_eq!(report.lines, [failed(said(REPORT_LEFT_EMPTY, Path::new("A.txt"))), kept]);
        assert_eq!(disk.files(), [".a.txt.ccold-1-1=a", "A.txt="]);
    }

    /// Read back by `Kept::of`, as any metadata the disk did not keep.
    #[test]
    fn a_lock_the_disk_did_not_keep_is_said() {
        let disk = Disk { far: ntfs_volume, ..disk(&[("a.txt", "a")]) };
        set_lock(&disk.path("a.txt"), commander_macos::UF_IMMUTABLE);
        let (disk, _) = over(disk, Plain::ntfs());

        let ran = disk.run(&disk.copy(&["a.txt"]), &answers(&[]), well());

        set_lock(&disk.path("a.txt"), 0);
        // The lock alone, as the file was never hidden.
        let locked = Kept::Partly {
            lost: vec![Metadata::Flags],
            by_disk: Vec::new(),
            flags: commander_core::MetadataFacts::LOCKED,
        };
        let lost = locked.text("a.txt").unwrap();
        assert_eq!(ran.report().lines, [ReportLine { kind: LineKind::KeptPartly, text: lost }]);
        assert_eq!(ran.report().items_done, 1);
        assert!(!is_locked(&disk.path("dst/a.txt")));
        assert_eq!(disk.files(), ["a.txt=a", "dst/a.txt=a"]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_change_of_case_the_disk_did_not_take_at_once_is_done_by_a_hidden_name() {
        for item in ["a.txt", "docs"] {
            let (disk, ran) =
                renamed_on(&[("a.txt", "a"), ("docs/in", "in")], Plain::ntfs(), item, &item.to_uppercase());

            assert_eq!(ran.report().land_on.as_deref(), Some(OsStr::new(&item.to_uppercase())), "{item}");
            assert_eq!(ran.report().lines, [], "{item}");
            let expected = if item == "docs" { ["DOCS/in=in", "a.txt=a"] } else { ["A.TXT=a", "docs/in=in"] };
            assert_eq!(disk.files(), expected, "{item}");
        }
    }

    #[test]
    fn a_copy_and_a_move_take_their_names_the_long_way() {
        for moves in [false, true] {
            let (disk, plain) = over(disk(&[("a.txt", "a"), ("docs/in", "in")]), Plain::ntfs());
            let operation = if moves { disk.moving(&["a.txt", "docs"]) } else { disk.copy(&["a.txt", "docs"]) };

            let ran = disk.run(&operation, &answers(&[]), well());

            assert_eq!((ran.report().items_done, ran.report().lines.clone()), (2, Vec::new()), "{moves}");
            assert!(plain.calls().contains(&Call::Empty), "{moves}: {:?}", plain.calls());
            let source = if moves { Vec::new() } else { vec!["a.txt=a", "docs/in=in"] };
            assert_eq!(disk.files(), [source, vec!["dst/a.txt=a", "dst/docs/in=in"]].concat(), "{moves}");
        }
    }
}
