//! A disk that went while it is written to, or another one that came at its path, is never written to: the device of
//! the folder of each new name is looked at right before it is made, and the run ends `core.operation.zone-gone` with
//! its report. A delete and a move whose items lie on a read-only volume are refused before their question.

use commander_core::{
    CopyOptions, DeleteMode, Destination, FieldAnswer, FieldValue, Kept, Location, Metadata,
    OPERATION_REFUSED_READ_ONLY, OPERATION_ZONE_GONE, VolumeFacts, ZoneId, core_text, name_field,
};
use commander_testing::{FakeVolumes, apfs_volume};

use super::*;
use crate::system::watched::Answer;

/// The disk of `dst` went: what was on it is no longer at its path, and the folder left at its mount point, empty, is
/// the Mac's own, on device 1.
fn went(disk: &Disk, volumes: &Arc<FakeVolumes>) -> impl Fn() + Send + Sync + 'static {
    let (dst, away, volumes) = (disk.path("dst"), renamed(disk, "dst", "../gone"), Arc::clone(volumes));
    move || {
        away();
        fs::create_dir(&dst).unwrap();
        volumes.now_on(&dst, 1);
    }
}

/// Another disk is at the path of `dst` from now on, on device 3, holding the same names.
fn came(disk: &Disk, volumes: &Arc<FakeVolumes>) -> impl Fn() + Send + Sync + 'static {
    let (dst, volumes) = (disk.path("dst"), Arc::clone(volumes));
    move || volumes.now_on(&dst, 3)
}

/// The disk of `dst` went and another one was mounted at its path on the same device number, 2, as macOS gives it to the
/// next disk: only the disks' table tells it, by another epoch.
fn replugged(disk: &Disk, volumes: &Arc<FakeVolumes>) -> impl Fn() + Send + Sync + 'static {
    let (dst, away, volumes) = (disk.path("dst"), renamed(disk, "dst", "../gone"), Arc::clone(volumes));
    move || {
        away();
        fs::create_dir(&dst).unwrap();
        volumes.set_epoch(2, 8);
    }
}

/// The disk of `dst` went and another one came at its path, on device 3, holding what `holds` puts in it.
fn another(disk: &Disk, volumes: &Arc<FakeVolumes>, holds: fn(&Path)) -> impl Fn() + Send + Sync + 'static {
    let (dst, away, volumes) = (disk.path("dst"), renamed(disk, "dst", "../gone"), Arc::clone(volumes));
    move || {
        away();
        fs::create_dir(&dst).unwrap();
        holds(&dst);
        volumes.now_on(&dst, 3);
    }
}

/// Answers `replies` in their order; `act` is done right before the question `nth`, from 0.
fn meanwhile<A: Fn() + Send + Sync>(nth: usize, replies: Vec<ScriptedReply>, act: A) -> Meanwhile<A> {
    Meanwhile { script: ScriptedQuestions::new(replies), nth, act }
}

/// The name `value` answered.
fn name(value: &str) -> ScriptedReply {
    let values = vec![FieldAnswer { field: name_field(), value: FieldValue::Text(value.to_owned()) }];
    ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
}

fn confirm() -> ScriptedReply {
    ScriptedReply::key(AnswerKey::Confirm)
}

/// Runs `operation` on `volumes`, each sync answered by `answer`.
fn run_on(
    disk: &Disk,
    volumes: &Arc<FakeVolumes>,
    operation: &Operation,
    questions: &dyn Questions,
    answer: Answer,
) -> Ran {
    disk.run_on(volumes, operation, questions, answer, &commander_core::CancelToken::new())
}

/// The run ended for the disk that went, with its report.
fn gone(ran: &Ran) -> &OperationReport {
    match &ran.result {
        Err(OperationError::Failed { reason, report }) if *reason == core_text(OPERATION_ZONE_GONE) => report,
        other => unreachable!("{other:?}"),
    }
}

/// An APFS volume on `device` that is read only, and so has no Trash.
fn read_only(device: u64) -> VolumeFacts {
    VolumeFacts { read_only: true, trash: false, ..apfs_volume(device) }
}

/// The run was refused as one that writes to a read-only volume.
fn refused_read_only(ran: &Ran) -> bool {
    matches!(&ran.result, Err(OperationError::Refused { reason }) if *reason == core_text(OPERATION_REFUSED_READ_ONLY))
}

