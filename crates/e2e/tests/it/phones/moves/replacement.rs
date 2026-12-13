//! The table of every request over a Replace within a phone: by a copy, by the phone's own move, and by a move that is
//! a copy and a removal; on a phone that renames and on one that deletes the old one first. Whatever fails at whatever
//! request, the old file or the new one is whole under a name that the panel or the report shows. The same once the
//! source, or the old one, is an entry without its file: then the other one is the only copy there is.

use std::collections::BTreeMap;

use super::negative::{faults, until_over};
use super::within::{S, T, changes, lose_the_file_of, phone, shown};
use super::*;

/// How the file comes to its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Copy,
    Move,
    /// On a phone that moves nothing itself.
    MoveByCopy,
}

/// Which of the two files is gone, its entry still listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dead {
    None,
    Source,
    Old,
}

#[derive(Clone, Copy, Debug)]
struct Case {
    by: By,
    renames: bool,
    dead: Dead,
    leftover: Leftover,
    acts: LeftoverActs,
}

/// One Replace of `B/a.txt` by `A/a.txt`, its first question asked and not answered yet. The phone tells no change, so
/// that a run asks the same each time.
struct Replacing {
    case: Case,
    app: App,
    phone: FakePhone,
    question: Box<commander_core::QuestionView>,
    new: Option<Vec<u8>>,
    old: Option<Vec<u8>>,
}

impl Replacing {
    #[track_caller]
    fn new(case: Case) -> Self {
        let phone = phone(case.renames, &[(S, SIZE), (T, 5)]).ignoring_case();
        let phone = if case.by == By::MoveByCopy { phone.without(Ability::Move) } else { phone };
        let phone = phone.with_leftover(case.leftover).with_leftover_acts(case.acts);
        match case.dead {
            Dead::None => {}
            Dead::Source => lose_the_file_of(&phone, "A", "a.txt"),
            Dead::Old => lose_the_file_of(&phone, "B", "a.txt"),
        }
        let (new, old) = (content(&phone, S), content(&phone, T));
        let new = new.filter(|_| case.dead != Dead::Source);
        let old = old.filter(|_| case.dead != Dead::Old);
        let mut app = shown(&phone);
        app.point_at(RIGHT, "a.txt");
        app.run(RIGHT, if case.by == By::Copy { "copy" } else { "move" });
        let question = app.until_question();
        phone.without_events();
        Self { case, app, phone, question, new, old }
    }

    #[track_caller]
    fn run(&mut self, to_an_error: AnswerKey) -> OperationReport {
        self.app.answer(&self.question);
        let outcome = until_over(&mut self.app, to_an_error);
        if let OperationOutcome::Refused { reason } = &outcome {
            // The folder is looked at once more before the first act: nothing was sent.
            assert_eq!(changes(&self.phone), [], "{reason:?}");
            return OperationReport::default();
        }
        let is_done = matches!(outcome, OperationOutcome::Done { .. });
        let report = report_of(outcome);
        assert!(!is_done || report.items_done == 1 || !report.lines.is_empty(), "not done, and in silence");
        report
    }

    /// Where a file of `bytes` is, hidden ones too.
    fn places_of(&self, bytes: &[u8]) -> Vec<String> {
        let whole = |name: &String| content(&self.phone, name).as_deref() == Some(bytes);
        names(&self.phone).into_iter().filter(whole).collect()
    }

