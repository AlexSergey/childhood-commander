//! A rename on a zone off the disk: the name asked, the zone's word on one that is taken, the item read under its new
//! name, and what is said of one that nobody can vouch for.

use std::path::Path;
use std::sync::{Arc, Weak};

use commander_core::{
    AnswerKey, CancelToken, CharacterRule, CopyOptions, Destination, EntryKind, LineKind, Location, NamePurpose,
    NameSet, OPERATION_REFUSED_DEVELOPMENT, OPERATION_REFUSED_NO_RENAME, OPERATION_REFUSED_READ_ONLY_ZONE,
    OPERATION_RENAME_NOT_SURE, OPERATION_ZONE_GONE, Operation, OperationReport, Phase, Placing, REPORT_ONE_FILE_TAKEN,
    REPORT_ONE_OF_TWO, REPORT_SKIPPED_CHANGED, ReportLine, SourceError, Text, TextArg, ZoneError, ZoneFiles, core_text,
    name_question,
};
use commander_testing::{
    LeftoverActs, MemoryNode, MemoryZoneFiles, ScriptedQuestions, ZoneCall, ZoneCallKind, remove_item, rename_item,
};

use super::make::{name, names, of_the_phone, refused_unasked};
use super::support::{PHONE_NAME, failed, failed_with, file, missing, on_phone, problems, sides};
use crate::copying::{cancelled, key, line};
use crate::support::{Meanwhile, Ran};

const A: &str = "/DCIM/a.jpg";

/// The folder `/DCIM` with `a.jpg`, `c.jpg` and the folder `trip` of one file.
fn pictures() -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[])
        .with_node(A, file(b"abc"))
        .with_node("/DCIM/c.jpg", file(b"his"))
        .with_node("/DCIM/trip/1.jpg", file(b"one"))
}

/// `item` under a new name, its own one proposed.
fn rename(item: &str) -> Operation {
    let item = on_phone(item);
    let folder = Location { zone: item.zone, path: item.path.parent().unwrap().to_path_buf() };
    let name = item.path.file_name().unwrap().to_owned();
    Operation::Move { items: vec![item], to: Destination::As { folder, name }, options: CopyOptions::default() }
}

/// `item` of `phone` renamed to `to`, its one question answered.
#[track_caller]
fn renamed(phone: &Arc<MemoryZoneFiles>, item: &str, to: &str) -> Ran {
    let questions = names(&[to]);
    let ran = sides(&[], Arc::clone(phone)).run(&rename(item), &questions);
    assert_eq!((questions.questions().len(), questions.refused()), (1, Vec::new()));
    ran
}

/// The act that gives `from` the name `to`, both in `/DCIM`.
fn act(from: &str, to: &str) -> ZoneCall {
    let path = |name| Path::new("/DCIM").join(name);
    ZoneCall::Rename { from: path(from), to: path(to) }
}

fn unknown(item: &str) -> ReportLine {
    failed_with(&ZoneError::Unconfirmed, item, PHONE_NAME)
}

/// The line of `a.jpg` or another, which is at one of two names in `/DCIM`.
fn either(from: &str, to: &str) -> ReportLine {
    let path = |name| TextArg::Path(Path::new("/DCIM").join(name).to_string_lossy().into_owned());
    let text = core_text(REPORT_ONE_OF_TWO)
        .with("name", TextArg::Text(from.to_owned()))
        .with("zone", TextArg::Text(PHONE_NAME.to_owned()))
        .with("one", path(from))
        .with("other", path(to));
    ReportLine { kind: LineKind::Failed, text }
}

/// The end of a rename after which nobody vouches for `item`, with `lines`.
fn not_sure(item: &str, lines: Vec<ReportLine>) -> (Text, OperationReport) {
    (core_text(OPERATION_RENAME_NOT_SURE).with("name", TextArg::Text(item.to_owned())), only(lines))
}

fn skipped(item: &str) -> ReportLine {
    line(LineKind::Skipped, REPORT_SKIPPED_CHANGED, item)
}

