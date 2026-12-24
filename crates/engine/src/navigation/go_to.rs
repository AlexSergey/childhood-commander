//! Go to folder: the dialog of a panel, its answer under the lock, and what a failed listing of the typed path comes
//! to (a file's folder listed with the cursor on it, or the dialog asked again).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    CancelToken, CommandError, EntryKind, Event, FIELD_PROBLEM_GO_TO_MISSING, FieldId, FieldProblem, GO_TO_FIELD,
    GoToProblem, Location, PanelId, QuestionId, Reply, SourceError, Text, TextRule, ZoneKey, completion_of, core_text,
    expand_path, field_folder, go_to_question, split_completion,
};

use crate::engine::Inner;
use crate::listing::{Arrival, Prepared, finish, prepare, spawn_listing, spawn_prepared, try_prepare};
use crate::questions::{Asker, Pending};
use crate::state::State;

/// What a Go to folder question was asked for: the panel and the folder relative paths start from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GoToAsk {
    pub(crate) panel: PanelId,
    pub(crate) folder: PathBuf,
}

/// What the failed listing of a typed path came to.
#[derive(Debug)]
pub(crate) enum GoneToFailure {
    /// The path is a file: its folder's listing, the cursor to land on the file (none when that zone is gone).
    Parent(Option<Prepared>),
    /// Nothing is at the path: the dialog is asked again.
    AskedAgain,
}

/// Queues the question for `panel`: the folder it shows or is going to (home for a panel on a phone, whose paths are
/// not the Mac's) proposed by `field_folder` (the text `proposal` instead when asked again), the rule `TextRule::Folder
/// { folder, home, roots: state.zones.disk_roots() }`, the suggestions the recent folders of a disk zone as
/// `field_folder` writes them, the first 10; `problem` preset under the field (`with_problems`). After shutdown asks
/// nothing.
pub(crate) fn ask_go_to(
    state: &mut State,
    panel: PanelId,
    proposal: Option<&str>,
    problem: Option<Text>,
) -> Result<(), CommandError> {
    if state.shut_down {
        return Ok(());
    }
    let heading = state.panels.get(panel).heading_to().clone();
    let startup = state.zones.startup_disk();
    let folder = match startup {
        Some(zone) if !state.zones.is_on_disk(heading.zone) => Location { zone, path: state.home.clone() },
        _ => heading,
    };
    let written = |location: &Location| field_folder(&location.path, &state.home, Some(location.zone) == startup);
    let proposal = proposal.map_or_else(|| written(&folder), str::to_owned);
    let recent: Vec<String> =
        state.navigation.recent.iter().filter(|location| state.zones.is_on_disk(location.zone)).map(written).collect();
    let rule =
        TextRule::Folder { folder: folder.path.clone(), home: state.home.clone(), roots: state.zones.disk_roots() };
    let mut question = go_to_question(&proposal, rule, &recent);
    if let (Some(text), Ok(field)) = (problem, FieldId::new(GO_TO_FIELD)) {
        question = question.with_problems(vec![FieldProblem { field, text }]);
    }
    let id = QuestionId::new(state.question_ids.next()?);
    let ask = GoToAsk { panel, folder: folder.path };
    if let Some(asked) = state.questions.push(Pending::own(id, Asker::GoTo(ask), question)) {
        state.queue(asked);
    }
    Ok(())
}

/// Under the lock, the answer: `expand_path` again with the ask's inputs, the zone `zone_at(path)`; no zone → asked
/// again with `outside-zones`; else `prepare(state, panel, Location { zone, path }, Arrival::GoneTo { text })`. A
/// listing that cannot be prepared (`Source(e)`) queues `OpenFailed { panel, reason: e.text() }`.
pub(crate) fn apply_go_to(state: &mut State, ask: &GoToAsk, reply: &Reply) -> Option<Prepared> {
    let text = reply.values.text(GO_TO_FIELD)?.trim();
    let path = expand_path(text, &ask.folder, &state.home).ok()?;
    let Some(zone) = state.zones.zone_at(&path) else {
        // Only a zone gone since the dialog was asked gets here: its rule took the path. Out of question ids, the
        // dialog is not asked again and nothing changes.
        let _ = ask_go_to(state, ask.panel, Some(text), Some(GoToProblem::OutsideZones.text()));
        return None;
    };
    let arrival = Arrival::GoneTo { text: text.to_owned() };
    match try_prepare(state, ask.panel, Location { zone, path }, arrival) {
        Ok(prepared) => Some(prepared),
        Err(CommandError::Source(error)) => {
            state.queue(Event::OpenFailed { panel: ask.panel, reason: Text::new(error.text()) });
            None
        }
        Err(_) => None,
    }
}