/// The line of a folder made that was no longer the one made when its metadata was due: none of it was set.
fn left_without_metadata(name: &str) -> Text {
    let lost = vec![
        Metadata::Modified,
        Metadata::Created,
        Metadata::Permissions,
        Metadata::Owner,
        Metadata::Acl,
        Metadata::ExtendedAttributes,
        Metadata::Tags,
        Metadata::Quarantine,
        Metadata::Flags,
    ];
    Kept::lost(lost).text(name).unwrap()
}

/// `home` itself in zone 1.
fn home(disk: &Disk) -> Location {
    Location { zone: ZoneId::new(1), path: disk.sandbox.path("home") }
}

mod negative {
    use super::*;

    #[test]
    fn a_disk_that_went_is_never_written_to() {
        in_the_question();
        after_the_temporary_file();
        before_the_rename();
        before_a_folder();
        before_a_new_folder_or_file();
        before_a_saved_list();
        before_an_append();
    }

    fn in_the_question() {
        let disk = disk(&[("a.txt", "a")]);
        let volumes = disk.volumes();
        let questions = meanwhile(0, vec![confirm()], came(&disk, &volumes));

        let ran = run_on(&disk, &volumes, &disk.copy(&["a.txt"]), &questions, well());

        gone(&ran);
        assert_eq!(disk.files(), ["a.txt=a"]);
    }

    fn after_the_temporary_file() {
        let disk = disk(&[("a.txt", "a")]);
        let volumes = disk.volumes();
        let answer = at("plain dst/.a.txt.ccpart-1-1", came(&disk, &volumes));

        let ran = run_on(&disk, &volumes, &disk.moving(&["a.txt"]), &answers(&[]), answer);

        gone(&ran);
        assert_eq!(disk.files(), ["a.txt=a"]);
    }

    /// Of a move within one volume, and of a rename.
    fn before_the_rename() {
        let disk = Disk { same_volume: true, ..disk(&[("a.txt", "a"), ("dst/b.txt", "b")]) };
        let volumes = disk.volumes();
        let questions = meanwhile(0, vec![confirm()], came(&disk, &volumes));
        let ran = run_on(&disk, &volumes, &disk.moving(&["a.txt"]), &questions, well());
        gone(&ran);

        let volumes = disk.volumes();
        let to = Destination::As { folder: disk.at("dst"), name: "b.txt".into() };
        let renaming = Operation::Move { items: vec![disk.at("dst/b.txt")], to, options: CopyOptions::default() };
        let questions = meanwhile(0, vec![name("c.txt")], came(&disk, &volumes));
        let ran = run_on(&disk, &volumes, &renaming, &questions, well());
        gone(&ran);

        assert_eq!(disk.files(), ["a.txt=a", "dst/b.txt=b"]);
    }

    fn before_a_folder() {
        let disk = disk(&[("a.txt", "a"), ("f/b.txt", "b")]);
        let volumes = disk.volumes();
        let act = came(&disk, &volumes);
        let (disk, _) = over(disk, Plain::as_the_mac().after(1, act));

        let ran = run_on(&disk, &volumes, &disk.copy(&["a.txt", "f"]), &answers(&[]), well());

        gone(&ran);
        assert_eq!(disk.files(), ["a.txt=a", "dst/a.txt=a", "f/b.txt=b"]);
        assert!(!disk.path("dst/f").exists());
    }

    fn before_a_new_folder_or_file() {
        for is_folder in [true, false] {
            let disk = disk(&[]);
            let volumes = disk.volumes();
            let (parent, new) = (disk.at("dst"), "new".to_owned());
            let made = if is_folder {
                Operation::MakeFolder { parent, name: new }
            } else {
                Operation::MakeFile { parent, name: new }
            };
            let questions = meanwhile(0, vec![name("new")], came(&disk, &volumes));

            let ran = run_on(&disk, &volumes, &made, &questions, well());

            gone(&ran);
            assert!(!disk.path("dst/new").exists(), "{is_folder}");
        }
    }

