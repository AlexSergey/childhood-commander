//! Every call of every way to move an item within a phone, each with every way to fail: each file is whole somewhere
//! the panel or the report shows, an old one goes only for a new one or by its own answer, and an item counts only when
//! it was moved. The same for a phone that has to copy within itself, for such a copy, and for a move into a new
//! folder.

use std::collections::BTreeMap;
use std::sync::Mutex;

use commander_core::{
    QUESTION_CONFLICT_TITLE, QUESTION_DELETE_FIRST_TITLE, QUESTION_ERROR_TITLE, Questions, Reply, Unanswered,
};

use super::*;

/// Answers by what is asked: a conflict with `conflict`, the delete of an old one with yes, an error with `error` the
/// first time, then with Skip.
struct Always {
    conflict: AnswerKey,
    error: Mutex<AnswerKey>,
}

impl Questions for Always {
    fn ask(&self, question: Question) -> Result<Reply, Unanswered> {
        let title = question.view(QuestionId::new(1)).title;
        let is = |key: CoreKey| title.key().as_str() == key.as_str();
        let answer = if is(QUESTION_CONFLICT_TITLE) {
            self.conflict
        } else if is(QUESTION_DELETE_FIRST_TITLE) {
            AnswerKey::Replace
        } else if is(QUESTION_ERROR_TITLE) {
            std::mem::replace(&mut *self.error.lock().unwrap(), AnswerKey::Skip)
        } else {
            AnswerKey::Confirm
        };
        Ok(question.check(answer, false, Vec::new()).unwrap())
    }
}

const ONE: &[&str] = &[S];
const TRIP: &[&str] = &["/A/trip"];

/// What is done with the items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    Move,
    Copy,
    /// Into a folder made for them in `B`.
    MoveIntoNew,
}

/// One way to move: what is there, what is moved, and the answer to a conflict.
struct Way {
    name: String,
    build: Box<dyn Fn() -> MemoryZoneFiles>,
    items: &'static [&'static str],
    conflict: AnswerKey,
    does: Does,
    /// An item gets the name it is listed under: a list that changes alone then shows no difference.
    is_named_in_place: bool,
}

/// The ways of a phone that moves its items itself.
fn ways_itself() -> Vec<Way> {
    let mut ways = Vec::new();
    for renames in [true, false] {
        let mut add = |name: &str, items, conflict, build: Box<dyn Fn() -> MemoryZoneFiles>| {
            let is_named_in_place = name.starts_with("numbered");
            let name = format!("{name}, renames {renames}");
            ways.push(Way { name, build, items, conflict, does: Does::Move, is_named_in_place });
        };
        add("free", ONE, AnswerKey::Skip, Box::new(move || phone(renames)));
        add("replace", ONE, AnswerKey::Replace, Box::new(move || over(renames)));
        let trip = move || {
            empty(renames)
                .with_node("/A/trip/a", file(b"one"))
                .with_node("/A/trip/in/b", file(b"two!"))
                .with_node("/B/trip/a", file(b"an old a"))
        };
        add("merge", TRIP, AnswerKey::Replace, Box::new(trip));
        add("a folder", TRIP, AnswerKey::Skip, Box::new(move || empty(renames).with_node("/A/trip/a", file(b"one"))));
        if renames {
            add("keep both", ONE, AnswerKey::KeepBoth, Box::new(move || over(renames)));
            add("rename the existing", ONE, AnswerKey::RenameExisting, Box::new(move || over(renames)));
            let twins = || empty(true).with_node(S, file(b"the first")).with_twin(S, "a (2).jpg", file(NEW));
            add("numbered", &[S, NUMBERED], AnswerKey::Replace, Box::new(twins));
            let over_one = move || twins().with_node(VISIBLE, file(OLDER));
            add("numbered, replace", &[NUMBERED], AnswerKey::Replace, Box::new(over_one));
        }
    }
    ways
}

