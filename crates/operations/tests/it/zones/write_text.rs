//! A saved list on a zone off the disk: written under a hidden name and read back before it takes its own, the old list
//! whole until then; and where nothing can be renamed, only ever written to a free name.

use std::path::Path;
use std::sync::Arc;

use commander_core::{
    AnswerKey, ByteSize, CancelToken, CharacterRule, EntryKind, LimitProblem, LineKind, OPERATION_REFUSED_DEVELOPMENT,
    OPERATION_REFUSED_NOT_A_FILE, OPERATION_REFUSED_READ_ONLY_ZONE, OPERATION_ZONE_GONE, Operation, OperationError,
    OperationReport, Phase, Placing, QuestionBody, REPORT_FAILED_LIST_NOT_SURE, REPORT_KEPT_REPLACED,
    REPORT_LEFT_UNFINISHED, REPORT_ONE_OF_TWO, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_NOT_ITS_NAME,
    REPORT_SKIPPED_ONE_FILE, REPORT_SKIPPED_TWIN, ReportLine, SourceError, Text, TextArg, Timestamp, ZoneError,
    core_text,
};
use commander_testing::{
    LeftBehind, MemoryNode, MemoryZoneFiles, ScriptedQuestions, ScriptedReply, ZoneCall, ZoneCallKind,
};

use super::make::{of_the_phone, refused_unasked};
use super::rename::take_away;
use super::support::{PHONE_NAME, Sides, failed, failed_with, file, missing, on_phone, sides};
use super::to_phone::{bytes_at, odd, removed, rename, sent, watched};
use crate::copying::{cancelled, key, line};
use crate::support::{Meanwhile, Ran};

const LIST: &str = "/lists/s.txt";
const HIDDEN: &str = "/lists/.s.txt.ccpart-1-1";
const OLD: &str = "/lists/.s.txt.ccold-1-1";
const NUMBERED: &str = "/lists/s (2).txt";

/// What `saving` writes.
const TEXT: &[u8] = b"a.jpg\nb.jpg\n";

/// The folder `/lists` with nothing in it.
fn empty() -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[]).with_node("/lists", MemoryNode::Folder)
}

/// The same with the old list.
fn old() -> MemoryZoneFiles {
    empty().with_node(LIST, file(b"old\n"))
}

/// That zone, which cannot rename.
fn direct(zone: MemoryZoneFiles) -> MemoryZoneFiles {
    zone.with_facts(|facts| facts.placing = Placing::Direct)
}

fn save(parent: &str, name: &str, lines: &[&str]) -> Operation {
    let lines = lines.iter().map(|line| (*line).to_owned()).collect();
    Operation::WriteText { parent: on_phone(parent), name: name.to_owned(), lines }
}

fn saving() -> Operation {
    save("/lists", "s.txt", &["a.jpg", "b.jpg"])
}

/// The list saved on `phone`, each answer taken and no question more.
#[track_caller]
fn saved(phone: &Arc<MemoryZoneFiles>, replies: Vec<ScriptedReply>) -> Ran {
    let (asked, questions) = (replies.len(), ScriptedQuestions::new(replies));
    let ran = sides(&[], Arc::clone(phone)).run(&saving(), &questions);
    assert_eq!((questions.questions().len(), questions.refused()), (asked, Vec::new()));
    ran
}

#[track_caller]
fn holds(zone: &MemoryZoneFiles, path: &str, bytes: &[u8]) {
    assert_eq!(bytes_at(zone, path).as_deref(), Some(bytes), "{path}: {:?}", zone.files());
}

/// `key` for the list, with the phone's name.
fn of_the_list(key: commander_core::CoreKey, kind: LineKind) -> ReportLine {
    let text = |value: &str| TextArg::Text(value.to_owned());
    ReportLine { kind, text: core_text(key).with("name", text("s.txt")).with("zone", text(PHONE_NAME)) }
}

fn at(mut line: ReportLine, name: &str, path: &str) -> ReportLine {
    line.text = line.text.with(name, TextArg::Path(path.to_owned()));
    line
}

fn left(path: &str) -> ReportLine {
    at(of_the_list(REPORT_LEFT_UNFINISHED, LineKind::Failed), "left", path)
}

/// The end of a list that nobody vouches for.
fn not_sure() -> Text {
    of_the_list(REPORT_FAILED_LIST_NOT_SURE, LineKind::Failed).text
}

mod negative {
    use super::*;