fn only(lines: Vec<ReportLine>) -> OperationReport {
    OperationReport { lines, ..OperationReport::default() }
}

/// The names the zone lists in `/DCIM`.
fn listed(phone: &MemoryZoneFiles) -> Vec<String> {
    let token = CancelToken::new();
    let folder = phone.look(Path::new("/DCIM"), &token).unwrap().unwrap();
    let inside = phone.children(&folder, &token).unwrap();
    inside.iter().map(|item| item.path.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

/// An app on the phone takes the file `path` away.
pub(super) fn take_away(phone: &MemoryZoneFiles, path: &str) {
    let item = phone.look(Path::new(path), &CancelToken::new()).unwrap().unwrap();
    remove_item(phone, &item).unwrap();
}

mod negative {
    use super::*;

    #[test]
    fn a_zone_that_cannot_rename_is_refused_before_the_question() {
        let sides = sides(&[], pictures().with_facts(|facts| facts.placing = Placing::Direct));
        assert_eq!(refused_unasked(&sides, &rename(A)), of_the_phone(OPERATION_REFUSED_NO_RENAME));
    }

    #[test]
    fn a_read_only_zone_is_refused() {
        let sides = sides(&[], pictures().with_facts(|facts| facts.read_only = true));
        assert_eq!(refused_unasked(&sides, &rename(A)), of_the_phone(OPERATION_REFUSED_READ_ONLY_ZONE));
    }

    /// A development build names no real phone.
    #[test]
    fn a_zone_the_rule_does_not_name_is_refused() {
        let sides = sides(&[], pictures()).read_only();
        assert_eq!(refused_unasked(&sides, &rename(A)), of_the_phone(OPERATION_REFUSED_DEVELOPMENT));
        assert_eq!(sides.phone.calls(), []);
    }

    #[test]
    fn an_item_that_is_not_there_is_refused() {
        assert_eq!(refused_unasked(&sides(&[], pictures()), &rename("/DCIM/x")), missing("/DCIM/x"));
        assert_eq!(refused_unasked(&sides(&[], pictures()), &rename("/gone/x")), missing("/gone"));
    }

    #[test]
    fn cancel_renames_nothing() {
        let sides = sides(&[], pictures());
        let questions = ScriptedQuestions::new(vec![key(AnswerKey::Cancel)]);

        assert_eq!(cancelled(sides.run(&rename(A), &questions).result), OperationReport::default());

        sides.nothing_changed();
    }

    #[test]
    fn a_run_cancelled_in_the_question_renames_nothing() {
        let (sides, token) = (sides(&[], pictures()), CancelToken::new());
        let questions = Meanwhile::new(vec![name("b.jpg")], 0, || token.cancel());

        cancelled(sides.run_with(&token, &rename(A), &questions, |_, _| {}).result);

        sides.nothing_changed();
    }

    #[test]
    fn its_own_name_does_nothing() {
        let sides = sides(&[], pictures());

        let ran = sides.run(&rename(A), &names(&["a.jpg"]));

        assert_eq!(ran.result, Ok(OperationReport::default()));
        sides.nothing_changed();
    }

    #[test]
    fn another_case_of_another_item_is_asked_again_and_that_item_keeps_its_bytes() {
        // The field knows another case, the zone alone the other form of an accent.
        let phone = pictures().with_node("/DCIM/\u{439}", file(b"1")).ignoring_case();
        let sides = sides(&[], phone);
        let before = sides.phone.files();
        let questions = names(&["C.JPG", "\u{438}\u{306}"]);

        cancelled(sides.run(&rename(A), &questions).result);

        assert_eq!(questions.refused().len(), 1);
        let asked = questions.questions();
        assert_eq!((asked.len(), problems(&asked[1])), (2, vec!["name: core.field.problem.taken".to_owned()]));
        // Asked of the zone, which renamed nothing.
        assert_eq!(sides.phone.acts(), [act("a.jpg", "\u{438}\u{306}")]);
        assert_eq!(sides.phone.files(), before);
        sides.phone.assert_kept();
    }

    #[test]
    fn a_name_taken_after_the_question_is_asked_again() {
        let phone = Arc::new(pictures().ignoring_case());
        let taken = || phone.write_over("/DCIM/B.jpg", file(b"new"));
        let questions = Meanwhile::new(vec![name("b.jpg"), name("d.jpg")], 0, taken);

        let report = sides(&[], Arc::clone(&phone)).run(&rename(A), &questions).result.unwrap();

        assert_eq!((report.land_on, report.lines), (Some("d.jpg".into()), Vec::new()));
        let asked = questions.questions();
        assert_eq!(problems(&asked[1]), ["name: core.field.problem.taken"]);
        assert_eq!(phone.acts(), [act("a.jpg", "b.jpg"), act("a.jpg", "d.jpg")]);
        assert_eq!(phone.files().get(Path::new("/DCIM/B.jpg")), Some(&file(b"new")));
        assert_eq!(phone.files().get(Path::new("/DCIM/d.jpg")), Some(&file(b"abc")));
        phone.assert_kept();
    }

    #[test]
    fn a_name_the_phone_refuses_is_asked_again() {
        let windows = |facts: &mut commander_core::ZoneFacts| facts.limits.characters = CharacterRule::Windows;
        let phone = Arc::new(pictures().with_facts(windows));
        let questions = names(&["a:b", "ab"]);

        let report = sides(&[], Arc::clone(&phone)).run(&rename(A), &questions).result.unwrap();

        assert_eq!(report.land_on, Some("ab".into()));
        assert_eq!(problems(&questions.questions()[1]).len(), 1);
        assert_eq!(phone.acts(), [act("a.jpg", "ab")]);
        phone.assert_kept();
    }

    #[test]
    fn an_item_changed_in_the_question_is_skipped() {
        let changes: [fn(&MemoryZoneFiles); 4] = [
            |phone| phone.write_over(A, file(b"longer")),
            |phone| take_away(phone, A),
            |phone| {
                take_away(phone, A);
                phone.write_over(A, file(b"abc"));
            },
            MemoryZoneFiles::replug,
        ];
        for (number, change) in changes.into_iter().enumerate() {
            let phone = Arc::new(pictures());
            let acts = std::sync::Mutex::new(Vec::new());
            let questions = Meanwhile::new(vec![name("b.jpg")], 0, || {
                change(&phone);
                *acts.lock().unwrap() = phone.acts();
            });

            let ran = sides(&[], Arc::clone(&phone)).run(&rename(A), &questions);

            assert_eq!(ran.result, Ok(only(vec![skipped("a.jpg")])), "{number}");
            assert_eq!(phone.acts(), *acts.lock().unwrap(), "{number}");
            phone.assert_kept();
        }
    }

    /// The zone finds a name in any case: what is there by now is another item than the panel shows.
    #[test]
    fn an_item_found_under_another_path_is_skipped_and_nothing_is_asked() {
        let replaced = || {
            let zone = MemoryZoneFiles::new(&[]).with_node("/DCIM/A.JPG", file(b"another"));
            zone.ignoring_case()
        };
        for (phone, item) in [(replaced(), A), (pictures().ignoring_case(), "/dcim/a.jpg")] {
            let (sides, questions) = (sides(&[], phone), names(&["b.jpg"]));

            let ran = sides.run(&rename(item), &questions);

            assert_eq!(ran.result, Ok(only(vec![skipped("a.jpg")])), "{item}");
            assert_eq!(questions.questions(), []);
            sides.nothing_changed();
        }
    }

    #[test]
    fn an_item_that_got_another_case_of_its_name_in_the_question_is_skipped() {
        let phone = Arc::new(pictures().ignoring_case());
        let other_case = || {
            let item = phone.look(Path::new(A), &CancelToken::new()).unwrap().unwrap();
            rename_item(phone.as_ref(), &item, "A.JPG".as_ref()).unwrap();
        };
        let questions = Meanwhile::new(vec![name("b.jpg")], 0, other_case);

        let ran = sides(&[], Arc::clone(&phone)).run(&rename(A), &questions);

        assert_eq!(ran.result, Ok(only(vec![skipped("a.jpg")])));
        assert_eq!(phone.acts(), [act("a.jpg", "A.JPG")]);
        phone.assert_kept();
    }

    #[test]
    fn a_cancel_while_the_names_are_read_again_renames_nothing() {
        let token = CancelToken::new();
        let cancel = token.clone();
        let phone = Arc::new(pictures().adding_before(ZoneCallKind::Rename, 1, "/DCIM/b.jpg", file(b"new")).watching(
            ZoneCallKind::Rename,
            1,
            move || cancel.cancel(),
        ));

        let sides = sides(&[], Arc::clone(&phone));
        let ran = sides.run_with(&token, &rename(A), &names(&["b.jpg", "d.jpg"]), |_, _| {});

        assert_eq!(cancelled(ran.result), OperationReport::default());
        assert_eq!(phone.acts(), [act("a.jpg", "b.jpg")]);
        assert_eq!(phone.files().get(Path::new(A)), Some(&file(b"abc")));
        phone.assert_kept();
    }

    #[test]
    fn a_way_back_without_an_answer_is_unknown() {
        let phone = pictures()
            .changing_the_list_alone(ZoneCallKind::Rename, 1)
            .with_leftover_acts(LeftoverActs::Done)
            .losing_the_answer(ZoneCallKind::Rename, 2);
        let phone = Arc::new(phone);

        let (reason, report) = failed(renamed(&phone, A, "b.jpg").result);

        assert_eq!((reason, report), (Text::new(SourceError::Silent.text()), only(vec![either("a.jpg", "b.jpg")])));
        assert_eq!(phone.acts(), [act("a.jpg", "b.jpg"), act("b.jpg", "a.jpg")]);
        phone.assert_kept();
    }

    /// It is called `a.jpg` there: sent back it would get the name it is listed under.
    #[test]
    fn a_twin_that_is_not_proved_is_not_sent_back() {
        let phone = pictures().with_twin(A, "a (2).jpg", file(b"twin"));
        let phone = Arc::new(phone.changing_the_list_alone(ZoneCallKind::Rename, 1));

        let (reason, report) = failed(renamed(&phone, "/DCIM/a (2).jpg", "b.jpg").result);

        let (expected, lines) = not_sure("a (2).jpg", vec![either("a (2).jpg", "b.jpg")]);
        assert_eq!((reason, report), (expected, OperationReport { land_on: Some("b.jpg".into()), ..lines }));
        assert_eq!(phone.acts(), [act("a (2).jpg", "b.jpg")]);
        phone.assert_kept();
    }

    #[test]
    fn an_item_changed_right_before_the_act_is_skipped() {
        // Looked at by the plan after its folder, after the question and its folder again, and right before the rename.
        let phone = Arc::new(pictures().adding_before(ZoneCallKind::Look, 7, A, file(b"longer")));

        assert_eq!(renamed(&phone, A, "b.jpg").result, Ok(only(vec![skipped("a.jpg")])));

        assert_eq!(phone.acts(), []);
        phone.assert_kept();
    }

    /// The first phone calls it done: its old name looks free then, and the next file of that name would replace it.
    #[test]
    fn a_rename_in_the_list_alone_is_said_and_its_name_given_back() {
        for (from, to) in [("a.jpg", "b.jpg"), ("trip", "tour")] {
            for (acts, at, lines) in [
                (LeftoverActs::Done, from, vec![unknown(from)]),
                // Listed under the new name still: both are named.
                (LeftoverActs::Refused, to, vec![either(from, to)]),
            ] {
                let phone = pictures().changing_the_list_alone(ZoneCallKind::Rename, 1).with_leftover_acts(acts);
                let phone = Arc::new(phone);
                let before = phone.files();

                let ran = renamed(&phone, &format!("/DCIM/{from}"), to);

                // Nothing done, and no Retry was asked.
                let (reason, mut report) = not_sure(from, lines);
                // Where it is listed, though it is not said as renamed.
                report.land_on = (at == to).then(|| to.into());
                assert_eq!(failed(ran.result), (reason, report), "{from} {acts:?}");
                assert_eq!(phone.acts(), [act(from, to), act(to, from)], "{from} {acts:?}");
                assert_eq!(phone.files(), before);
                let mut names: Vec<String> = ["a.jpg", "c.jpg", "trip"].map(str::to_owned).to_vec();
                names.retain(|name| name != from);
                names.push(at.to_owned());
                names.sort();
                let mut listed = listed(&phone);
                listed.sort();
                assert_eq!(listed, names, "{from} {acts:?}");
                phone.assert_kept();
            }
        }
    }

    #[test]
    fn an_item_that_the_list_shows_unrenamed_is_unknown() {
        let phone = Arc::new(pictures().failing(ZoneCallKind::Rename, ZoneError::OnlySaid));

        assert_eq!(failed(renamed(&phone, A, "b.jpg").result), not_sure("a.jpg", vec![unknown("a.jpg")]));

        assert_eq!(phone.acts(), [act("a.jpg", "b.jpg")]);
        phone.assert_kept();
    }

    #[test]
    fn an_item_gone_from_its_new_name_is_unknown_and_what_took_the_name_is_left_alone() {
        for takes_its_place in [false, true] {
            let phone = Arc::new_cyclic(|phone: &Weak<MemoryZoneFiles>| {
                let phone = Weak::clone(phone);
                // Right before it is looked at under its new name.
                pictures().watching(ZoneCallKind::Look, 8, move || {
                    let phone = phone.upgrade().unwrap();
                    take_away(&phone, "/DCIM/b.jpg");
                    if takes_its_place {
                        phone.write_over("/DCIM/b.jpg", file(b"another"));
                    }
                })
            });

            let lines = vec![either("a.jpg", "b.jpg")];
            assert_eq!(failed(renamed(&phone, A, "b.jpg").result), not_sure("a.jpg", lines));

            assert_eq!(phone.acts(), [act("a.jpg", "b.jpg"), ZoneCall::Remove("/DCIM/b.jpg".into())]);
            let there = phone.files().remove(Path::new("/DCIM/b.jpg"));
            assert_eq!(there, takes_its_place.then(|| file(b"another")));
            phone.assert_kept();
        }
    }

    #[test]
    fn a_lost_answer_is_unknown() {
        let phone = Arc::new(pictures().losing_the_answer(ZoneCallKind::Rename, 1));

        let (reason, report) = failed(renamed(&phone, A, "b.jpg").result);

        assert_eq!(reason, Text::new(SourceError::Silent.text()));
        // It is at either name.
        assert_eq!(report, only(vec![either("a.jpg", "b.jpg")]));
        assert_eq!(phone.acts(), [act("a.jpg", "b.jpg")]);
        phone.assert_kept();
    }

    #[test]
    fn whatever_says_no_end_of_the_act_is_unknown_and_is_never_repeated() {
        for error in [ZoneError::Gone, ZoneError::Silent, ZoneError::Busy, ZoneError::Locked] {
            // Told by the rename, or by the first question after it.
            for (kind, nth) in [(ZoneCallKind::Rename, 1), (ZoneCallKind::Look, 8), (ZoneCallKind::Open, 2)] {
                let phone = Arc::new(pictures().failing_at(kind, nth, error.clone()));

                let (reason, report) = failed(renamed(&phone, A, "b.jpg").result);

                assert!(!reason.key().as_str().contains("refused"), "{reason:?}");
                assert_eq!(report, only(vec![either("a.jpg", "b.jpg")]), "{error:?} {kind:?}");
                assert_eq!(phone.acts(), [act("a.jpg", "b.jpg")], "{error:?} {kind:?}");
                phone.assert_kept();
            }
        }
    }

    #[test]
    fn a_zone_lost_before_the_act_ends_the_run_and_nothing_is_called_unknown() {
        // The looks after the question, at the folders and at the item, and the read before the act.
        let looks = (4..=7).map(|nth| (ZoneCallKind::Look, nth));
        for (kind, nth) in looks.chain([(ZoneCallKind::Open, 1)]) {
            let phone = Arc::new(pictures().unplugged_at(kind, nth));

            let (reason, report) = failed(renamed(&phone, A, "b.jpg").result);

            assert_eq!(
                (reason, report),
                (core_text(OPERATION_ZONE_GONE), OperationReport::default()),
                "{kind:?} {nth}"
            );
            assert_eq!(phone.acts(), []);
            phone.assert_kept();
        }
    }

    #[test]
    fn an_item_that_cannot_be_read_is_refused_with_the_zones_words_and_not_renamed() {
        let odd = ZoneError::Failed { kind: "odd".to_owned() };
        let phone = Arc::new(pictures().failing(ZoneCallKind::Open, odd.clone()));

        let (reason, report) = failed(renamed(&phone, A, "b.jpg").result);

        assert_eq!((reason, report), (odd.text("a.jpg", PHONE_NAME), OperationReport::default()));
        assert_eq!(phone.acts(), []);
        phone.assert_kept();
    }

    #[test]
    fn a_refusal_of_the_zone_fails_with_its_words() {
        let odd = ZoneError::Failed { kind: "odd".to_owned() };
        for error in [ZoneError::PermissionDenied, ZoneError::Unsupported, odd] {
            let phone = Arc::new(pictures().failing(ZoneCallKind::Rename, error.clone()));
            let before = phone.files();

            let (reason, report) = failed(renamed(&phone, A, "b.jpg").result);

            assert_eq!((reason, report), (error.text("a.jpg", PHONE_NAME), OperationReport::default()));
            assert_eq!(phone.files(), before);
            phone.assert_kept();
        }
    }

    /// Asked by the run, by the plan, then by each act for the item and for its name.
    #[test]
    fn a_reach_that_refuses_the_act_renames_nothing_also_after_a_taken_name() {
        let refusal = of_the_phone(OPERATION_REFUSED_DEVELOPMENT);
        for times in [2, 3] {
            let sides = sides(&[], pictures()).changeable_for(times);
            let ran = sides.run(&rename(A), &names(&["b.jpg"]));
            let refused = commander_core::OperationError::Refused { reason: refusal.clone() };
            assert_eq!(ran.result, Err(refused), "{times}");
            sides.nothing_changed();
        }

        let phone = Arc::new(pictures());
        let questions =
            Meanwhile::new(vec![name("b.jpg"), name("d.jpg")], 0, || phone.write_over("/DCIM/b.jpg", file(b"new")));
        let ran = sides(&[], Arc::clone(&phone)).changeable_for(4).run(&rename(A), &questions);
        assert_eq!(ran.result, Err(commander_core::OperationError::Refused { reason: refusal }));
        assert_eq!(phone.acts(), [act("a.jpg", "b.jpg")]);
        assert_eq!(phone.files().get(Path::new(A)), Some(&file(b"abc")));
        phone.assert_kept();
    }
}

mod positive {
    use super::*;

    /// `from` of `phone` renamed to `to` in `/DCIM`, with nothing but `lines` said.
    #[track_caller]
    fn lands(phone: MemoryZoneFiles, from: &str, to: &str, lines: Vec<ReportLine>) -> Arc<MemoryZoneFiles> {
        let phone = Arc::new(phone);
        let ran = renamed(&phone, &format!("/DCIM/{from}"), to);
        let expected = OperationReport {
            items_done: 1,
            land_on: Some(to.into()),
            done: vec![Path::new("/DCIM").join(from)],
            lines,
            ..OperationReport::default()
        };
        assert_eq!(ran.result, Ok(expected));
        let phases: Vec<Phase> = ran.progress.iter().map(|told| told.phase).collect();
        assert_eq!(phases, [Phase::Planning, Phase::Confirming, Phase::Acting]);
        assert_eq!(phone.acts(), [act(from, to)]);
        assert!(listed(&phone).contains(&to.to_owned()));
        phone.assert_kept();
        phone
    }

    #[test]
    fn lands_on_the_new_name() {
        let phone = lands(pictures(), "a.jpg", "b.jpg", Vec::new());
        assert_eq!(phone.files().get(Path::new("/DCIM/b.jpg")), Some(&file(b"abc")));
        assert_eq!(phone.files().get(Path::new(A)), None);
        // Read before the act, and under its new name after it.
        assert_eq!(phone.reads(), [A, "/DCIM/b.jpg"].map(std::path::PathBuf::from));
    }

    #[test]
    fn a_folder_is_renamed_with_its_content() {
        let phone = lands(pictures(), "trip", "tour", Vec::new());
        assert_eq!(phone.files().get(Path::new("/DCIM/tour/1.jpg")), Some(&file(b"one")));
        lands(pictures().with_node("/DCIM/empty", MemoryNode::Folder), "empty", "void", Vec::new());
    }

    /// A folder's date changes with its content.
    #[test]
    fn a_folder_that_gained_a_file_in_the_question_is_renamed_with_it() {
        let phone = Arc::new(pictures());
        let gained = || phone.write_over("/DCIM/trip/2.jpg", file(b"two"));
        let questions = Meanwhile::new(vec![name("tour")], 0, gained);

        let report = sides(&[], Arc::clone(&phone)).run(&rename("/DCIM/trip"), &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(phone.files().get(Path::new("/DCIM/tour/2.jpg")), Some(&file(b"two")));
        phone.assert_kept();
    }

    #[test]
    fn a_cancel_during_the_act_waits_for_its_end() {
        let phone = Arc::new(pictures());

        // The third that is told is the act.
        let ran = sides(&[], Arc::clone(&phone)).run_cancelled_at(2, &rename(A), &names(&["b.jpg"]));

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.land_on, report.lines), (1, Some("b.jpg".into()), Vec::new()));
        assert_eq!(phone.acts(), [act("a.jpg", "b.jpg")]);
        phone.assert_kept();
    }

    #[test]
    fn a_change_of_case_renames_the_item_itself() {
        let phone = lands(pictures().ignoring_case(), "a.jpg", "A.JPG", Vec::new());
        assert_eq!(phone.files().get(Path::new("/DCIM/A.JPG")), Some(&file(b"abc")));
        lands(pictures().ignoring_case(), "trip", "Trip", Vec::new());
    }

    #[test]
    fn a_rename_of_one_of_two_entries_of_one_file_is_said() {
        let taken = |name: &str, other: &str| {
            let text = |value: &str| TextArg::Text(value.to_owned());
            let said = core_text(REPORT_ONE_FILE_TAKEN).with("name", text(name)).with("other", text(other));
            ReportLine { kind: LineKind::Note, text: said.with("zone", text(PHONE_NAME)) }
        };
        let two = pictures().ignoring_case().with_second_entry(A, "A.JPG");
        lands(two, "a.jpg", "b.jpg", vec![taken("a.jpg", "A.JPG")]);
        let twins = pictures().with_twin(A, "a (2).jpg", file(b"twin"));
        lands(twins, "a.jpg", "b.jpg", vec![taken("a.jpg", "a (2).jpg")]);
    }

    #[test]
    fn the_name_is_asked_beside_the_names_of_the_others() {
        for (item, kind, others) in
            [("a.jpg", EntryKind::File, ["c.jpg", "trip"]), ("trip", EntryKind::Folder, ["a.jpg", "c.jpg"])]
        {
            let (sides, questions) = (sides(&[], pictures()), ScriptedQuestions::new(Vec::new()));

            cancelled(sides.run(&rename(&format!("/DCIM/{item}")), &questions).result);

            let taken = NameSet::new(others.map(str::to_owned));
            assert_eq!(questions.questions(), [name_question(NamePurpose::Rename, item, kind, taken)]);
            sides.nothing_changed();
        }
    }
}