/// Under the lock, in `end_listing`: the open of `GoneTo { text }` failed with `error`. `NotAFolder` → the parent of
/// the path prepared as the user's open, the cursor landing on its name (`Arrival::Up { left: name }`: an `Opened`
/// would forget a name to land on in another folder; history and the recent folders take both alike); `NotFound` →
/// asked again with `text` and `core.field.problem.go-to.missing`; any other → `None` (an open's failure, as today).
pub(crate) fn gone_to_failed(
    state: &mut State,
    panel: PanelId,
    at: &Location,
    text: &str,
    error: SourceError,
) -> Option<GoneToFailure> {
    match error {
        SourceError::NotAFolder => {
            let (parent, name) = (at.path.parent()?, at.path.file_name()?);
            let parent = Location { zone: at.zone, path: parent.to_path_buf() };
            let arrival = Arrival::Up { left: name.to_os_string() };
            Some(GoneToFailure::Parent(prepare(state, panel, parent, arrival)))
        }
        SourceError::NotFound => {
            ask_go_to(state, panel, Some(text), Some(core_text(FIELD_PROBLEM_GO_TO_MISSING))).ok()?;
            Some(GoneToFailure::AskedAgain)
        }
        _ => None,
    }
}

/// The name of the thread that asks the disk for the real path of a typed one.
const REAL_PATH_THREAD: &str = "commander-real-path";

/// The open of a typed path, prepared and not listed yet.
pub(crate) struct Typed {
    pub(crate) panel: PanelId,
    /// The path as typed, expanded.
    pub(crate) folder: PathBuf,
    /// The key of its zone.
    pub(crate) key: ZoneKey,
    pub(crate) cancel: CancelToken,
    pub(crate) text: String,
}

/// Asks the disk for the real path of `typed` on a thread, never under the lock, then lists that one in its own zone:
/// one folder has one path, whatever was typed (another case, a link), in the history, the favourites and the zone's
/// tab. A path the disk cannot resolve, or one that no zone holds, is listed as typed.
pub(crate) fn spawn_typed(inner: &Arc<Inner>, typed: Typed) {
    let typed = Arc::new(typed);
    let (worker, asked) = (Arc::clone(inner), Arc::clone(&typed));
    let spawned = inner.workers.spawn(REAL_PATH_THREAD, move || {
        match real_path(&worker, &asked.key, &asked.folder, &asked.cancel) {
            Some(real) => open_real(&worker, &asked, real),
            None => list_as_typed(&worker, &asked),
        }
    });
    if spawned.is_err() {
        list_as_typed(inner, &typed);
    }
}

fn list_as_typed(inner: &Arc<Inner>, typed: &Typed) {
    // One that cannot start shows its panel failed.
    let _ = spawn_listing(inner, typed.panel, typed.folder.clone(), &typed.key, &typed.cancel);
}

/// The open of `typed` begun anew at its path `real`, unless another took its place meanwhile. A zone that may not be
/// opened now (it is leaving) refuses it, as an open there.
fn open_real(inner: &Arc<Inner>, typed: &Typed, real: PathBuf) {
    let mut state = inner.state.lock_lenient();
    if typed.cancel.is_cancelled() {
        return;
    }
    let Some(zone) = state.zones.zone_at(&real) else {
        drop(state);
        return list_as_typed(inner, typed);
    };
    let arrival = Arrival::GoneTo { text: typed.text.clone() };
    let prepared = try_prepare(&mut state, typed.panel, Location { zone, path: real }, arrival);
    drop(state);
    match prepared {
        Ok(prepared) => {
            inner.send_events();
            spawn_prepared(inner, prepared.resolved());
        }
        Err(CommandError::Source(error)) => {
            finish(inner, typed.panel, &typed.folder, &typed.key, &typed.cancel, Err(error), None);
        }
        Err(_) => list_as_typed(inner, typed),
    }
}

