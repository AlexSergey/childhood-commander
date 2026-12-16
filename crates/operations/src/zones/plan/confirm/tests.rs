use std::sync::Arc;

use commander_core::{
    AnswerKey, CancelToken, FieldAnswer, FieldValue, NullTrace, OperationReport, RunPolicies, RunTrace, VolumeError,
    VolumeFacts, Volumes, ZoneFiles, ZoneId, ZoneKey, ZoneKind, ZonePlace,
};
use commander_testing::{
    FakeCopier, FakeTrash, MemoryNode, MemoryZoneFiles, ScriptedQuestions, ScriptedReply, apfs_volume,
};

use super::*;
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::zones::disk_files::DiskFiles;
use crate::{DiskCopier, DiskPorts, Reach, ZoneReach, ZoneRule};

/// A volume as the system tells it: a path that is not there has no facts.
struct OnlyWhatIsThere;

impl Volumes for OnlyWhatIsThere {
    fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError> {
        if path.is_dir() { Ok(apfs_volume(1)) } else { Err(VolumeError::Unreadable) }
    }

    fn device(&self, path: &Path) -> Result<u64, VolumeError> {
        self.facts(path).map(|facts| facts.device)
    }

    fn is_mounted_at(&self, _folder: &Path, _device: u64, _above: u64) -> bool {
        false
    }
}

fn place(key: &str, kind: ZoneKind) -> ZonePlace {
    ZonePlace { key: ZoneKey::new(key), kind, name: key.to_owned() }
}

fn mac(sandbox: &TestSandbox) -> Side {
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
        volumes: Arc::new(OnlyWhatIsThere),
        trace: Arc::new(NullTrace),
    };
    let files = DiskFiles::new(Reach::Sandbox(sandbox.root.clone()), Arc::new(ports), sandbox.path("home"));
    Side::on_disk(place("/", ZoneKind::StartupDisk), files)
}

/// Copies `/a.jpg` of a phone into `to` of the Mac's, answering with `replies`.
fn confirmed(
    sandbox: &TestSandbox,
    to: &Path,
    replies: Vec<ScriptedReply>,
) -> (Result<Confirmed, ItemEnd>, Vec<Question>, OperationReport) {
    let reach = ZoneReach::new(Reach::Sandbox(sandbox.root.clone()), ZoneRule::ReadOnly);
    let phone = Arc::new(MemoryZoneFiles::new(&[("/a.jpg", b"a")]));
    let from = Side::off_disk(place("phone", ZoneKind::Phone), Arc::<MemoryZoneFiles>::clone(&phone));
    let questions = ScriptedQuestions::new(replies);
    let mut run = ZoneRun {
        number: 1,
        reach: &reach,
        cancel: &CancelToken::new(),
        progress: &mut Vec::new(),
        questions: &questions,
        report: OperationReport::default(),
        policies: RunPolicies::default(),
        items_total: None,
        bytes_total: None,
        deleted_first: None,
        acted: false,
        shut: crate::zones::shut::Shut::default(),
        has_failed: false,
        trace: RunTrace::off(),
    };
    let items = [Location { zone: ZoneId::new(2), path: "/a.jpg".into() }];
    let done =
        confirm(&mut run, &items, (&from, &mac(sandbox)), to, (&CopyOptions::default(), Transfer::Copy, Route::Stream));
    phone.assert_kept();
    (done, questions.questions(), run.report.clone())
}

fn answered(destination: &str, verify: bool) -> ScriptedReply {
    let field = |id, value| FieldAnswer { field: FieldId::new(id).unwrap(), value };
    let values = vec![
        field(DESTINATION_FIELD, FieldValue::Text(destination.to_owned())),
        field(VERIFY_FIELD, FieldValue::Check(verify)),
    ];
    ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
}

mod negative {
    use super::*;

