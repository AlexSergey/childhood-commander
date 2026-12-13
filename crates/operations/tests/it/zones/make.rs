//! A new folder and a new file on a zone off the disk: the name asked, the zone's word on a name that is taken, and
//! what is said of one that stopped.

use std::path::Path;
use std::sync::{Arc, Weak};

use commander_core::{
    AnswerKey, CancelToken, CharacterRule, CoreKey, EntryKind, FieldValue, LimitProblem, LineKind, NameProblem,
    NamePurpose, NameSet, OPERATION_REFUSED_DEVELOPMENT, OPERATION_REFUSED_READ_ONLY_ZONE, OPERATION_ZONE_GONE,
    Operation, OperationError, OperationReport, Phase, REPORT_LEFT_UNFINISHED, ReportLine, SourceError, Text, TextArg,
    ZoneError, ZoneFiles, core_text, name_question,
};
use commander_testing::{
    LeftBehind, MemoryNode, MemoryZoneFiles, ScriptedQuestions, ScriptedReply, ZoneCall, ZoneCallKind,
};

use super::rename::take_away;
use super::support::{PHONE_NAME, Sides, failed, failed_with, file, missing, on_phone, problems, sides};
use crate::copying::{cancelled, key};
use crate::support::{Meanwhile, confirm};

const BOTH: [NamePurpose; 2] = [NamePurpose::NewFolder, NamePurpose::NewFile];

/// The folder `/DCIM` with `a.jpg`.
fn pictures() -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[]).with_node("/DCIM/a.jpg", file(b"abc"))
}

fn make(purpose: NamePurpose, parent: &str) -> Operation {
    let (parent, name) = (on_phone(parent), "New".to_owned());
    match purpose {
        NamePurpose::NewFile => Operation::MakeFile { parent, name },
        _ => Operation::MakeFolder { parent, name },
    }
}

/// The act that makes `path`.
fn made(purpose: NamePurpose, path: &str) -> ZoneCall {
    match purpose {
        NamePurpose::NewFile => ZoneCall::WriteNew { path: path.into(), bytes: 0 },
        _ => ZoneCall::MakeFolder(path.into()),
    }
}

fn act(purpose: NamePurpose) -> ZoneCallKind {
    if purpose == NamePurpose::NewFile { ZoneCallKind::WriteNew } else { ZoneCallKind::MakeFolder }
}

pub(super) fn name(value: &str) -> ScriptedReply {
    confirm(&[("name", FieldValue::Text(value.to_owned()))])
}

pub(super) fn names(values: &[&str]) -> ScriptedQuestions {
    ScriptedQuestions::new(values.iter().map(|value| name(value)).collect())
}

fn named(key: CoreKey, name: &str) -> Text {
    core_text(key).with("name", TextArg::Text(name.to_owned()))
}

pub(super) fn of_the_phone(key: CoreKey) -> Text {
    core_text(key).with("zone", TextArg::Text(PHONE_NAME.to_owned()))
}

/// The line of `x`, which may be left at `/DCIM/x`.
fn left() -> ReportLine {
    let text = named(REPORT_LEFT_UNFINISHED, "x")
        .with("zone", TextArg::Text(PHONE_NAME.to_owned()))
        .with("left", TextArg::Path("/DCIM/x".to_owned()));
    ReportLine { kind: LineKind::Failed, text }
}

fn failure(kind: &str) -> ZoneError {
    ZoneError::Failed { kind: kind.to_owned() }
}

/// What `operation` ends with, refused before any question; nothing changed.
#[track_caller]
pub(super) fn refused_unasked(sides: &Sides, operation: &Operation) -> Text {
    let questions = names(&["x"]);
    let ran = sides.run(operation, &questions);
    assert_eq!(questions.questions(), []);
    sides.nothing_changed();
    match ran.result {
        Err(OperationError::Refused { reason }) => reason,
        other => unreachable!("{other:?}"),
    }
}

