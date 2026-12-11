//! The operation runner: one operation at a time, on its own thread, through the `Operations` port.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{
    ActionId, ByteSize, CancelToken, CommandError, Destination, Event, LineKind, Location, OPERATION_ZONE_GONE,
    Operation, OperationError, OperationId, OperationKind, OperationOutcome, OperationProgress, OperationReport,
    OperationView, PanelId, Phase, ProgressSink, Text, Timestamp, ZoneId, check_listed, core_text, operation_title,
};

use crate::engine::Inner;
use crate::listing::{Arrival, Keep, prepare_listing, spawn_listing};
use crate::questions::{Asker, EngineQuestions};
use crate::selection;
use crate::state::State;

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
/// refusal. It is checked now, against what `panel` lists now, not against what it listed when the request began.
/// With no operation id left, an action's request is `ActionFailed` and the engine's is said in `panel`'s status.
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
    let refusal = match &state.operation {
        Some(running) => Some(CommandError::Busy { running: running.id }),
        None => check_listed(&operation, &target, other).err(),
    };
    if let Some(error) = refusal {
        let outcome = OperationOutcome::Refused { reason: error.text() };
        state.queue(Event::operation_finished(id, operation.kind(), outcome));
        return None;
    }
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
        panel,
    });
    Some(Launch { id, operation, cancel })
}