    #[test]
    fn a_destination_that_is_not_there_is_missing_though_its_volume_has_no_facts() {
        let sandbox = test_sandbox();
        let nowhere = sandbox.path("home/nowhere");

        let (done, asked, _) = confirmed(&sandbox, &nowhere, Vec::new());
        assert_eq!(done.err(), Some(ItemEnd::Refused(crate::ReachError::Missing { path: nowhere }.text())));
        assert_eq!(asked, []);

        let (done, asked, _) = confirmed(&sandbox, &sandbox.path("home"), vec![answered("nowhere", false)]);
        assert_eq!(done.err(), Some(ItemEnd::Cancelled));
        let problems = asked[1].view(commander_core::QuestionId::new(1)).problems;
        assert_eq!(problems, [under_destination(commander_core::DestinationProblem::Missing.text()).unwrap()]);
    }

    #[test]
    fn a_path_of_a_phone_that_climbs_over_the_root_stays_at_it_and_one_of_the_mac_is_kept_as_typed() {
        let phone = Side::off_disk(place("phone", ZoneKind::Phone), Arc::new(MemoryZoneFiles::new(&[])));
        assert_eq!(resolved(&phone, Path::new("/a/../../b/./c/")), Path::new("/b/c"));
        assert_eq!(resolved(&phone, Path::new("/..")), Path::new("/"));

        let sandbox = test_sandbox();
        for path in ["/..", "/nowhere/../x"] {
            assert_eq!(resolved(&mac(&sandbox), Path::new(path)), Path::new(path));
        }
    }
}

mod positive {
    use super::*;

    /// An item the plan left out is not kept, whether it was selected or not.
    #[test]
    fn a_note_and_a_line_name_each_other_entry_that_is_not_kept() {
        let phone = MemoryZoneFiles::new(&[("/x/a.jpg", b"a"), ("/b.jpg", b"b")])
            .with_second_entry("/x/a.jpg", "A.JPG")
            .with_twin(
                "/x/a.jpg",
                "a (2).jpg",
                MemoryNode::File { bytes: Vec::new(), modified: None, protected: None },
            );
        let item = |path: &str| phone.look(Path::new(path), &CancelToken::new()).unwrap().unwrap();
        let (one, other, twin, alone) = (item("/x/a.jpg"), item("/x/A.JPG"), item("/x/a (2).jpg"), item("/b.jpg"));
        let note = |name, other| one_file_note(name, other, "phone");

        assert_eq!(one_file_notes(&[&one, &other, &twin, &alone], "phone"), []);
        assert_eq!(one_file_notes(&[&one, &twin], "phone"), [note("a.jpg", "A.JPG")]);
        assert_eq!(one_file_notes(&[&alone, &one, &other], "phone"), [note("a.jpg", "a (2).jpg")]);

        let line = |other: &str| {
            let text = |value: &str| TextArg::Text(value.to_owned());
            let line = core_text(REPORT_ONE_FILE_TAKEN).with("name", text("a.jpg"));
            line.with("other", text(other)).with("zone", text("phone"))
        };
        assert_eq!(one_file_lines(&one, &[&one], "phone"), [line("A.JPG"), line("a (2).jpg")]);
        assert_eq!(one_file_lines(&one, &[&one, &twin], "phone"), [line("A.JPG")]);
        assert_eq!(one_file_lines(&alone, &[&alone], "phone"), []);
    }

    #[test]
    fn what_was_confirmed_is_the_typed_folder_on_its_own_side_and_the_verify() {
        let sandbox = test_sandbox();
        let docs = sandbox.path("home/docs");
        let replies = vec![answered("docs", false), answered(&docs.to_string_lossy(), true)];

        let (done, asked, report) = confirmed(&sandbox, &sandbox.path("home"), replies);

        let confirmed = done.ok().unwrap();
        assert_eq!(asked.len(), 2);
        assert_eq!(confirmed.options, CopyOptions { verify: true });
        assert_eq!(confirmed.plan.folder.path, docs);
        assert_eq!(confirmed.plan.acts[0].target, docs.join("a.jpg"));
        assert!(confirmed.to.disk.is_some());
        assert_eq!(report.written_to, Some(docs));
    }
}
