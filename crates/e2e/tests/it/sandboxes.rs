//! Every case of every case file, run: each case in a temporary folder holding the sandbox and an outside canary, the
//! case file generated into it, the app composed in sandbox mode on a fixed probe and a fake clock, the steps played
//! through the engine's commands with entries found by name. A negative case leaves the sandbox byte for byte as it
//! was, every expectation holds, nothing outside the sandbox changes, and the report is compared with
//! `fixtures/sandboxes/golden/<feature>.txt`; what the core answered, for the UI's tests to play, is compared with
//! `<feature>.json`. `UPDATE_GOLDEN=1 npm run test:e2e:core` rewrites both.

mod answer;
pub(crate) mod disks;
pub(crate) mod phones;
pub(crate) mod run;

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::support::assert_golden;
use commander_core::{
    ByteSize, CaseRule, ChoiceOption, CommandError, Event, Field, FieldId, FieldKind, FieldProblem, FilterView,
    LineKind, ListingState, ModuleId, NameSet, OperationId, OperationKind, OperationOutcome, OperationProgress,
    OperationReport, PanelId, PanelView, PathStart, PathView, Phase, QuestionId, QuestionView, ReportLine, RowWindow,
    Selection, Sort, Text, TextArg, TextKey, TextRule, ZoneId, form_question,
};
use commander_sandbox::{CaseFile, CaseKind, CaseValue, Expected, Step};
use commander_testing::{FixtureTree, Node};
use run::{
    Driver, case_files_folder, check_expected, judge, root_reads_a_locked_folder, run_case, run_feature, volumes_of,
};

/// The features whose case files this test runs.
const TESTED: [&str; 12] = [
    "android",
    "commands",
    "demo",
    "file-operations",
    "hotkeys",
    "navigation",
    "panels",
    "select-by-mask",
    "selection",
    "sorting",
    "viewer",
    "volumes",
];

/// The core's features with a case file of their own; a later plan adds to it.
const CORE_FEATURES: &[&str] =
    &["android", "navigation", "panels", "select-by-mask", "selection", "sorting", "viewer", "volumes"];

/// The registered modules without a case file, by id, in the modules' order.
fn missing_case_files(modules: &[ModuleId], features: &[String]) -> Vec<String> {
    modules
        .iter()
        .map(ModuleId::as_str)
        .filter(|id| !features.iter().any(|feature| feature == id))
        .map(str::to_owned)
        .collect()
}

/// The case files whose feature is neither a registered module nor one of `CORE_FEATURES`, sorted.
fn unknown_case_files(modules: &[ModuleId], features: &[String]) -> Vec<String> {
    let mut unknown: Vec<String> = features
        .iter()
        .filter(|feature| {
            !CORE_FEATURES.contains(&feature.as_str())
                && !modules.iter().any(|module| module.as_str() == feature.as_str())
        })
        .cloned()
        .collect();
    unknown.sort();
    unknown
}

fn expected(path: &str) -> Expected {
    Expected {
        path: path.to_owned(),
        text: None,
        size: None,
        folder: None,
        link: None,
        absent: None,
        mode: None,
        locked: None,
    }
}

/// A sandbox folder with `home/a.txt` of three bytes.
fn sandbox() -> FixtureTree {
    FixtureTree::build(&[Node::File("home/a.txt", 3)]).unwrap()
}

const CANARY: &str = "canary-1f3e";

/// The demo's form as the core shows it: a name, a kind, a password and a check box.
fn form() -> QuestionView {
    let text = |key: &str| Text::new(TextKey::new(key).unwrap());
    let field =
        |id: &str, kind| Field { id: FieldId::new(id).unwrap(), label: text("demo.ask.label"), hint: None, kind };
    let fields = vec![
        field(
            "name",
            FieldKind::Text {
                value: String::new(),
                placeholder: None,
                select: Selection::All,
                rule: TextRule::NewName { taken: NameSet::new([]) },
                suggestions: Vec::new(),
            },
        ),
        field(
            "kind",
            FieldKind::Choice {
                options: vec![ChoiceOption { value: "folder".to_owned(), label: text("demo.ask.kind.folder") }],
                selected: "folder".to_owned(),
            },
        ),
        field("password", FieldKind::Secret),
        field("open", FieldKind::Check { on: false }),
    ];
    form_question(text("demo.ask.title"), None, fields, text("demo.ask.confirm")).unwrap().view(QuestionId::new(1))
}