    #[test]
    fn a_zone_that_takes_no_change_is_refused() {
        for build in [empty, || direct(empty())] {
            let sides = sides(&[], build().with_facts(|facts| facts.read_only = true));
            assert_eq!(refused_unasked(&sides, &saving()), of_the_phone(OPERATION_REFUSED_READ_ONLY_ZONE));
        }
        let sides = sides(&[], empty()).read_only();
        assert_eq!(refused_unasked(&sides, &saving()), of_the_phone(OPERATION_REFUSED_DEVELOPMENT));
        assert_eq!(sides.phone.calls(), []);
    }

    #[test]
    fn a_folder_that_is_not_there_and_a_name_the_zone_refuses_are_refused() {
        assert_eq!(refused_unasked(&sides(&[], empty()), &save("/gone", "s.txt", &[])), missing("/gone"));

        let windows = empty().with_facts(|facts| facts.limits.characters = CharacterRule::Windows);
        let reason = refused_unasked(&sides(&[], windows), &save("/lists", "a:b", &[]));
        assert_eq!(reason, LimitProblem::InvalidCharacter { character: ':' }.text("a:b"));
    }

    #[test]
    fn a_folder_at_the_name_refuses_the_run() {
        for build in [empty, || direct(empty())] {
            let sides = sides(&[], build().with_node("/lists/s.txt/x", file(b"x")));
            let reason = core_text(OPERATION_REFUSED_NOT_A_FILE).with("name", TextArg::Text("s.txt".to_owned()));
            assert_eq!(refused_unasked(&sides, &saving()), reason);
        }
    }

    /// `sides` after the list was not saved: no act, no file less.
    #[track_caller]
    fn untouched(sides: &Sides, questions: &ScriptedQuestions) {
        assert_eq!(questions.questions().len(), 1);
        sides.nothing_changed();
    }