    /// In its question, and after its temporary file.
    fn before_a_saved_list() {
        let disk = disk(&[("dst/l", "old")]);
        let volumes = disk.volumes();
        let questions = meanwhile(0, vec![replace()], came(&disk, &volumes));
        let ran = run_on(&disk, &volumes, &list(&disk, &["x"]), &questions, well());
        gone(&ran);
        assert_eq!(disk.files(), ["dst/l=old"]);

        let disk = super::disk(&[]);
        let volumes = disk.volumes();
        let answer = at("full dst/.l.ccpart-1-1", came(&disk, &volumes));
        let ran = run_on(&disk, &volumes, &list(&disk, &["x"]), &answers(&[]), answer);
        gone(&ran);
        assert!(disk.files().is_empty(), "{:?}", disk.files());
    }

    fn before_an_append() {
        let disk = disk(&[("a.txt", "abc"), ("dst/a.txt", "ab")]);
        let volumes = disk.volumes();
        let questions = meanwhile(1, vec![confirm(), ScriptedReply::key(AnswerKey::Resume)], came(&disk, &volumes));

        let ran = run_on(&disk, &volumes, &disk.copy(&["a.txt"]), &questions, well());

        gone(&ran);
        assert_eq!(disk.files(), ["a.txt=abc", "dst/a.txt=ab"]);
    }

    #[test]
    fn a_disk_that_went_ends_the_run_with_its_report() {
        let disk = disk(&[("a.txt", "a"), ("b.txt", "b")]);
        let volumes = disk.volumes();
        let act = went(&disk, &volumes);
        let (disk, _) = over(disk, Plain::as_the_mac().after(1, act));

        let ran = run_on(&disk, &volumes, &disk.copy(&["a.txt", "b.txt"]), &answers(&[]), well());

        let report = gone(&ran);
        assert_eq!((report.items_done, report.done.clone()), (1, vec![disk.path("a.txt")]));
        assert_eq!(disk.files(), ["a.txt=a", "b.txt=b"]);
        assert_eq!(fs::read_to_string(disk.sandbox.path("gone/a.txt")).unwrap(), "a");
    }

    #[test]
    fn another_disk_given_the_same_device_number_is_never_written_to() {
        let disk = disk(&[("a.txt", "a"), ("b.txt", "b")]);
        let volumes = disk.volumes();
        volumes.set_epoch(2, 7);
        let act = replugged(&disk, &volumes);
        let (disk, _) = over(disk, Plain::as_the_mac().after(1, act));

        let ran = run_on(&disk, &volumes, &disk.copy(&["a.txt", "b.txt"]), &answers(&[]), well());

        let report = gone(&ran);
        assert_eq!((report.items_done, report.done.clone()), (1, vec![disk.path("a.txt")]));
        assert_eq!(disk.files(), ["a.txt=a", "b.txt=b"]);
        assert_eq!(fs::read_to_string(disk.sandbox.path("gone/a.txt")).unwrap(), "a");
    }

    #[test]
    fn what_was_copied_before_it_went_keeps_its_source() {
        let disk = disk(&[("a.txt", "a"), ("b.txt", "b")]);
        let volumes = disk.volumes();
        let act = went(&disk, &volumes);
        let (disk, _) = over(disk, Plain::as_the_mac().after(1, act));

        let ran = run_on(&disk, &volumes, &disk.moving(&["a.txt", "b.txt"]), &answers(&[]), well());

        let report = gone(&ran);
        assert_eq!((report.items_done, report.lines.clone()), (0, vec![source_kept("a.txt")]));
        assert_eq!(disk.files(), ["a.txt=a", "b.txt=b"]);
        assert_eq!(fs::read_to_string(disk.sandbox.path("gone/a.txt")).unwrap(), "a");
    }

    #[test]
    fn another_disk_at_the_same_path_is_never_written_to() {
        let disk = disk(&[("f/b.txt", "b"), ("f/c.txt", "c")]);
        let volumes = disk.volumes();
        let act = another(&disk, &volumes, |dst| fs::write(dst.join("his.txt"), "his").unwrap());

        let ran = run_on(&disk, &volumes, &disk.copy(&["f"]), &meanwhile(0, vec![confirm()], act), well());

        gone(&ran);
        assert_eq!(disk.files(), ["dst/his.txt=his", "f/b.txt=b", "f/c.txt=c"]);
        assert!(!disk.path("dst/f").exists());
    }

