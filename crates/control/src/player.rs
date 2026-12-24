//! The player: plays commands on the engine as a person would and waits for each to end, every event told a
//! `Witness`. The sandbox runner writes its golden lines in one; an agent's session plays with `Silent`.

mod calls;
mod end;
mod values;

use std::fmt;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use commander_core::{
    AgentSessionId, AnswerKey, Answerer, CommandError, CoreKey, CursorMove, EntryId, Event, FOLDERS_FIRST_SETTING,
    FieldAnswer, FilterRequest, KeyCommand, KeymapEdit, ListingState, OperationId, OperationKind, OperationOutcome,
    PanelId, PanelView, Phase, PickTarget, PickerItemId, PickerItemView, PickerRequest, QUESTION_COMPARE_TITLE,
    QUESTION_FAVOURITE_ADD_TITLE, QUESTION_FAVOURITE_GROUP_TITLE, QUESTION_FAVOURITE_RENAME_TITLE,
    QUESTION_FILTER_BY_MASK_TITLE, QUESTION_GO_TO_TITLE, QUESTION_SELECT_BY_MASK_TITLE,
    QUESTION_UNSELECT_BY_MASK_TITLE, QuestionId, Refusal, SelectRequest, SettingUpdate, Snapshot, UserCommandId,
    UserCommandsEdit, ZoneAct, ZoneId,
};
use commander_engine::{Engine, MAX_WINDOW};

use crate::words::Words;

pub use calls::plays;
pub use end::settled;
use end::{End, quick_viewed, viewed};
pub use values::{Given, typed};

/// Told every event the player receives; `true` when it says something a step may wait for. The runner writes its
/// golden lines in one; the session's is `Silent`.
pub trait Witness {
    /// Takes `event` in; `false` when no wait may end on it.
    fn saw(&mut self, event: &Event) -> bool;
    /// A command was refused: told before the barrier, so its line comes before the barrier's events.
    fn refused(&mut self, _refusal: &Refusal) {}
    /// A sizing or a count of `panel` is waited for (`Some`) or no longer (`None`).
    fn settling(&mut self, _panel: Option<PanelId>) {}
    /// `panel` was listed again after an operation ended: the view that ended the wait.
    fn listed_again(&mut self, _panel: PanelId, _view: &PanelView) {}
    /// Asked once a step's end came: `true` hands the rest of the step to the caller, the panels not listed again
    /// and no barrier (the runner's places settle after a phone failed).
    fn takes_over(&mut self) -> bool {
        false
    }
}

/// Writes nothing; every event may end a wait.
#[derive(Clone, Copy, Debug, Default)]
pub struct Silent;

impl Witness for Silent {
    fn saw(&mut self, _event: &Event) -> bool {
        true
    }
}

/// The item a pick names when no picker is open: the engine's ids start at 1, so none holds it, and the engine
/// refuses `no-picker` before it looks.
fn no_item() -> PickerItemId {
    PickerItemId::new(0)
}

/// A command the player plays, as a person would give it.
#[derive(Debug)]
pub enum Call<'a> {
    /// Opens `entry` of `panel`.
    Open {
        /// The panel.
        panel: PanelId,
        /// The entry.
        entry: EntryId,
    },
    /// Lists the folder above the one `panel` shows.
    Parent {
        /// The panel.
        panel: PanelId,
    },
    /// Puts `panel`'s cursor on `entry`.
    Cursor {
        /// The panel.
        panel: PanelId,
        /// The entry.
        entry: EntryId,
    },
    /// A click's toggle of `entry`'s selection: the cursor does not move.
    Toggle {
        /// The panel.
        panel: PanelId,
        /// The entry.
        entry: EntryId,
    },
    /// Sets `panel`'s quick filter to `text`; an empty one clears it.
    Filter {
        /// The panel.
        panel: PanelId,
        /// The text.
        text: &'a str,
    },
    /// Picks `item` of the open picker for `target`.
    Pick {
        /// The item.
        item: PickerItemId,
        /// Where it opens.
        target: PickTarget,
    },
    /// Makes `panel` the active one.
    Activate {
        /// The panel.
        panel: PanelId,
    },
    /// What the UI calls for `command` on `panel`; the panel is not made active first.
    Command {
        /// The panel.
        panel: PanelId,
        /// The command, one that `plays`.
        command: &'a KeyCommand,
    },
    /// Lists `zone`'s root in `panel`.
    OpenZone {
        /// The panel.
        panel: PanelId,
        /// The zone.
        zone: ZoneId,
    },
    /// Ejects, unmounts or mounts `zone`.
    ZoneAct {
        /// The zone.
        zone: ZoneId,
        /// The act.
        act: ZoneAct,
    },
    /// Answers the shown question `question` as `by`.
    Answer {
        /// Who answers.
        by: Answerer,
        /// The question.
        question: QuestionId,
        /// The answer.
        answer: AnswerKey,
        /// Whether it is for every question of its kind left.
        for_all: bool,
        /// The fields' values.
        values: Vec<FieldAnswer>,
    },
    /// Cancels the running `operation`.
    Cancel {
        /// The operation.
        operation: OperationId,
    },
    /// Changes a setting: the runner's alone, never a tool's.
    Setting(SettingUpdate),
    /// Edits the keymap: the runner's alone.
    Keymap(KeymapEdit),
    /// Edits the user commands: the runner's alone.
    UserCommands(UserCommandsEdit),
    /// Runs the user command `command` on `panel`: the runner's alone.
    RunUserCommand {
        /// The panel.
        panel: PanelId,
        /// The command.
        command: UserCommandId,
    },
}