/// The real path of `folder`, asked of the zone `key` as its reader, with no lock held; `None` when it is `folder`
/// itself, when the zone cannot tell and when `cancel` came first.
fn real_path(inner: &Inner, key: &ZoneKey, folder: &Path, cancel: &CancelToken) -> Option<PathBuf> {
    let source = inner.ports.zones.source(key)?;
    let _reading = inner.readers.enter(key);
    if cancel.is_cancelled() {
        return None;
    }
    // A source that panics cannot tell.
    let real = catch_unwind(AssertUnwindSafe(|| source.real_path(folder))).ok()?.ok()?;
    (real != folder).then_some(real)
}

/// The name of the completion's worker thread.
const THREAD_NAME: &str = "commander-completion";

/// Lists, on a worker, the folder of `text` and answers `FolderCompletions` (see `Engine::complete_folder`). Under the
/// lock only the question is checked, the old completion cancelled and the new token kept; a text that names no folder
/// of a disk zone is answered at once with no items.
pub(crate) fn complete_folder(inner: &Arc<Inner>, question: QuestionId, text: String) -> Result<(), CommandError> {
    let (head, rest) = split_completion(&text);
    let (head, rest) = (head.to_owned(), rest.to_owned());
    let mut state = inner.state.lock()?;
    let Some((shown, _, Asker::GoTo(ask))) = state.questions.shown() else {
        return Err(CommandError::UnknownQuestion { question });
    };
    if shown != question {
        return Err(CommandError::UnknownQuestion { question });
    }
    let folder = if head.is_empty() { Ok(ask.folder.clone()) } else { expand_path(&head, &ask.folder, &state.home) };
    let target = folder.ok().and_then(|folder| {
        let zone = state.zones.zone_at(&folder)?;
        let key = state.zones.info(zone).filter(|_| state.zones.closed(zone).is_none())?.key.clone();
        Some((key, folder))
    });
    if let Some(old) = state.navigation.completion.take() {
        old.cancel();
    }
    let Some((key, folder)) = target else {
        state.queue(Event::FolderCompletions { question, text, items: Vec::new(), common: None });
        drop(state);
        inner.send_events();
        return Ok(());
    };
    let token = CancelToken::new();
    state.navigation.completion = Some(token.clone());
    drop(state);
    let job = Completion { question, text, head, rest, key, folder, token };
    let worker = Arc::clone(inner);
    let shared = Arc::new(job);
    let started = Arc::clone(&shared);
    let spawned = inner.workers.spawn(THREAD_NAME, move || {
        let listed = catch_unwind(AssertUnwindSafe(|| folder_names(&worker, &started)));
        // A source that panics, or fails, offers no folders; a cancelled listing is overtaken and says nothing.
        let names = match listed {
            Ok(Ok(names)) => names,
            Ok(Err(SourceError::Cancelled)) => return,
            Ok(Err(_)) | Err(_) => Vec::new(),
        };
        answer(&worker, &started, &names);
    });
    if spawned.is_err() {
        answer(inner, &shared, &[]);
    }
    Ok(())
}

/// What one completion asks: the question, the text, its two halves, and the folder to list.
struct Completion {
    question: QuestionId,
    text: String,
    head: String,
    rest: String,
    key: ZoneKey,
    folder: PathBuf,
    token: CancelToken,
}

/// Where the folder of `job` is listed: its real path in the zone that holds it, refused as an open there when that
/// zone is closed; as typed when the disk tells no other path, or no zone holds it.
fn completed_in(inner: &Inner, job: &Completion) -> Result<(ZoneKey, PathBuf), SourceError> {
    let as_typed = || (job.key.clone(), job.folder.clone());
    let Some(real) = real_path(inner, &job.key, &job.folder, &job.token) else { return Ok(as_typed()) };
    let state = inner.state.lock_lenient();
    let Some(zone) = state.zones.zone_at(&real) else { return Ok(as_typed()) };
    match state.zones.closed(zone) {
        Some(error) => Err(error),
        None => Ok(state.zones.info(zone).map_or_else(as_typed, |info| (info.key.clone(), real))),
    }
}