/// Starts an accepted operation on a thread; when the thread cannot start, the operation ends failed.
pub(crate) fn launch(inner: &Arc<Inner>, launch: Launch) {
    let Launch { id, operation, cancel } = launch;
    let worker = Arc::clone(inner);
    let kept = operation.clone();
    let spawned = inner.workers.spawn(THREAD_NAME, move || run(&worker, id, &operation, &cancel));
    if spawned.is_err() {
        end(inner, id, &kept, None, false, Err(failed(0)));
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
/// it ends failed. The events are queued; the caller sends them.
pub(crate) fn zones_gone(state: &mut State, gone: &[ZoneId]) {
    let Some(running) = &mut state.operation else { return };
    if !gone.iter().any(|zone| running.zones.contains(zone)) {
        return;
    }
    running.zone_gone = true;
    running.cancel.cancel();
    let id = running.id;
    close_question(state, id);
}

/// Under the state lock: wakes the operation `id`'s question `Cancelled` and queues what the window must show.
fn close_question(state: &mut State, id: OperationId) {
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

/// The thread's work: runs the port, asking through the engine's questions, a panic of which ends the operation as
/// failed.
fn run(inner: &Arc<Inner>, id: OperationId, operation: &Operation, cancel: &CancelToken) {
    let mut throttle = Throttle { inner, id, last_sent: None, first_acting: None, unsent: None, items_done: 0 };
    let questions = EngineQuestions::new(Arc::downgrade(inner), Asker::Operation(id), cancel.clone());
    let ran =
        catch_unwind(AssertUnwindSafe(|| inner.ports.operations.run(operation, cancel, &mut throttle, &questions)));
    let result = ran.unwrap_or_else(|_| Err(failed(throttle.items_done)));
    let acted = throttle.first_acting.is_some();
    end(inner, id, operation, throttle.unsent, acted, result);
}

/// Frees the slot and turns the end into events with the summary; the panels showing a folder the operation touched
/// or the report's `written_to` are listed again, each cursor kept on its entry's name, the one showing the landing
/// folder with its cursor on `land_on`; a run that completed with no skipped, failed or refused line clears the
/// selection of the panel that asked for it, any other panel or run keeps the selected names still listed but the
/// report's `done` items; a written text keeps the whole selection. A refused run, or one cancelled before it `acted`
/// (it never told the acting phase), changed nothing: no panel is listed again.
fn end(
    inner: &Arc<Inner>,
    id: OperationId,
    operation: &Operation,
    unsent: Option<OperationProgress>,
    acted: bool,
    result: Result<OperationReport, OperationError>,
) {
    let mut guard = inner.state.lock_lenient();
    let state = &mut *guard;
    let (zone_gone, requester) = match state.operation.take_if(|running| running.id == id) {
        Some(running) => (running.zone_gone, running.panel),
        // `shutdown` took it: no one is told.
        None => return,
    };
    if state.shut_down {
        return;
    }
    if let Some(progress) = unsent {
        state.queue(Event::OperationProgress { operation: id, progress });
    }
    let outcome = match result {
        Err(OperationError::Cancelled { report }) if zone_gone => {
            OperationOutcome::Failed { reason: core_text(OPERATION_ZONE_GONE), report }
        }
        Err(OperationError::Failed { report, .. }) if zone_gone => {
            OperationOutcome::Failed { reason: core_text(OPERATION_ZONE_GONE), report: *report }
        }
        other => OperationOutcome::from(other),
    };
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
    state.queue(Event::operation_finished(id, operation.kind(), outcome));
    if unchanged {
        drop(guard);
        inner.send_events();
        return;
    }
    let touched = touched_folders(operation);
    let landing = landing_folder(operation);
    let mut listings = Vec::new();
    for panel in [PanelId::Left, PanelId::Right] {
        let shown = state.panels.get(panel).location().clone();
        if !touched.contains(&shown) && written_to.as_deref() != Some(shown.path.as_path()) {
            continue;
        }
        // A panel whose zone is gone was moved home already: there is nothing to list again.
        let keep = if operation.kind() == OperationKind::WriteText {
            // A written list is none of the selected items: the selection stays, whatever the outcome.
            Keep::AllBut(Vec::new())
        } else {
            keep_after(clean && panel == requester, &done, &shown)
        };
        let arrival = Arrival::Refreshed { keep };
        if let Ok((key, cancel)) = prepare_listing(state, panel, &shown, arrival) {
            // After the listing is prepared, which may make the panel anew.
            if let Some(name) = land_on.clone().filter(|_| landing == Some(&shown)) {
                state.panels.get_mut(panel).land_on(name);
            }
            listings.push((panel, shown.path, key, cancel));
        }
    }
    drop(guard);
    inner.send_events();
    for (panel, path, key, cancel) in listings {
        // A listing that cannot start shows its panel failed.
        let _ = spawn_listing(inner, panel, path, &key, &cancel);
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
/// for the end. It fills each progress's `seconds_left` from the clock.
struct Throttle<'a> {
    inner: &'a Inner,
    id: OperationId,
    /// The phase and the clock second of the last progress sent.
    last_sent: Option<(Phase, Timestamp)>,
    /// The clock second and the bytes done of the first acting progress.
    first_acting: Option<(Timestamp, ByteSize)>,
    /// The newest progress not sent yet.
    unsent: Option<OperationProgress>,
    items_done: u64,
}

impl ProgressSink for Throttle<'_> {
    fn progress(&mut self, mut progress: OperationProgress) {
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
            running.progress = Some(progress.clone());
        }
        state.queue(Event::OperationProgress { operation: self.id, progress });
        drop(state);
        self.inner.send_events();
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
        QuestionView, Questions, SelectRequest, Target, Text, TextKey, ZoneInfo, ZoneKey, ZoneKind, delete_question,
        form_question, operation_title,
    };
    use commander_core::{REPORT_SKIPPED_ANSWERED, ReportLine};
    use commander_testing::{FakeClock, FakeFolderSource, Gate, Node, RecordingOperations};

    use super::*;
    use crate::testing::{Setup, TestModule, descriptor, engine_with_ports, next_event};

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
            .answering(Err(OperationError::Cancelled { report: finished }));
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
                Err(OperationError::Cancelled { report: report(2) })
            }
        }
    }

    /// Runs `operations` on a volume shown in the left panel, removes the volume while it runs, and returns how the
    /// operation ended.
    fn vanish_during(operations: Arc<impl Operations + 'static>) -> (OperationId, OperationOutcome) {
        let setup = ready(delete_cursor(), operations);
        let key = ZoneKey::new("/Volumes/Stick");
        let info = ZoneInfo {
            key: key.clone(),
            kind: ZoneKind::Volume,
            name: "Stick".to_owned(),
            root: "/Volumes/Stick".into(),
            space: None,
        };
        let stick = FakeFolderSource::new(std::path::Path::new("/Volumes/Stick"), &[Node::File("a.txt", 1)]).unwrap();
        setup.zones.add(info, Arc::new(stick));
        let Event::ZonesChanged { zones } = next_event(&setup.events, |e| matches!(e, Event::ZonesChanged { .. }))
        else {
            unreachable!("only zones are awaited")
        };
        let volume = zones.iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id;
        setup.engine.open_zone(PanelId::Left, volume).unwrap();
        next_event(&setup.events, is_ready);
        setup.engine.run_action(&go(), PanelId::Left).unwrap();
        next_progress(&setup.events);

        setup.zones.remove(&key);
        let ended = next_finished(&setup.events);
        assert_eq!(setup.engine.cancel_operation(ended.0), Err(CommandError::NotRunning { operation: ended.0 }));
        ended
    }

    mod negative {
        use super::*;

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
            let cancelled = Err(OperationError::Cancelled { report: report(0) });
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