/// How a played command ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Played {
    /// It ended, the panels it touched listed again, the barrier passed.
    Done,
    /// The engine refused it; the barrier passed.
    Refused(Refusal),
    /// Its end did not come within the guard: nothing is undone, the caller waits again.
    Running,
}

/// Why the player could not play or wait.
#[derive(Debug, thiserror::Error)]
pub enum PlayError {
    /// No row of the panel shows the name (at the row given).
    #[error("`{name}` is not in the {panel:?} panel's rows")]
    NotListed {
        /// The panel.
        panel: PanelId,
        /// The name.
        name: String,
    },
    /// More than one row shows the name, and no row was given.
    #[error("`{name}` is shown in {} rows of the {panel:?} panel", rows.len())]
    AmbiguousName {
        /// The panel.
        panel: PanelId,
        /// The name.
        name: String,
        /// The index of each row that shows it.
        rows: Vec<u32>,
    },
    /// No picker is open.
    #[error("no picker is open")]
    NoPicker,
    /// No zone's tab shows the name.
    #[error("there is no zone `{name}`")]
    NoSuchZone {
        /// The name.
        name: String,
    },
    /// Two zones' tabs show the name.
    #[error("two tabs are named `{name}`")]
    AmbiguousZone {
        /// The name.
        name: String,
    },
    /// The command is the window's own: it calls nothing on the core.
    #[error("{command:?} is the window's own")]
    NotACommand {
        /// The command.
        command: KeyCommand,
    },
    /// The shown question has no such field.
    #[error("`{field}` is not a field of the question")]
    NotAField {
        /// The field's id.
        field: String,
    },
    /// The value is of another shape than the field takes.
    #[error("`{field}` is given a value of another shape than the field takes")]
    WrongValue {
        /// The field's id.
        field: String,
    },
    /// The barrier did not come within the guard.
    #[error("no barrier within the guard")]
    NoBarrier,
    /// The engine's events ended, or the session played for (`Player::of_session`) ended.
    #[error("the engine's events ended, or the session played for ended")]
    Disconnected,
    /// The engine refused what the player asked of it.
    #[error(transparent)]
    Engine(#[from] CommandError),
}

/// What `Player::wait` waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    /// No operation runs: the running one ended and the panels it touched were listed again.
    OperationEnded,
    /// A question is shown.
    QuestionAsked,
    /// `panel`'s listing is `Ready`.
    PanelListed {
        /// The panel.
        panel: PanelId,
    },
    /// The zones changed.
    ZonesChanged,
}

/// What ends the wait for a panel's listing in `listed_again_from`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Listing {
    /// Its next `Ready`: the listing may have begun before the wait (a run's end, a user command's).
    Again,
    /// Its `Ready`, or `Failed` for a panel without rows, after its own `Loading` among the call's events: the call
    /// began it, so a `Ready` left from before the call ends nothing. A panel whose `Loading` is not among them (only
    /// the state showed it) ends on its next `Ready`, as with `Again`.
    Begun,
}

/// Plays commands on the engine as a person would and waits for each to end.
pub struct Player<'e> {
    engine: &'e Engine,
    events: Receiver<Event>,
    guard: Duration,
    /// The panel of the last action or saved list: what an operation it starts touches.
    acting: Option<PanelId>,
    /// The panels the running operation touches, from its `OperationStarted` on.
    running: Option<Vec<PanelId>>,
    /// The panels the operation that just ended touched, until they are listed again; none when it changed nothing
    /// (refused, or cancelled before it acted), as the engine lists nothing again then.
    ended: Option<Vec<PanelId>>,
    /// Those of `ended` no `Ready` `PanelChanged` was told of since, however it was received (a catch-up, a barrier):
    /// only they are waited for.
    unlisted: Vec<PanelId>,
    /// The end of the wait under way: what it receives shares it.
    deadline: Option<Instant>,
    /// The running operation told its acting phase.
    acted: bool,
    /// The panel whose save form is shown: its answer ends in the operation's question or end, or in the status
    /// line's refusal.
    saving: Option<PanelId>,
    /// A user command's run is asking or running: an answer to its question ends in the next question or the run's
    /// end.
    programming: bool,
    /// The Go to folder dialog the player asked (no id while it waits behind another question) and its panel: an answer
    /// to it ends in the panel listed, its failure or the dialog asked again; kept while the dialog is shown. One the
    /// user opened is the active panel's.
    going_to: Option<(Option<QuestionId>, PanelId)>,
    /// The last `OperationFinished` seen.
    last_report: Option<Event>,
    /// The events a command that lists panels sent before it returned, taken to learn which panels it began to list;
    /// told before any other while its end is waited for.
    sent: Vec<Event>,
    /// The agent's session it plays for, if any: its `AgentDisconnected` ends every wait (`Disconnected`).
    session: Option<AgentSessionId>,
    /// The session played for ended: every later play or wait is `Disconnected` at once.
    gone: bool,
}