    #[test]
    fn cancel_on_the_conflict_changes_nothing() {
        for build in [old, || direct(old())] {
            let (sides, questions) = (sides(&[], build()), ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]));
            assert_eq!(cancelled(sides.run(&saving(), &questions).result), OperationReport::default());
            untouched(&sides, &questions);
        }
    }

    #[test]
    fn a_run_cancelled_in_the_question_changes_nothing() {
        let (sides, token) = (sides(&[], old()), CancelToken::new());
        let questions = Meanwhile::new(vec![key(AnswerKey::Replace)], 0, || token.cancel());

        cancelled(sides.run_with(&token, &saving(), &questions, |_, _| {}).result);

        sides.nothing_changed();
    }

    #[test]
    fn skip_keeps_the_old_list() {
        let (sides, questions) = (sides(&[], old()), ScriptedQuestions::new(vec![key(AnswerKey::Skip)]));

        let report = sides.run(&saving(), &questions).result.unwrap();

        let lines = vec![line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "s.txt")];
        assert_eq!(report, OperationReport { lines, ..OperationReport::default() });
        untouched(&sides, &questions);
    }

    /// Its text is only in memory: were the old one deleted first, a failure would leave neither.
    #[test]
    fn a_list_never_replaces_on_a_phone_that_cannot_rename() {
        let phone = Arc::new(direct(old()));
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::KeepBoth)]);

        let report = sides(&[], Arc::clone(&phone)).run(&saving(), &questions).result.unwrap();

        let offered: Vec<AnswerKey> = questions.questions()[0].answers().iter().map(|answer| answer.key).collect();
        assert_eq!(offered, [AnswerKey::KeepBoth, AnswerKey::Skip, AnswerKey::Cancel]);
        assert_eq!((report.items_done, report.land_on), (1, Some("s (2).txt".into())));
        assert_eq!(phone.acts(), [sent(NUMBERED, 12)]);
        holds(&phone, LIST, b"old\n");
        holds(&phone, NUMBERED, TEXT);
        phone.assert_kept();
    }

    #[test]
    fn a_list_never_replaces_what_does_not_stand_alone() {
        let other = |key, other: &str| {
            let mut line = of_the_list(key, LineKind::Skipped);
            line.text = line.text.with("other", TextArg::Text(other.to_owned()));
            line
        };
        let two = || old().ignoring_case().with_second_entry(LIST, "S.TXT");
        let twins = || old().with_twin(LIST, "s (2).txt", file(b"twin"));
        for answer in [AnswerKey::Replace, AnswerKey::RenameExisting] {
            for (phone, said) in
                [(two(), other(REPORT_SKIPPED_ONE_FILE, "S.TXT")), (twins(), other(REPORT_SKIPPED_TWIN, "s (2).txt"))]
            {
                let (sides, questions) = (sides(&[], phone), ScriptedQuestions::new(vec![key(answer)]));
                assert_eq!(sides.run(&saving(), &questions).result.unwrap().lines, [said]);
                untouched(&sides, &questions);
            }

            // It is listed so, and has another name there; the one that has it is gone.
            let phone = Arc::new(twins());
            take_away(&phone, LIST);
            let before = (phone.acts(), phone.files());
            let questions = ScriptedQuestions::new(vec![key(answer)]);
            let save = save("/lists", "s (2).txt", &["a"]);
            let report = sides(&[], Arc::clone(&phone)).run(&save, &questions).result.unwrap();
            assert_eq!(report.lines.len(), 1);
            assert_eq!(report.lines[0].text.key().as_str(), REPORT_SKIPPED_NOT_ITS_NAME.as_str());
            assert_eq!((phone.acts(), phone.files()), before);
        }
    }

    #[test]
    fn an_unplug_while_writing_keeps_the_old_list() {
        let cut = |zone: MemoryZoneFiles| zone.stopping_after(3, ZoneError::Gone, LeftBehind::Unknown);
        let gone = || failed_with(&ZoneError::Gone, "s.txt", PHONE_NAME);

        let phone = Arc::new(cut(old()));
        let (reason, report) = failed(saved(&phone, vec![key(AnswerKey::Replace)]).result);
        assert_eq!((reason, report.items_done), (core_text(OPERATION_ZONE_GONE), 0));
        assert_eq!(report.lines, [left(HIDDEN), gone()]);
        assert_eq!(phone.acts(), [sent(HIDDEN, 3)]);
        holds(&phone, LIST, b"old\n");
        phone.assert_kept();

        let phone = Arc::new(cut(direct(empty())));
        let (_, report) = failed(saved(&phone, Vec::new()).result);
        assert_eq!((report.lines, report.land_on), (vec![left(LIST), gone()], None));
        assert_eq!(phone.acts(), [sent(LIST, 3)]);
        phone.assert_kept();
    }

    #[test]
    fn a_refusal_of_the_zone_fails_the_run_with_its_words_and_is_not_asked_about() {
        for error in [odd(), ZoneError::NoSpace, ZoneError::PermissionDenied] {
            for (build, replies) in [(old(), vec![key(AnswerKey::Replace)]), (direct(empty()), Vec::new())] {
                let phone = Arc::new(build.stopping_after(0, error.clone(), LeftBehind::Nothing));
                let before = phone.files();

                let (reason, report) = failed(saved(&phone, replies).result);

                assert_eq!((reason, report), (error.text("s.txt", PHONE_NAME), OperationReport::default()));
                assert_eq!((phone.acts().len(), phone.files()), (1, before));
                phone.assert_kept();
            }
        }
    }

    #[test]
    fn a_new_list_that_cannot_be_read_keeps_the_old_one() {
        let refused = Arc::new(old().failing(ZoneCallKind::Open, odd()));
        // The same size and date, and other bytes at its end, after those that prove a file.
        let other = || MemoryNode::File {
            bytes: b"a.jpg\nb.jpX\n".to_vec(),
            modified: Some(Timestamp::from_secs(1_780_272_000)),
            protected: None,
        };
        let changed = watched(ZoneCallKind::Open, 1, old, move |zone| zone.write_over(HIDDEN, other()));
        for (phone, reason) in [(refused, odd().text("s.txt", PHONE_NAME)), (changed, not_sure())] {
            let (said, report) = failed(saved(&phone, vec![key(AnswerKey::Replace)]).result);

            assert_eq!((said, report.items_done, report.land_on), (reason, 0, None));
            // Nothing was renamed, and the new one is gone again.
            assert!(!phone.acts().iter().any(|act| matches!(act, ZoneCall::Rename { .. })), "{:?}", phone.acts());
            holds(&phone, LIST, b"old\n");
            phone.assert_kept();
        }
    }

    #[test]
    fn a_long_list_is_read_back_to_its_last_byte() {
        let name = "x".repeat(100_000);
        let other = || MemoryNode::File {
            bytes: [vec![b'x'; 99_999], b"X\n".to_vec()].concat(),
            modified: Some(Timestamp::from_secs(1_780_272_000)),
            protected: None,
        };
        for (build, at) in [(old as fn() -> MemoryZoneFiles, HIDDEN), (|| direct(empty()), LIST)] {
            let phone = watched(ZoneCallKind::Open, 1, build, move |zone| zone.write_over(at, other()));
            let replies = if at == HIDDEN { vec![key(AnswerKey::Replace)] } else { Vec::new() };
            let questions = ScriptedQuestions::new(replies);

            let ran = sides(&[], Arc::clone(&phone)).run(&save("/lists", "s.txt", &[&name]), &questions);

            assert_eq!(failed(ran.result).0, not_sure());
            phone.assert_kept();
        }
    }

    #[test]
    fn a_list_not_seen_under_its_name_removes_nothing() {
        // The second rename changes the list alone: the new one lies at its hidden name.
        let phone = Arc::new(old().changing_the_list_alone(ZoneCallKind::Rename, 2));

        let (reason, report) = failed(saved(&phone, vec![key(AnswerKey::Replace)]).result);

        assert_eq!((reason, report.items_done, &report.land_on), (not_sure(), 0, &None));
        let kept = core_text(REPORT_KEPT_REPLACED).with("name", TextArg::Text("s.txt".to_owned()));
        let kept = kept.with("kept", TextArg::Path(NUMBERED.to_owned()));
        let either = at(at(of_the_list(REPORT_ONE_OF_TWO, LineKind::Failed), "one", HIDDEN), "other", LIST);
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Failed, text: kept }, either]);
        holds(&phone, NUMBERED, b"old\n");
        holds(&phone, HIDDEN, TEXT);
        phone.assert_kept();
    }

    #[test]
    fn a_list_written_directly_that_cannot_be_read_is_named_and_not_counted() {
        let phone = Arc::new(direct(empty()).unplugged_at(ZoneCallKind::Open, 1));

        let (reason, report) = failed(saved(&phone, Vec::new()).result);

        assert_eq!((reason, report.items_done), (core_text(OPERATION_ZONE_GONE), 0));
        assert!(report.lines.contains(&left(LIST)), "{:?}", report.lines);
        assert_eq!(phone.acts()[0], sent(LIST, 12));
        phone.assert_kept();
    }

    #[test]
    fn a_name_taken_meanwhile_is_asked_about_and_never_written_over() {
        let his = || file(b"his");
        let before_the_rename = empty().adding_before(ZoneCallKind::Rename, 1, LIST, his());
        let before_the_write = direct(empty()).adding_before(ZoneCallKind::WriteNew, 1, LIST, his());
        for phone in [before_the_rename, before_the_write] {
            let phone = Arc::new(phone);

            let report = saved(&phone, vec![key(AnswerKey::Skip)]).result.unwrap();

            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "s.txt")]);
            assert_eq!((report.items_done, report.bytes_done, report.land_on), (0, ByteSize::new(0), None));
            assert_eq!(phone.files().len(), 2, "{:?}", phone.files());
            assert_eq!(phone.files().get(Path::new(LIST)), Some(&his()));
            phone.assert_kept();
        }
    }

    #[test]
    fn a_cancel_while_writing_leaves_the_old_list_and_nothing_else() {
        for (build, at, replies) in
            [(old(), HIDDEN, vec![key(AnswerKey::Replace)]), (direct(empty()), LIST, Vec::new())]
        {
            let (phone, questions) = (Arc::new(build), ScriptedQuestions::new(replies));
            let before = phone.files();
            let cancel_once_sent = |told: &commander_core::OperationProgress, token: &CancelToken| {
                if told.bytes_done.get() > 0 {
                    token.cancel();
                }
            };

            let ran = sides(&[], Arc::clone(&phone)).run_told(&saving(), &questions, cancel_once_sent);

            assert_eq!(cancelled(ran.result), OperationReport::default());
            assert_eq!(phone.acts(), [sent(at, 12), removed(at)]);
            assert_eq!(phone.files(), before);
            phone.assert_kept();
        }
    }

    #[test]
    fn a_lost_answer_is_unknown_and_both_lists_are_named() {
        let phone = Arc::new(old().losing_the_answer(ZoneCallKind::Rename, 1));

        let (reason, report) = failed(saved(&phone, vec![key(AnswerKey::Replace)]).result);

        assert_eq!(reason, Text::new(SourceError::Silent.text()));
        let either = at(at(of_the_list(REPORT_ONE_OF_TWO, LineKind::Failed), "one", LIST), "other", OLD);
        assert_eq!(report.lines, [either, left(HIDDEN)]);
        phone.assert_kept();
    }

    #[test]
    fn a_reach_that_refuses_the_act_writes_nothing() {
        let sides = sides(&[], empty()).changeable_for(2);
        let refused = OperationError::Refused { reason: of_the_phone(OPERATION_REFUSED_DEVELOPMENT) };
        assert_eq!(sides.run(&saving(), &ScriptedQuestions::new(Vec::new())).result, Err(refused));
        sides.nothing_changed();
    }
}