fn answer_step(values: &[(&str, CaseValue)]) -> Step {
    Step::Answer {
        answer: "confirm".to_owned(),
        for_all: false,
        values: values.iter().map(|(id, value)| ((*id).to_owned(), value.clone())).collect(),
    }
}

fn password() -> CaseValue {
    CaseValue::Text(CANARY.to_owned())
}

fn text(key: &str) -> Text {
    Text::new(TextKey::new(key).unwrap())
}

fn named(key: &str, name: &str) -> Text {
    text(key).with("name", TextArg::Text(name.to_owned()))
}

fn finished(outcome: OperationOutcome) -> Event {
    let display = outcome.display();
    Event::OperationFinished {
        operation: OperationId::new(3),
        outcome,
        summary: text("core.outcome.copy.done"),
        display,
    }
}

fn line_of(event: &Event, root: &str) -> String {
    crate::lines::event_line(event, &crate::lines::Names::new(), Path::new(root))
}

fn assert_feature(feature: &str) {
    match run_feature(feature) {
        Ok(run) => {
            assert_golden(&run.report, &format!("sandboxes/golden/{feature}.txt"));
            assert_golden(&run.answers, &format!("sandboxes/golden/{feature}.json"));
        }
        Err(failure) => assert!(failure.is_empty(), "{failure}"),
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_secret_is_never_written_in_an_answer_line() {
        let step = answer_step(&[("password", password()), ("name", CaseValue::Text("albums".to_owned()))]);
        let Step::Answer { answer, for_all, values } = &step else { unreachable!() };

        let shown = answer::answer_words(answer, *for_all, values, Some(&form()));
        let blind = answer::answer_words(answer, *for_all, values, None);

        assert_eq!(shown, "answer confirm name=albums password=<secret>");
        assert_eq!(blind, "answer confirm");
        assert!(!shown.contains(CANARY) && !blind.contains(CANARY));
    }

    #[test]
    fn a_masked_step_holds_no_secret() {
        let step = answer_step(&[
            ("password", password()),
            ("name", CaseValue::Text("albums".to_owned())),
            ("stray", password()),
        ]);

        let shown = serde_json::to_string(&answer::masked(&step, Some(&form()))).unwrap();
        let blind = serde_json::to_string(&answer::masked(&step, None)).unwrap();

        assert!(!shown.contains(CANARY), "{shown}");
        assert!(shown.contains(r#""password":"<secret>""#) && shown.contains(r#""name":"albums""#), "{shown}");
        assert!(!blind.contains(CANARY), "{blind}");
    }

    #[test]
    fn a_value_of_another_shape_than_its_field_is_refused() {
        let step = answer_step(&[("open", CaseValue::Text("yes".to_owned()))]);
        let Step::Answer { values, .. } = &step else { unreachable!() };
        let unknown = answer_step(&[("colour", CaseValue::Text("red".to_owned()))]);
        let Step::Answer { values: unknown, .. } = &unknown else { unreachable!() };

        assert!(commander_control::typed(&answer::given(values), &form()).is_err());
        assert!(commander_control::typed(&answer::given(unknown), &form()).is_err());
    }

    #[test]
    fn a_secret_that_reaches_a_golden_fails_the_case() {
        let text = "feature = \"demo\"\n[[case]]\nname = \"leaky\"\nkind = \"negative\"\n\
                    [[case.step]]\ndo = \"run\"\npanel = \"left\"\naction = \"demo.ask\"\n\
                    [[case.step]]\ndo = \"answer\"\nanswer = \"cancel\"\n\
                    values = { name = \"left\", password = \"left\" }\n[case.expect]\n";
        let file = CaseFile::parse("demo", text).unwrap();

        let failure = run_case(&file, &file.cases[0], Driver::Direct).err().unwrap();

        assert!(failure.contains("a golden would hold a secret"), "{failure}");
    }

    #[test]
    fn an_answer_without_a_question_fails_the_case() {
        let text = "feature = \"demo\"\n[[case]]\nname = \"lonely\"\nkind = \"negative\"\n\
                    [[case.step]]\ndo = \"answer\"\nanswer = \"cancel\"\n[case.expect]\n";
        let file = CaseFile::parse("demo", text).unwrap();

        let failure = run_case(&file, &file.cases[0], Driver::Direct).err().unwrap();

        assert!(failure.contains("no question is shown"), "{failure}");
    }

    #[test]
    fn a_registered_module_without_a_case_file_fails() {
        let modules = [ModuleId::new("demo").unwrap(), ModuleId::new("ghost").unwrap()];
        let features = ["demo".to_owned(), "panels".to_owned()];

        assert_eq!(missing_case_files(&modules, &features), ["ghost"]);
    }

    #[test]
    fn a_case_file_of_an_unknown_feature_fails() {
        let modules = [ModuleId::new("demo").unwrap()];
        let features = ["demo".to_owned(), "panels".to_owned(), "stray".to_owned()];

        assert_eq!(unknown_case_files(&modules, &features), ["stray"]);
    }

    #[test]
    fn a_save_whose_panel_left_the_folder_ends_its_step() {
        let text = "feature = \"selection\"\n[[case]]\nname = \"left\"\nkind = \"negative\"\n\
                    [[case.dir]]\npath = \"home/docs\"\n[[case.file]]\npath = \"home/a.txt\"\n\
                    [[case.step]]\ndo = \"select\"\npanel = \"left\"\nnames = [\"a.txt\"]\n\
                    [[case.step]]\ndo = \"command\"\npanel = \"left\"\ncommand = \"save-selection\"\n\
                    [[case.step]]\ndo = \"open\"\npanel = \"left\"\nname = \"docs\"\n\
                    [[case.step]]\ndo = \"answer\"\nanswer = \"confirm\"\n[case.expect]\n";
        let file = CaseFile::parse("selection", text).unwrap();

        let (lines, _) = run_case(&file, &file.cases[0], Driver::Direct).unwrap();

        let answered = lines.iter().position(|line| line.contains("step 4 answer confirm")).unwrap();
        assert!(lines.iter().skip(answered).all(|line| !line.contains("operation-started")), "{lines:#?}");
    }

    #[test]
    fn an_expectation_that_does_not_hold_is_reported() {
        let tree = sandbox();

        let size = check_expected(tree.root(), &Expected { size: Some(5), ..expected("home/a.txt") });
        let absent = check_expected(tree.root(), &Expected { absent: Some(true), ..expected("home/a.txt") });
        let link = check_expected(tree.root(), &Expected { link: Some("x".to_owned()), ..expected("home/a.txt") });

        let size = size.unwrap_err();
        assert!(size.contains("home/a.txt") && size.contains('5') && size.contains('3'), "{size}");
        assert!(absent.unwrap_err().contains("home/a.txt"));
        assert!(link.unwrap_err().contains("home/a.txt"));
    }

    #[test]
    fn an_operation_line_never_holds_a_path_of_the_machine() {
        let kept = named("core.report.kept.replaced", "a.txt")
            .with("kept", TextArg::Path("/machine/sandbox/home/n1/.a.txt.ccpart-1-1".to_owned()));
        let report = OperationReport {
            lines: vec![ReportLine { kind: LineKind::Failed, text: kept }],
            ..OperationReport::default()
        };

        let line = line_of(&finished(OperationOutcome::Done { report }), "/machine/sandbox");

        assert!(!line.contains("/machine"), "{line}");
        assert!(line.contains("kept=home/n1/.a.txt.ccpart-1-1"), "{line}");
    }

    #[test]
    fn a_mode_that_does_not_hold_is_reported() {
        let tree = sandbox();
        fs::set_permissions(tree.root().join("home/a.txt"), Permissions::from_mode(0o600)).unwrap();

        let failure = check_expected(tree.root(), &Expected { mode: Some(0o644), ..expected("home/a.txt") });

        let failure = failure.unwrap_err();
        assert!(failure.contains("0o644") && failure.contains("0o600"), "{failure}");
    }

    #[test]
    fn a_locked_expectation_on_an_unlocked_file_fails() {
        let tree = sandbox();

        let failure = check_expected(tree.root(), &Expected { locked: Some(true), ..expected("home/a.txt") });

        let failure = failure.unwrap_err();
        assert!(failure.contains("home/a.txt locked") && failure.contains("unlocked"), "{failure}");
    }

    const DELETES: &str = "[[case.phone]]\nname = \"My phone\"\n[[case.phone.storage]]\nname = \"Internal\"\n\
                           files = [{ path = \"a.jpg\", size = 3 }]\n\
                           [[case.step]]\ndo = \"open-zone\"\npanel = \"left\"\nzone = \"My phone — Internal\"\n\
                           [[case.step]]\ndo = \"cursor\"\npanel = \"left\"\nname = \"a.jpg\"\n\
                           [[case.step]]\ndo = \"run\"\npanel = \"left\"\naction = \"file-operations.delete\"\n\
                           [[case.step]]\ndo = \"answer\"\nanswer = \"confirm\"\n[case.expect]\n";

    /// Why the one case of this kind and body failed.
    fn failure_of(kind: &str, body: &str) -> String {
        let text = format!("feature = \"android\"\n[[case]]\nname = \"one\"\nkind = \"{kind}\"\n{body}");
        let file = CaseFile::parse("android", &text).unwrap();
        run_case(&file, &file.cases[0], Driver::Direct).err().unwrap()
    }

    #[test]
    fn a_change_on_a_phone_in_a_negative_case_fails() {
        let failure = failure_of("negative", DELETES);

        assert!(failure.contains("a negative case changed a phone"), "{failure}");
        assert!(failure.contains("- My phone — Internal a.jpg size 3"), "{failure}");
    }

    #[test]
    fn a_phones_expectation_that_does_not_hold_is_reported() {
        for (said, expected, found) in [
            ("path = \"a.jpg\", size = 3", "a.jpg size 3", "nothing"),
            ("path = \"a.jpg\", folder = true", "a.jpg folder", "nothing"),
            ("path = \"a.jpg\", text = \"x\"", "a.jpg text \"x\"", "nothing"),
        ] {
            let failure =
                failure_of("positive", &format!("{DELETES}phone = [{{ zone = \"My phone — Internal\", {said} }}]\n"));

            assert_eq!(failure, format!("expected My phone — Internal {expected}, found {found}"));
        }
        let kept = DELETES.replace("confirm", "cancel");
        let failure = failure_of(
            "negative",
            &format!("{kept}phone = [{{ zone = \"My phone — Internal\", path = \"a.jpg\", absent = true }}]\n"),
        );
        assert_eq!(failure, "expected My phone — Internal a.jpg absent, found a file of 3 bytes");
    }

    #[test]
    fn a_serial_number_that_reaches_a_golden_fails_the_case() {
        // The fake's serial number is `FAKE-` and its name: a phone of such a name stands in for a leak.
        let failure = failure_of("positive", &DELETES.replace("My phone", "FAKE-My phone"));

        assert_eq!(failure, "a golden would hold a serial number or a key of a phone");
    }

    #[test]
    fn a_zones_key_that_reaches_a_golden_fails_the_case() {
        // As above: a phone named as a key is.
        let failure = failure_of("positive", &DELETES.replace("My phone", "phone:0123456789abcdef"));

        assert_eq!(failure, "a golden would hold a serial number or a key of a phone");
        assert!(phones::holds_a_key("key=phone:0123456789abcdef:65537"));
        assert!(!phones::holds_a_key("zones-changed [Disk, My phone:core.source.locked]"));
    }

    const CARD: &str = "[[case.dir]]\npath = \"home/c/CARD\"\n[[case.disk]]\nname = \"CARD\"\nkind = \"removable\"\nroot = \"c/CARD\"\n\
                        [[case.step]]\ndo = \"open-zone\"\npanel = \"left\"\nzone = \"CARD\"\n[case.expect]\n";

    #[test]
    fn a_key_of_a_disk_that_reaches_a_golden_fails_the_case() {
        // The id of the fake disk is `fakedisk0` and the key of a zone not mounted begins `unmounted:`: a disk named so
        // stands for a leak.
        for leak in ["fakedisk0", "unmounted:x"] {
            let failure = failure_of("positive", &CARD.replace("CARD", leak));

            assert_eq!(failure, "a golden would hold the id or the key of a disk", "{leak}");
        }
    }

    #[test]
    fn a_refusal_of_a_disk_never_asked_for_fails_the_case() {
        let body = CARD.replace("root = \"c/CARD\"\n", "root = \"c/CARD\"\nrefuses = { unmount = \"no-answer\" }\n");
        let text = format!("feature = \"volumes\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{body}");
        let file = CaseFile::parse("volumes", &text).unwrap();

        let ran = std::panic::catch_unwind(|| run_case(&file, &file.cases[0], Driver::Direct).is_ok());

        let said = ran.expect_err("a case that proved nothing");
        let said = said.downcast_ref::<String>().expect("the words of `assert_kept`");
        assert!(said.contains("never asked") && said.contains("Unmount"), "{said}");
    }

    #[test]
    fn a_fault_that_never_happens_fails_the_case() {
        let body =
            DELETES.replace("[[case.phone.storage]]", "fail = { unplug = { on = \"move\" } }\n[[case.phone.storage]]");
        let text = format!("feature = \"android\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{body}");
        let file = CaseFile::parse("android", &text).unwrap();

        let ran = std::panic::catch_unwind(|| run_case(&file, &file.cases[0], Driver::Direct).is_ok());

        let said = ran.expect_err("a case that proved nothing");
        let said = said.downcast_ref::<String>().expect("the words of `assert_kept`");
        assert!(said.contains("what never happened") && said.contains("MoveObject"), "{said}");
        assert!(said.ends_with("the broken rules: []"), "{said}");
    }

    #[test]
    fn a_change_in_a_negative_case_fails() {
        assert!(judge(CaseKind::Negative, "~ home/a.txt").is_err());
        assert_eq!(judge(CaseKind::Positive, "~ home/a.txt"), Ok("tree changed\n    ~ home/a.txt".to_owned()));
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_question_lines_name_the_fields_and_mark_the_default() {
        let asked = Event::QuestionAsked { question: Box::new(form()) };
        let closed = Event::QuestionClosed { question: QuestionId::new(1) };
        let names = crate::lines::Names::new();

        assert_eq!(
            crate::lines::event_line(&asked, &names, Path::new("/root")),
            "question-asked id=1 kind=form title=demo.ask.title() fields=[name:text kind:choice password:secret open:check] answers=[confirm* cancel]"
        );
        assert_eq!(crate::lines::event_line(&closed, &names, Path::new("/root")), "question-closed id=1");
    }

    #[test]
    fn a_refused_answer_names_its_fields() {
        let problem = |field: &str, key: &str| FieldProblem {
            field: FieldId::new(field).unwrap(),
            text: Text::new(TextKey::new(key).unwrap()).with("name", TextArg::Text("Photos".to_owned())),
        };
        let refusal =
            CommandError::InvalidFields { problems: vec![problem("name", "core.field.problem.taken")] }.refusal();

        assert_eq!(
            run::refusal_line(&refusal, Path::new("/root")),
            "refused invalid-fields name=core.field.problem.taken(name=Photos)"
        );
    }

    #[test]
    fn an_answer_is_written_with_its_values_in_the_fields_order() {
        let step = Step::Answer {
            answer: "confirm".to_owned(),
            for_all: true,
            values: [
                ("open".to_owned(), CaseValue::Check(true)),
                ("name".to_owned(), CaseValue::Text("albums".to_owned())),
                ("password".to_owned(), password()),
            ]
            .into(),
        };
        let Step::Answer { answer, for_all, values } = &step else { unreachable!() };

        assert_eq!(
            answer::answer_words(answer, *for_all, values, Some(&form())),
            "answer confirm for-all name=albums password=<secret> open=true"
        );
    }

    #[test]
    fn an_expectation_that_holds_is_its_report_line() {
        let tree = sandbox();

        let size = check_expected(tree.root(), &Expected { size: Some(3), ..expected("home/a.txt") });
        let folder = check_expected(tree.root(), &Expected { folder: Some(true), ..expected("home") });
        let absent = check_expected(tree.root(), &Expected { absent: Some(true), ..expected("home/gone") });

        assert_eq!(size, Ok("home/a.txt size 3".to_owned()));
        assert_eq!(folder, Ok("home folder".to_owned()));
        assert_eq!(absent, Ok("home/gone absent".to_owned()));
        assert_eq!(judge(CaseKind::Negative, ""), Ok("tree unchanged".to_owned()));
    }

    #[test]
    fn a_failed_act_names_its_zone_and_its_reason() {
        let reason = text("core.disk.in-use").with("zone", TextArg::Text("STICK".to_owned()));
        let event = Event::ZoneActFailed { zone: ZoneId::new(4), reason };
        let zones = crate::lines::ZoneNames::from([(ZoneId::new(4), "STICK".to_owned())]);
        let line_in = crate::lines::event_line_in(&event, &crate::lines::Names::new(), &zones, Path::new("/root"));

        assert_eq!(line_in, "zone-act-failed zone=STICK reason=core.disk.in-use(zone=STICK)");
        assert_eq!(line_of(&event, "/root"), "zone-act-failed zone=4 reason=core.disk.in-use(zone=STICK)");
    }

    #[test]
    fn the_operation_lines_name_phase_and_items() {
        let title = text("core.operation.title.copy").with("count", TextArg::Count(2));
        let started = Event::OperationStarted { operation: OperationId::new(3), kind: OperationKind::Copy, title };
        let progress = |phase, items_done, items_total| Event::OperationProgress {
            operation: OperationId::new(3),
            progress: OperationProgress {
                phase,
                items_done,
                items_total,
                bytes_done: ByteSize::new(4096),
                bytes_total: Some(ByteSize::new(8192)),
                current: Some("a.txt".to_owned()),
                seconds_left: Some(9),
                written_to: None,
            },
        };
        let report = OperationReport {
            items_done: 1,
            lines: vec![
                ReportLine { kind: LineKind::Skipped, text: named("core.report.skipped.answered", "a.txt") },
                ReportLine { kind: LineKind::KeptPartly, text: named("core.report.kept-partly", "b.txt") },
            ],
            ..OperationReport::default()
        };
        let failed = OperationOutcome::Failed { reason: text("core.report.failed.failed"), report: report.clone() };
        let refused = OperationOutcome::Refused { reason: text("core.operation.refused.read-only") };

        assert_eq!(
            line_of(&started, "/root"),
            "operation-started id=3 kind=copy title=core.operation.title.copy(count=2)"
        );
        assert_eq!(
            line_of(&progress(Phase::Planning, 0, None), "/root"),
            "operation-progress id=3 phase=planning items=0/?"
        );
        assert_eq!(
            line_of(&progress(Phase::Acting, 1, Some(2)), "/root"),
            "operation-progress id=3 phase=acting items=1/2"
        );
        assert_eq!(
            line_of(&finished(OperationOutcome::Done { report }), "/root"),
            "operation-finished id=3 outcome=done display=strip summary=core.outcome.copy.done() \
             lines=[skipped:core.report.skipped.answered(name=a.txt) kept-partly:core.report.kept-partly(name=b.txt)]"
        );
        assert_eq!(
            line_of(&finished(failed), "/root"),
            "operation-finished id=3 outcome=failed display=strip summary=core.outcome.copy.done() \
             lines=[skipped:core.report.skipped.answered(name=a.txt) kept-partly:core.report.kept-partly(name=b.txt)] \
             reason=core.report.failed.failed()"
        );
        assert_eq!(
            line_of(&finished(refused), "/root"),
            "operation-finished id=3 outcome=refused display=dialog summary=core.outcome.copy.done() lines=[] \
             reason=core.operation.refused.read-only()"
        );
    }

    #[test]
    fn a_case_volume_is_answered_for_the_sandbox() {
        let text = "feature = \"file-operations\"\n[[case]]\nname = \"msdos\"\nkind = \"negative\"\n\
                    [case.volume]\nfile-system = \"msdos\"\nfile-size-bits = 32\n[case.expect]\n";
        let file = CaseFile::parse("file-operations", text).unwrap();
        let tree = sandbox();

        let facts = volumes_of(&file.cases[0], tree.root()).unwrap().facts(&tree.root().join("home")).unwrap();

        assert_eq!(facts.file_system, "msdos");
        assert_eq!(facts.limits.case, CaseRule::Insensitive);
        assert_eq!(facts.limits.max_file_size, Some(ByteSize::new((1 << 32) - 1)));
    }

    /// What came to the panels of a phone that went while a file was sent, as a line of words: the operation's thread
    /// and the bus's race.
    fn in_one_order(came: &[&str]) -> Vec<String> {
        let (disk, phone) = (ZoneId::new(1), ZoneId::new(2));
        let shown = |zone: ZoneId, listing: ListingState| PanelView {
            zone,
            space: None,
            folder: PathView { segments: Vec::new(), start: PathStart::ZoneRoot },
            total: 0,
            rows: RowWindow { first: 0, entries: Vec::new() },
            cursor: None,
            selected: 0,
            sort: Sort::default(),
            listing,
            status: text("core.panel.loading"),
            stale: false,
            filter: FilterView::default(),
            favourite: None,
        };
        let event = |word: &&str| match *word {
            "closed" => Event::QuestionClosed { question: QuestionId::new(1) },
            "finished" => finished(OperationOutcome::Cancelled { report: OperationReport::default() }),
            "zones" => Event::ZonesChanged { zones: Vec::new() },
            "left" => Event::PanelChanged { panel: PanelId::Left, view: shown(disk, ListingState::Ready) },
            "refused" => Event::OpenFailed { panel: PanelId::Right, reason: text("core.source.gone") },
            "phone" => Event::PanelChanged { panel: PanelId::Right, view: shown(phone, ListingState::Loading) },
            _ => Event::PanelChanged { panel: PanelId::Right, view: shown(disk, ListingState::Ready) },
        };
        let at_home = |event: &Event| matches!(event, Event::PanelChanged { view, .. } if view.zone == disk);
        let ordered = phones::in_order(came.iter().map(event).collect(), |panel| panel == PanelId::Right, at_home);
        ordered.iter().map(|event| line_of(event, "/root").split(" folder").next().unwrap().to_owned()).collect()
    }

    #[test]
    fn a_phone_that_goes_is_written_in_one_order_whichever_thread_was_first() {
        let operation_first =
            in_one_order(&["closed", "finished", "phone", "left", "phone", "refused", "zones", "home"]);
        let zones_first = in_one_order(&["zones", "zones", "home", "closed", "finished", "left"]);

        assert_eq!(operation_first, zones_first);
        let words: Vec<&str> = operation_first.iter().map(|line| line.split(' ').next().unwrap()).collect();
        assert_eq!(words, ["question-closed", "operation-finished", "zones-changed", "panel-changed", "panel-changed"]);
        assert_eq!(operation_first[3..], ["panel-changed panel=Left", "panel-changed panel=Right"]);
    }

    /// The lines of a case whose phone, locked at first, is told by `step` that its files are allowed.
    fn lines_allowed_by(step: &str) -> Vec<String> {
        let text = format!(
            "feature = \"android\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n\
             [[case.phone]]\nname = \"My phone\"\nstate = \"locked\"\n[[case.phone.storage]]\nname = \"Internal\"\n\
             [[case.step]]\ndo = \"{step}\"\nphone = \"My phone\"\n[case.expect]\n"
        );
        let file = CaseFile::parse("android", &text).unwrap();
        run_case(&file, &file.cases[0], Driver::Direct).unwrap().0
    }

    #[test]
    fn a_phone_that_left_is_told_from_one_that_stayed() {
        let (stayed, left) = (lines_allowed_by("unlock"), lines_allowed_by("allow-access"));

        assert_eq!(stayed[2], "    phone My phone opened=1");
        assert_eq!(left[2], "    phone My phone opened=2");
    }

    /// The lines of the one case of `feature` with this `body`, played directly.
    fn lines_of(feature: &str, body: &str) -> Vec<String> {
        let text = format!("feature = \"{feature}\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{body}");
        let file = CaseFile::parse(feature, &text).unwrap();
        run_case(&file, &file.cases[0], Driver::Direct).unwrap().0
    }

    /// `docs` of the home folder left, then moved to the Trash with its panel at home.
    const DOCS_DELETED: &str = "[[case.step]]\ndo = \"parent\"\npanel = \"left\"\n\
                                [[case.step]]\ndo = \"run\"\npanel = \"left\"\naction = \"file-operations.trash\"\n\
                                [[case.step]]\ndo = \"answer\"\nanswer = \"confirm\"\n";

    /// `docs` opened in the left panel.
    const DOCS_OPENED: &str = "[[case.file]]\npath = \"home/docs/a.txt\"\n\
                               [[case.step]]\ndo = \"open\"\npanel = \"left\"\nname = \"docs\"\n";

    #[test]
    fn the_favourites_removed_are_named_as_the_window_hears_them() {
        let added = "[[case.step]]\ndo = \"command\"\npanel = \"left\"\ncommand = \"add-favourite\"\n\
                     [[case.step]]\ndo = \"answer\"\nanswer = \"confirm\"\nvalues = { name = \"Papers\" }\n";

        let lines = lines_of("navigation", &format!("{DOCS_OPENED}{added}{DOCS_DELETED}[case.expect]\n"));

        let removed = "favourites-changed tabs=[] read-only=false \
                       removed=core.favourites.removed(names=[core.picker.name(name=Papers)])";
        assert!(lines.iter().any(|line| line.trim() == removed), "{lines:#?}");
    }

    #[test]
    fn a_step_that_shows_the_history_ends_once_its_gone_folders_are_marked() {
        let shown = "[[case.step]]\ndo = \"command\"\npanel = \"left\"\ncommand = \"show-history\"\n\
                     [[case.step]]\ndo = \"pick\"\nlabel = \"docs\"\n[case.expect]\n";

        let lines = lines_of("navigation", &format!("{DOCS_OPENED}{DOCS_DELETED}{shown}"));

        let at = lines.iter().position(|line| line.contains("step 6 pick docs")).unwrap();
        assert!(lines[at - 1].contains("docs:missing"), "{lines:#?}");
        assert_eq!(lines[at + 1].trim(), "refused place-missing");
    }

    #[test]
    fn the_android_cases_hold() {
        assert_feature("android");
    }

    #[test]
    fn the_file_operations_cases_hold() {
        assert_feature("file-operations");
    }

    #[test]
    fn the_hotkeys_cases_hold() {
        assert_feature("hotkeys");
    }

    #[test]
    fn the_navigation_cases_hold() {
        assert_feature("navigation");
    }

    #[test]
    fn the_panels_cases_hold() {
        if root_reads_a_locked_folder() {
            println!("skipped: root reads a folder of mode 000");
            return;
        }
        assert_feature("panels");
    }

    #[test]
    fn the_select_by_mask_cases_hold() {
        assert_feature("select-by-mask");
    }

    #[test]
    fn the_selection_cases_hold() {
        if root_reads_a_locked_folder() {
            println!("skipped: root reads a folder of mode 000");
            return;
        }
        assert_feature("selection");
    }

    #[test]
    fn the_sorting_cases_hold() {
        assert_feature("sorting");
    }

    #[test]
    fn the_commands_cases_hold() {
        assert_feature("commands");
    }

    #[test]
    fn the_demo_cases_hold() {
        assert_feature("demo");
    }

    #[test]
    fn the_viewer_cases_hold() {
        if root_reads_a_locked_folder() {
            println!("skipped: root reads a file of mode 000");
            return;
        }
        assert_feature("viewer");
    }

    #[test]
    fn the_volumes_cases_hold() {
        assert_feature("volumes");
    }

    #[test]
    fn every_case_file_has_its_test() {
        let features = CaseFile::features(&case_files_folder()).unwrap();

        assert_eq!(features, TESTED);
    }

    #[test]
    fn every_registered_module_has_a_case_file() {
        let modules = commander_app::module_ids().unwrap();
        let features = CaseFile::features(&case_files_folder()).unwrap();

        assert_eq!(missing_case_files(&modules, &features), Vec::<String>::new());
        assert_eq!(unknown_case_files(&modules, &features), Vec::<String>::new());
    }
}