impl fmt::Debug for Player<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Player")
            .field("guard", &self.guard)
            .field("running", &self.running)
            .field("session", &self.session)
            .field("gone", &self.gone)
            .finish_non_exhaustive()
    }
}

impl<'e> Player<'e> {
    /// A player on `engine` that receives `events` (subscribed by the caller) and waits at most `guard` for each.
    pub fn new(engine: &'e Engine, events: Receiver<Event>, guard: Duration) -> Self {
        Self {
            engine,
            events,
            guard,
            acting: None,
            running: None,
            ended: None,
            unlisted: Vec::new(),
            deadline: None,
            acted: false,
            saving: None,
            sent: Vec::new(),
            programming: false,
            going_to: None,
            last_report: None,
            session: None,
            gone: false,
        }
    }

    /// The same player, playing for `session`: from here an `AgentDisconnected` of `session` received by any wait
    /// ends it with `PlayError::Disconnected`, nothing undone, and every later `play` or `wait` is `Disconnected` at
    /// once. The runner's player plays for none.
    #[must_use]
    pub fn of_session(self, session: AgentSessionId) -> Self {
        Self { session: Some(session), ..self }
    }

    /// The engine it plays on.
    pub fn engine(&self) -> &'e Engine {
        self.engine
    }

    /// The entry `name` (and `row`, its index in the listing, when two rows show it) in `panel`'s whole listing,
    /// read by `Engine::rows` a window at a time.
    pub fn entry(&self, panel: PanelId, name: &str, row: Option<u32>) -> Result<EntryId, PlayError> {
        let total = view_of(&self.engine.peek()?, panel).total;
        let mut found = Vec::new();
        let mut first = 0;
        while first < total {
            let window = self.engine.rows(panel, first, MAX_WINDOW)?;
            if window.entries.is_empty() {
                break;
            }
            for (index, entry) in (window.first..).zip(&window.entries) {
                if entry.name == name {
                    found.push((index, entry.id));
                }
            }
            first = window.first.saturating_add(u32::try_from(window.entries.len()).unwrap_or(u32::MAX));
        }
        let not_listed = || PlayError::NotListed { panel, name: name.to_owned() };
        match (row, found.as_slice()) {
            (Some(row), _) => found.iter().find(|(index, _)| *index == row).map(|(_, id)| *id).ok_or_else(not_listed),
            (None, []) => Err(not_listed()),
            (None, [(_, id)]) => Ok(*id),
            (None, _) => Err(PlayError::AmbiguousName {
                panel,
                name: name.to_owned(),
                rows: found.iter().map(|(index, _)| *index).collect(),
            }),
        }
    }

    /// The open picker's panel and the item named `name`: the one whose label, in the window's words, it is; with no
    /// such label, the one whose detail it is. Of several, the one whose detail is `name` too (a disk's root), or the
    /// first when all are one folder of the startup disk listed again; else `AmbiguousName`. `NotListed` for none;
    /// `NoPicker`.
    pub fn picker_item(&self, name: &str) -> Result<(PanelId, PickerItemId), PlayError> {
        let picker = self.engine.peek()?.picker.ok_or(PlayError::NoPicker)?;
        let words = Words::of(self.engine)?;
        let items = || (0_u32..).zip(&picker.items);
        let is_detail = |item: &PickerItemView| item.detail.as_deref() == Some(name);
        let mut named: Vec<_> = items().filter(|(_, item)| words.text(&item.label) == name).collect();
        if named.is_empty() {
            named = items().filter(|(_, item)| is_detail(item)).collect();
        }
        let Some((_, first)) = named.first() else {
            return Err(PlayError::NotListed { panel: picker.panel, name: name.to_owned() });
        };
        // Below another zone the detail starts with that zone's name, which two zones may share.
        let is_one_path = first.detail.as_deref().is_some_and(|detail| detail.starts_with(['~', '/']));
        if named.len() == 1 || is_one_path && named.iter().all(|(_, item)| item.detail == first.detail) {
            return Ok((picker.panel, first.id));
        }
        let mut detailed = named.iter().filter(|(_, item)| is_detail(item));
        match (detailed.next(), detailed.next()) {
            (Some((_, item)), None) => Ok((picker.panel, item.id)),
            _ => Err(PlayError::AmbiguousName {
                panel: picker.panel,
                name: name.to_owned(),
                rows: named.iter().map(|(index, _)| *index).collect(),
            }),
        }
    }

    /// The call that picks the item `label` (`picker_item`) of the open picker, for the other panel when `other`. With
    /// no picker open the call is made all the same, for an item nothing holds: the engine's refusal `no-picker` is
    /// then told as any refusal is, and the case and the agent show the same line.
    pub fn pick_call(&self, label: &str, other: bool) -> Result<Call<'static>, PlayError> {
        let target = if other { PickTarget::OtherPanel } else { PickTarget::ThisPanel };
        match self.picker_item(label) {
            Ok((_, item)) => Ok(Call::Pick { item, target }),
            Err(PlayError::NoPicker) => Ok(Call::Pick { item: no_item(), target }),
            Err(error) => Err(error),
        }
    }

    /// The zone whose tab shows `name`.
    pub fn zone(&self, name: &str) -> Result<ZoneId, PlayError> {
        let zones = self.engine.peek()?.zones;
        let mut named = zones.iter().filter(|zone| zone.name == name);
        match (named.next(), named.next()) {
            (Some(zone), None) => Ok(zone.id),
            (None, _) => Err(PlayError::NoSuchZone { name: name.to_owned() }),
            (Some(_), Some(_)) => Err(PlayError::AmbiguousZone { name: name.to_owned() }),
        }
    }

    /// Runs `call`, waits for its end, the touched panels listed again and the barrier. `Running` when the end has
    /// not come within the guard: nothing is undone, the caller waits again.
    pub fn play(&mut self, call: Call<'_>, witness: &mut dyn Witness) -> Result<Played, PlayError> {
        if self.gone {
            return Err(PlayError::Disconnected);
        }
        match call {
            Call::Open { panel, entry } => self.open(panel, entry, witness),
            Call::Parent { panel } => self.open_parent(panel, witness),
            Call::Cursor { panel, entry } => {
                let result = self.engine.move_cursor(panel, CursorMove::To { entry });
                self.finish(result, &End::Nothing, witness)
            }
            Call::Toggle { panel, entry } => {
                let result = self.engine.select(panel, SelectRequest::Toggle { entry });
                self.finish(result, &End::Nothing, witness)
            }
            Call::Filter { panel, text } => {
                let result = self.engine.filter(panel, FilterRequest::Quick { text: text.to_owned() });
                self.finish(result, &End::Nothing, witness)
            }
            Call::Pick { item, target } => {
                let result = self.engine.picker(PickerRequest::Pick { item, target });
                self.arrived(result, witness)
            }
            Call::Activate { panel } => {
                let result = self.engine.activate_panel(panel);
                self.finish(result, &End::Activated { panel }, witness)
            }
            Call::Command { panel, command } => self.command(panel, command, witness),
            Call::OpenZone { panel, zone } => {
                let result = self.engine.open_zone(panel, zone);
                self.finish(result, &End::Entered { panel, zone }, witness)
            }
            Call::ZoneAct { zone, act } => {
                let zones = self.engine.peek()?.zones;
                let was_mounted = zones.iter().find(|shown| shown.id == zone).is_none_or(end::is_mounted);
                let result = self.engine.act_on_zone(zone, act);
                self.finish(result, &End::ZoneActed { zone, was_mounted }, witness)
            }
            Call::Answer { by, question, answer, for_all, values } => {
                self.answer(by, question, answer, for_all, values, witness)
            }
            Call::Cancel { operation } => {
                let result = self.engine.cancel_operation(operation);
                self.finish(result, &End::Operation, witness)
            }
            Call::Setting(update) => {
                let end = if update.key == FOLDERS_FIRST_SETTING {
                    End::Sorted { panel: PanelId::Right }
                } else {
                    End::Nothing
                };
                let result = self.engine.update_setting(update);
                self.finish(result, &end, witness)
            }
            Call::Keymap(edit) => {
                let result = self.engine.edit_keymap(edit);
                self.finish(result, &End::Nothing, witness)
            }
            Call::UserCommands(edit) => {
                let result = self.engine.edit_user_commands(edit);
                self.finish(result, &End::Nothing, witness)
            }
            Call::RunUserCommand { panel, command } => {
                let result = self.engine.run_user_command(command, panel);
                self.programming = result.is_ok();
                self.finish(result, &End::Program, witness)
            }
        }
    }

    /// Waits for `until` at most `limit`, then the barrier; `false` when the limit came first. It changes nothing.
    /// Every wait within it, the panels listed again after an operation too, ends by the same limit.
    pub fn wait(&mut self, until: Until, limit: Duration, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        if self.gone {
            return Err(PlayError::Disconnected);
        }
        // A limit past the clock's end waits for as long as it takes.
        self.deadline = Instant::now().checked_add(limit);
        let waited = self.waited(until, witness);
        self.deadline = None;
        let reached = waited?;
        self.barrier(witness)?;
        Ok(reached)
    }

    fn waited(&mut self, until: Until, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        if until != Until::OperationEnded {
            return Ok(already(&self.engine.peek()?, until) || self.wait_for(until, witness)?);
        }
        // Every event sent so far told first, so an operation that ended already is known, and so are the panels it
        // touched that were listed again on the way.
        self.barrier(witness)?;
        if self.running.is_none() && self.engine.peek()?.operation.is_none() {
            return self.list_ended_again(witness);
        }
        self.wait_for(Until::OperationEnded, witness)
    }

    /// Tells `witness` every event received already, waiting for none: a read sees what ended since the last call.
    pub fn catch_up(&mut self, witness: &mut dyn Witness) {
        while !self.gone
            && let Ok(event) = self.events.try_recv()
        {
            // The only error is the end of the session played for: `gone` ends the loop.
            let _ = self.tell(&event, witness);
        }
    }

    /// The last `OperationFinished` seen, if any.
    pub fn last_report(&self) -> Option<&Event> {
        self.last_report.as_ref()
    }

    /// Receives the next event within the guard and tells `witness`; `NoBarrier` when none comes.
    pub fn next(&mut self, witness: &mut dyn Witness) -> Result<(), PlayError> {
        self.next_within(self.guard, witness)
    }

    /// `next`, within `limit`: what is left of its caller's own wait.
    pub fn next_within(&mut self, limit: Duration, witness: &mut dyn Witness) -> Result<(), PlayError> {
        let event = self.receive(limit)?.ok_or(PlayError::NoBarrier)?;
        self.tell(&event, witness)?;
        Ok(())
    }

    /// Activates the active panel again and tells `witness` every event before that `ActivePanelChanged`. The panel is
    /// the one active when the engine takes it, so a switch by the user meanwhile stays.
    pub fn barrier(&mut self, witness: &mut dyn Witness) -> Result<(), PlayError> {
        self.engine.activate_panel_again()?;
        loop {
            let event = self.receive(self.guard)?.ok_or(PlayError::NoBarrier)?;
            if matches!(event, Event::ActivePanelChanged { .. }) {
                return Ok(());
            }
            self.tell(&event, witness)?;
        }
    }

    /// The panels the operation that just ended touched, held until a wait lists them again; empty when none.
    pub fn take_ended(&mut self) -> Vec<PanelId> {
        self.ended.take().unwrap_or_default()
    }

    /// Lists the folder `entry` of `panel`; while the panels are linked, as `arrived`: the other may follow.
    fn open(&mut self, panel: PanelId, entry: EntryId, witness: &mut dyn Witness) -> Result<Played, PlayError> {
        let from = self.folder(panel)?;
        let linked = self.engine.peek()?.linked;
        let result = self.engine.open_entry(panel, entry);
        if linked {
            return self.arrived(result, witness);
        }
        self.finish(result, &End::Listed { panel, from }, witness)
    }

    /// Goes up from `panel`'s folder; while the panels are linked, as `arrived`: the other may follow.
    fn open_parent(&mut self, panel: PanelId, witness: &mut dyn Witness) -> Result<Played, PlayError> {
        let from = self.folder(panel)?;
        let linked = self.engine.peek()?.linked;
        let result = self.engine.open_parent(panel);
        if linked {
            return self.arrived(result, witness);
        }
        let end = if from.is_empty() { End::Nothing } else { End::Listed { panel, from } };
        self.finish(result, &end, witness)
    }

    /// A command that lists one or both panels without a name typed ends with each panel it began to list `Ready`
    /// again (none: at once). A panel is begun when it is `Loading` right after the call, or when the events the call
    /// sent before it returned show it `Loading`: a listing may end before the state is read.
    fn arrived(&mut self, result: Result<(), CommandError>, witness: &mut dyn Witness) -> Result<Played, PlayError> {
        let mut panels = Vec::new();
        if result.is_ok() {
            self.sent = self.events.try_iter().collect();
            let shown = self.engine.peek()?;
            for panel in [PanelId::Left, PanelId::Right] {
                let began = self.sent.iter().any(|event| {
                    matches!(event, Event::PanelChanged { panel: changed, view }
                        if *changed == panel && view.listing == ListingState::Loading)
                });
                if began || view_of(&shown, panel).listing == ListingState::Loading {
                    panels.push(panel);
                }
            }
        }
        self.finish(result, &End::Arrived { panels }, witness)
    }

    /// Answers as `by`; its end follows what the question shown is, whoever asked it: Go to folder's, a dialog of the
    /// panels' own (`OWN_DIALOGS`), a saved list's form, an operation's (a Cancel ends the operation too) or a user
    /// command's. What came before the answer is told first: it is no end of it.
    fn answer(
        &mut self,
        by: Answerer,
        question: QuestionId,
        answer: AnswerKey,
        for_all: bool,
        values: Vec<FieldAnswer>,
        witness: &mut dyn Witness,
    ) -> Result<Played, PlayError> {
        let cancel = answer == AnswerKey::Cancel;
        self.catch_up(witness);
        if self.gone {
            return Err(PlayError::Disconnected);
        }
        let shown = self.engine.peek()?;
        let going_to = go_to_shown(&shown).map(|dialog| match self.going_to {
            Some((asked, panel)) if asked.is_none_or(|asked| asked == dialog) => panel,
            _ => shown.active,
        });
        let is_own = is_titled(&shown, &OWN_DIALOGS);
        let result = self.engine.answer_as(by, question, answer, for_all, values);
        let accepted = result.is_ok();
        let end = match (&self.running, self.saving, going_to) {
            (_, _, Some(panel)) if !cancel => End::GoneTo { panel },
            _ if is_own => End::Nothing,
            (_, Some(panel), _) if !cancel => End::Saved { panel },
            (_, Some(_), _) => End::Answered { cancel },
            (Some(_), None, _) if cancel => End::Operation,
            _ if self.programming && !cancel => End::Program,
            _ => End::Answered { cancel },
        };
        // A refused answer keeps the dialog; an accepted one or a Cancel closes it.
        if result.is_ok() {
            self.saving = None;
            self.programming &= !cancel;
        }
        let played = self.finish(result, &end, witness);
        // Asked again, the dialog is still the one the panel goes to.
        if accepted {
            let again = || self.engine.peek().ok().and_then(|shown| go_to_shown(&shown));
            self.going_to = going_to.filter(|_| !cancel).and_then(|panel| Some((Some(again()?), panel)));
        }
        played
    }

    /// The entry under `panel`'s cursor, if any.
    fn cursor_entry(&self, panel: PanelId) -> Result<Option<EntryId>, PlayError> {
        Ok(view_of(&self.engine.peek()?, panel).cursor.map(|at| at.entry))
    }

    /// The folder `panel` shows now, by its segments below the zone's root.
    fn folder(&self, panel: PanelId) -> Result<Vec<String>, PlayError> {
        Ok(view_of(&self.engine.peek()?, panel).folder.segments.clone())
    }

    /// A refused command is told `witness`; otherwise its end is awaited, then the panels the operation that ended
    /// touched are listed again. Then the barrier.
    fn finish(
        &mut self,
        result: Result<(), CommandError>,
        end: &End,
        witness: &mut dyn Witness,
    ) -> Result<Played, PlayError> {
        if let Err(error) = result {
            let refusal = error.refusal();
            witness.refused(&refusal);
            self.barrier(witness)?;
            return Ok(Played::Refused(refusal));
        }
        let ended = match end {
            End::Nothing => true,
            End::Viewed => self.viewed_ends(witness)?,
            End::QuickViewed => self.quick_viewed_ends(witness)?,
            End::Program => self.program_ends(witness)?,
            End::Arrived { panels } => {
                let sent = std::mem::take(&mut self.sent);
                self.listed_again_from(panels.clone(), Listing::Begun, sent, witness)?.is_empty()
            }
            End::Saved { .. } => self.saved_ends(end, witness)? && self.list_ended_again(witness)?,
            _ => {
                if !self.ends(end, witness)? {
                    return Ok(Played::Running);
                }
                if witness.takes_over() {
                    return Ok(Played::Done);
                }
                self.list_ended_again(witness)?
            }
        };
        if !ended {
            return Ok(Played::Running);
        }
        self.barrier(witness)?;
        Ok(Played::Done)
    }

    /// Receives events until one `witness` says something of reaches `end`; `false` when the guard came first.
    fn ends(&mut self, end: &End, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        loop {
            match self.record(witness)? {
                None => return Ok(false),
                Some(event) if end.reached(&event) => return Ok(true),
                Some(_) => {}
            }
        }
    }

    /// Tells `witness` the next event within the guard, whether it says something of it or not: the runner says nothing
    /// of a viewer's events, which a wait for a viewer looks past at what is shown. `false` when the guard came first.
    fn hears(&mut self, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        let Some(event) = self.receive(self.guard)? else { return Ok(false) };
        self.tell(&event, witness)?;
        Ok(true)
    }

    /// The viewer's file looked at, by what is shown now: an event may be of what was shown before the call, as the
    /// numbers of the lines come after the text. `false` when it was not within the guard.
    fn viewed_ends(&mut self, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        while !viewed(self.engine.peek()?.viewer.as_ref()) {
            if !self.hears(witness)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The quick view's file read, by what is shown now, as `viewed_ends`. `false` when it was not within the guard.
    fn quick_viewed_ends(&mut self, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        while !quick_viewed(self.engine.peek()?.quick_view.as_ref()) {
            if !self.hears(witness)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The panels of the operation that just ended, listed again; `false` when they were not within the guard, or
    /// inside a wait within its deadline, whichever comes first. Those not listed in time are kept, so a later wait
    /// waits for them.
    fn list_ended_again(&mut self, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        let Some(mut panels) = self.ended.take() else { return Ok(true) };
        panels.retain(|panel| self.unlisted.contains(panel));
        let left = self.listed_again_from(panels, Listing::Again, Vec::new(), witness)?;
        let listed = left.is_empty();
        self.ended = (!listed).then_some(left);
        Ok(listed)
    }

    /// A saved list's end: the events the answer sent before it returned are told; it is over when one of them is
    /// `end`, or when they started no operation (nothing more comes); else the end is awaited. `false` when it did not
    /// come within the guard.
    fn saved_ends(&mut self, end: &End, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        let mut reached = false;
        // What comes after the end is waited for in its own turn: a panel listed again already would else be missed.
        while !reached && let Ok(event) = self.events.try_recv() {
            reached = self.tell(&event, witness)? && end.reached(&event);
        }
        while !reached && self.running.is_some() {
            match self.record(witness)? {
                None => return Ok(false),
                Some(event) => reached = end.reached(&event),
            }
        }
        Ok(true)
    }

    /// A user command's run ends in a question, or in both panels listed again; its `ProgramFailed` and
    /// `ModuleShows` come before the listings and are told as they come. `false` when it did not end within the guard.
    fn program_ends(&mut self, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        loop {
            let Some(event) = self.receive(self.guard)? else { return Ok(false) };
            match event {
                Event::QuestionAsked { .. } => {
                    self.tell(&event, witness)?;
                    return Ok(true);
                }
                Event::PanelChanged { .. } => {
                    self.programming = false;
                    let both = vec![PanelId::Left, PanelId::Right];
                    let left = self.listed_again_from(both, Listing::Again, vec![event], witness)?;
                    return Ok(left.is_empty());
                }
                other => {
                    self.tell(&other, witness)?;
                }
            }
        }
    }

    /// Receives events (`first`, those received already, then the rest) until a `Ready` `PanelChanged` of each of
    /// `panels` came, `witness` told each listing; they are told the left panel's first, since the two listings race.
    /// The panels not listed within the guard; none when all were.
    fn listed_again_from(
        &mut self,
        mut panels: Vec<PanelId>,
        listing: Listing,
        first: Vec<Event>,
        witness: &mut dyn Witness,
    ) -> Result<Vec<PanelId>, PlayError> {
        // A panel taken in only because the state showed it `Loading` (its `Loading` told before the call, or still to
        // come from another thread's send) is not held to a `Loading` in the wait.
        let mut loading: Vec<PanelId> = match listing {
            Listing::Again => Vec::new(),
            Listing::Begun => panels
                .iter()
                .copied()
                .filter(|panel| {
                    !first.iter().any(|event| {
                        matches!(event, Event::PanelChanged { panel: changed, view }
                            if changed == panel && view.listing == ListingState::Loading)
                    })
                })
                .collect(),
        };
        let mut first = first.into_iter();
        let mut received = Vec::new();
        loop {
            let event = match first.next() {
                Some(event) => event,
                None if panels.is_empty() => break,
                None => match self.receive(self.within())? {
                    Some(event) => event,
                    None => break,
                },
            };
            if let Event::PanelChanged { panel, view } = &event
                && panels.contains(panel)
            {
                let begun = listing == Listing::Again || loading.contains(panel);
                match view.listing {
                    ListingState::Loading => loading.push(*panel),
                    ListingState::Ready if begun => {
                        panels.retain(|waiting| waiting != panel);
                        witness.listed_again(*panel, view);
                    }
                    ListingState::Failed if listing == Listing::Begun && begun => {
                        panels.retain(|waiting| waiting != panel);
                    }
                    ListingState::Ready | ListingState::Failed => {}
                }
            }
            let ends_session = self.ends_session(&event);
            received.push(event);
            if ends_session {
                break;
            }
        }
        received.sort_by_key(|event| match event {
            Event::PanelChanged { panel: PanelId::Right, .. } => 1,
            _ => 0,
        });
        for event in &received {
            self.tell(event, witness)?;
        }
        Ok(panels)
    }

    /// Waits for `until` until the wait's deadline; `false` when it came first.
    fn wait_for(&mut self, until: Until, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        loop {
            let left =
                self.deadline.map_or(Duration::MAX, |deadline| deadline.saturating_duration_since(Instant::now()));
            let Some(event) = self.receive(left)? else { return Ok(false) };
            if !self.tell(&event, witness)? {
                continue;
            }
            match (until, &event) {
                (Until::OperationEnded, Event::OperationFinished { .. }) => return self.list_ended_again(witness),
                (Until::QuestionAsked, Event::QuestionAsked { .. })
                | (Until::ZonesChanged, Event::ZonesChanged { .. }) => return Ok(true),
                (Until::PanelListed { panel }, Event::PanelChanged { panel: changed, view })
                    if panel == *changed && view.listing == ListingState::Ready =>
                {
                    return Ok(true);
                }
                _ => {}
            }
        }
    }

    /// The guard, or less when a wait's deadline comes first.
    fn within(&self) -> Duration {
        self.deadline.map_or(self.guard, |deadline| self.guard.min(deadline.saturating_duration_since(Instant::now())))
    }

    /// Receives events within the guard until one `witness` says something of, and returns it; `None` when the guard
    /// came first.
    fn record(&mut self, witness: &mut dyn Witness) -> Result<Option<Event>, PlayError> {
        loop {
            let Some(event) = self.receive(self.guard)? else { return Ok(None) };
            if self.tell(&event, witness)? {
                return Ok(Some(event));
            }
        }
    }

    /// The next event within `limit`; `None` when none came. `Disconnected` when the events ended or the session
    /// played for ended before.
    fn receive(&self, limit: Duration) -> Result<Option<Event>, PlayError> {
        if self.gone {
            return Err(PlayError::Disconnected);
        }
        match self.events.recv_timeout(limit) {
            Ok(event) => Ok(Some(event)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(PlayError::Disconnected),
        }
    }

    /// Takes `event` in, then tells `witness`: whether a wait may end on it. The menu's and the button bar's changes
    /// follow the cursor and the selection, which the panels' events already show: they are never told and end no
    /// wait. The end of the session played for is told, then `Disconnected`.
    fn tell(&mut self, event: &Event, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        if matches!(event, Event::MenuChanged { .. } | Event::ButtonsChanged { .. }) {
            return Ok(false);
        }
        self.track(event);
        let said = witness.saw(event);
        if self.ends_session(event) {
            self.gone = true;
            return Err(PlayError::Disconnected);
        }
        Ok(said)
    }

    /// Whether `event` ends the session played for.
    fn ends_session(&self, event: &Event) -> bool {
        matches!(event, Event::AgentDisconnected { session } if Some(*session) == self.session)
    }

    /// Follows the running operation: the panels it touches, whether it acted, and the panels to list again.
    fn track(&mut self, event: &Event) {
        match event {
            Event::OperationStarted { kind, .. } => {
                self.running = Some(self.touched_panels(*kind));
                self.acted = false;
            }
            Event::OperationProgress { progress, .. } if progress.phase == Phase::Acting => self.acted = true,
            Event::OperationFinished { outcome, .. } => {
                let unchanged = match outcome {
                    OperationOutcome::Refused { .. } => true,
                    OperationOutcome::Cancelled { .. } => !self.acted,
                    OperationOutcome::Done { .. } | OperationOutcome::Failed { .. } => false,
                };
                self.ended = self.running.take().filter(|_| !unchanged);
                self.unlisted = self.ended.clone().unwrap_or_default();
                self.last_report = Some(event.clone());
            }
            Event::PanelChanged { panel, view } if view.listing == ListingState::Ready => {
                self.unlisted.retain(|waiting| waiting != panel);
            }
            _ => {}
        }
    }

    /// The panels showing a folder an operation of `kind`, started by the last action or saved list, touches: both
    /// for a copy or a move into the other panel's folder; else the acting panel and the other one when it shows the
    /// same folder. Both when unsure.
    fn touched_panels(&self, kind: OperationKind) -> Vec<PanelId> {
        let both = vec![PanelId::Left, PanelId::Right];
        let (Some(acting), Ok(snapshot)) = (self.acting, self.engine.peek()) else { return both };
        if matches!(kind, OperationKind::Copy | OperationKind::Move) {
            return both;
        }
        let folder = |panel: PanelId| {
            let view = view_of(&snapshot, panel);
            (view.zone, &view.folder)
        };
        both.into_iter().filter(|panel| *panel == acting || folder(*panel) == folder(acting)).collect()
    }
}

/// The dialogs of the panels' own: an answer to one is over when its command returns, as it published what it changes.
const OWN_DIALOGS: [CoreKey; 7] = [
    QUESTION_SELECT_BY_MASK_TITLE,
    QUESTION_UNSELECT_BY_MASK_TITLE,
    QUESTION_FILTER_BY_MASK_TITLE,
    QUESTION_COMPARE_TITLE,
    QUESTION_FAVOURITE_ADD_TITLE,
    QUESTION_FAVOURITE_RENAME_TITLE,
    QUESTION_FAVOURITE_GROUP_TITLE,
];

/// The Go to folder dialog `shown`, if any.
fn go_to_shown(shown: &Snapshot) -> Option<QuestionId> {
    shown.question.as_ref().filter(|_| is_titled(shown, &[QUESTION_GO_TO_TITLE])).map(|question| question.id)
}

/// Whether the question `shown` has one of `titles`.
fn is_titled(shown: &Snapshot, titles: &[CoreKey]) -> bool {
    let title = shown.question.as_ref().map(|question| question.title.key().as_str());
    titles.iter().any(|key| title == Some(key.as_str()))
}

/// Whether `until` holds in `snapshot` already; an operation's end is never known from a snapshot alone.
fn already(snapshot: &Snapshot, until: Until) -> bool {
    match until {
        Until::OperationEnded | Until::ZonesChanged => false,
        Until::QuestionAsked => snapshot.question.is_some(),
        Until::PanelListed { panel } => view_of(snapshot, panel).listing == ListingState::Ready,
    }
}

/// What `panel` shows in `snapshot`.
fn view_of(snapshot: &Snapshot, panel: PanelId) -> &PanelView {
    match panel {
        PanelId::Left => &snapshot.left,
        PanelId::Right => &snapshot.right,
    }
}
