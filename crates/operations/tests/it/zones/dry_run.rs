//! A dry run of an operation that touches a phone: the Mac's paths checked on the disk, the phone's by their spelling
//! alone; the phone is asked nothing, and each act is logged with the zone it is on.

use std::fs;

use commander_core::{
    DeleteMode, Destination, LineKind, OPERATION_REFUSED_NOT_PLAIN, Operation, OperationReport, ReportLine, TextArg,
    core_text,
};
use commander_operations::{DryRun, JsonlRunLog, Reach, RunId};
use commander_testing::{MemoryZoneFiles, Node, ScriptedQuestions};

use super::support::{PHONE_NAME, Sides, copy_of, mac, missing, on_phone, sides};

fn both() -> Sides {
    sides(&[Node::File("b.txt", 1), Node::Folder("dst")], MemoryZoneFiles::new(&[("/DCIM/a.jpg", b"abc")]))
}

/// Runs `operations` dry, one after the other; their reports and the log's lines.
fn dry(sides: &Sides, operations: &[Operation]) -> (Vec<OperationReport>, Vec<serde_json::Value>) {
    let run = RunId::new(commander_core::Timestamp::from_secs(1), 1);
    let folder = fs::canonicalize(sides.sandbox.tree.root()).unwrap().join("logs");
    let log = JsonlRunLog::create(&folder, &run).unwrap();
    let path = log.path().to_path_buf();
    let executor = sides.executor_on(Reach::DryRun(DryRun::new(Some(log), |error| unreachable!("{error}"))));
    let questions = ScriptedQuestions::new(Vec::new());
    let reports = operations.iter().map(|operation| sides.run_on(&executor, operation, &questions).unwrap()).collect();
    assert_eq!(questions.questions(), []);
    let lines = fs::read_to_string(path).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    (reports, lines)
}

mod negative {
    use super::*;

    #[test]
    fn a_dry_run_asks_the_phone_nothing_and_asks_no_question() {
        // Nor is the rule of the zones asked: what would be done is logged where nothing may be.
        let sides = both().read_only();
        let copy = sides.copy(&["/DCIM/a.jpg"], "dst");
        let delete = Operation::Delete { items: vec![on_phone("/DCIM/a.jpg")], mode: DeleteMode::Permanent };

        let (reports, _) = dry(&sides, &[copy, delete]);

        assert_eq!(reports, vec![OperationReport { dry_run: true, ..OperationReport::default() }; 2]);
        assert_eq!(sides.phone.calls(), []);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_path_that_is_not_plain_is_a_refused_line() {
        let sides = both();
        let operation = sides.copy(&["/DCIM/../a.jpg", "/DCIM/a.jpg", "/DCIM/a\0.jpg", "/"], "dst");

        let (reports, log) = dry(&sides, &[operation]);

        let refused = |path: &str| ReportLine {
            kind: LineKind::Refused,
            text: core_text(OPERATION_REFUSED_NOT_PLAIN).with("path", TextArg::Path(path.to_owned())),
        };
        assert!(reports[0].dry_run);
        assert_eq!(reports[0].lines, [refused("/DCIM/../a.jpg"), refused("/DCIM/a\0.jpg"), refused("/")]);
        let checks: Vec<_> = log[0]["acts"].as_array().unwrap().iter().map(|act| act["check"].clone()).collect();
        assert_eq!(checks, ["refused", "ok", "refused", "refused"]);
        assert_eq!(log[0]["acts"][0]["reason"], "not-plain");
        assert_eq!(sides.phone.calls(), []);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_path_of_the_macs_is_checked_on_the_disk() {
        let sides = both();

        let (reports, log) = dry(&sides, &[sides.copy(&["/DCIM/a.jpg"], "nowhere")]);

        let nowhere = missing(&sides.sandbox.home("nowhere").to_string_lossy());
        assert_eq!(reports[0].lines, [ReportLine { kind: LineKind::Refused, text: nowhere }]);
        assert_eq!(log[0]["acts"][0]["reason"], "missing");
        sides.the_phone_is_untouched();
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_log_names_the_zone_before_its_path() {
        let sides = both();
        let mut file = sides.sandbox.at("b.txt");
        file.zone = mac();
        let from_the_phone = sides.copy(&["/DCIM/a.jpg"], "dst");
        let to_the_phone = copy_of(vec![file], on_phone("/DCIM"));
        let items = vec![on_phone("/DCIM/a.jpg")];
        let into_a_new_one = Operation::MoveToNewFolder { items, parent: on_phone("/DCIM"), name: "new".to_owned() };
        let to = Destination::As { folder: on_phone("/DCIM"), name: "c.jpg".into() };
        let renamed = Operation::Move {
            items: vec![on_phone("/DCIM/a.jpg")],
            to,
            options: commander_core::CopyOptions::default(),
        };

        let (reports, log) = dry(&sides, &[from_the_phone, to_the_phone, into_a_new_one, renamed]);

        assert!(reports.iter().all(|report| report.dry_run && report.lines.is_empty()));
        let on_the_phone = |path: &str| format!("{PHONE_NAME}:{path}");
        let on_the_mac = |path: &str| sides.sandbox.home(path).to_string_lossy().into_owned();
        let act = |act: &str, from: String, to: String| serde_json::json!({ "act": act, "from": from, "to": to, "check": "ok" });
        assert_eq!(log[0]["seq"], 1);
        assert_eq!(log[0]["operation"], "copy");
        assert_eq!(log[0]["acts"][0], act("copy", on_the_phone("/DCIM/a.jpg"), on_the_mac("dst/a.jpg")));
        assert_eq!(log[1]["acts"][0], act("copy", on_the_mac("b.txt"), on_the_phone("/DCIM/b.txt")));
        assert_eq!(log[2]["acts"][0]["to"], on_the_phone("/DCIM/new"));
        let moved = act("move-to-new-folder", on_the_phone("/DCIM/a.jpg"), on_the_phone("/DCIM/new/a.jpg"));
        assert_eq!(log[2]["acts"][1], moved);
        assert_eq!(log[3]["acts"][0], act("rename", on_the_phone("/DCIM/a.jpg"), on_the_phone("/DCIM/c.jpg")));
        assert_eq!(sides.phone.calls(), []);
        sides.the_phone_is_untouched();
    }
}