/// The names of the folders in the folder of `job`, from its zone, with no lock held.
fn folder_names(inner: &Inner, job: &Completion) -> Result<Vec<String>, SourceError> {
    let (key, folder) = completed_in(inner, job)?;
    let source = inner.ports.zones.source(&key).ok_or(SourceError::Gone)?;
    let _reading = inner.readers.enter(&key);
    if job.token.is_cancelled() {
        return Err(SourceError::Cancelled);
    }
    let mut entries = Vec::new();
    source.list(&folder, &job.token, &mut entries)?;
    Ok(entries.into_iter().filter(|entry| entry.kind == EntryKind::Folder).map(|entry| entry.name).collect())
}

/// Under the lock, once: queues the completions of `names`, unless the completion was overtaken or its question is no
/// longer shown.
fn answer(inner: &Arc<Inner>, job: &Completion, names: &[String]) {
    let mut state = inner.state.lock_lenient();
    if job.token.is_cancelled() || state.shut_down {
        return;
    }
    state.navigation.completion = None;
    if !matches!(state.questions.shown(), Some((shown, _, Asker::GoTo(_))) if shown == job.question) {
        return;
    }
    let (items, common) = completion_of(&job.head, &job.rest, names);
    state.queue(Event::FolderCompletions { question: job.question, text: job.text.clone(), items, common });
    drop(state);
    inner.send_events();
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::Receiver;

    use commander_core::{AnswerKey, FieldAnswer, FieldValue, ListingState, ZoneAct, ZoneKind};
    use commander_testing::{FakeFolderSource, FakeZones, Node, startup_disk};

    use super::*;
    use crate::Engine;
    use crate::engine::LIMITS;
    use crate::testing::{engine_on, engine_over_zones, events_so_far, next_event, root, zone_info};

    const TREE: &[Node<'_>] = &[Node::Folder("home/docs/inner")];
    const STICK: &str = "/Volumes/STICK";

    /// The id of the dialog shown and the text it proposes.
    fn shown(engine: &Engine) -> (QuestionId, String) {
        let question = engine.snapshot().unwrap().question.unwrap();
        let commander_core::FieldViewKind::Text { value, .. } = &question.fields[0].kind else {
            unreachable!("the folder is a text")
        };
        (question.id, value.clone())
    }

    fn go(engine: &Engine, text: &str) {
        engine.go_to_folder(PanelId::Left).unwrap();
        let field = FieldId::new(GO_TO_FIELD).unwrap();
        let typed = vec![FieldAnswer { field, value: FieldValue::Text(text.to_owned()) }];
        engine.answer_question(shown(engine).0, AnswerKey::Confirm, false, typed).unwrap();
    }

    fn opened(events: &Receiver<Event>, is_there: impl Fn(&Location) -> bool, engine: &Engine) {
        next_event(events, |event| {
            let shown = engine.inner().state.lock_lenient().panels.get(PanelId::Left).location().clone();
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready)
                && is_there(&shown)
        });
    }

    /// The completion of `~/d` for `question`, whose folder is not listed here.
    fn completion(question: QuestionId, token: CancelToken) -> Completion {
        let (key, folder) = (ZoneKey::new("any"), root().join("home"));
        Completion { question, text: "~/d".into(), head: "~/".into(), rest: "d".into(), key, folder, token }
    }

    /// Whether completions were answered before now, also when another thread sends them.
    fn has_completions(engine: &Engine, events: &Receiver<Event>) -> bool {
        events_so_far(engine, events).iter().any(|event| matches!(event, Event::FolderCompletions { .. }))
    }

    mod negative {
        use super::*;

        #[test]
        fn a_completion_cancelled_or_after_the_shutdown_answers_nothing() {
            let setup = engine_on(TREE, Vec::new());
            setup.engine.go_to_folder(PanelId::Left).unwrap();
            let question = shown(&setup.engine).0;
            let (inner, names) = (setup.engine.inner(), ["docs".to_owned()]);
            let newer = CancelToken::new();
            inner.state.lock_lenient().navigation.completion = Some(newer);

            let overtaken = completion(question, CancelToken::new());
            overtaken.token.cancel();
            answer(inner, &overtaken, &names);
            assert!(!has_completions(&setup.engine, &setup.events), "overtaken");
            assert!(inner.state.lock_lenient().navigation.completion.is_some(), "the newer one goes on");

            inner.state.lock_lenient().shut_down = true;
            answer(inner, &completion(question, CancelToken::new()), &names);
            assert!(!has_completions(&setup.engine, &setup.events), "after the shutdown");

            inner.state.lock_lenient().shut_down = false;
            answer(inner, &completion(question, CancelToken::new()), &names);
            assert!(has_completions(&setup.engine, &setup.events), "one asked for is answered");
        }

        #[test]
        fn a_link_to_a_volume_that_is_leaving_is_refused_and_never_listed() {
            let photos = PathBuf::from(STICK).join("Photos");
            let disk = FakeFolderSource::new(&root(), TREE).unwrap().with_real_path("home/stick", &photos);
            let stick = Arc::new(FakeFolderSource::new(STICK.as_ref(), &[Node::Folder("Photos")]).unwrap());
            let zones = FakeZones::new()
                .with(startup_disk(&root(), "Disk"), Arc::new(disk))
                .with(zone_info(STICK, ZoneKind::Volume, STICK.into()), Arc::clone(&stick) as _);
            let (engine, events) = engine_over_zones(Arc::new(zones), LIMITS.shutdown);
            assert!(engine.wait_idle(LIMITS.shutdown));
            let mut state = engine.inner().state.lock_lenient();
            let zone = state.zones.find(&ZoneKey::new(STICK)).unwrap().0;
            state.zones.begin_act(&[zone], ZoneAct::Eject);
            drop(state);

            go(&engine, "~/stick");

            let refused = next_event(&events, |event| matches!(event, Event::OpenFailed { .. }));
            let reason = Text::new(SourceError::Leaving.text());
            assert_eq!(refused, Event::OpenFailed { panel: PanelId::Left, reason });
            assert_eq!(stick.listings(), 0);
            assert_eq!(engine.snapshot().unwrap().left.listing, ListingState::Ready);
        }

        #[test]
        fn a_phones_folder_is_never_proposed_as_a_path_of_the_mac() {
            let source = || Arc::new(FakeFolderSource::new(&root(), TREE).unwrap());
            let zones = FakeZones::new()
                .with(startup_disk(&root(), "Disk"), source())
                .with(zone_info("phone:1", ZoneKind::Phone, root()), source());
            let (engine, events) = engine_over_zones(Arc::new(zones), LIMITS.shutdown);
            assert!(engine.wait_idle(LIMITS.shutdown));
            let phone = engine.inner().state.lock_lenient().zones.find(&ZoneKey::new("phone:1")).unwrap().0;
            engine.open_zone(PanelId::Left, phone).unwrap();
            opened(&events, |at| at.zone == phone, &engine);

            engine.go_to_folder(PanelId::Left).unwrap();

            assert_eq!(shown(&engine).1, "~");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_folder_being_opened_is_proposed_and_relative_paths_start_from_it() {
            let (source, gate) = FakeFolderSource::new(&root(), TREE).unwrap().with_held("home/docs");
            let zones = FakeZones::new().with(startup_disk(&root(), "Disk"), Arc::new(source));
            let (engine, events) = engine_over_zones(Arc::new(zones), LIMITS.shutdown);
            assert!(engine.wait_idle(LIMITS.shutdown));
            let docs = engine.snapshot().unwrap().left.rows.entries[1].id;
            engine.open_entry(PanelId::Left, docs).unwrap();

            engine.go_to_folder(PanelId::Left).unwrap();
            assert_eq!(shown(&engine).1, "~/docs");
            engine.answer_question(shown(&engine).0, AnswerKey::Cancel, false, Vec::new()).unwrap();
            go(&engine, "inner");
            opened(&events, |at| at.path == root().join("home/docs/inner"), &engine);
            gate.open();
        }
    }
}