/// The ways of a phone that copies within itself: a move where it moves nothing, a copy, and Keep both where it moves
/// and cannot rename.
fn ways_by_a_copy() -> Vec<Way> {
    let mut ways = Vec::new();
    for way in ways_itself() {
        if way.is_named_in_place {
            continue;
        }
        // A copy is the first half of the move: those that touch another item say enough.
        let does: &[Does] = if way.conflict == AnswerKey::Replace { &[Does::Move, Does::Copy] } else { &[Does::Move] };
        let build: std::rc::Rc<dyn Fn() -> MemoryZoneFiles> = way.build.into();
        for &does in does {
            let build = std::rc::Rc::clone(&build);
            let build =
                Box::new(move || build().with_facts(|facts| (facts.moves, facts.copies_within) = (false, true)));
            ways.push(Way {
                name: format!("{does:?} by a copy, {}", way.name),
                build,
                does,
                ..way_of(way.items, way.conflict)
            });
        }
    }
    let direct = || over(false).with_facts(|facts| facts.copies_within = true);
    ways.push(Way {
        name: "keep both without a rename".to_owned(),
        build: Box::new(direct),
        ..way_of(ONE, AnswerKey::KeepBoth)
    });
    ways
}

/// A move of `items` of an empty phone.
fn way_of(items: &'static [&'static str], conflict: AnswerKey) -> Way {
    let build = Box::new(|| empty(true));
    Way { name: String::new(), build, items, conflict, does: Does::Move, is_named_in_place: false }
}

/// The ways into a new folder: the phone moves the items, or copies them within and then removes them.
fn ways_into_a_new_folder() -> Vec<Way> {
    let mut ways = Vec::new();
    for renames in [true, false] {
        for moves in [true, false] {
            let build = move || {
                let zone = empty(renames).with_node(S, file(NEW)).with_node("/A/trip/a", file(b"one"));
                zone.with_facts(|facts| (facts.moves, facts.copies_within) = (moves, true))
            };
            ways.push(Way {
                name: format!("into a new folder, renames {renames}, moves {moves}"),
                build: Box::new(build),
                does: Does::MoveIntoNew,
                ..way_of(&[S, "/A/trip"], AnswerKey::Skip)
            });
        }
    }
    ways
}

fn kind_of(call: &ZoneCall) -> ZoneCallKind {
    match call {
        ZoneCall::Facts => ZoneCallKind::Facts,
        ZoneCall::Look(_) => ZoneCallKind::Look,
        ZoneCall::Children(_) => ZoneCallKind::Children,
        ZoneCall::Open(_) => ZoneCallKind::Open,
        ZoneCall::Rename { .. } => ZoneCallKind::Rename,
        ZoneCall::MoveTo { .. } => ZoneCallKind::MoveTo,
        ZoneCall::Remove(_) => ZoneCallKind::Remove,
        ZoneCall::MakeFolder(_) => ZoneCallKind::MakeFolder,
        ZoneCall::CopyWithin { .. } => ZoneCallKind::CopyWithin,
        other => unreachable!("{other:?}"),
    }
}

fn run(way: &Way, zone: &Arc<MemoryZoneFiles>, error: AnswerKey) -> Result<OperationReport, OperationError> {
    let sides = sides(&[], Arc::clone(zone));
    let items = way.items.iter().map(|item| on_phone(item)).collect();
    let questions = Always { conflict: way.conflict, error: Mutex::new(error) };
    let operation = match way.does {
        Does::Move => move_of(items, on_phone(B)),
        Does::Copy => copy_of(items, on_phone(B)),
        Does::MoveIntoNew => Operation::MoveToNewFolder { items, parent: on_phone(B), name: "new".to_owned() },
    };
    sides.run(&operation, &questions).result
}

fn is_question(kind: ZoneCallKind) -> bool {
    matches!(kind, ZoneCallKind::Facts | ZoneCallKind::Look | ZoneCallKind::Children | ZoneCallKind::Open)
}

