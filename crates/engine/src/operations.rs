//! The operation runner: one operation at a time, on its own thread, through the port of its zones (`run_on`).

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    ActionId, ByteSize, CancelToken, CommandError, Destination, Event, LineKind, Location,
    OPERATION_REFUSED_READ_ONLY_ZONE, OPERATION_ZONE_GONE, Operation, OperationError, OperationId, OperationKind,
    OperationOutcome, OperationProgress, OperationReport, OperationView, PanelId, Phase, ProgressSink, Questions,
    SourceError, Text, TextArg, Timestamp, ZoneId, ZoneKey, ZonePlaces, ZoneState, check_listed, core_text,
    operation_title,
};

use crate::agent;
use crate::engine::{Inner, Ports};
use crate::listing::{Keep, Refresh, prepare_refresh, spawn_prepared};
use crate::navigation::favourites;
use crate::questions::{Asker, EngineQuestions};
use crate::selection;
use crate::state::State;
use crate::zones::ZoneTable;

/// The name of every operation thread.
const THREAD_NAME: &str = "commander-operation";

/// The running operation, as the state keeps it.
#[derive(Debug)]
pub(crate) struct RunningOperation {
    id: OperationId,
    kind: OperationKind,
    title: Text,
    /// The last progress sent.
    progress: Option<OperationProgress>,
    cancel: CancelToken,
    /// The zones the operation reads or changes.
    zones: BTreeSet<ZoneId>,
    /// One of `zones` went away during the run.
    zone_gone: bool,
    /// It told the acting phase: from then on it may have written.
    acted: bool,
    /// It was cancelled while it only asked, as a zone of it went (`let_go_of`).
    let_go: bool,
    /// The panel that asked for it: the one whose items it acts on.
    panel: PanelId,
}

impl RunningOperation {
    /// The operation as the snapshot shows it.
    pub(crate) fn view(&self) -> OperationView {
        OperationView { id: self.id, kind: self.kind, title: self.title.clone(), progress: self.progress.clone() }
    }
}

/// An operation accepted under the lock, to be started once it is released.
pub(crate) struct Launch {
    id: OperationId,
    operation: Operation,
    /// The zones it names, as they were when it was accepted.
    places: ZonePlaces,
    cancel: CancelToken,
}

/// Who requests an operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Requester {
    /// A module's action (its failures are `ActionFailed` of that action).
    Action(ActionId),
    /// The engine itself (a saved list).
    Engine,
}

/// Under the state lock: accepts `operation`, requested by `by` for `panel`, and queues its start, or queues the
/// refusal. It is checked now, against what `panel` lists now, not against what it listed when the request began; an
/// operation that names a zone the table does not hold is refused, as is one that names a volume that does not answer
/// or writes to a read-only one (`refused_by_zones`), and the kinds of its zones are read here, under the same lock: a
/// `ZoneId` is never used again, so no zone changes its ground between the choice of the port and the run. With no
/// operation id left, an action's request is `ActionFailed` and the engine's is said in `panel`'s status.
pub(crate) fn request(state: &mut State, by: &Requester, panel: PanelId, operation: Operation) -> Option<Launch> {
    let Ok(number) = state.operation_ids.next() else {
        match by {
            Requester::Action(action) => {
                state.queue(Event::ActionFailed { action: action.clone(), reason: CommandError::Internal.text() });
            }
            Requester::Engine => {
                state.panels.get_mut(panel).say(CommandError::Internal.text());
                state.queue_panel(panel);
            }
        }
        return None;
    };
    let id = OperationId::new(number);
    let other = state.panels.get(panel.other()).location();
    let target = state.panels.get(panel).target(panel, other);
    let checked = match &state.operation {
        Some(running) => Err(CommandError::Busy { running: running.id }.text()),
        None => check_listed(&operation, &target, other).map_err(|error| error.text()),
    };
    let resolved = checked
        .and_then(|()| places_of(&state.zones, &operation).ok_or_else(|| core_text(OPERATION_ZONE_GONE)))
        .and_then(|places| refused_by_zones(&state.zones, &operation).map_or(Ok(places), Err));
    let places = match resolved {
        Ok(places) => places,
        Err(reason) => {
            let outcome = OperationOutcome::Refused { reason };
            state.queue(Event::operation_finished(id, operation.kind(), outcome));
            return None;
        }
    };
    let cancel = CancelToken::new();
    let zones = operation.locations().iter().map(|location| location.zone).collect();
    let (kind, title) = (operation.kind(), operation_title(&operation));
    selection::keep(state, panel, kind);
    state.queue(Event::OperationStarted { operation: id, kind, title: title.clone() });
    state.operation = Some(RunningOperation {
        id,
        kind,
        title,
        progress: None,
        cancel: cancel.clone(),
        zones,
        zone_gone: false,
        acted: false,
        let_go: false,
        panel,
    });
    Some(Launch { id, operation, places, cancel })
}

/// Every zone `operation` names, as the table holds it now; `None` when one is not there.
fn places_of(zones: &ZoneTable, operation: &Operation) -> Option<ZonePlaces> {
    let places: Option<BTreeMap<_, _>> =
        operation.locations().into_iter().map(|at| Some((at.zone, zones.place(at.zone)?))).collect();
    places.map(ZonePlaces::new)
}

/// Why `operation` is refused before it is planned, by the zones it names: first a volume that is leaving, then one that
/// does not answer, also one it only reads, then a read-only one it writes to. The states of a phone are its executor's
/// to word.
fn refused_by_zones(zones: &ZoneTable, operation: &Operation) -> Option<Text> {
    if let Some(closed) = operation.locations().iter().find_map(|at| zones.closed(at.zone)) {
        return Some(Text::new(closed.text()));
    }
    let is_silent = |at: &&Location| zones.info(at.zone).is_some_and(|info| info.state == ZoneState::NotAnswering);
    if operation.locations().iter().any(is_silent) {
        return Some(Text::new(SourceError::NotAnswering.text()));
    }
    let read_only =
        |at: &Location| zones.info(at.zone).filter(|info| info.volume.as_ref().is_some_and(|volume| volume.read_only));
    let zone = operation.written().into_iter().find_map(read_only)?;
    Some(core_text(OPERATION_REFUSED_READ_ONLY_ZONE).with("zone", TextArg::Text(zone.name.clone())))
}

/// Runs `operation` on the port of its zones, the one place that chooses: the disk's only when every zone it names is
/// on the disk, else the zones' own. The disk's port takes a path for one of the Mac's whatever its zone.
fn run_on(
    ports: &Ports,
    operation: &Operation,
    places: &ZonePlaces,
    cancel: &CancelToken,
    progress: &mut dyn ProgressSink,
    questions: &dyn Questions,
) -> Result<OperationReport, OperationError> {
    if places.all_on_disk() {
        ports.operations.run(operation, cancel, progress, questions)
    } else {
        ports.zone_operations.run(operation, places, cancel, progress, questions)
    }
}

/// Whether a path of the operation's zone `of` names the same item in the zone `shown`: one zone, or both on the disk.
/// `of` may be gone by now, so its kind is the one it was accepted with.
fn share_paths(zones: &ZoneTable, places: &ZonePlaces, of: ZoneId, shown: ZoneId) -> bool {
    of == shown || (places.get(of).is_some_and(|place| place.kind.is_on_disk()) && zones.is_on_disk(shown))
}

/// Starts an accepted operation on a thread; when the thread cannot start, the operation ends failed.
pub(crate) fn launch(inner: &Arc<Inner>, launch: Launch) {
    let launch = Arc::new(launch);
    let (worker, job) = (Arc::clone(inner), Arc::clone(&launch));
    let spawned = inner.workers.spawn(THREAD_NAME, move || run(&worker, &job));
    if spawned.is_err() {
        end(inner, &launch, Ended { unsent: None, acted: false, typed: None }, Err(failed(0)));
    }
}

/// Cancels the running operation `operation` and closes its question; `NotRunning` when it is not the one running.
pub(crate) fn cancel(inner: &Inner, operation: OperationId) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    match &state.operation {
        Some(running) if running.id == operation => running.cancel.cancel(),
        _ => return Err(CommandError::NotRunning { operation }),
    }
    close_question(&mut state, operation);
    drop(state);
    inner.send_events();
    Ok(())
}

/// Under the lock: cancels the running operation when it is `id` (a Cancel answer to its question).
pub(crate) fn cancel_asker(state: &State, id: OperationId) {
    if let Some(running) = &state.operation
        && running.id == id
    {
        running.cancel.cancel();
    }
}

/// Under the state lock: cancels the running operation when it touches a zone that is gone and closes its question;
/// it ends failed, or cancelled without a word when it `only_asks`. The events are queued; the caller sends them.
pub(crate) fn zones_gone(state: &mut State, gone: &[ZoneId]) {
    if let Some(id) = let_go_of(state, gone) {
        close_question(state, id);
        return;
    }
    let Some(running) = &state.operation else { return };
    if gone.iter().any(|zone| running.zones.contains(zone)) {
        let id = running.id;
        end_as_gone(state, id);
    }
}

/// Under the state lock, as `zones` go or are ejected: the running operation that touches one of them but `only_asks`
/// is cancelled, its id returned for its question to be closed; it ends cancelled, as when the user cancels it, with
/// no line of a gone place. Nothing else.
pub(crate) fn let_go_of(state: &mut State, zones: &[ZoneId]) -> Option<OperationId> {
    let asking = state.operation.as_ref().is_some_and(|running| only_asks(state, running));
    let running = state.operation.as_mut().filter(|_| asking)?;
    if !zones.iter().any(|zone| running.zones.contains(zone)) {
        return None;
    }
    running.let_go = true;
    running.cancel.cancel();
    Some(running.id)
}

/// Whether `running` only asks its question: it waits for an answer and has not told the acting phase, so it has
/// written nothing; or it was let go of so.
fn only_asks(state: &State, running: &RunningOperation) -> bool {
    !running.acted && (running.let_go || state.questions.holds(&Asker::Operation(running.id)))
}

/// Under the state lock: the running operation `id` ends as one whose zone is gone, its question closed.
fn end_as_gone(state: &mut State, id: OperationId) {
    let Some(running) = state.operation.as_mut().filter(|running| running.id == id) else { return };
    running.zone_gone = true;
    running.cancel.cancel();
    close_question(state, id);
}

/// The title of the running operation when it reads or changes one of `zones`; one that `only_asks` uses none.
pub(crate) fn using(state: &State, zones: &[ZoneId]) -> Option<Text> {
    let running = state.operation.as_ref().filter(|running| !only_asks(state, running))?;
    zones.iter().any(|zone| running.zones.contains(zone)).then(|| running.title.clone())
}

/// Under the state lock, once a run of `id` tells the folder typed in its question: the mounted zone of the disk that
/// holds it joins the zones of the run, so an act on it is refused and its going ends the run; its key, for its space.
/// When that zone is leaving, the run ends as for a zone that is gone, before it writes there. No zone holds it: nothing.
fn join_typed(state: &mut State, id: OperationId, typed: &Path) -> Option<ZoneKey> {
    let zone = state.zones.zone_at(typed)?;
    if state.zones.closed(zone).is_some() {
        end_as_gone(state, id);
        return None;
    }
    let key = state.zones.info(zone)?.key.clone();
    state.operation.as_mut().filter(|running| running.id == id)?.zones.insert(zone);
    Some(key)
}

/// Under the state lock: wakes the operation `id`'s question `Cancelled` and queues what the window must show.
pub(crate) fn close_question(state: &mut State, id: OperationId) {
    for event in state.questions.purge(&Asker::Operation(id)) {
        state.queue(event);
    }
}

/// Under the state lock, at shutdown: cancels the running operation; it ends without a word.
pub(crate) fn shut_down(state: &mut State) {
    if let Some(running) = state.operation.take() {
        running.cancel.cancel();
    }
}

/// A failure of the engine's own, after `items_done` items.
fn failed(items_done: u64) -> OperationError {
    OperationError::Failed {
        reason: CommandError::Internal.text(),
        report: Box::new(OperationReport { items_done, ..OperationReport::default() }),
    }
}

/// The thread's work: runs the port of the operation's zones, asking through the engine's questions, a panic of which
/// ends the operation as failed.
fn run(inner: &Arc<Inner>, launch: &Launch) {
    let Launch { id, operation, places, cancel } = launch;
    let id = *id;
    let destination = destination_zone(operation).and_then(|zone| places.get(zone));
    // A folder typed for a phone is the phone's path: it joins no volume.
    let typed = if destination.is_some_and(|place| place.kind.is_on_disk()) { Typed::Awaited } else { Typed::Never };
    let destination = destination.map(|place| &place.key);
    let mut throttle =
        Throttle { inner, id, destination, typed, last_sent: None, first_acting: None, unsent: None, items_done: 0 };
    let questions = EngineQuestions::new(Arc::downgrade(inner), Asker::Operation(id), cancel.clone());
    let ran =
        catch_unwind(AssertUnwindSafe(|| run_on(&inner.ports, operation, places, cancel, &mut throttle, &questions)));
    let result = ran.unwrap_or_else(|_| Err(failed(throttle.items_done)));
    let acted = throttle.first_acting.is_some();
    let typed = match throttle.typed {
        Typed::Joined(key) => Some(key),
        Typed::Awaited | Typed::Never | Typed::Told => None,
    };
    end(inner, launch, Ended { unsent: throttle.unsent, acted, typed }, result);
}