    #[track_caller]
    fn nothing_is_lost(&self, report: &OperationReport, what: &str) {
        let said = format!("{report:?}");
        let is_shown = |path: &String| {
            let name = path.rsplit('/').next().unwrap();
            !name.starts_with('.') || said.contains(name)
        };
        let new = self.new.as_ref().map(|new| self.places_of(new)).unwrap_or_default();
        let old = self.old.as_ref().map(|old| self.places_of(old)).unwrap_or_default();
        // What has another content than either file is a part, and somebody has to be told where it is.
        for path in names(&self.phone) {
            let Some(there) = content(&self.phone, &path) else { continue };
            let is_whole = [&self.new, &self.old].iter().any(|whole| whole.as_ref() == Some(&there));
            assert!(is_whole || said.contains(&path), "{what}: a part at {path}, and nobody said it; {said}");
        }
        let has_line = |key: CoreKey| report.lines.iter().any(|line| line.text.key().as_str() == key.as_str());
        if self.new.is_some() {
            assert!(new.iter().any(is_shown), "{what}: the new one is at {new:?}; {said}");
        }
        if self.case.by == By::Copy && self.new.is_some() {
            assert!(new.iter().any(|path| path == S), "{what}: a copy took its source; {said}");
        }
        if report.items_done == 1 {
            assert!(new.iter().any(|path| path == T), "{what}: counted, and the new one is at {new:?}; {said}");
            let is_moved = self.case.by != By::Copy;
            assert_eq!(new.iter().any(|path| path == S), !is_moved, "{what}: {said}");
        }
        if self.old.is_none() || old.iter().any(is_shown) {
            return;
        }
        assert!(self.new.is_some(), "{what}: the only copy went for an entry without its file; {said}");
        let is_told = has_line(REPORT_DELETED_FIRST) || has_line(REPORT_DELETED_FIRST_UNKNOWN);
        assert!(
            new.iter().any(|path| path == T) || is_told || has_line(REPORT_UNKNOWN),
            "{what}: the old one is nowhere, the new one at {new:?}; {said}"
        );
    }
}

/// The requests that change something on the phone.
const CHANGING: [Op; 8] = [
    Op::SendObjectInfo,
    Op::SendObject,
    Op::BeginEditObject,
    Op::SendPartialObject,
    Op::EndEditObject,
    Op::SetPropertyValue,
    Op::MoveObject,
    Op::DeleteObject,
];

/// The requests of one whole run, counted by operation.
struct Counted {
    /// Those up to the last one that changes something or reads a file: all are the run's own, so each fault has to
    /// happen.
    sure: BTreeMap<Op, usize>,
    /// All of them. What comes after those are looks and lists: the last ones of the run, and those of the panels,
    /// which list their folders again once it is over, so a fault there may wait for a request that never comes.
    all: BTreeMap<Op, usize>,
}

impl Counted {
    fn of(calls: &[Op]) -> Self {
        let is_changing = |call: &Op| CHANGING.contains(call);
        let last = calls.iter().rposition(|call| is_changing(call) || *call == Op::GetPartialObject64);
        let begun = calls.iter().position(is_changing).unwrap_or(0);
        let end = last.map_or(0, |last| last + 1);
        let mut counted = Self { sure: BTreeMap::new(), all: BTreeMap::new() };
        for (at, call) in calls.iter().enumerate() {
            // From the first change on the thread of the phones asks these too, at any time.
            if matches!(call, Op::GetStorageIds | Op::GetStorageInfo) && at >= begun {
                continue;
            }
            *counted.all.entry(*call).or_default() += 1;
            if at < end {
                *counted.sure.entry(*call).or_default() += 1;
            }
        }
        counted
    }
}

/// What a whole run has to send to change anything, so that no table is empty where it matters.
fn changing_requests(case: Case) -> Vec<Op> {
    let copy = [Op::SendObjectInfo, Op::SendObject, Op::BeginEditObject, Op::SendPartialObject, Op::EndEditObject];
    let mut wanted = match case.by {
        By::Move => vec![Op::MoveObject],
        By::Copy | By::MoveByCopy => copy.to_vec(),
    };
    wanted.push(Op::DeleteObject);
    wanted.extend(case.renames.then_some(Op::SetPropertyValue));
    wanted.sort();
    wanted
}