/// `x` made in `/DCIM` of `phone`, which ends failed after its one question: the reason and the report.
#[track_caller]
fn failed_once(purpose: NamePurpose, phone: &Arc<MemoryZoneFiles>) -> (Text, OperationReport) {
    let questions = names(&["x"]);
    let ran = sides(&[], Arc::clone(phone)).run(&make(purpose, "/DCIM"), &questions);
    assert_eq!(questions.questions().len(), 1);
    phone.assert_kept();
    let (reason, report) = failed(ran.result);
    assert_eq!((report.items_done, &report.land_on), (0, &None));
    assert!(!reason.key().as_str().contains("refused"), "{reason:?}");
    (reason, report)
}

mod negative {
    use super::*;

    #[test]
    fn a_read_only_zone_is_refused() {
        for purpose in BOTH {
            let sides = sides(&[], pictures().with_facts(|facts| facts.read_only = true));
            let reason = refused_unasked(&sides, &make(purpose, "/DCIM"));
            assert_eq!(reason, of_the_phone(OPERATION_REFUSED_READ_ONLY_ZONE));
        }
    }

    #[test]
    fn a_zone_the_rule_does_not_name_is_refused() {
        for purpose in BOTH {
            let sides = sides(&[], pictures()).read_only();
            assert_eq!(refused_unasked(&sides, &make(purpose, "/DCIM")), of_the_phone(OPERATION_REFUSED_DEVELOPMENT));
            assert_eq!(sides.phone.calls(), []);
        }
    }

    #[test]
    fn a_folder_that_is_not_there_is_refused() {
        for purpose in BOTH {
            assert_eq!(refused_unasked(&sides(&[], pictures()), &make(purpose, "/gone")), missing("/gone"));
            let reason = refused_unasked(&sides(&[], pictures()), &make(purpose, "/DCIM/a.jpg"));
            assert_eq!(reason.key().as_str(), "core.operation.refused.unreadable");
        }
    }