/// What the run told the engine by the end, besides its result.
struct Ended {
    /// The last progress, not sent yet.
    unsent: Option<OperationProgress>,
    /// Whether it told the acting phase.
    acted: bool,
    /// The zone that the folder typed in its question joined to it.
    typed: Option<ZoneKey>,
}

/// Frees the slot and turns the end into events with the summary; the panels showing a folder the operation touched
/// or the report's `written_to` are listed again, each cursor kept on its entry's name, the one showing the landing
/// folder with its cursor on `land_on`; a run that completed with no skipped, failed or refused line clears the
/// selection of the panel that asked for it, any other panel or run keeps the selected names still listed but the
/// report's `done` items; a written text keeps the whole selection. A refused run, or one cancelled before it `acted`
/// (it never told the acting phase), changed nothing: no panel is listed again and no space asked for; after any other
/// the space of every zone it names is, and of the zone its typed folder joined. `written_to` and `done` are paths of
/// the operation's zones: a panel takes them for its own only where `share_paths` says so.
fn end(inner: &Arc<Inner>, launch: &Launch, ended: Ended, result: Result<OperationReport, OperationError>) {
    let Ended { unsent, acted, typed } = ended;
    let Launch { id, operation, places, .. } = launch;
    let id = *id;
    let mut guard = inner.state.lock_lenient();
    let state = &mut *guard;
    let running = state.operation.take_if(|running| running.id == id);
    let Some(running) = running.filter(|_| !state.shut_down) else {
        // `shutdown` took it: no one is told, but the favourites follow what it moved.
        let followed = favourites::followed(state, operation, &OperationOutcome::from(result));
        drop(guard);
        favourites::follow(inner, &followed);
        return;
    };
    let (zone_gone, requester) = (running.zone_gone, running.panel);
    if let Some(progress) = unsent {
        state.queue(Event::OperationProgress { operation: id, progress });
    }
    let mut outcome = match result {
        Err(OperationError::Cancelled { report }) if zone_gone => {
            OperationOutcome::Failed { reason: core_text(OPERATION_ZONE_GONE), report: *report }
        }
        Err(OperationError::Failed { report, .. }) if zone_gone => {
            OperationOutcome::Failed { reason: core_text(OPERATION_ZONE_GONE), report: *report }
        }
        other => OperationOutcome::from(other),
    };
    agent::report_answers(state, id, &mut outcome);
    let (land_on, written_to) = match &outcome {
        OperationOutcome::Done { report }
        | OperationOutcome::Cancelled { report }
        | OperationOutcome::Failed { report, .. } => (report.land_on.clone(), report.written_to.clone()),
        OperationOutcome::Refused { .. } => (None, None),
    };
    let unchanged = match &outcome {
        OperationOutcome::Refused { .. } => true,
        OperationOutcome::Cancelled { .. } => !acted,
        OperationOutcome::Done { .. } | OperationOutcome::Failed { .. } => false,
    };
    let (clean, done) = match &outcome {
        OperationOutcome::Done { report } => {
            (report.lines.iter().all(|line| !is_unfinished(line.kind)), report.done.clone())
        }
        OperationOutcome::Cancelled { report } | OperationOutcome::Failed { report, .. } => {
            (false, report.done.clone())
        }
        OperationOutcome::Refused { .. } => (false, Vec::new()),
    };
    let followed = favourites::followed(state, operation, &outcome);
    state.queue(Event::operation_finished(id, operation.kind(), outcome));
    if unchanged {
        drop(guard);
        inner.send_events();
        favourites::follow(inner, &followed);
        return;
    }
    let touched = touched_folders(operation);
    let landing = landing_folder(operation);
    let mut listings = Vec::new();
    let shares = |zones: &ZoneTable, of: Option<ZoneId>, at: &Location| {
        of.is_some_and(|of| share_paths(zones, places, of, at.zone))
    };
    let is_changed = |zones: &ZoneTable, at: &Location| {
        let is_written_to = written_to.as_deref() == Some(at.path.as_path());
        touched.contains(at) || is_written_to && shares(zones, destination_zone(operation), at)
    };
    for panel in [PanelId::Left, PanelId::Right] {
        let shown = state.panels.get(panel).location().clone();
        let done: &[PathBuf] = if shares(&state.zones, source_zone(operation), &shown) { &done } else { &[] };
        let keep = if operation.kind() == OperationKind::WriteText {
            // A written list is none of the selected items: the selection stays, whatever the outcome.
            Keep::AllBut(Vec::new())
        } else {
            keep_after(clean && panel == requester, done, &shown)
        };
        let land_on = land_on.clone().filter(|_| landing == Some(&shown));
        listings.extend(prepare_refresh(state, panel, Refresh { keep, land_on }, &is_changed));
    }
    drop(guard);
    inner.send_events();
    // Its `FavouritesChanged` comes right after `OperationFinished`, before the panels are listed again.
    favourites::follow(inner, &followed);
    // No panel may show them, and then no listing asks for their space.
    for place in places.values() {
        inner.ports.zones.look_again(&place.key);
    }
    if let Some(key) = typed.filter(|key| !places.values().any(|place| place.key == *key)) {
        inner.ports.zones.look_again(&key);
    }
    for listing in listings {
        spawn_prepared(inner, listing);
    }
}

/// Whether a report line says its item was not finished.
fn is_unfinished(kind: LineKind) -> bool {
    matches!(kind, LineKind::Skipped | LineKind::Failed | LineKind::Refused)
}

/// What the panel showing `shown` keeps selected: nothing when `clear`, else all but the `done` items in it.
fn keep_after(clear: bool, done: &[PathBuf], shown: &Location) -> Keep {
    if clear {
        return Keep::None;
    }
    let names = done
        .iter()
        .filter(|path| path.parent() == Some(shown.path.as_path()))
        .filter_map(|path| path.file_name().map(OsStr::to_os_string))
        .collect();
    Keep::AllBut(names)
}

/// The zone of the paths of the report's `done`: the items', all of one panel; `None` for an operation without items.
fn source_zone(operation: &Operation) -> Option<ZoneId> {
    match operation {
        Operation::MakeFolder { .. } | Operation::MakeFile { .. } | Operation::WriteText { .. } => None,
        Operation::Copy { items, .. }
        | Operation::Move { items, .. }
        | Operation::Delete { items, .. }
        | Operation::MoveToNewFolder { items, .. } => items.first().map(|item| item.zone),
    }
}

/// The zone of the report's `written_to`, where a typed folder is too; `None` for a delete.
fn destination_zone(operation: &Operation) -> Option<ZoneId> {
    match operation {
        Operation::MakeFolder { parent, .. }
        | Operation::MakeFile { parent, .. }
        | Operation::WriteText { parent, .. }
        | Operation::MoveToNewFolder { parent, .. } => Some(parent.zone),
        Operation::Copy { to, .. } | Operation::Move { to, .. } => Some(to.folder().zone),
        Operation::Delete { .. } => None,
    }
}

/// The folders whose content the operation changes or reads: the parents of its items and its destination.
fn touched_folders(operation: &Operation) -> Vec<Location> {
    let parent = |item: &Location| item.path.parent().map(|path| Location { zone: item.zone, path: path.to_owned() });
    match operation {
        Operation::MakeFolder { parent, .. }
        | Operation::MakeFile { parent, .. }
        | Operation::WriteText { parent, .. }
        | Operation::MoveToNewFolder { parent, .. } => vec![parent.clone()],
        Operation::Copy { items, to, .. } | Operation::Move { items, to, .. } => {
            items.iter().filter_map(parent).chain(std::iter::once(to.folder().clone())).collect()
        }
        Operation::Delete { items, .. } => items.iter().filter_map(parent).collect(),
    }
}

/// The folder whose panel puts its cursor on the report's `land_on`: the parent of a new item, a written text or the
/// folder a move into a new folder made, the `As` folder of a copy or a move; an `Into` copy or move and a delete land
/// nowhere.
fn landing_folder(operation: &Operation) -> Option<&Location> {
    match operation {
        Operation::MakeFolder { parent, .. }
        | Operation::MakeFile { parent, .. }
        | Operation::WriteText { parent, .. }
        | Operation::MoveToNewFolder { parent, .. } => Some(parent),
        Operation::Copy { to: Destination::As { folder, .. }, .. }
        | Operation::Move { to: Destination::As { folder, .. }, .. } => Some(folder),
        Operation::Copy { .. } | Operation::Move { .. } | Operation::Delete { .. } => None,
    }
}

/// The seconds left at `progress`, from the clock second and bytes of the first acting progress: `None` within that
/// second, without a total, or with no byte done since; else the bytes left at the rate so far, rounded up.
fn seconds_left(first: (Timestamp, ByteSize), now: Timestamp, progress: &OperationProgress) -> Option<u64> {
    let (first_at, first_bytes) = first;
    let elapsed = now.secs().saturating_sub(first_at.secs());
    let total = progress.bytes_total?.get();
    let done = progress.bytes_done.get();
    let gained = done.checked_sub(first_bytes.get()).filter(|gained| *gained > 0)?;
    if elapsed == 0 {
        return None;
    }
    let left = u128::from(total.saturating_sub(done)) * u128::from(elapsed);
    Some(u64::try_from(left.div_ceil(u128::from(gained))).unwrap_or(u64::MAX))
}

/// Sends the first progress and each change of phase at once, else at most one per clock second; the last one is kept
/// for the end. It fills each progress's `seconds_left` from the clock, and with each acting one it sends it asks for
/// the space of the destination's zone and of the zone its typed folder joined. The typed folder is joined before
/// anything is throttled.
struct Throttle<'a> {
    inner: &'a Inner,
    id: OperationId,
    /// The zone that fills up while the operation acts.
    destination: Option<&'a ZoneKey>,
    /// The folder typed in the question, as far as it is known.
    typed: Typed,
    /// The phase and the clock second of the last progress sent.
    last_sent: Option<(Phase, Timestamp)>,
    /// The clock second and the bytes done of the first acting progress.
    first_acting: Option<(Timestamp, ByteSize)>,
    /// The newest progress not sent yet.
    unsent: Option<OperationProgress>,
    items_done: u64,
}

/// What became of the folder typed in the question of a run.
#[derive(Debug, PartialEq, Eq)]
enum Typed {
    /// None is told yet.
    Awaited,
    /// The destination is not on the disk: a typed folder is its zone's path.
    Never,
    /// It was told and joined no zone, or ended the run.
    Told,
    /// It was told; this zone joined the run.
    Joined(ZoneKey),
}

impl Throttle<'_> {
    /// The first folder typed that a progress tells joins the run, under the lock; once a run.
    fn join(&mut self, progress: &OperationProgress) {
        let Some(path) = progress.written_to.as_deref().filter(|_| self.typed == Typed::Awaited) else { return };
        let mut state = self.inner.state.lock_lenient();
        let joined = if state.shut_down { None } else { join_typed(&mut state, self.id, path) };
        drop(state);
        self.inner.send_events();
        self.typed = joined.map_or(Typed::Told, Typed::Joined);
    }
}