/// One whole run is counted, then it is made once for each request and each fault, on a fresh phone.
#[track_caller]
fn at_every_request(case: Case) {
    let mut whole = Replacing::new(case);
    let before = whole.phone.calls().len();
    let report = whole.run(AnswerKey::Skip);
    let calls: Vec<Op> = whole.phone.calls().split_off(before).iter().map(|call| call.operation).collect();
    whole.nothing_is_lost(&report, &format!("{case:?}"));
    let counted = Counted::of(&calls);
    let changing: Vec<Op> = counted.sure.keys().copied().filter(|call| CHANGING.contains(call)).collect();
    match case.dead {
        Dead::None => {
            assert_eq!(report.items_done, 1, "{case:?}: {:?}", report.lines);
            assert_eq!(changing, changing_requests(case), "{case:?}");
        }
        Dead::Source => assert_eq!(changing, [], "{case:?}"),
        Dead::Old => {}
    }
    whole.app.end(&whole.phone);

    for (operation, count) in counted.all {
        for nth in 1..=count {
            for fault in faults(operation) {
                let answers: &[AnswerKey] = match fault {
                    Fault::Refuse { .. } => &[AnswerKey::Skip, AnswerKey::Retry],
                    _ => &[AnswerKey::Skip],
                };
                for answer in answers {
                    let what = format!("{case:?}: {operation:?} {nth} {fault:?} {answer:?}");
                    let mut replacing = Replacing::new(case);
                    replacing.phone.fail_at(nth, fault.clone());
                    let report = replacing.run(*answer);
                    replacing.nothing_is_lost(&report, &what);
                    let waiting = replacing.phone.unused_cues();
                    let is_sure = nth <= counted.sure.get(&operation).copied().unwrap_or(0);
                    assert!(waiting.is_empty() || !is_sure, "{what}: {waiting:?}");
                    replacing.phone.forget_cues();
                    replacing.app.end(&replacing.phone);
                }
            }
        }
    }
}

fn cases(by: By, renames: bool, dead: Dead) -> Vec<Case> {
    let case = |leftover, acts| Case { by, renames, dead, leftover, acts };
    let all = vec![
        case(Leftover::StillListed, LeftoverActs::Refused),
        case(Leftover::StillListed, LeftoverActs::Done),
        case(Leftover::Refused, LeftoverActs::Refused),
    ];
    all.into_iter().take(if dead == Dead::None { 1 } else { 3 }).collect()
}

/// One test for each way, on each kind of phone: in one they would come near the time a test may take.
macro_rules! at_every_request_of {
    ($($name:ident: $by:ident, $dead:ident;)*) => {
        $(#[test]
        fn $name() {
            for case in cases(By::$by, RENAMES, Dead::$dead) {
                at_every_request(case);
            }
        })*
    };
}

macro_rules! the_same_at_every_request_of_a_replacement {
    () => {
        at_every_request_of! {
            by_a_copy: Copy, None;
            by_a_move: Move, None;
            by_a_move_that_is_a_copy: MoveByCopy, None;
            by_a_copy_of_an_entry_without_its_file: Copy, Source;
            by_a_move_of_an_entry_without_its_file: Move, Source;
            by_a_move_that_is_a_copy_of_an_entry_without_its_file: MoveByCopy, Source;
            by_a_copy_over_an_entry_without_its_file: Copy, Old;
            by_a_move_over_an_entry_without_its_file: Move, Old;
            by_a_move_that_is_a_copy_over_an_entry_without_its_file: MoveByCopy, Old;
        }
    };
}

mod negative {
    use super::*;

    mod the_same_at_every_request_of_a_replacement {
        use super::*;

        mod where_it_renames {
            use super::*;

            const RENAMES: bool = true;
            the_same_at_every_request_of_a_replacement!();
        }

        mod where_the_old_one_goes_first {
            use super::*;

            const RENAMES: bool = false;
            the_same_at_every_request_of_a_replacement!();
        }
    }
}