mod positive {
    use super::*;

    fn written(name: &str) -> OperationReport {
        OperationReport {
            items_done: 1,
            bytes_done: ByteSize::new(12),
            land_on: Some(name.into()),
            ..OperationReport::default()
        }
    }

    #[test]
    fn writes_a_new_list_under_a_hidden_name_first() {
        let phone = Arc::new(empty());

        let ran = saved(&phone, Vec::new());

        assert_eq!(ran.result, Ok(written("s.txt")));
        assert_eq!(phone.acts(), [sent(HIDDEN, 12), rename(HIDDEN, LIST)]);
        // Read back there, and opened under its name.
        assert_eq!(phone.reads(), [Path::new(HIDDEN), Path::new(LIST)]);
        holds(&phone, LIST, TEXT);
        let mut phases: Vec<Phase> = ran.progress.iter().map(|told| told.phase).collect();
        phases.dedup();
        assert_eq!(phases, [Phase::Planning, Phase::Acting]);
        phone.assert_kept();
    }

    #[test]
    fn a_free_name_is_written_at_once_where_nothing_is_renamed() {
        let phone = Arc::new(direct(empty()));
        assert_eq!(saved(&phone, Vec::new()).result, Ok(written("s.txt")));
        assert_eq!(phone.acts(), [sent(LIST, 12)]);
        assert!(phone.reads().iter().all(|read| read == Path::new(LIST)) && !phone.reads().is_empty());
        phone.assert_kept();
    }