    #[test]
    fn cancel_makes_nothing() {
        for purpose in BOTH {
            let sides = sides(&[], pictures());
            let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);

            let report = cancelled(sides.run(&make(purpose, "/DCIM"), &questions).result);

            assert_eq!(report, OperationReport::default());
            sides.nothing_changed();
        }
    }

    #[test]
    fn a_run_cancelled_in_the_question_makes_nothing() {
        for purpose in BOTH {
            let (sides, token) = (sides(&[], pictures()), CancelToken::new());
            let questions = Meanwhile::new(vec![name("x")], 0, || token.cancel());

            cancelled(sides.run_with(&token, &make(purpose, "/DCIM"), &questions, |_, _| {}).result);

            sides.nothing_changed();
        }
    }

    #[test]
    fn a_taken_name_in_another_case_is_asked_again_and_nothing_is_written() {
        for purpose in BOTH {
            // The field knows another case, the zone alone the other form of an accent.
            let phone = pictures().with_node("/DCIM/\u{439}", file(b"1")).ignoring_case();
            let sides = sides(&[], phone);
            let questions = names(&["A.JPG", "\u{438}\u{306}"]);

            cancelled(sides.run(&make(purpose, "/DCIM"), &questions).result);

            assert_eq!(questions.refused().len(), 1);
            let asked = questions.questions();
            assert_eq!(asked.len(), 2);
            assert_eq!(problems(&asked[1]), ["name: core.field.problem.taken"]);
            // Asked of the zone, which wrote nothing.
            assert_eq!(sides.phone.acts(), [made(purpose, "/DCIM/\u{438}\u{306}")]);
            assert_eq!(sides.phone.files().len(), 3);
            sides.phone.assert_kept();
        }
    }

    #[test]
    fn a_name_taken_after_the_question_is_asked_again() {
        for purpose in BOTH {
            let phone = Arc::new(pictures());
            let taken = || phone.write_over("/DCIM/x", file(b"his"));
            let questions = Meanwhile::new(vec![name("x"), name("y")], 0, taken);

            let report = sides(&[], Arc::clone(&phone)).run(&make(purpose, "/DCIM"), &questions).result.unwrap();

            assert_eq!(report.land_on, Some("y".into()));
            let kind = if purpose == NamePurpose::NewFile { EntryKind::File } else { EntryKind::Folder };
            let taken = NameSet::new(["a.jpg".to_owned(), "x".to_owned()]);
            let problem = commander_core::FieldProblem {
                field: commander_core::FieldId::new("name").unwrap(),
                text: NameProblem::Taken.text("x"),
            };
            let again = name_question(purpose, "x", kind, taken).with_problems(vec![problem]);
            assert_eq!(questions.questions()[1], again);
            assert_eq!(phone.files().get(Path::new("/DCIM/x")), Some(&file(b"his")));
            phone.assert_kept();
        }
    }

    #[test]
    fn a_name_the_phone_refuses_is_asked_again() {
        for purpose in BOTH {
            let windows = |facts: &mut commander_core::ZoneFacts| facts.limits.characters = CharacterRule::Windows;
            let sides = sides(&[], pictures().with_facts(windows));
            let questions = names(&["a:b", "ab"]);

            let report = sides.run(&make(purpose, "/DCIM"), &questions).result.unwrap();

            assert_eq!(report.land_on, Some("ab".into()));
            let key = LimitProblem::InvalidCharacter { character: ':' }.text("a:b").key().as_str().to_owned();
            assert_eq!(problems(&questions.questions()[1]), [format!("name: {key}")]);
            assert_eq!(sides.phone.acts(), [made(purpose, "/DCIM/ab")]);
            sides.phone.assert_kept();
        }
    }

    #[test]
    fn a_lost_answer_is_unknown() {
        for purpose in BOTH {
            let phone = Arc::new(pictures().losing_the_answer(act(purpose), 1));

            let (reason, report) = failed_once(purpose, &phone);

            assert_eq!(reason, Text::new(SourceError::Silent.text()));
            let unknown = failed_with(&ZoneError::Unconfirmed, "x", PHONE_NAME);
            let lines = if purpose == NamePurpose::NewFile { vec![left(), unknown] } else { vec![unknown] };
            assert_eq!(report.lines, lines);
            // Never looked for by its name, never removed.
            assert_eq!(phone.acts(), [made(purpose, "/DCIM/x")]);
        }
    }

    #[test]
    fn whatever_says_no_end_of_the_act_is_unknown() {
        for purpose in BOTH {
            for error in [ZoneError::Gone, ZoneError::Silent, ZoneError::Busy, ZoneError::Locked] {
                let phone = Arc::new(pictures().failing(act(purpose), error.clone()));

                let (reason, report) = failed_once(purpose, &phone);

                assert_eq!(report.lines, [failed_with(&ZoneError::Unconfirmed, "x", PHONE_NAME)], "{error:?}");
                if error == ZoneError::Gone {
                    assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
                }
            }
        }
    }

    #[test]
    fn a_refusal_of_the_zone_fails_with_its_words() {
        for purpose in BOTH {
            let phone = Arc::new(pictures().failing(act(purpose), ZoneError::NoSpace));

            let (reason, report) = failed_once(purpose, &phone);

            assert_eq!(reason, ZoneError::NoSpace.text("x", PHONE_NAME));
            assert_eq!((report.lines, phone.files().len()), (Vec::new(), 2));
        }
    }

    #[test]
    fn a_folder_taken_away_in_the_question_is_the_one_named() {
        for purpose in BOTH {
            let phone = Arc::new(MemoryZoneFiles::new(&[]).with_node("/DCIM", MemoryNode::Folder));
            let token = CancelToken::new();
            let item = phone.look(Path::new("/DCIM"), &token).unwrap().unwrap();
            let gone = || commander_testing::remove_item(phone.as_ref(), &item).unwrap();
            let questions = Meanwhile::new(vec![name("x")], 0, gone);

            let ran = sides(&[], Arc::clone(&phone)).run(&make(purpose, "/DCIM"), &questions);

            assert_eq!(ran.result, Err(OperationError::Refused { reason: missing("/DCIM") }));
            assert!(phone.files().is_empty());
            phone.assert_kept();

            // And right before the act.
            let phone = Arc::new_cyclic(|phone: &Weak<MemoryZoneFiles>| {
                let phone = Weak::clone(phone);
                let empty = MemoryZoneFiles::new(&[]).with_node("/DCIM", MemoryNode::Folder);
                empty.watching(act(purpose), 1, move || take_away(&phone.upgrade().unwrap(), "/DCIM"))
            });
            let ran = sides(&[], Arc::clone(&phone)).run(&make(purpose, "/DCIM"), &names(&["x"]));
            assert_eq!(failed(ran.result).0, ZoneError::NotFound.text("DCIM", PHONE_NAME));
            phone.assert_kept();
        }
    }

    #[test]
    fn a_folder_that_is_not_as_sent_is_named_as_left_and_never_removed() {
        for kind in ["put-elsewhere", "not-as-sent"] {
            let phone = Arc::new(pictures().failing(ZoneCallKind::MakeFolder, failure(kind)));

            let (reason, report) = failed_once(NamePurpose::NewFolder, &phone);

            assert_eq!(reason, failure(kind).text("x", PHONE_NAME));
            assert_eq!(report.lines, [left()]);
            assert_eq!(phone.acts(), [made(NamePurpose::NewFolder, "/DCIM/x")]);
        }
    }

    #[test]
    fn of_a_file_that_stopped_only_what_was_handed_back_is_removed_once() {
        let file = made(NamePurpose::NewFile, "/DCIM/x");
        let removed = ZoneCall::Remove("/DCIM/x".into());
        for (behind, lines, acts) in [
            (LeftBehind::Nothing, Vec::new(), vec![file.clone()]),
            (LeftBehind::Unknown, vec![left()], vec![file.clone()]),
            // Its entry is listed on after the delete.
            (LeftBehind::TheItem, vec![left()], vec![file, removed]),
        ] {
            let phone = Arc::new(pictures().stopping_after(0, failure("odd"), behind));

            let (reason, report) = failed_once(NamePurpose::NewFile, &phone);

            assert_eq!(reason, failure("odd").text("x", PHONE_NAME), "{behind:?}");
            assert_eq!(report.lines, lines, "{behind:?}");
            assert_eq!(phone.acts(), acts, "{behind:?}");
        }
    }
}