    #[test]
    fn a_folder_of_another_disk_at_the_same_path_gets_nothing_of_a_made_one() {
        let disk = disk(&[("f/b.txt", "b"), ("f/c.txt", "c")]);
        set_mode(&disk.path("f"), 0o700);
        let volumes = disk.volumes();
        let act = another(&disk, &volumes, |dst| {
            fs::create_dir(dst.join("f")).unwrap();
            set_mode(&dst.join("f"), 0o755);
        });
        let (disk, _) = over(disk, Plain::as_the_mac().after(1, act));

        let ran = run_on(&disk, &volumes, &disk.copy(&["f"]), &answers(&[]), well());

        let lines = &gone(&ran).lines;
        let without = |line: &ReportLine| line.kind == LineKind::KeptPartly && line.text == left_without_metadata("f");
        assert!(lines.iter().any(without), "{lines:?}");
        assert!(disk.files().iter().all(|file| !file.starts_with("dst/")), "{:?}", disk.files());
        assert_eq!(fs::metadata(disk.path("dst/f")).unwrap().permissions().mode() & 0o777, 0o755);
        set_mode(&disk.path("f"), 0o755);
    }

    #[test]
    fn a_delete_on_a_read_only_volume_is_refused_before_its_question() {
        for mode in [DeleteMode::Trash, DeleteMode::Permanent] {
            let disk = Disk { far: read_only, ..disk(&[("dst/x.txt", "x")]) };
            let questions = ScriptedQuestions::new(Vec::new());
            let delete = Operation::Delete { items: vec![disk.at("dst/x.txt")], mode };

            let ran = disk.run(&delete, &questions, well());

            assert!(refused_read_only(&ran), "{mode:?} {:?}", ran.result);
            assert_eq!(questions.questions(), []);
            assert_eq!(disk.files(), ["dst/x.txt=x"]);
        }
    }

    #[test]
    fn a_move_from_a_read_only_volume_is_refused_before_its_question() {
        let disk = Disk { far: read_only, ..disk(&[("dst/x.txt", "x")]) };
        let questions = ScriptedQuestions::new(Vec::new());
        let to = Destination::Into(home(&disk));
        let moving = Operation::Move { items: vec![disk.at("dst/x.txt")], to, options: CopyOptions::default() };

        let ran = disk.run(&moving, &questions, well());

        assert!(refused_read_only(&ran), "{:?}", ran.result);
        assert_eq!(questions.questions(), []);
        assert_eq!(disk.files(), ["dst/x.txt=x"]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_disk_whose_epoch_stays_is_written_to() {
        let disk = disk(&[("a.txt", "a"), ("b.txt", "b")]);
        let volumes = disk.volumes();
        volumes.set_epoch(2, 7);

        let ran = run_on(&disk, &volumes, &disk.copy(&["a.txt", "b.txt"]), &answers(&[]), well());

        assert_eq!(ran.report().items_done, 2);
        assert_eq!(disk.files(), ["a.txt=a", "b.txt=b", "dst/a.txt=a", "dst/b.txt=b"]);
    }

    #[test]
    fn a_copy_from_a_read_only_volume_runs() {
        let disk = Disk { far: read_only, ..disk(&[("dst/x.txt", "x")]) };
        let to = Destination::Into(home(&disk));
        let copying = Operation::Copy { items: vec![disk.at("dst/x.txt")], to, options: CopyOptions::default() };

        let ran = disk.run(&copying, &answers(&[]), well());

        assert_eq!(ran.report().items_done, 1);
        assert_eq!(disk.files(), ["dst/x.txt=x", "x.txt=x"]);
    }

    #[test]
    fn a_disk_that_stays_is_written_to() {
        let disk = disk(&[("a.txt", "a"), ("f/b.txt", "b")]);
        let volumes = disk.volumes();
        // The same device told again changes nothing.
        let (dst, told) = (disk.path("dst"), Arc::clone(&volumes));
        let questions = meanwhile(0, vec![confirm()], move || told.now_on(&dst, 2));

        let ran = run_on(&disk, &volumes, &disk.moving(&["a.txt", "f"]), &questions, well());

        assert_eq!(ran.report().items_done, 2);
        assert_eq!(disk.files(), ["dst/a.txt=a", "dst/f/b.txt=b"]);
    }
}