impl ProgressSink for Throttle<'_> {
    fn progress(&mut self, mut progress: OperationProgress) {
        self.join(&progress);
        self.items_done = progress.items_done;
        let now = self.inner.ports.clock.now();
        if progress.phase == Phase::Acting && self.first_acting.is_none() {
            self.first_acting = Some((now, progress.bytes_done));
        }
        progress.seconds_left = self.first_acting.and_then(|first| seconds_left(first, now, &progress));
        if self.last_sent.is_some_and(|(phase, sent)| phase == progress.phase && now.secs() <= sent.secs()) {
            self.unsent = Some(progress);
            return;
        }
        self.last_sent = Some((progress.phase, now));
        self.unsent = None;
        let mut state = self.inner.state.lock_lenient();
        if state.shut_down {
            return;
        }
        if let Some(running) = state.operation.as_mut().filter(|running| running.id == self.id) {
            running.acted |= matches!(progress.phase, Phase::Acting | Phase::Verifying);
            running.progress = Some(progress.clone());
        }
        let is_acting = progress.phase == Phase::Acting;
        state.queue(Event::OperationProgress { operation: self.id, progress });
        drop(state);
        self.inner.send_events();
        if is_acting {
            let typed = match &self.typed {
                Typed::Joined(key) => Some(key).filter(|key| self.destination != Some(*key)),
                Typed::Awaited | Typed::Never | Typed::Told => None,
            };
            for zone in self.destination.into_iter().chain(typed) {
                self.inner.ports.zones.look_again(zone);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, channel};
    use std::time::{Duration, Instant};

    use std::ffi::OsString;

    use commander_core::{
        AnswerKey, ByteSize, Clock, CopyOptions, CursorMove, DeleteMode, Destination, ERROR_INTERNAL, EntryRef,
        ListingState, Module, OperationKind, OperationView, Operations, OutcomeDisplay, Phase, Question, QuestionId,
        QuestionView, Questions, SelectRequest, Target, Text, TextKey, VolumeInfo, VolumeKind, ZoneInfo, ZoneKind,
        ZoneState, delete_question, form_question, operation_title,
    };
    use commander_core::{REPORT_SKIPPED_ANSWERED, ReportLine};
    use commander_testing::{FakeClock, FakeFolderSource, Gate, Node, RecordingOperations, ScriptedQuestions};

    use super::*;
    use crate::testing::{
        Setup, TestModule, descriptor, engine_with_both_ports, engine_with_ports, next_event, zone_info,
    };

    const GUARD: Duration = Duration::from_secs(10);

    const TREE: &[Node<'_>] =
        &[Node::Folder("home/docs"), Node::File("home/docs/inner.txt", 3), Node::File("home/a.txt", 5)];

    fn go() -> ActionId {
        ActionId::parse("demo.go").unwrap()
    }

    fn step(items_done: u64) -> OperationProgress {
        OperationProgress {
            phase: Phase::Acting,
            items_done,
            items_total: Some(9),
            bytes_done: ByteSize::new(0),
            bytes_total: None,
            current: None,
            seconds_left: None,
            written_to: None,
        }
    }

    fn planning() -> OperationProgress {
        OperationProgress { phase: Phase::Planning, ..step(0) }
    }

    /// An acting progress at `bytes_done` of 400 bytes.
    fn acting(items_done: u64, bytes_done: u64) -> OperationProgress {
        OperationProgress {
            bytes_done: ByteSize::new(bytes_done),
            bytes_total: Some(ByteSize::new(400)),
            ..step(items_done)
        }
    }

    fn at(path: &str) -> Location {
        Location { zone: ZoneId::new(1), path: path.into() }
    }

    /// A module whose action `demo.go` requests what `build` makes of its target.
    fn requesting(build: impl Fn(&Target) -> Operation + Send + Sync + 'static) -> Vec<Box<dyn Module>> {
        let module = TestModule::with_run(descriptor("demo", &[("demo.go", None)]), move |_, target, _, out| {
            out.request(build(target));
            Ok(())
        });
        vec![Box::new(module)]
    }

    /// Deletes what the cursor is on (the first entry: `home/docs`).
    fn delete_cursor() -> Vec<Box<dyn Module>> {
        requesting(|target| delete(target.cursor.iter().map(|entry| entry.location.clone()).collect()))
    }

    fn delete(items: Vec<Location>) -> Operation {
        Operation::Delete { items, mode: DeleteMode::Trash }
    }

    /// The list of the selected names written as `selection.txt` in the target's folder.
    fn list_of(target: &Target) -> Operation {
        Operation::WriteText {
            parent: target.folder.clone(),
            name: "selection.txt".to_owned(),
            lines: target.selected.iter().map(|entry| entry.name.clone()).collect(),
        }
    }

    /// Writes the list of the selected names (`list_of`).
    fn writing_a_list() -> Vec<Box<dyn Module>> {
        requesting(list_of)
    }

    /// Deletes the selected entries.
    fn delete_selection() -> Vec<Box<dyn Module>> {
        requesting(|target| delete(target.selected.iter().map(|entry| entry.location.clone()).collect()))
    }

    /// The names of the left panel's cursor entry and selected entries, from the engine's snapshot.
    fn left_cursor_and_selection(setup: &Setup) -> (String, Vec<String>) {
        let left = setup.engine.snapshot().unwrap().left;
        let cursor = left.cursor.map(|cursor| cursor.entry);
        let on = left.rows.entries.iter().find(|entry| Some(entry.id) == cursor).map(|entry| entry.name.clone());
        let selected =
            left.rows.entries.iter().filter(|entry| entry.selected).map(|entry| entry.name.clone()).collect();
        (on.unwrap_or_default(), selected)
    }

    /// Selects `a.txt` in the left panel, the cursor staying on `docs`.
    fn select_a(setup: &Setup) {
        let file = setup.engine.snapshot().unwrap().left.rows.entries[2].id;
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: file }).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }));
    }

    /// Selects in the left panel as `request` says.
    fn select_left(setup: &Setup, request: SelectRequest) {
        setup.engine.select(PanelId::Left, request).unwrap();
    }

    /// Selects `docs` and `a.txt` in the left panel.
    fn select_docs_and_a(setup: &Setup) {
        let docs = setup.engine.snapshot().unwrap().left.rows.entries[1].id;
        setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: docs }).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }));
        select_a(setup);
    }

    fn skipped_line() -> ReportLine {
        line_of(LineKind::Skipped)
    }

    fn line_of(kind: LineKind) -> ReportLine {
        ReportLine { kind, text: core_text(REPORT_SKIPPED_ANSWERED) }
    }

    /// `docs` and `a.txt` selected, a run cancelled after acting that finished `a.txt` only, the panel listed again.
    fn cancelled_after_finishing_a() -> Setup {
        let finished = OperationReport { done: vec![crate::testing::home().join("a.txt")], ..report(1) };
        let operations = RecordingOperations::new()
            .with_progress(vec![step(0)])
            .answering(Err(OperationError::Cancelled { report: Box::new(finished) }));
        let setup = ready(delete_selection(), Arc::new(operations));
        select_docs_and_a(&setup);
        run_and_list_again(&setup);
        setup
    }

    /// Runs `demo.go` on the left panel and waits until the panel is listed again.
    fn run_and_list_again(setup: &Setup) {
        setup.engine.run_action(&go(), PanelId::Left).unwrap();
        next_finished(&setup.events);
        left_listed_again(setup);
    }

    /// The left panel listed again and ready.
    fn left_listed_again(setup: &Setup) {
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready),
        );
        assert!(setup.engine.wait_idle(GUARD));
    }

    fn is_ready(event: &Event) -> bool {
        matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready)
    }

    /// An engine over `modules` and `operations` with both panels listed.
    fn ready(modules: Vec<Box<dyn Module>>, operations: Arc<impl Operations + 'static>) -> Setup {
        ready_on(modules, Arc::new(FakeClock::at(0)), operations)
    }

    fn ready_on(modules: Vec<Box<dyn Module>>, clock: Arc<dyn Clock>, operations: Arc<dyn Operations>) -> Setup {
        ready_in(TREE, modules, clock, operations)
    }

    fn ready_in(
        tree: &[Node<'_>],
        modules: Vec<Box<dyn Module>>,
        clock: Arc<dyn Clock>,
        operations: Arc<dyn Operations>,
    ) -> Setup {
        let setup = engine_with_ports(tree, modules, clock, operations);
        for _ in 0..2 {
            next_event(&setup.events, is_ready);
        }
        assert!(setup.engine.wait_idle(GUARD));
        off_the_parent_row(&setup);
        setup
    }

    /// The home folder lists the parent row first and the cursor starts on it; actions need a real entry.
    fn off_the_parent_row(setup: &Setup) {
        setup.engine.move_cursor(PanelId::Left, CursorMove::Next).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }));
    }

    fn next_finished(events: &Receiver<Event>) -> (OperationId, OperationOutcome) {
        let Event::OperationFinished { operation, outcome, .. } =
            next_event(events, |event| matches!(event, Event::OperationFinished { .. }))
        else {
            unreachable!("only finished operations are awaited")
        };
        (operation, outcome)
    }

    fn next_progress(events: &Receiver<Event>) -> (OperationId, OperationProgress) {
        let Event::OperationProgress { operation, progress } =
            next_event(events, |event| matches!(event, Event::OperationProgress { .. }))
        else {
            unreachable!("only progress is awaited")
        };
        (operation, progress)
    }

    /// Every progress event up to the operation's end.
    fn progresses_before_finish(events: &Receiver<Event>) -> Vec<OperationProgress> {
        let mut sent = Vec::new();
        loop {
            match next_event(events, |event| {
                matches!(event, Event::OperationProgress { .. } | Event::OperationFinished { .. })
            }) {
                Event::OperationProgress { progress, .. } => sent.push(progress),
                _ => return sent,
            }
        }
    }

    /// The `items_done` of every progress event up to the operation's end.
    fn progress_before_finish(events: &Receiver<Event>) -> Vec<u64> {
        progresses_before_finish(events).iter().map(|progress| progress.items_done).collect()
    }

    /// Every event up to and with the operation's end.
    fn events_until_finished(events: &Receiver<Event>) -> Vec<Event> {
        let mut seen = Vec::new();
        loop {
            let event = next_event(events, |_| true);
            let finished = matches!(event, Event::OperationFinished { .. });
            seen.push(event);
            if finished {
                return seen;
            }
        }
    }

    fn refused(error: &CommandError) -> OperationOutcome {
        OperationOutcome::Refused { reason: error.text() }
    }

    fn report(items_done: u64) -> OperationReport {
        OperationReport { items_done, ..OperationReport::default() }
    }

    /// An operations port that sends each progress, then moves the clock by its seconds.
    struct Ticking {
        clock: Arc<FakeClock>,
        steps: Vec<(OperationProgress, u64)>,
    }

    impl Operations for Ticking {
        fn run(
            &self,
            _: &Operation,
            _: &CancelToken,
            progress: &mut dyn ProgressSink,
            _: &dyn Questions,
        ) -> Result<OperationReport, OperationError> {
            for (sent, advance) in &self.steps {
                progress.progress(sent.clone());
                self.clock.advance(*advance);
            }
            Ok(report(0))
        }
    }

    /// A port that fails, instead of cancelling, once cancelled.
    struct FailsOnCancel;

    impl Operations for FailsOnCancel {
        fn run(
            &self,
            _: &Operation,
            cancel: &CancelToken,
            progress: &mut dyn ProgressSink,
            _: &dyn Questions,
        ) -> Result<OperationReport, OperationError> {
            progress.progress(step(2));
            Gate::new().wait_or_cancel(cancel);
            Err(OperationError::Failed { reason: CommandError::Internal.text(), report: Box::new(report(2)) })
        }
    }

    fn trash() -> Question {
        delete_question(DeleteMode::Trash, 1, None, vec!["docs".to_owned()])
    }

    fn next_asked(events: &Receiver<Event>) -> QuestionView {
        let Event::QuestionAsked { question } =
            next_event(events, |event| matches!(event, Event::QuestionAsked { .. }))
        else {
            unreachable!("only asked questions are awaited")
        };
        *question
    }

    /// A port that reports 2 items, asks a question whatever its answer, then waits for its cancel.
    struct AsksThenWaits;

    impl Operations for AsksThenWaits {
        fn run(
            &self,
            _: &Operation,
            cancel: &CancelToken,
            progress: &mut dyn ProgressSink,
            questions: &dyn Questions,
        ) -> Result<OperationReport, OperationError> {
            progress.progress(step(2));
            let _ = questions.ask(trash());
            if Gate::new().wait_or_cancel(cancel) {
                Ok(report(2))
            } else {
                Err(OperationError::Cancelled { report: Box::new(report(2)) })
            }
        }
    }

    fn stick_source() -> Arc<FakeFolderSource> {
        let root = Path::new("/Volumes/Stick");
        Arc::new(FakeFolderSource::new(root, &[Node::File("a.txt", 1)]).unwrap())
    }

    /// Runs `operations` on a volume shown in the left panel, removes the volume while it runs, and returns how the
    /// operation ended.
    fn vanish_during(operations: Arc<impl Operations + 'static>) -> (OperationId, OperationOutcome) {
        lose_during(operations, |setup, stick| setup.zones.remove(&stick.key))
    }

    /// `vanish_during`, the volume taken away by `lose`.
    fn lose_during(
        operations: Arc<impl Operations + 'static>,
        lose: impl FnOnce(&Setup, ZoneInfo),
    ) -> (OperationId, OperationOutcome) {
        let setup = ready(delete_cursor(), operations);
        let info = ZoneInfo {
            key: ZoneKey::new("/Volumes/Stick"),
            kind: ZoneKind::Volume,
            name: "Stick".to_owned(),
            root: "/Volumes/Stick".into(),
            space: None,
            state: ZoneState::Ready,
            parts: None,
            epoch: 0,
            volume: None,
        };
        setup.zones.add(info.clone(), stick_source());
        let Event::ZonesChanged { zones } = next_event(&setup.events, |e| matches!(e, Event::ZonesChanged { .. }))
        else {
            unreachable!("only zones are awaited")
        };
        let volume = zones.iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id;
        setup.engine.open_zone(PanelId::Left, volume).unwrap();
        next_event(&setup.events, is_ready);
        setup.engine.run_action(&go(), PanelId::Left).unwrap();
        next_progress(&setup.events);

        lose(&setup, info);
        let ended = next_finished(&setup.events);
        assert_eq!(setup.engine.cancel_operation(ended.0), Err(CommandError::NotRunning { operation: ended.0 }));
        ended
    }

    /// The startup disk (1), a volume (2) and two phones (3, 4).
    fn mixed_table() -> ZoneTable {
        let zones = vec![
            zone_info("/", ZoneKind::StartupDisk, "/".into()),
            zone_info("/Volumes/Stick", ZoneKind::Volume, "/Volumes/Stick".into()),
            zone_info("phone:1:1", ZoneKind::Phone, "/".into()),
            zone_info("phone:2:1", ZoneKind::Phone, "/".into()),
        ];
        let mut table = ZoneTable::default();
        table.refresh(zones, &mut crate::ids::IdCounter::new()).unwrap();
        table
    }

    const DISK: u32 = 1;
    const VOLUME: u32 = 2;
    const PHONE: u32 = 3;
    const OTHER_PHONE: u32 = 4;

    /// One of each variant; `rows` makes the table's rows of each.
    fn every_variant() -> Vec<Operation> {
        let (at, items) = (at("/DCIM"), vec![at("/DCIM/a.jpg")]);
        let (name, options) = ("new".to_owned(), CopyOptions::default());
        vec![
            Operation::MakeFolder { parent: at.clone(), name: name.clone() },
            Operation::MakeFile { parent: at.clone(), name: name.clone() },
            Operation::Copy { items: items.clone(), to: Destination::Into(at.clone()), options: options.clone() },
            Operation::Move { items: items.clone(), to: Destination::Into(at.clone()), options },
            Operation::Delete { items: items.clone(), mode: DeleteMode::Trash },
            Operation::WriteText { parent: at.clone(), name: name.clone(), lines: Vec::new() },
            Operation::MoveToNewFolder { items, parent: at, name },
        ]
    }

    /// The rows of the variant of `operation`, its items in the zone `from` and its destination in `to`: `Into` and
    /// `As`, both delete modes. No wildcard: a new variant does not compile until it has its rows (and its place in
    /// `every_variant`).
    fn rows(operation: &Operation, from: u32, to: u32) -> Vec<Operation> {
        let in_zone = |zone, path: &str| Location { zone: ZoneId::new(zone), path: path.into() };
        let items = vec![in_zone(from, "/DCIM/a.jpg")];
        let folder = in_zone(to, "/DCIM");
        let destinations = [
            Destination::Into(folder.clone()),
            Destination::As { folder: folder.clone(), name: OsString::from("b.jpg") },
        ];
        match operation.clone() {
            Operation::MakeFolder { name, .. } => vec![Operation::MakeFolder { parent: folder, name }],
            Operation::MakeFile { name, .. } => vec![Operation::MakeFile { parent: folder, name }],
            Operation::WriteText { name, lines, .. } => vec![Operation::WriteText { parent: folder, name, lines }],
            Operation::Copy { options, .. } => {
                destinations.map(|to| Operation::Copy { items: items.clone(), to, options: options.clone() }).into()
            }
            Operation::Move { options, .. } => {
                destinations.map(|to| Operation::Move { items: items.clone(), to, options: options.clone() }).into()
            }
            Operation::Delete { .. } => [DeleteMode::Trash, DeleteMode::Permanent]
                .map(|mode| Operation::Delete { items: items.clone(), mode })
                .into(),
            Operation::MoveToNewFolder { name, .. } => {
                vec![Operation::MoveToNewFolder { items, parent: folder, name }]
            }
        }
    }

    /// Every row of every variant from the first zone of each pair to the second.
    fn table_of(pairs: &[(u32, u32)]) -> Vec<Operation> {
        let variants = every_variant();
        pairs.iter().flat_map(|(from, to)| variants.iter().flat_map(|of| rows(of, *from, *to))).collect()
    }

    /// Runs `operations` through `run_on` over `mixed_table`; returns what the disk's port and the zones' port got.
    fn run_all(operations: &[Operation]) -> (Arc<RecordingOperations>, Arc<RecordingOperations>) {
        let (on_disk, on_zones) = (Arc::new(RecordingOperations::new()), Arc::new(RecordingOperations::new()));
        let setup = engine_with_both_ports(TREE, Vec::new(), Arc::clone(&on_disk) as _, Arc::clone(&on_zones) as _);
        let (ports, table) = (&setup.engine.inner().ports, mixed_table());
        for operation in operations {
            let places = places_of(&table, operation).unwrap();
            let questions = ScriptedQuestions::new(Vec::new());
            run_on(ports, operation, &places, &CancelToken::new(), &mut Vec::new(), &questions).unwrap();
        }
        (on_disk, on_zones)
    }

    /// Connects a zone of `kind` with its root at `root` and `TREE` in it; returns its id and its source.
    fn connect(setup: &Setup, key: &str, kind: ZoneKind, root: PathBuf) -> (ZoneId, Arc<FakeFolderSource>) {
        connect_zone(setup, zone_info(key, kind, root))
    }

    fn connect_zone(setup: &Setup, zone: ZoneInfo) -> (ZoneId, Arc<FakeFolderSource>) {
        let (name, source) = (zone.name.clone(), Arc::new(FakeFolderSource::new(&zone.root, TREE).unwrap()));
        setup.zones.add(zone, Arc::clone(&source) as _);
        assert!(setup.engine.wait_idle(GUARD));
        let zones = setup.engine.snapshot().unwrap().zones;
        (zones.iter().find(|zone| zone.name == name).unwrap().id, source)
    }

    /// Opens `home` of `zone` in the right panel and waits until it is listed.
    fn open_home_on_the_right(setup: &Setup, zone: ZoneId) {
        open_home(setup, PanelId::Right, zone);
    }

    /// Opens `home` of `zone` in `panel` and waits until it is listed.
    fn open_home(setup: &Setup, panel: PanelId, zone: ZoneId) {
        let shown = || {
            let snapshot = setup.engine.snapshot().unwrap();
            if panel == PanelId::Left { snapshot.left } else { snapshot.right }
        };
        setup.engine.open_zone(panel, zone).unwrap();
        assert!(setup.engine.wait_idle(GUARD));
        let home = shown().rows.entries.remove(0);
        assert_eq!(home.name, "home");
        setup.engine.open_entry(panel, home.id).unwrap();
        assert!(setup.engine.wait_idle(GUARD));
        assert_eq!(shown().zone, zone);
    }

    /// The card, its files at the very paths of the startup disk's, so only its zone tells them apart.
    fn card(read_only: bool) -> ZoneInfo {
        let volume = VolumeInfo {
            kind: VolumeKind::Removable,
            read_only,
            device: "disk4".to_owned(),
            acts: Vec::new(),
            uuid: None,
        };
        ZoneInfo { volume: Some(volume), ..zone_info("CARD", ZoneKind::Volume, crate::testing::root()) }
    }

    /// Both ports, and the setup with `home` of each zone in its panel (`None`: the startup disk), the left cursor on
    /// `docs`.
    struct OverZones {
        setup: Setup,
        on_disk: Arc<RecordingOperations>,
        on_zones: Arc<RecordingOperations>,
    }

    impl OverZones {
        fn new(left: Option<ZoneInfo>, right: Option<ZoneInfo>) -> Self {
            let (on_disk, on_zones) = (Arc::new(RecordingOperations::new()), Arc::new(RecordingOperations::new()));
            let setup = engine_with_both_ports(TREE, Vec::new(), Arc::clone(&on_disk) as _, Arc::clone(&on_zones) as _);
            assert!(setup.engine.wait_idle(GUARD));
            for (panel, zone) in [(PanelId::Left, left), (PanelId::Right, right)] {
                if let Some(zone) = zone {
                    let (id, _) = connect_zone(&setup, zone);
                    open_home(&setup, panel, id);
                }
            }
            off_the_parent_row(&setup);
            setup.engine.inner().state.lock_lenient().next_outbox();
            Self { setup, on_disk, on_zones }
        }

        /// The left panel's cursor entry, its folder and the right panel's.
        fn shown(&self) -> (Location, Location, Location) {
            let state = self.setup.engine.inner().state.lock_lenient();
            let other = state.panels.get(PanelId::Right).location().clone();
            let target = state.panels.get(PanelId::Left).target(PanelId::Left, &other);
            (target.cursor.unwrap().location, target.folder, other)
        }

        /// Requests `operation` for the left panel: whether it was accepted, and the events it queued.
        fn request(&self, by: &Requester, operation: Operation) -> (Option<Launch>, Vec<Event>) {
            let mut state = self.setup.engine.inner().state.lock_lenient();
            let launch = request(&mut state, by, PanelId::Left, operation);
            (launch, state.next_outbox().unwrap_or_default())
        }

        /// `operation` is refused as a write to the card, whoever asks for it, and nothing else happens.
        fn assert_read_only(&self, operation: &Operation) {
            let reason = core_text(OPERATION_REFUSED_READ_ONLY_ZONE).with("zone", TextArg::Text("CARD".to_owned()));
            let refused = OperationOutcome::Refused { reason };
            for by in [Requester::Action(go()), Requester::Engine] {
                let (launch, events) = self.request(&by, operation.clone());
                assert!(launch.is_none(), "{operation:?}");
                assert!(
                    matches!(events.as_slice(), [Event::OperationFinished { outcome, .. }] if *outcome == refused),
                    "{operation:?}: {events:?}"
                );
                let state = self.setup.engine.inner().state.lock_lenient();
                assert!(state.operation.is_none());
            }
            assert_eq!((self.on_disk.recorded(), self.on_zones.recorded()), (Vec::new(), Vec::new()));
        }
    }

    /// `home` of a phone.
    fn phone() -> ZoneInfo {
        zone_info("phone:1:1", ZoneKind::Phone, crate::testing::root())
    }

    /// Into `folder`, and in it under a new name.
    fn both_ways(folder: &Location) -> [Destination; 2] {
        [Destination::Into(folder.clone()), Destination::As { folder: folder.clone(), name: "new".into() }]
    }

    fn copies(item: &Location, folder: &Location) -> Vec<Operation> {
        let copy = |to| Operation::Copy { items: vec![item.clone()], to, options: CopyOptions::default() };
        both_ways(folder).map(copy).into()
    }

    fn moves(item: &Location, folder: &Location) -> Vec<Operation> {
        let relocate = |to| Operation::Move { items: vec![item.clone()], to, options: CopyOptions::default() };
        both_ways(folder).map(relocate).into()
    }

    /// What makes something new in `folder`: a folder, a file, a saved list.
    fn makes(folder: &Location) -> Vec<Operation> {
        let (parent, name) = (folder.clone(), "new".to_owned());
        vec![
            Operation::MakeFolder { parent: parent.clone(), name: name.clone() },
            Operation::MakeFile { parent: parent.clone(), name: name.clone() },
            Operation::WriteText { parent, name, lines: vec!["docs".to_owned()] },
        ]
    }

    fn right_selection(setup: &Setup) -> Vec<String> {
        let rows = setup.engine.snapshot().unwrap().right.rows.entries;
        rows.into_iter().filter(|entry| entry.selected).map(|entry| entry.name).collect()
    }

    /// `home` of the startup disk on the left, the cursor on `docs`, and of the volume `STICK` on the right, over
    /// `operations`, whose run is a copy from the left to the right. With the keys of the two zones.
    fn copying_to_a_stick(clock: Arc<dyn Clock>, operations: Arc<dyn Operations>) -> (Setup, ZoneKey, ZoneKey) {
        let copy = requesting(|target| Operation::Copy {
            items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
            to: Destination::Into(target.other_folder.clone()),
            options: CopyOptions::default(),
        });
        let setup = ready_on(copy, clock, operations);
        let (stick, _) = connect(&setup, "STICK", ZoneKind::Volume, "/Volumes/STICK".into());
        open_home_on_the_right(&setup, stick);
        (setup, ZoneKey::new(crate::testing::root().to_string_lossy()), ZoneKey::new("STICK"))
    }

    mod negative {
        use super::*;

        #[test]
        fn no_operation_that_names_a_phone_reaches_the_disks_port() {
            let pairs =
                [(PHONE, DISK), (PHONE, VOLUME), (DISK, PHONE), (VOLUME, PHONE), (PHONE, PHONE), (PHONE, OTHER_PHONE)];
            let phones = [ZoneId::new(PHONE), ZoneId::new(OTHER_PHONE)];
            let names_a_phone =
                |operation: &Operation| operation.locations().iter().any(|at| phones.contains(&at.zone));
            let operations: Vec<Operation> = table_of(&pairs).into_iter().filter(names_a_phone).collect();
            for variant in every_variant() {
                let has_row = |row: &Operation| std::mem::discriminant(row) == std::mem::discriminant(&variant);
                assert!(operations.iter().any(has_row), "{variant:?} has no row");
            }

            let (on_disk, on_zones) = run_all(&operations);

            assert_eq!(on_disk.recorded(), []);
            assert_eq!(on_zones.recorded(), operations);
            let table = mixed_table();
            let places: Vec<ZonePlaces> =
                operations.iter().map(|operation| places_of(&table, operation).unwrap()).collect();
            assert_eq!(on_zones.places(), places);
        }

        #[test]
        fn an_operation_that_names_no_zone_never_reaches_the_disks_port() {
            let (on_disk, on_zones) = run_all(&[delete(Vec::new())]);
            assert_eq!(on_disk.recorded(), []);
            assert_eq!(on_zones.recorded().len(), 1);
        }

        #[test]
        fn an_operation_whose_zone_is_gone_is_refused_and_reaches_no_port() {
            let (on_disk, on_zones) = (Arc::new(RecordingOperations::new()), Arc::new(RecordingOperations::new()));
            let setup = engine_with_both_ports(TREE, Vec::new(), Arc::clone(&on_disk) as _, Arc::clone(&on_zones) as _);
            assert!(setup.engine.wait_idle(GUARD));
            off_the_parent_row(&setup);
            let mut state = setup.engine.inner().state.lock_lenient();
            state.next_outbox();
            state.zones = ZoneTable::default();
            let other = state.panels.get(PanelId::Right).location().clone();
            let target = state.panels.get(PanelId::Left).target(PanelId::Left, &other);
            let cursor = target.cursor.unwrap().location;
            let copy =
                Operation::Copy { items: vec![cursor], to: Destination::Into(other), options: CopyOptions::default() };

            let launch = request(&mut state, &Requester::Action(go()), PanelId::Left, copy);

            assert!(launch.is_none());
            assert!(state.operation.is_none());
            assert!(state.kept.is_empty());
            let events = state.next_outbox().unwrap_or_default();
            let refused = OperationOutcome::Refused { reason: core_text(OPERATION_ZONE_GONE) };
            assert!(
                matches!(events.as_slice(), [Event::OperationFinished { outcome, .. }] if *outcome == refused),
                "{events:?}"
            );
            drop(state);
            assert_eq!((on_disk.recorded(), on_zones.recorded()), (Vec::new(), Vec::new()));
        }

        #[test]
        fn a_write_to_a_read_only_volume_is_refused_and_reaches_no_port() {
            let mut tried = Vec::new();
            // Its own items: made, copied beside themselves, renamed, deleted, moved into a new folder and away.
            for right in [None, Some(phone())] {
                let from_card = OverZones::new(Some(card(true)), right);
                let (item, folder, other) = from_card.shown();
                let mut writes = [makes(&folder), moves(&item, &folder), moves(&item, &other)].concat();
                writes.extend(copies(&item, &folder));
                writes.extend(
                    [DeleteMode::Trash, DeleteMode::Permanent]
                        .map(|mode| Operation::Delete { items: vec![item.clone()], mode }),
                );
                writes.push(Operation::MoveToNewFolder { items: vec![item], parent: folder, name: "new".to_owned() });
                for write in &writes {
                    from_card.assert_read_only(write);
                }
                tried.extend(writes);
            }
            // As the destination, of the Mac's items and of a phone's.
            for left in [None, Some(phone())] {
                let to_card = OverZones::new(left, Some(card(true)));
                let (item, _, other) = to_card.shown();
                let writes = [copies(&item, &other), moves(&item, &other), makes(&other)].concat();
                for write in &writes {
                    to_card.assert_read_only(write);
                }
            }
            for variant in every_variant() {
                let has_row = |row: &Operation| std::mem::discriminant(row) == std::mem::discriminant(&variant);
                assert!(tried.iter().any(has_row), "{variant:?} has no row");
            }
        }

        #[test]
        fn a_volume_that_became_read_only_after_it_was_shown_is_refused() {
            let over = OverZones::new(Some(card(false)), None);
            let (item, _, _) = over.shown();

            connect_zone(&over.setup, card(true));

            assert_eq!(over.shown().0, item, "the panel stays in the volume");
            over.setup.engine.inner().state.lock_lenient().next_outbox();
            over.assert_read_only(&delete(vec![item]));
        }

        #[test]
        fn a_refused_write_keeps_no_names_for_restore() {
            let over = OverZones::new(Some(card(true)), None);
            select_left(&over.setup, SelectRequest::All);
            let (item, _, _) = over.shown();
            over.setup.engine.inner().state.lock_lenient().next_outbox();

            over.assert_read_only(&delete(vec![item]));

            assert!(over.setup.engine.inner().state.lock_lenient().kept.is_empty());
        }

        /// A folder is made in the phone's `home`, which the right panel shows, while that panel opens `docs`, held by
        /// the gate and then refused when `is_denied`; the report names `written_to`. Returns once the listing of
        /// `docs` waits at the gate, so it is counted, and the run ended.
        fn opening_while_a_run_ends(
            is_denied: bool,
            written_to: Option<PathBuf>,
        ) -> (Setup, Arc<FakeFolderSource>, Arc<Gate>) {
            let done = OperationReport { land_on: Some("a.txt".into()), written_to, ..report(1) };
            let on_zones = Arc::new(RecordingOperations::new().answering(Ok(done)));
            let modules = requesting(|target| Operation::MakeFolder {
                parent: target.other_folder.clone(),
                name: "new".to_owned(),
            });
            let setup = engine_with_both_ports(TREE, modules, Arc::new(RecordingOperations::new()), on_zones as _);
            assert!(setup.engine.wait_idle(GUARD));
            let root = crate::testing::root();
            let (source, gate) = FakeFolderSource::new(&root, TREE).unwrap().with_held("home/docs");
            let source = Arc::new(if is_denied { source.with_denied(&["home/docs"]) } else { source });
            setup.zones.add(zone_info("phone:1:1", ZoneKind::Phone, root), Arc::clone(&source) as _);
            assert!(setup.engine.wait_idle(GUARD));
            let zones = setup.engine.snapshot().unwrap().zones;
            let phone = zones.iter().find(|zone| zone.name == "phone:1:1").unwrap().id;
            open_home_on_the_right(&setup, phone);
            let docs = setup.engine.snapshot().unwrap().right.rows.entries[1].clone();
            assert_eq!(docs.name, "docs");
            setup.engine.open_entry(PanelId::Right, docs.id).unwrap();
            assert!(gate.wait_until_reached());

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            (setup, source, gate)
        }

        fn right_path(setup: &Setup) -> (PathBuf, Vec<String>) {
            let right = setup.engine.inner().state.lock_lenient().panels.get(PanelId::Right).location().path.clone();
            let rows = setup.engine.snapshot().unwrap().right.rows.entries;
            (right, rows.into_iter().map(|entry| entry.name).collect())
        }

        #[test]
        fn the_folder_the_user_is_opening_is_not_dropped_by_the_end_of_a_run() {
            let (setup, source, gate) = opening_while_a_run_ends(false, None);
            let before = source.listings();
            gate.open();
            assert!(setup.engine.wait_idle(GUARD));
            let docs = crate::testing::home().join("docs");
            assert_eq!(right_path(&setup), (docs, vec!["..".to_owned(), "inner.txt".to_owned()]));
            assert_eq!(source.listings(), before, "and the folder it left is not listed for nothing");
        }

        #[test]
        fn the_folder_shown_is_listed_again_when_that_open_fails() {
            let (setup, source, gate) = opening_while_a_run_ends(true, None);
            let before = source.listings();
            gate.open();
            next_event(&setup.events, |event| matches!(event, Event::OpenFailed { panel: PanelId::Right, .. }));
            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(right_path(&setup).0, crate::testing::home());
            assert_eq!(source.listings(), before + 1);
            // The cursor lands on what the run made, as it would have at its end.
            let right = setup.engine.snapshot().unwrap().right;
            let cursor = right.cursor.map(|cursor| cursor.entry);
            let on = right.rows.entries.iter().find(|entry| Some(entry.id) == cursor).unwrap();
            assert_eq!((on.name.as_str(), right.listing), ("a.txt", ListingState::Ready));
        }

        #[test]
        fn a_folder_that_a_run_changed_while_it_was_opened_is_read_from_its_start() {
            let (setup, source, gate) = opening_while_a_run_ends(false, Some(crate::testing::home().join("docs")));
            gate.open();
            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(right_path(&setup).0, crate::testing::home().join("docs"));
            // The zone's root, `home`, then `docs` twice.
            assert_eq!(source.listings(), 4);
        }

        #[test]
        fn a_folder_of_the_same_path_in_another_zone_is_not_listed_again() {
            // The phone's report names the path of its folder; the left panel shows that path on the disk.
            let written = OperationReport { written_to: Some(crate::testing::home()), ..report(1) };
            let on_zones = Arc::new(RecordingOperations::new().answering(Ok(written)));
            let modules = requesting(|target| Operation::MakeFolder {
                parent: target.other_folder.clone(),
                name: "new".to_owned(),
            });
            let on_disk = Arc::new(RecordingOperations::new());
            let setup = engine_with_both_ports(TREE, modules, Arc::clone(&on_disk) as _, Arc::clone(&on_zones) as _);
            assert!(setup.engine.wait_idle(GUARD));
            let (phone, phones_source) = connect(&setup, "phone:1:1", ZoneKind::Phone, crate::testing::root());
            open_home_on_the_right(&setup, phone);
            let (disk_before, phone_before) = (setup.source.listings(), phones_source.listings());

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            assert!(setup.engine.wait_idle(GUARD));

            assert_eq!((on_disk.recorded().len(), on_zones.recorded().len()), (0, 1));
            assert_eq!(phones_source.listings(), phone_before + 1);
            assert_eq!(setup.source.listings(), disk_before);
        }

        #[test]
        fn a_finished_name_of_the_same_path_in_another_zone_stays_selected() {
            // Copied from the disk to the phone's folder of the same path: the disk's item is done, the phone's is
            // another one.
            let finished = OperationReport { done: vec![crate::testing::home().join("a.txt")], ..report(1) };
            let on_zones = Arc::new(RecordingOperations::new().answering(Ok(finished)));
            let modules = requesting(|target| Operation::Copy {
                items: target.selected.iter().map(|entry| entry.location.clone()).collect(),
                to: Destination::Into(target.other_folder.clone()),
                options: CopyOptions::default(),
            });
            let setup = engine_with_both_ports(TREE, modules, Arc::new(RecordingOperations::new()), on_zones as _);
            assert!(setup.engine.wait_idle(GUARD));
            let (phone, phones_source) = connect(&setup, "phone:1:1", ZoneKind::Phone, crate::testing::root());
            open_home_on_the_right(&setup, phone);
            let phones_file = setup.engine.snapshot().unwrap().right.rows.entries[2].id;
            setup.engine.select(PanelId::Right, SelectRequest::Toggle { entry: phones_file }).unwrap();
            assert_eq!(right_selection(&setup), ["a.txt"]);
            select_a(&setup);
            let before = phones_source.listings();

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            assert!(setup.engine.wait_idle(GUARD));

            assert_eq!(phones_source.listings(), before + 1);
            assert_eq!(right_selection(&setup), ["a.txt"]);
        }

        /// Asks `request` for the left panel's `selection.txt` with the operation ids used up; returns what it gave.
        fn request_without_an_id(by: &Requester) -> (Setup, Option<Launch>) {
            let setup = ready(delete_cursor(), Arc::new(RecordingOperations::new()));
            let mut state = setup.engine.inner().state.lock_lenient();
            state.operation_ids = crate::ids::IdCounter::starting_at(u32::MAX);
            state.next_outbox();
            let write = Operation::WriteText {
                parent: state.panels.get(PanelId::Left).location().clone(),
                name: "selection.txt".to_owned(),
                lines: Vec::new(),
            };
            let launch = request(&mut state, by, PanelId::Left, write);
            drop(state);
            (setup, launch)
        }

        #[test]
        fn an_engine_request_without_an_operation_id_says_so_in_the_panels_status() {
            let (setup, launch) = request_without_an_id(&Requester::Engine);

            assert!(launch.is_none());
            let state = setup.engine.inner().state.lock_lenient();
            assert_eq!(state.panels.get(PanelId::Left).view(None, None).status, CommandError::Internal.text());
        }

        #[test]
        fn an_actions_request_without_an_operation_id_fails_the_action() {
            let (setup, launch) = request_without_an_id(&Requester::Action(go()));

            assert!(launch.is_none());
            let events = setup.engine.inner().state.lock_lenient().next_outbox().unwrap_or_default();
            assert!(events.contains(&Event::ActionFailed { action: go(), reason: CommandError::Internal.text() }));
        }

        #[test]
        fn a_cancel_before_any_act_lists_nothing_again() {
            let cancelled = Err(OperationError::Cancelled { report: Box::new(report(0)) });
            let setup = ready(delete_cursor(), Arc::new(RecordingOperations::new().answering(cancelled)));
            let before = setup.source.listings();

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(setup.source.listings(), before);
            assert_eq!(left_cursor_and_selection(&setup).0, "docs");
        }

        #[test]
        fn a_refused_run_lists_nothing_again() {
            let refused = Err(OperationError::Refused { reason: CommandError::Internal.text() });
            let setup = ready(delete_selection(), Arc::new(RecordingOperations::new().answering(refused)));
            select_a(&setup);
            let before = setup.source.listings();

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(setup.source.listings(), before);
            assert_eq!(left_cursor_and_selection(&setup), ("docs".to_owned(), vec!["a.txt".to_owned()]));
        }

        #[test]
        fn a_request_outside_the_listing_is_refused_as_not_listed() {
            let operations = Arc::new(RecordingOperations::new());
            let modules = requesting(|_| delete(vec![at("/disk/home/ghost.txt")]));
            let setup = ready(modules, Arc::clone(&operations));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            assert_eq!(next_finished(&setup.events).1, refused(&CommandError::NotListed));
            assert_eq!(operations.recorded(), Vec::<Operation>::new());
        }

        #[test]
        fn a_request_naming_another_folder_is_refused() {
            let operations = Arc::new(RecordingOperations::new());
            let modules = requesting(|target| Operation::Copy {
                items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
                to: Destination::Into(at("/disk/elsewhere")),
                options: CopyOptions::default(),
            });
            let setup = ready(modules, Arc::clone(&operations));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            assert_eq!(next_finished(&setup.events).1, refused(&CommandError::NotListed));
            assert_eq!(operations.recorded(), Vec::<Operation>::new());
        }

        #[test]
        fn a_request_for_an_entry_the_panel_left_before_the_run_ended_is_refused() {
            let operations = Arc::new(RecordingOperations::new());
            let gate = Arc::new(Gate::new());
            let held = Arc::clone(&gate);
            let module = TestModule::with_run(descriptor("demo", &[("demo.go", None)]), move |_, target, cx, out| {
                // The target is the one of the action's start: the cursor is on `docs`.
                held.wait_or_cancel(cx.cancel);
                out.request(delete(target.cursor.iter().map(|entry| entry.location.clone()).collect()));
                Ok(())
            });
            let setup = ready(vec![Box::new(module)], Arc::clone(&operations));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let docs = setup.engine.snapshot().unwrap().left.rows.entries[1].id;
            setup.engine.open_entry(PanelId::Left, docs).unwrap();
            next_event(&setup.events, is_ready);

            gate.open();
            assert_eq!(next_finished(&setup.events).1, refused(&CommandError::NotListed));
            assert_eq!(operations.recorded(), Vec::<Operation>::new());
        }

        #[test]
        fn a_second_operation_while_one_runs_is_refused_busy() {
            let (held, gate) = RecordingOperations::new().with_progress(vec![step(1)]).held();
            let setup = ready(delete_cursor(), Arc::new(held));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let (running, _) = next_progress(&setup.events);

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let (second, outcome) = next_finished(&setup.events);
            assert_ne!(second, running);
            assert_eq!(outcome, refused(&CommandError::Busy { running }));
            gate.open();
            assert_eq!(next_finished(&setup.events).0, running);
        }

        #[test]
        fn a_progress_without_a_second_has_no_time_left() {
            let clock = Arc::new(FakeClock::at(0));
            let ticking = Ticking { clock: Arc::clone(&clock), steps: vec![(acting(1, 100), 0), (acting(2, 200), 0)] };
            let setup = ready_on(delete_cursor(), clock, Arc::new(ticking));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            let sent = progresses_before_finish(&setup.events);
            assert_eq!(sent.iter().map(|progress| progress.seconds_left).collect::<Vec<_>>(), [None, None]);
        }

        #[test]
        fn a_planning_run_asks_for_no_space() {
            let (held, gate) = RecordingOperations::new().with_progress(vec![planning()]).held();
            let (setup, ..) = copying_to_a_stick(Arc::new(FakeClock::at(0)), Arc::new(held));
            let before = setup.zones.looks();

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let (running, _) = next_progress(&setup.events);
            assert!(gate.wait_until_reached());
            assert_eq!(setup.zones.looks(), before);

            // Nor does its end: it changed nothing.
            setup.engine.cancel_operation(running).unwrap();
            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(setup.zones.looks(), before);
        }

        #[test]
        fn progress_within_a_second_asks_once() {
            let (held, gate) = RecordingOperations::new().with_progress(vec![step(1), step(2), step(3)]).held();
            let (setup, _, stick) = copying_to_a_stick(Arc::new(FakeClock::at(0)), Arc::new(held));
            let before = setup.zones.looks().len();

            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            assert!(gate.wait_until_reached());
            assert_eq!(setup.zones.looks()[before..], [stick]);
        }

        #[test]
        fn a_phase_change_is_sent_at_once() {
            let operations = RecordingOperations::new().with_progress(vec![planning(), step(1), step(2)]);
            let setup = ready(delete_cursor(), Arc::new(operations));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            // The clock stands still: planning at once, acting at once as a new phase, the last at the end.
            assert_eq!(progress_before_finish(&setup.events), [0, 1, 2]);
        }

        #[test]
        fn a_refused_request_sends_no_start() {
            let operations = Arc::new(RecordingOperations::new());
            let setup = ready(requesting(|_| delete(vec![at("/disk/home/ghost.txt")])), operations);
            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            let seen = events_until_finished(&setup.events);
            assert!(!seen.iter().any(|event| matches!(event, Event::OperationStarted { .. })));
            let Some(Event::OperationFinished { outcome, summary, display, .. }) = seen.last() else {
                unreachable!("the events end with the finish")
            };
            assert_eq!(summary, &commander_core::summary(OperationKind::Trash, outcome));
            assert_eq!(*display, OutcomeDisplay::Dialog);
        }

        #[test]
        fn cancelling_when_idle_is_not_running() {
            let setup = ready(delete_cursor(), Arc::new(RecordingOperations::new()));
            let operation = OperationId::new(1);
            assert_eq!(setup.engine.cancel_operation(operation), Err(CommandError::NotRunning { operation }));
        }

        #[test]
        fn cancelling_another_id_is_not_running() {
            let (held, gate) = RecordingOperations::new().with_progress(vec![step(1)]).held();
            let setup = ready(delete_cursor(), Arc::new(held));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let (running, _) = next_progress(&setup.events);

            let other = OperationId::new(running.get() + 1);
            assert_eq!(setup.engine.cancel_operation(other), Err(CommandError::NotRunning { operation: other }));
            gate.open();
            assert_eq!(next_finished(&setup.events), (running, OperationOutcome::Done { report: report(0) }));
        }

        #[test]
        fn a_cancelled_operation_ends_cancelled_with_its_report() {
            let (held, _gate) = RecordingOperations::new().with_progress(vec![step(2)]).held();
            let setup = ready(delete_cursor(), Arc::new(held));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let (running, _) = next_progress(&setup.events);

            assert_eq!(setup.engine.cancel_operation(running), Ok(()));
            assert_eq!(next_finished(&setup.events), (running, OperationOutcome::Cancelled { report: report(2) }));
            assert_eq!(setup.engine.cancel_operation(running), Err(CommandError::NotRunning { operation: running }));
        }

        #[test]
        fn an_unavailable_operation_ends_refused() {
            let operations = RecordingOperations::new().answering(Err(OperationError::Unavailable));
            let setup = ready(delete_cursor(), Arc::new(operations));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let expected = OperationOutcome::from(Err(OperationError::Unavailable));
            assert_eq!(next_finished(&setup.events).1, expected);
            assert!(matches!(expected, OperationOutcome::Refused { .. }));
        }

        #[test]
        fn a_failing_port_ends_the_operation_failed_with_its_report() {
            let failure = OperationError::Failed { reason: core_text(ERROR_INTERNAL), report: Box::new(report(1)) };
            let operations = RecordingOperations::new().answering(Err(failure));
            let setup = ready(delete_cursor(), Arc::new(operations));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let outcome = OperationOutcome::Failed { reason: core_text(ERROR_INTERNAL), report: report(1) };
            assert_eq!(next_finished(&setup.events).1, outcome);
        }

        #[test]
        fn a_panicking_port_ends_the_operation_failed_and_the_engine_goes_on() {
            struct Boom;
            impl Operations for Boom {
                fn run(
                    &self,
                    _: &Operation,
                    _: &CancelToken,
                    progress: &mut dyn ProgressSink,
                    _: &dyn Questions,
                ) -> Result<OperationReport, OperationError> {
                    progress.progress(step(3));
                    std::panic::resume_unwind(Box::new("an adapter fails"))
                }
            }
            let setup = ready(delete_cursor(), Arc::new(Boom));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let outcome = OperationOutcome::Failed { reason: CommandError::Internal.text(), report: report(3) };
            assert_eq!(next_finished(&setup.events).1, outcome);
            // Both panels show the folder the operation touched, so both are listed again; only a listed entry may be
            // acted on, so the next run waits for both.
            for _ in 0..2 {
                next_event(&setup.events, is_ready);
            }
            assert!(setup.engine.wait_idle(GUARD));
            off_the_parent_row(&setup);

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            assert_eq!(next_finished(&setup.events).1, outcome);
        }

        #[test]
        fn a_vanished_zone_fails_its_operation() {
            let (held, _gate) = RecordingOperations::new().with_progress(vec![step(2)]).held();
            let (_, outcome) = vanish_during(Arc::new(held));
            assert_eq!(outcome, OperationOutcome::Failed { reason: core_text(OPERATION_ZONE_GONE), report: report(2) });
        }

        #[test]
        fn a_stick_mounted_anew_ends_its_operation() {
            let (held, _gate) = RecordingOperations::new().with_progress(vec![step(2)]).held();
            let (_, outcome) = lose_during(Arc::new(held), |setup, stick| {
                setup.zones.add(ZoneInfo { epoch: stick.epoch + 1, ..stick }, stick_source());
            });
            assert_eq!(outcome, OperationOutcome::Failed { reason: core_text(OPERATION_ZONE_GONE), report: report(2) });
        }

        #[test]
        fn a_port_failing_after_its_zone_vanished_still_names_the_zone() {
            let (_, outcome) = vanish_during(Arc::new(FailsOnCancel));
            assert_eq!(outcome, OperationOutcome::Failed { reason: core_text(OPERATION_ZONE_GONE), report: report(2) });
        }

        #[test]
        fn a_cancel_answer_cancels_the_operation() {
            let setup = ready(delete_cursor(), Arc::new(AsksThenWaits));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let (running, _) = next_progress(&setup.events);
            let shown = next_asked(&setup.events);

            setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
            // Without the cancel the port would wait on its gate and no end would come within the guard.
            assert_eq!(next_finished(&setup.events), (running, OperationOutcome::Cancelled { report: report(2) }));
        }

        #[test]
        fn browsing_does_not_wait_for_a_running_operation() {
            let (held, gate) = RecordingOperations::new().with_progress(vec![step(1)]).held();
            let setup = ready(delete_cursor(), Arc::new(held));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let (running, _) = next_progress(&setup.events);

            assert_eq!(setup.engine.move_cursor(PanelId::Right, CursorMove::Last), Ok(()));
            next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Right, .. }));
            assert_eq!(setup.engine.cancel_operation(running), Ok(()));
            gate.open();
            next_finished(&setup.events);
        }

        #[test]
        fn a_done_run_with_no_line_clears_the_selection() {
            let setup = ready(delete_selection(), Arc::new(RecordingOperations::new()));
            select_a(&setup);

            run_and_list_again(&setup);
            assert_eq!(left_cursor_and_selection(&setup), ("docs".to_owned(), Vec::new()));
        }

        #[test]
        fn a_done_run_with_a_failed_or_refused_line_keeps_the_selection() {
            for kind in [LineKind::Failed, LineKind::Refused] {
                let unfinished = OperationReport { lines: vec![line_of(kind)], ..report(0) };
                let operations = RecordingOperations::new().answering(Ok(unfinished));
                let setup = ready(delete_selection(), Arc::new(operations));
                select_a(&setup);

                run_and_list_again(&setup);
                assert_eq!(left_cursor_and_selection(&setup).1, ["a.txt"], "{kind:?}");
            }
        }

        #[test]
        fn a_done_run_never_unselects_a_finished_name_from_another_folder() {
            let elsewhere = crate::testing::home().join("docs").join("a.txt");
            let finished = OperationReport { done: vec![elsewhere], lines: vec![skipped_line()], ..report(1) };
            let setup = ready(delete_selection(), Arc::new(RecordingOperations::new().answering(Ok(finished))));
            select_a(&setup);

            run_and_list_again(&setup);
            assert_eq!(left_cursor_and_selection(&setup).1, ["a.txt"]);
        }

        #[test]
        fn a_refused_operation_keeps_no_names() {
            let modules = requesting(|_| delete(vec![at("/disk/home/ghost.txt")]));
            let setup = ready(modules, Arc::new(RecordingOperations::new()));
            select_a(&setup);
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            assert_eq!(next_finished(&setup.events).1, refused(&CommandError::NotListed));

            select_left(&setup, SelectRequest::None);
            select_left(&setup, SelectRequest::Restore);
            assert_eq!(left_cursor_and_selection(&setup).1, Vec::<String>::new());
        }

        #[test]
        fn restore_in_another_folder_selects_nothing() {
            const WITH_INNER: &[Node<'_>] =
                &[Node::Folder("home/docs"), Node::File("home/docs/a.txt", 3), Node::File("home/a.txt", 5)];
            let setup = ready_in(
                WITH_INNER,
                delete_selection(),
                Arc::new(FakeClock::at(0)),
                Arc::new(RecordingOperations::new()),
            );
            select_a(&setup);
            run_and_list_again(&setup);
            let docs = setup.engine.snapshot().unwrap().left.rows.entries[1].id;
            setup.engine.open_entry(PanelId::Left, docs).unwrap();
            left_listed_again(&setup);

            select_left(&setup, SelectRequest::Restore);
            assert_eq!(left_cursor_and_selection(&setup).1, Vec::<String>::new());
        }

        #[test]
        fn a_new_folder_keeps_no_names() {
            let modules = requesting(|target| Operation::MakeFolder {
                parent: target.folder.clone(),
                name: "New folder".to_owned(),
            });
            let setup = ready(modules, Arc::new(RecordingOperations::new()));
            select_a(&setup);
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            assert!(setup.engine.wait_idle(GUARD));

            select_left(&setup, SelectRequest::None);
            select_left(&setup, SelectRequest::Restore);
            assert_eq!(left_cursor_and_selection(&setup).1, Vec::<String>::new());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_copy_from_a_read_only_volume_runs() {
            for (right, is_on_disk) in [(None, true), (Some(phone()), false)] {
                let over = OverZones::new(Some(card(true)), right);
                let (item, _, other) = over.shown();
                let copy = copies(&item, &other).remove(0);

                let (accepted, _) = over.request(&Requester::Action(go()), copy.clone());
                launch(over.setup.engine.inner(), accepted.unwrap());
                assert!(over.setup.engine.wait_idle(GUARD));

                let (ran, idle) =
                    if is_on_disk { (&over.on_disk, &over.on_zones) } else { (&over.on_zones, &over.on_disk) };
                assert_eq!((ran.recorded(), idle.recorded()), (vec![copy], Vec::new()));
            }
        }

        #[test]
        fn a_phone_is_not_refused_by_the_volumes_rule() {
            let table = mixed_table();
            for operation in table_of(&[(PHONE, DISK), (DISK, PHONE), (PHONE, PHONE), (VOLUME, PHONE)]) {
                assert_eq!(refused_by_zones(&table, &operation), None, "{operation:?}");
            }
        }

        #[test]
        fn a_listing_again_keeps_the_cursor_on_its_name() {
            let setup = ready(delete_cursor(), Arc::new(RecordingOperations::new()));
            setup.engine.move_cursor(PanelId::Left, CursorMove::Next).unwrap();
            next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }));

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            left_listed_again(&setup);
            assert_eq!(left_cursor_and_selection(&setup).0, "a.txt");
        }

        #[test]
        fn a_done_run_with_only_notes_clears_the_selection() {
            for kind in [LineKind::KeptPartly, LineKind::DeletedPermanently] {
                let noted = OperationReport { lines: vec![line_of(kind)], ..report(1) };
                let setup = ready(delete_selection(), Arc::new(RecordingOperations::new().answering(Ok(noted))));
                select_a(&setup);

                run_and_list_again(&setup);
                assert_eq!(left_cursor_and_selection(&setup).1, Vec::<String>::new(), "{kind:?}");
            }
        }

        #[test]
        fn a_clean_run_keeps_the_other_panels_selection_but_its_done_items() {
            let finished = OperationReport { done: vec![crate::testing::home().join("docs")], ..report(1) };
            let setup = ready(delete_selection(), Arc::new(RecordingOperations::new().answering(Ok(finished))));
            let right = setup.engine.snapshot().unwrap().right.rows.entries;
            for entry in [right[1].id, right[2].id] {
                setup.engine.select(PanelId::Right, SelectRequest::Toggle { entry }).unwrap();
            }
            select_docs_and_a(&setup);

            run_and_list_again(&setup);
            let selected: Vec<String> = setup
                .engine
                .snapshot()
                .unwrap()
                .right
                .rows
                .entries
                .iter()
                .filter(|entry| entry.selected)
                .map(|entry| entry.name.clone())
                .collect();
            assert_eq!(left_cursor_and_selection(&setup).1, Vec::<String>::new());
            assert_eq!(selected, ["a.txt"]);
        }

        #[test]
        fn a_done_run_unselects_what_it_finished() {
            let finished = OperationReport {
                done: vec![crate::testing::home().join("a.txt")],
                lines: vec![skipped_line()],
                ..report(1)
            };
            let setup = ready(delete_selection(), Arc::new(RecordingOperations::new().answering(Ok(finished))));
            select_docs_and_a(&setup);

            run_and_list_again(&setup);
            assert_eq!(left_cursor_and_selection(&setup), ("docs".to_owned(), vec!["docs".to_owned()]));
        }

        #[test]
        fn a_done_run_with_a_skipped_item_keeps_it_selected() {
            let skipped = OperationReport { lines: vec![skipped_line()], ..report(0) };
            let setup = ready(delete_selection(), Arc::new(RecordingOperations::new().answering(Ok(skipped))));
            select_a(&setup);

            run_and_list_again(&setup);
            assert_eq!(left_cursor_and_selection(&setup), ("docs".to_owned(), vec!["a.txt".to_owned()]));
        }

        #[test]
        fn a_run_cancelled_after_acting_keeps_the_selection_but_the_finished() {
            let setup = cancelled_after_finishing_a();
            assert_eq!(left_cursor_and_selection(&setup), ("docs".to_owned(), vec!["docs".to_owned()]));
        }

        #[test]
        fn restore_brings_back_what_a_run_finished() {
            let setup = cancelled_after_finishing_a();

            select_left(&setup, SelectRequest::Restore);
            let (_, selected) = left_cursor_and_selection(&setup);
            assert_eq!(selected, ["docs", "a.txt"]);
        }

        #[test]
        fn a_requested_operation_is_handed_to_the_port_as_built() {
            let operations = Arc::new(RecordingOperations::new().answering(Ok(report(1))));
            let modules = requesting(|target| Operation::Copy {
                items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
                to: Destination::Into(target.folder.clone()),
                options: CopyOptions { verify: true },
            });
            let setup = ready(modules, Arc::clone(&operations));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            let (_, outcome) = next_finished(&setup.events);
            assert_eq!(outcome, OperationOutcome::Done { report: report(1) });
            let zone = setup.engine.snapshot().unwrap().left.zone;
            let docs = Location { zone, path: crate::testing::home().join("docs") };
            let home = Location { zone, path: crate::testing::home() };
            let options = CopyOptions { verify: true };
            assert_eq!(
                operations.recorded(),
                [Operation::Copy { items: vec![docs], to: Destination::Into(home), options }]
            );
        }

        #[test]
        fn operation_started_carries_its_title() {
            let setup = ready(delete_cursor(), Arc::new(RecordingOperations::new()));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            let started = next_event(&setup.events, |event| matches!(event, Event::OperationStarted { .. }));
            let Event::OperationStarted { operation, kind, title } = started else {
                unreachable!("only a start is awaited")
            };
            let zone = setup.engine.snapshot().unwrap().left.zone;
            let docs = Location { zone, path: crate::testing::home().join("docs") };
            assert_eq!(kind, OperationKind::Trash);
            assert_eq!(title, operation_title(&delete(vec![docs])));
            assert_eq!(next_finished(&setup.events).0, operation);
        }

        #[test]
        fn the_snapshot_holds_the_running_operation() {
            let (held, gate) = RecordingOperations::new().with_progress(vec![step(1), step(2)]).held();
            let setup = ready(delete_cursor(), Arc::new(held));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let (running, _) = next_progress(&setup.events);

            let shown = setup.engine.snapshot().unwrap().operation.unwrap();
            let OperationView { id, kind, title, progress } = shown;
            assert_eq!((id, kind, progress), (running, OperationKind::Trash, Some(step(1))));
            assert_eq!(title.key().as_str(), "core.operation.title.trash");
            gate.open();
            next_finished(&setup.events);
            assert_eq!(setup.engine.snapshot().unwrap().operation, None);
        }

        #[test]
        fn the_summary_comes_with_the_outcome() {
            let setup = ready(delete_cursor(), Arc::new(RecordingOperations::new().answering(Ok(report(2)))));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            let finished = next_event(&setup.events, |event| matches!(event, Event::OperationFinished { .. }));
            let Event::OperationFinished { outcome, summary, display, .. } = finished else {
                unreachable!("only a finish is awaited")
            };
            assert_eq!(outcome, OperationOutcome::Done { report: report(2) });
            assert_eq!(summary, commander_core::summary(OperationKind::Trash, &outcome));
            assert_eq!(display, OutcomeDisplay::Strip);
        }

        #[test]
        fn time_left_follows_the_fake_clock() {
            let clock = Arc::new(FakeClock::at(0));
            let ticking = Ticking { clock: Arc::clone(&clock), steps: vec![(acting(1, 100), 2), (acting(2, 200), 0)] };
            let setup = ready_on(delete_cursor(), clock, Arc::new(ticking));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            // (400 - 200) bytes left at (200 - 100) bytes per 2 seconds.
            let sent = progresses_before_finish(&setup.events);
            assert_eq!(sent.iter().map(|progress| progress.seconds_left).collect::<Vec<_>>(), [None, Some(4)]);
        }

        #[test]
        fn the_panel_lands_on_the_new_folder() {
            const WITH_NEW: &[Node<'_>] =
                &[Node::Folder("home/docs"), Node::Folder("home/new"), Node::File("home/a.txt", 5)];
            let made =
                OperationReport { items_done: 1, land_on: Some(OsString::from("new")), ..OperationReport::default() };
            let operations = Arc::new(RecordingOperations::new().answering(Ok(made)));
            let modules = requesting(|target| Operation::MakeFolder {
                parent: target.folder.clone(),
                name: "New folder".to_owned(),
            });
            let setup = ready_in(WITH_NEW, modules, Arc::new(FakeClock::at(0)), operations);
            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            next_finished(&setup.events);
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready),
            );
            let left = setup.engine.snapshot().unwrap().left;
            let cursor = left.cursor.unwrap().entry;
            let on = left.rows.entries.iter().find(|entry| entry.id == cursor).unwrap();
            assert_eq!(on.name, "new");
        }

        #[test]
        fn the_panel_lands_on_the_folder_a_move_to_a_new_folder_made() {
            const WITH_NEW: &[Node<'_>] = &[Node::Folder("home/docs"), Node::Folder("home/new")];
            let made =
                OperationReport { items_done: 1, land_on: Some(OsString::from("new")), ..OperationReport::default() };
            let operations = Arc::new(RecordingOperations::new().answering(Ok(made)));
            let modules = requesting(|target| Operation::MoveToNewFolder {
                items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
                parent: target.folder.clone(),
                name: "New folder".to_owned(),
            });
            let setup = ready_in(WITH_NEW, modules, Arc::new(FakeClock::at(0)), operations);
            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            next_finished(&setup.events);
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready),
            );
            let left = setup.engine.snapshot().unwrap().left;
            let cursor = left.cursor.unwrap().entry;
            let on = left.rows.entries.iter().find(|entry| entry.id == cursor).unwrap();
            assert_eq!(on.name, "new");
        }

        #[test]
        fn a_move_to_a_new_folder_failed_after_the_folder_was_made_lands_on_it() {
            const WITH_NEW: &[Node<'_>] = &[Node::Folder("home/docs"), Node::Folder("home/new")];
            let made = OperationReport { land_on: Some(OsString::from("new")), ..OperationReport::default() };
            let failure = OperationError::Failed { reason: core_text(ERROR_INTERNAL), report: Box::new(made) };
            let operations = Arc::new(RecordingOperations::new().answering(Err(failure)));
            let modules = requesting(|target| Operation::MoveToNewFolder {
                items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
                parent: target.folder.clone(),
                name: "New folder".to_owned(),
            });
            let setup = ready_in(WITH_NEW, modules, Arc::new(FakeClock::at(0)), operations);
            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            let (_, outcome) = next_finished(&setup.events);
            assert!(matches!(outcome, OperationOutcome::Failed { .. }), "{outcome:?}");
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready),
            );
            let left = setup.engine.snapshot().unwrap().left;
            let cursor = left.cursor.unwrap().entry;
            let on = left.rows.entries.iter().find(|entry| entry.id == cursor).unwrap();
            assert_eq!(on.name, "new");
        }

        #[test]
        fn a_typed_destination_is_listed_again() {
            let written = OperationReport { written_to: Some(crate::testing::home().join("docs")), ..report(1) };
            let operations = Arc::new(RecordingOperations::new().answering(Ok(written)));
            let modules = requesting(|target| Operation::Copy {
                items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
                to: Destination::Into(target.folder.clone()),
                options: CopyOptions::default(),
            });
            let setup = ready(modules, operations);
            let docs = setup.engine.snapshot().unwrap().right.rows.entries[1].id;
            setup.engine.open_entry(PanelId::Right, docs).unwrap();
            next_event(&setup.events, is_ready);
            assert!(setup.engine.wait_idle(GUARD));

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            // The right panel shows `docs`, which the operation names nowhere: only `written_to` lists it again.
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { panel: PanelId::Right, view } if view.listing == ListingState::Loading),
            );
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { panel: PanelId::Right, view } if view.listing == ListingState::Ready),
            );
        }

        #[test]
        fn operations_between_two_disks_go_to_the_disks_port() {
            let operations = table_of(&[(DISK, VOLUME), (VOLUME, DISK), (DISK, DISK), (VOLUME, VOLUME)]);

            let (on_disk, on_zones) = run_all(&operations);

            assert_eq!(on_disk.recorded(), operations);
            assert_eq!(on_zones.recorded(), []);
        }

        #[test]
        fn a_typed_folder_on_another_volume_is_listed_again() {
            let written = OperationReport { written_to: Some(crate::testing::home()), ..report(1) };
            let modules = requesting(|target| Operation::MakeFolder {
                parent: target.other_folder.clone(),
                name: "new".to_owned(),
            });
            let setup = ready(modules, Arc::new(RecordingOperations::new().answering(Ok(written))));
            let (volume, _) = connect(&setup, "/Volumes/Stick", ZoneKind::Volume, "/Volumes/Stick".into());
            open_home_on_the_right(&setup, volume);
            let before = setup.source.listings();

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            assert!(setup.engine.wait_idle(GUARD));

            assert_eq!(setup.source.listings(), before + 1);
        }

        #[test]
        fn progress_is_throttled_by_the_clock() {
            let clock = Arc::new(FakeClock::at(0));
            let steps = vec![(step(1), 0), (step(2), 1), (step(3), 0), (step(4), 0)];
            let ticking = Ticking { clock: Arc::clone(&clock), steps };
            let setup = ready_on(delete_cursor(), clock, Arc::new(ticking));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();

            // Second 0: 1 at once, 2 held back; second 1: 3 sent, 4 held back and sent as the last.
            assert_eq!(progress_before_finish(&setup.events), [1, 3, 4]);
        }

        #[test]
        fn a_copy_asks_for_the_space_of_its_destination() {
            let clock = Arc::new(FakeClock::at(0));
            let steps = vec![(planning(), 0), (step(1), 1), (step(2), 0), (step(3), 1), (step(4), 0)];
            let ticking = Ticking { clock: Arc::clone(&clock), steps };
            let (setup, disk, stick) = copying_to_a_stick(clock, Arc::new(ticking));
            let before = setup.zones.looks().len();

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            assert!(setup.engine.wait_idle(GUARD));

            let looks = setup.zones.looks().split_off(before);
            // One in each of the three seconds, then the end's, then those of the panels listed again.
            assert_eq!(looks[..5], [&stick, &stick, &stick, &disk, &stick].map(Clone::clone));
            assert_eq!(looks.len(), 7);
        }

        #[test]
        fn the_end_of_a_run_asks_for_every_zone_it_named() {
            let (held, gate) = RecordingOperations::new().with_progress(vec![step(1)]).held();
            let (setup, disk, stick) = copying_to_a_stick(Arc::new(FakeClock::at(0)), Arc::new(held));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            assert!(gate.wait_until_reached());
            let before = setup.zones.looks().len();
            // No panel shows a zone of the run when it ends, so no listing asks for one.
            let card = zone_info("CARD", ZoneKind::Volume, "/Volumes/CARD".into());
            let source = FakeFolderSource::new(&card.root, TREE).unwrap();
            setup.zones.add(card.clone(), Arc::new(source));
            let zones = loop {
                let Event::ZonesChanged { zones } =
                    next_event(&setup.events, |event| matches!(event, Event::ZonesChanged { .. }))
                else {
                    unreachable!("only zones are awaited")
                };
                if zones.len() == 3 {
                    break zones;
                }
            };
            let id = zones.iter().find(|zone| zone.name == "CARD").unwrap().id;
            for panel in [PanelId::Left, PanelId::Right] {
                setup.engine.open_zone(panel, id).unwrap();
                next_event(&setup.events, |event| {
                    matches!(event, Event::PanelChanged { panel: changed, view }
                        if *changed == panel && view.zone == id && view.listing == ListingState::Ready)
                });
            }

            gate.open();
            assert!(setup.engine.wait_idle(GUARD));

            let looks = setup.zones.looks().split_off(before);
            assert_eq!(looks.into_iter().filter(|zone| *zone != card.key).collect::<Vec<_>>(), [disk, stick]);
        }

        #[test]
        fn the_last_progress_is_always_sent() {
            let steps = vec![step(1), step(2), step(3)];
            let operations = RecordingOperations::new().with_progress(steps);
            let setup = ready(delete_cursor(), Arc::new(operations));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            // The clock stands still: the first at once, the last at the end, the one between held back.
            assert_eq!(progress_before_finish(&setup.events), [1, 3]);
        }

        #[test]
        fn a_finished_operation_lists_the_touched_panels_again() {
            let operations = Arc::new(RecordingOperations::new());
            let setup = ready(delete_cursor(), operations);
            let docs = setup.engine.snapshot().unwrap().right.rows.entries[1].id;
            setup.engine.open_entry(PanelId::Right, docs).unwrap();
            next_event(&setup.events, is_ready);
            assert!(setup.engine.wait_idle(GUARD));
            let before = setup.source.listings();

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Loading),
            );
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready),
            );
            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(setup.source.listings(), before + 1);
        }

        #[test]
        fn a_finished_rename_lists_its_folder_again() {
            let setup = ready(
                requesting(|target| Operation::Move {
                    items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
                    to: Destination::As { folder: target.folder.clone(), name: "renamed".into() },
                    options: CopyOptions::default(),
                }),
                Arc::new(RecordingOperations::new()),
            );
            let docs = setup.engine.snapshot().unwrap().right.rows.entries[1].id;
            setup.engine.open_entry(PanelId::Right, docs).unwrap();
            next_event(&setup.events, is_ready);
            assert!(setup.engine.wait_idle(GUARD));
            let before = setup.source.listings();

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            next_event(&setup.events, is_ready);
            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(setup.source.listings(), before + 1);
        }

        #[test]
        fn a_copy_to_the_other_panel_lists_both_panels_again() {
            let setup = ready(
                requesting(|target| Operation::Copy {
                    items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
                    to: Destination::Into(target.other_folder.clone()),
                    options: CopyOptions::default(),
                }),
                Arc::new(RecordingOperations::new()),
            );
            let docs = setup.engine.snapshot().unwrap().right.rows.entries[1].id;
            setup.engine.open_entry(PanelId::Right, docs).unwrap();
            next_event(&setup.events, is_ready);
            assert!(setup.engine.wait_idle(GUARD));
            let before = setup.source.listings();

            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            for _ in 0..2 {
                next_event(&setup.events, is_ready);
            }
            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(setup.source.listings(), before + 2);
        }

        #[test]
        fn shutdown_wakes_an_operation_waiting_on_its_question() {
            let operations = RecordingOperations::new().with_progress(vec![step(1)]).asking(vec![trash()]);
            let setup = ready(delete_cursor(), Arc::new(operations));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_asked(&setup.events);

            setup.engine.shutdown();
            // A run still waiting on its question would hold its thread past the shutdown's limit.
            assert_eq!(setup.engine.inner().workers.running(), 0);
            assert!(!setup.events.try_iter().any(|event| matches!(event, Event::OperationFinished { .. })));
        }

        #[test]
        fn a_module_form_waits_behind_an_operations_question() {
            let text = |key: &str| Text::new(TextKey::new(key).unwrap());
            let form = form_question(text("demo.form.title"), None, Vec::new(), text("demo.form.confirm")).unwrap();
            let (sent, replies) = channel();
            let module = TestModule::with_run(
                descriptor("demo", &[("demo.go", None), ("demo.ask", None)]),
                move |action, target, cx, out| {
                    if action.name() == "ask" {
                        let _ = sent.send(cx.questions.ask(form.clone()));
                    } else {
                        out.request(delete(target.cursor.iter().map(|entry| entry.location.clone()).collect()));
                    }
                    Ok(())
                },
            );
            let operations = Arc::new(RecordingOperations::new().with_progress(vec![step(1)]).asking(vec![trash()]));
            let setup = ready(vec![Box::new(module)], Arc::clone(&operations));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            let conflict = next_asked(&setup.events);

            setup.engine.run_action(&ActionId::parse("demo.ask").unwrap(), PanelId::Left).unwrap();
            let deadline = Instant::now() + GUARD;
            while setup.engine.inner().state.lock_lenient().questions.waiting() == 0 {
                assert!(Instant::now() < deadline, "the form is not queued after {GUARD:?}");
                std::thread::yield_now();
            }
            let waiting = QuestionId::new(conflict.id.get() + 1);
            assert_eq!(
                setup.engine.answer_question(waiting, AnswerKey::Confirm, false, Vec::new()),
                Err(CommandError::UnknownQuestion { question: waiting })
            );
            assert_eq!(setup.engine.snapshot().unwrap().question, Some(conflict.clone()));

            setup.engine.answer_question(conflict.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
            // The first question shown after the operation's is the form, once the operation's is closed.
            let closed = next_event(&setup.events, |event| {
                matches!(event, Event::QuestionClosed { .. } | Event::QuestionAsked { .. })
            });
            assert_eq!(closed, Event::QuestionClosed { question: conflict.id });
            let form = next_asked(&setup.events);
            assert_eq!(form.id, waiting);

            setup.engine.answer_question(form.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
            assert_eq!(replies.recv_timeout(GUARD).unwrap().unwrap().answer, AnswerKey::Confirm);
            assert_eq!(next_finished(&setup.events).1, OperationOutcome::Done { report: report(0) });
            assert_eq!(operations.replies().iter().map(|reply| reply.answer).collect::<Vec<_>>(), [AnswerKey::Confirm]);
        }

        #[test]
        fn shutdown_cancels_the_running_operation() {
            let (held, _gate) = RecordingOperations::new().with_progress(vec![step(1)]).held();
            let setup = ready(delete_cursor(), Arc::new(held));
            setup.engine.run_action(&go(), PanelId::Left).unwrap();
            next_progress(&setup.events);

            setup.engine.shutdown();
            assert!(setup.engine.wait_idle(Duration::ZERO));
            assert!(!setup.events.try_iter().any(|event| matches!(event, Event::OperationFinished { .. })));
            assert_eq!(
                setup.engine.cancel_operation(OperationId::new(1)),
                Err(CommandError::NotRunning { operation: OperationId::new(1) })
            );
        }

        #[test]
        fn restore_selects_again_what_a_done_run_cleared() {
            let setup = ready(delete_selection(), Arc::new(RecordingOperations::new()));
            select_a(&setup);
            run_and_list_again(&setup);
            assert_eq!(left_cursor_and_selection(&setup).1, Vec::<String>::new());

            select_left(&setup, SelectRequest::Restore);
            assert_eq!(left_cursor_and_selection(&setup).1, ["a.txt"]);
        }

        #[test]
        fn a_written_list_lists_its_folder_again_and_lands_on_it() {
            const WITH_LIST: &[Node<'_>] =
                &[Node::Folder("home/docs"), Node::File("home/a.txt", 5), Node::File("home/selection.txt", 6)];
            let written = OperationReport {
                items_done: 1,
                land_on: Some(OsString::from("selection.txt")),
                ..OperationReport::default()
            };
            let operations = Arc::new(RecordingOperations::new().answering(Ok(written)));
            let setup = ready_in(WITH_LIST, writing_a_list(), Arc::new(FakeClock::at(0)), operations);

            run_and_list_again(&setup);
            assert_eq!(left_cursor_and_selection(&setup).0, "selection.txt");
        }

        #[test]
        fn a_written_list_keeps_the_selection() {
            let setup = ready(writing_a_list(), Arc::new(RecordingOperations::new().answering(Ok(report(1)))));
            select_docs_and_a(&setup);

            run_and_list_again(&setup);
            assert_eq!(left_cursor_and_selection(&setup).1, ["docs", "a.txt"]);
        }

        #[test]
        fn a_written_list_keeps_no_names_for_restore() {
            let module = TestModule::with_run(
                descriptor("demo", &[("demo.go", None), ("demo.write", None)]),
                |action, target, _, out| {
                    let selected = target.selected.iter().map(|entry| entry.location.clone()).collect();
                    out.request(if *action == ActionId::parse("demo.write").unwrap() {
                        list_of(target)
                    } else {
                        Operation::Copy {
                            items: selected,
                            to: Destination::Into(target.other_folder.clone()),
                            options: CopyOptions::default(),
                        }
                    });
                    Ok(())
                },
            );
            let setup = ready(vec![Box::new(module)], Arc::new(RecordingOperations::new()));
            select_a(&setup);
            run_and_list_again(&setup);
            let docs = setup.engine.snapshot().unwrap().left.rows.entries[1].id;
            select_left(&setup, SelectRequest::Toggle { entry: docs });
            setup.engine.run_action(&ActionId::parse("demo.write").unwrap(), PanelId::Left).unwrap();
            next_finished(&setup.events);
            left_listed_again(&setup);

            select_left(&setup, SelectRequest::None);
            select_left(&setup, SelectRequest::Restore);
            assert_eq!(left_cursor_and_selection(&setup).1, ["a.txt"]);
        }

        #[test]
        fn an_empty_selection_keeps_the_earlier_names() {
            let selected_or_cursor = |target: &Target| {
                let entries: Vec<&EntryRef> = if target.selected.is_empty() {
                    target.cursor.iter().collect()
                } else {
                    target.selected.iter().collect()
                };
                delete(entries.iter().map(|entry| entry.location.clone()).collect())
            };
            let setup = ready(requesting(selected_or_cursor), Arc::new(RecordingOperations::new()));
            select_a(&setup);
            run_and_list_again(&setup);
            run_and_list_again(&setup);

            select_left(&setup, SelectRequest::Restore);
            assert_eq!(left_cursor_and_selection(&setup).1, ["a.txt"]);
        }
    }
}