mod positive {
    use super::*;

    /// `purpose` done in `parent`, and its report.
    #[track_caller]
    fn lands(purpose: NamePurpose, parent: &str, at: &str) -> Arc<MemoryZoneFiles> {
        let phone = Arc::new(pictures());

        let ran = sides(&[], Arc::clone(&phone)).run(&make(purpose, parent), &names(&["x"]));

        let expected = OperationReport { items_done: 1, land_on: Some("x".into()), ..OperationReport::default() };
        assert_eq!(ran.result, Ok(expected));
        assert_eq!(phone.acts(), [made(purpose, at)]);
        let phases: Vec<Phase> = ran.progress.iter().map(|told| told.phase).collect();
        assert_eq!(phases, [Phase::Planning, Phase::Confirming, Phase::Acting]);
        phone.assert_kept();
        phone
    }

    #[test]
    fn makes_a_folder_and_lands_on_it() {
        let phone = lands(NamePurpose::NewFolder, "/DCIM", "/DCIM/x");
        assert_eq!(phone.files().get(Path::new("/DCIM/x")), Some(&MemoryNode::Folder));
        lands(NamePurpose::NewFolder, "/", "/x");
    }

    #[test]
    fn makes_an_empty_file_and_lands_on_it() {
        let phone = lands(NamePurpose::NewFile, "/DCIM", "/DCIM/x");
        let there = phone.files().remove(Path::new("/DCIM/x"));
        assert!(matches!(&there, Some(MemoryNode::File { bytes, .. }) if bytes.is_empty()), "{there:?}");
        lands(NamePurpose::NewFile, "/", "/x");
    }

    #[test]
    fn the_start_name_is_proposed_beside_the_names_that_are_there() {
        for (purpose, kind) in [(NamePurpose::NewFolder, EntryKind::Folder), (NamePurpose::NewFile, EntryKind::File)] {
            let (sides, questions) = (sides(&[], pictures()), ScriptedQuestions::new(Vec::new()));

            cancelled(sides.run(&make(purpose, "/DCIM"), &questions).result);

            let expected = name_question(purpose, "New", kind, NameSet::new(["a.jpg".to_owned()]));
            assert_eq!(questions.questions(), [expected]);
            sides.nothing_changed();
        }
    }
}