type Fault = (&'static str, fn(MemoryZoneFiles, ZoneCallKind, usize) -> MemoryZoneFiles);

/// What goes wrong at a call of `kind`.
fn faults(kind: ZoneCallKind) -> Vec<Fault> {
    let mut all: Vec<Fault> = vec![
        ("unplugged", MemoryZoneFiles::unplugged_at),
        ("no answer", MemoryZoneFiles::losing_the_answer),
        ("refused", |zone, kind, nth| zone.failing_at(kind, nth, odd())),
        ("changed", |zone, kind, nth| zone.failing_at(kind, nth, ZoneError::Changed)),
        ("silent", |zone, kind, nth| zone.failing_at(kind, nth, ZoneError::Silent)),
    ];
    if matches!(kind, ZoneCallKind::Rename | ZoneCallKind::MoveTo) {
        all.push(("taken", |zone, kind, nth| zone.failing_at(kind, nth, ZoneError::Exists)));
        all.push(("the list alone", MemoryZoneFiles::changing_the_list_alone));
        all.push(("the list alone, and it lists nothing", MemoryZoneFiles::changing_the_list_alone_and_emptying_it));
        all.push(("the disk alone", MemoryZoneFiles::changing_the_disk_alone));
        // And what is done to an entry without its file is called done too.
        all.push(("the list alone, all called done", |zone, kind, nth| {
            zone.with_leftover_acts(LeftoverActs::Done).changing_the_list_alone(kind, nth)
        }));
        all.push(("the disk alone, all called done", |zone, kind, nth| {
            zone.with_leftover_acts(LeftoverActs::Done).changing_the_disk_alone(kind, nth)
        }));
    }
    if kind == ZoneCallKind::CopyWithin {
        all.push(("stopped", |zone, _, nth| zone.stopping_at(nth, 2, ZoneError::Changed, LeftBehind::TheItem)));
        all.push(("stopped at once", |zone, _, nth| zone.stopping_at(nth, 0, odd(), LeftBehind::TheItem)));
        all.push(("stopped, and nobody is told", |zone, _, nth| zone.stopping_at(nth, 2, odd(), LeftBehind::Unknown)));
        all.push(("cut", |zone, _, nth| zone.stopping_at(nth, 2, ZoneError::Gone, LeftBehind::Unknown)));
    }
    if kind != ZoneCallKind::Remove {
        // Said of a file that is there it would be a lie, and a removal takes it for the truth.
        all.push(("not found", |zone, kind, nth| zone.failing_at(kind, nth, ZoneError::NotFound)));
    }
    if matches!(kind, ZoneCallKind::Rename | ZoneCallKind::MoveTo | ZoneCallKind::Remove) {
        all.push(("only said", |zone, kind, nth| zone.failing_at(kind, nth, ZoneError::OnlySaid)));
    }
    all
}

/// Nothing of `before` is lost, hidden in silence or counted for nothing.
#[track_caller]
fn judge(
    (what, does): (&str, Does),
    before: &MemoryZoneFiles,
    after: &MemoryZoneFiles,
    ended: &Result<OperationReport, OperationError>,
) {
    let report = match ended {
        Ok(report) => report.clone(),
        Err(OperationError::Cancelled { report } | OperationError::Failed { report, .. }) => (**report).clone(),
        // Nothing was done then.
        Err(OperationError::Refused { .. }) => {
            assert_eq!((after.acts(), after.files()), (Vec::new(), before.files()), "{what}");
            return;
        }
        Err(other) => unreachable!("{what}: {other:?}"),
    };
    let said = format!("{ended:?}");
    let bytes = |node: &MemoryNode| if let MemoryNode::File { bytes, .. } = node { Some(bytes.clone()) } else { None };
    let is_hidden = |path: &Path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'));
    let now: BTreeMap<PathBuf, Vec<u8>> =
        after.files().iter().filter_map(|(path, node)| Some((path.clone(), bytes(node)?))).collect();
    let was: Vec<(PathBuf, Vec<u8>)> =
        before.files().iter().filter_map(|(path, node)| Some((path.clone(), bytes(node)?))).collect();
    let came: Vec<&Vec<u8>> = was.iter().filter(|(path, _)| path.starts_with("/A")).map(|(_, bytes)| bytes).collect();
    for (path, there) in &now {
        let is_whole = was.iter().any(|(_, was)| was == there);
        let name = path.to_string_lossy();
        assert!(is_whole || said.contains(&*name), "{what}: a part at {name}, and nobody said it; {said}");
    }
    for (path, was) in before.files().iter().filter_map(|(path, node)| Some((path, bytes(node)?))) {
        let places: Vec<&PathBuf> = now.iter().filter(|(_, now)| **now == was).map(|(path, _)| path).collect();
        let is_told = |path: &&&PathBuf| !is_hidden(path) || said.contains(path.file_name().unwrap().to_str().unwrap());
        if path.starts_with("/A") {
            // A copy may stand beside its source; a move of the phone's own never makes two.
            let is_copied = after.calls().iter().any(|call| matches!(call, ZoneCall::CopyWithin { .. }));
            assert!(
                places.len() == 1 || (is_copied && places.len() > 1),
                "{what}: {} is at {places:?}; {said}",
                path.display()
            );
            assert!(does != Does::Copy || now.contains_key(path), "{what}: a copy took its source; {said}");
            assert!(places.iter().any(|path| is_told(&path)), "{what}: hidden at {places:?}; {said}");
        } else if places.is_empty() {
            // By a whole one of those that came, not by a part of it.
            let is_replaced = now.get(path).is_some_and(|there| came.contains(&there));
            let is_deleted = said.contains("core.report.deleted-first") || said.contains("core.report.unknown");
            assert!(is_replaced || is_deleted, "{what}: the old one is nowhere; {said}");
        } else {
            assert!(places.iter().any(|path| is_told(&path)), "{what}: hidden at {places:?}; {said}");
        }
    }
    for item in &report.done {
        let is_there = after.files().contains_key(item);
        assert!(is_there == (does == Does::Copy), "{what}: {} is counted; {said}", item.display());
    }
    assert_eq!(report.done.len() as u64, report.items_done, "{what}");
}

mod negative {
    use super::*;

    #[test]
    fn nothing_is_lost_whatever_fails_at_whatever_call() {
        assert!(every_call_of(ways_itself()) > 3000);
    }

    #[test]
    fn nothing_is_lost_by_a_copy_within_whatever_fails_at_whatever_call() {
        assert!(every_call_of(ways_by_a_copy()) > 3000);
    }

    #[test]
    fn nothing_is_lost_on_the_way_to_a_new_folder_whatever_fails_at_whatever_call() {
        assert!(every_call_of(ways_into_a_new_folder()) > 1000);
    }

    /// Runs each way once whole, then once for each of its calls and each fault; how many runs that were.
    #[track_caller]
    fn every_call_of(ways: Vec<Way>) -> usize {
        let mut tried = 0;
        for way in ways {
            let whole = Arc::new((way.build)());
            let report = run(&way, &whole, AnswerKey::Skip).unwrap();
            assert_eq!(report.items_done, way.items.len() as u64, "{}", way.name);
            assert!(
                report.lines.iter().all(|line| matches!(line.kind, LineKind::Note | LineKind::KeptPartly)),
                "{}: {:?}",
                way.name,
                report.lines
            );
            let mut counts: BTreeMap<ZoneCallKind, usize> = BTreeMap::new();
            for call in whole.calls() {
                *counts.entry(kind_of(&call)).or_default() += 1;
            }
            for (kind, count) in counts {
                for nth in 1..=count {
                    for (fault, with) in faults(kind) {
                        for answer in [AnswerKey::Skip, AnswerKey::Retry] {
                            let what = format!("{}: {kind:?} {nth} {fault}, {answer:?}", way.name);
                            let zone = Arc::new(with((way.build)(), kind, nth));

                            let ended = run(&way, &zone, answer);

                            judge((&what, way.does), &(way.build)(), &zone, &ended);
                            let is_whole =
                                ended.as_ref().is_ok_and(|report| report.items_done == way.items.len() as u64);
                            let report = match &ended {
                                Ok(report) => Some(report),
                                Err(OperationError::Cancelled { report } | OperationError::Failed { report, .. }) => {
                                    Some(&**report)
                                }
                                Err(_) => None,
                            };
                            // A run that ends on a question says why itself; what an act left has a line.
                            let is_said = report.is_none_or(|report| !report.lines.is_empty())
                                || (ended.is_err() && (is_question(kind) || kind == ZoneCallKind::MakeFolder));
                            assert!(is_whole || is_said, "{what}: not moved, and in silence");
                            if way.is_named_in_place && kind == ZoneCallKind::Rename {
                                zone.forget_cues();
                            }
                            assert_eq!(zone.unused_cues(), Vec::<String>::new(), "{what}");
                            tried += 1;
                        }
                    }
                }
            }
        }
        tried
    }
}