    #[test]
    fn an_empty_list_is_an_empty_file() {
        for build in [empty, || direct(empty())] {
            let phone = Arc::new(build());
            let report = sides(&[], Arc::clone(&phone))
                .run(&save("/lists", "s.txt", &[]), &ScriptedQuestions::new(Vec::new()))
                .result
                .unwrap();
            assert_eq!((report.items_done, report.lines), (1, Vec::new()));
            holds(&phone, LIST, b"");
            phone.assert_kept();
        }
    }

    #[test]
    fn replace_keeps_the_old_list_until_the_new_one_is_checked() {
        let phone = Arc::new(old());

        assert_eq!(saved(&phone, vec![key(AnswerKey::Replace)]).result, Ok(written("s.txt")));

        let acts = [sent(HIDDEN, 12), rename(LIST, OLD), rename(HIDDEN, LIST), removed(OLD)];
        assert_eq!(phone.acts(), acts);
        // The new one is read under its name before the old one goes.
        let calls = phone.calls();
        let place = |wanted: &ZoneCall| calls.iter().rposition(|call| call == wanted).unwrap();
        assert!(place(&acts[2]) < place(&ZoneCall::Open(LIST.into())));
        assert!(place(&ZoneCall::Open(LIST.into())) < place(&acts[3]));
        assert_eq!(phone.files().len(), 2);
        holds(&phone, LIST, TEXT);
        phone.assert_kept();
    }

    #[test]
    fn keep_both_and_rename_the_existing_keep_the_old_list() {
        for (answer, old_at, new_at) in
            [(AnswerKey::KeepBoth, LIST, NUMBERED), (AnswerKey::RenameExisting, NUMBERED, LIST)]
        {
            let phone = Arc::new(old());
            let name = new_at.trim_start_matches("/lists/");
            assert_eq!(saved(&phone, vec![key(answer)]).result, Ok(written(name)), "{answer:?}");
            holds(&phone, old_at, b"old\n");
            holds(&phone, new_at, TEXT);
            assert_eq!(phone.files().len(), 3);
            phone.assert_kept();
        }
    }

    #[test]
    fn the_question_names_the_old_list_and_the_size_of_the_text() {
        let (sides, questions) = (sides(&[], old()), ScriptedQuestions::new(Vec::new()));

        cancelled(sides.run(&saving(), &questions).result);

        let asked = questions.questions();
        let QuestionBody::Conflict { existing, incoming, .. } = asked[0].body() else { unreachable!("{asked:?}") };
        assert_eq!((existing.name.as_str(), existing.size), ("s.txt", Some(ByteSize::new(4))));
        assert_eq!((incoming.name.as_str(), incoming.kind), ("s.txt", EntryKind::File));
        assert_eq!((incoming.size, incoming.modified), (Some(ByteSize::new(12)), None));
        let offered: Vec<AnswerKey> = asked[0].answers().iter().map(|answer| answer.key).collect();
        assert!(offered.contains(&AnswerKey::Replace) && !offered.contains(&AnswerKey::Resume), "{offered:?}");
        assert!(asked[0].check(AnswerKey::Skip, true, Vec::new()).is_err(), "no answer for all");
        sides.nothing_changed();
    }
}
