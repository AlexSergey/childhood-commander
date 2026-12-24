//! A case played by an agent's session in the sandbox (`Driver::Agent`): each step with a tool sent as a `tools/call`
//! through `Session::answer_with`, the others on the session's own player; an answer only the user may give is left
//! to the user. The agent's own events are no line, the report's `answered-by-agent` lines are checked against the
//! agent's answers and taken out, and the Help menu's check of the switch the session needs is shown off, so the
//! goldens are the runner's.

use std::borrow::Cow;
use std::sync::mpsc::Receiver;

use commander_control::{NOT_EXPOSED, Player, Session, Silent, plays};
use commander_core::{
    AgentPlace, Event, KeyCommand, MenuBar, MenuItem, OperationId, OperationOutcome, QuestionView,
    REPORT_ANSWERED_BY_AGENT, ReportLine, Snapshot, Text, TextArg, core_text,
};
use commander_engine::Engine;
use commander_sandbox::{CaseValue, Side, Step};
use serde_json::{Map, Value, json};

use super::{Recorder, command_named, panel_of, play_step as play_on_player, side_word};
use crate::sandboxes::answer::key;

/// What an agent's run of a case leaves for the parity's tests.
pub(crate) struct AgentCase {
    /// The number of each `answer` step played as the user's.
    pub(crate) left_to_user: Vec<usize>,
    /// The number of each step played by its tool.
    pub(crate) tool_steps: Vec<usize>,
    /// How many `tools/call`s the steps sent, `read_log`'s not counted.
    pub(crate) calls: usize,
    /// What `read_log` answered once the steps were played.
    pub(crate) log: Value,
}

/// The agent's session playing one case.
pub(super) struct AgentRun<'e> {
    session: Session<'e>,
    /// The id of the last message sent.
    sent: u64,
    left_to_user: Vec<usize>,
    tool_steps: Vec<usize>,
    calls: usize,
    /// A user command's run is asking: its questions are the user's.
    programming: bool,
}

/// How a tool's call ended for the step.
enum Called {
    Done,
    /// The engine refused it; the player told the recorder.
    Refused,
    /// The agent may not run it: the step is played as the user plays it.
    NotExposed,
}

impl<'e> AgentRun<'e> {
    /// Turns the control on and opens a session in the sandbox on `events`, the receiver the panels settled on;
    /// `initialize` and its notification sent.
    pub(super) fn open(
        engine: &'e Engine,
        events: Receiver<Event>,
        recorder: &mut Recorder<'_>,
    ) -> Result<Self, String> {
        engine.set_agent_listening(true).map_err(|error| error.to_string())?;
        let session = Session::open_on(engine, AgentPlace::Sandbox, events).map_err(|error| error.to_string())?;
        let mut run =
            Self { session, sent: 0, left_to_user: Vec::new(), tool_steps: Vec::new(), calls: 0, programming: false };
        let initialize = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} });
        run.session.answer_with(initialize.to_string().as_bytes(), recorder).ok_or("no answer to initialize")?;
        let initialized = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        run.session.answer_with(initialized.to_string().as_bytes(), recorder);
        Ok(run)
    }

    /// Plays step `number`: by its tool when it has one and the agent may give it, else on the session's player.
    pub(super) fn play_step(
        &mut self,
        recorder: &mut Recorder<'_>,
        step: &Step,
        number: usize,
        question: Option<&QuestionView>,
    ) -> Result<(), String> {
        let engine = self.session.player().engine();
        let shown = engine.snapshot().map_err(|error| error.to_string())?;
        let programming = self.programming && matches!(step, Step::Answer { .. });
        self.programming = programming || matches!(step, Step::RunCommand { .. });
        if let Step::Answer { answer, .. } = step
            && (programming || !agent_may(engine, question, answer)?)
        {
            self.left_to_user.push(number);
            return play_on_player(self.session.player(), recorder, step, question);
        }
        let first = first_call(step, &shown, self.next_id());
        let Some(line) = tool_of(step, &shown, question, self.next_id())? else {
            return play_on_player(self.session.player(), recorder, step, question);
        };
        if let Some(first) = first {
            self.call(&first, recorder)?;
        }
        let counted = counted_answer(step, &shown, question)?;
        if let Some((operation, line)) = &counted {
            recorder.agent_answers()?.count(*operation, line.clone());
        }
        let called = self.call(&line, recorder)?;
        if counted.is_some() && !matches!(called, Called::Done) {
            recorder.agent_answers()?.uncount();
        }
        if !matches!(called, Called::NotExposed) {
            self.tool_steps.push(number);
        }
        match (called, step) {
            (Called::NotExposed, step) if is_never_the_agents(step) => {
                play_on_player(self.session.player(), recorder, step, question)
            }
            (Called::NotExposed, _) => Err("refused not-exposed: a step an agent may play".to_owned()),
            (called, Step::Command { panel, command }) => {
                let command = command_named(command)?;
                let accepted = matches!(called, Called::Done);
                recorder.look_ends(self.session.player(), &command)?;
                recorder.after_command(engine, panel_of(*panel), &command, accepted)
            }
            _ => Ok(()),
        }
    }

    /// The session's own player, for what is waited for after the steps.
    pub(super) fn player(&mut self) -> &mut Player<'e> {
        self.session.player()
    }

    /// What `read_log` answers once the steps were played, with the answers left to the user: no line, no event told.
    pub(super) fn finish(mut self) -> Result<AgentCase, String> {
        let line = call_line("read_log", &Map::new(), self.next_id());
        let answer = self.session.answer_with(&line, &mut Silent).ok_or("no answer to read_log")?;
        let answer: Value = serde_json::from_slice(&answer).map_err(|error| error.to_string())?;
        let log = answer["result"]["structuredContent"].clone();
        Ok(AgentCase { left_to_user: self.left_to_user, tool_steps: self.tool_steps, calls: self.calls, log })
    }

    fn next_id(&mut self) -> u64 {
        self.sent += 1;
        self.sent
    }

    /// Sends a `tools/call` line. A refusal the engine gave was written by the recorder (the player told it); one of
    /// the control's own is the step's error, but `not-exposed`, which leaves the step to the user. A step that did not
    /// end within the guard fails; when a phone failed as it ended, the places settle.
    fn call(&mut self, line: &[u8], recorder: &mut Recorder<'_>) -> Result<Called, String> {
        self.calls += 1;
        let refused_before = recorder.refusals;
        let answer = self.session.answer_with(line, recorder).ok_or("no answer to a tools/call")?;
        let answer: Value = serde_json::from_slice(&answer).map_err(|error| error.to_string())?;
        let result = &answer["result"];
        if !result.is_object() {
            return Err(format!("the protocol refused the call: {answer}"));
        }
        let content = &result["structuredContent"];
        if result["isError"] == true {
            if recorder.refusals > refused_before {
                return Ok(Called::Refused);
            }
            let code = content["code"].as_str().unwrap_or_default();
            if code == "not-exposed" {
                return Ok(Called::NotExposed);
            }
            return Err(format!("refused {code}: {}", content["message"].as_str().unwrap_or_default()));
        }
        if content["outcome"] == "running" {
            return Err("the step did not end within the guard".to_owned());
        }
        if std::mem::take(&mut recorder.took_over) {
            recorder.places_settle(self.session.player())?;
        }
        Ok(Called::Done)
    }
}

/// Whether `step` is a command an agent never runs (`NOT_EXPOSED`): the control refuses it `not-exposed`, and the step
/// is played as the user plays it.
pub(crate) fn is_never_the_agents(step: &Step) -> bool {
    matches!(step, Step::Command { command, .. } if NOT_EXPOSED.contains(&command.as_str()))
}

/// Whether the agent may give `answer` to the shown question, as `Engine::agent_may` says in the sandbox.
fn agent_may(engine: &Engine, question: Option<&QuestionView>, answer: &str) -> Result<bool, String> {
    let question = question.ok_or("no question is shown")?;
    engine.agent_may(question.id, key(answer)?, AgentPlace::Sandbox).map_err(|error| error.to_string())
}

/// The `tools/call` line a step is played by, or `None` for a step with no tool (its own player plays it).
pub(super) fn tool_of(
    step: &Step,
    snapshot: &Snapshot,
    question: Option<&QuestionView>,
    id: u64,
) -> Result<Option<Vec<u8>>, String> {
    let on = |panel: &Side, more: Value| {
        let mut arguments = Map::from_iter([("panel".to_owned(), json!(side_word(*panel)))]);
        if let Value::Object(more) = more {
            arguments.extend(more);
        }
        arguments
    };
    let (tool, arguments) = match step {
        Step::Open { panel, name } => ("open", on(panel, json!({ "name": name }))),
        Step::Cursor { panel, name } => ("put_cursor", on(panel, json!({ "name": name }))),
        Step::View { panel, .. } => ("run_command", on(panel, json!({ "command": "view" }))),
        Step::Parent { panel } => ("open_parent", on(panel, Value::Null)),
        Step::Activate { panel } => ("activate_panel", on(panel, Value::Null)),
        Step::Select { panel, names } => ("select", on(panel, json!({ "names": names }))),
        Step::Run { panel, action } => ("run_command", on(panel, json!({ "command": action }))),
        Step::Command { panel, command } => {
            if command.contains('.') {
                return Err(format!("`{command}` is an action: use a `run` step"));
            }
            if !plays(&command_named(command)?) {
                return Ok(None);
            }
            ("run_command", on(panel, json!({ "command": command })))
        }
        Step::Filter { panel, text } => ("filter", on(panel, json!({ "text": text }))),
        Step::Pick { label, other } => {
            let arguments = Map::from_iter([("item".to_owned(), json!(label)), ("other".to_owned(), json!(other))]);
            ("pick", arguments)
        }
        Step::SelectByMask { panel } => ("run_command", on(panel, json!({ "command": "select-by-mask" }))),
        Step::UnselectByMask { panel } => ("run_command", on(panel, json!({ "command": "unselect-by-mask" }))),
        Step::OpenZone { panel, zone } => ("open_zone", on(panel, json!({ "zone": zone }))),
        Step::Answer { answer, for_all, values } => {
            let question = question.or(snapshot.question.as_ref()).ok_or("no question is shown")?;
            let values: Map<String, Value> = values
                .iter()
                .map(|(field, value)| {
                    let value = match value {
                        CaseValue::Text(text) => json!(text),
                        CaseValue::Check(on) => json!(on),
                    };
                    (field.clone(), value)
                })
                .collect();
            let arguments = json!({
                "question": question.id.get(),
                "answer": answer,
                "forAll": for_all,
                "values": values,
            });
            let Value::Object(arguments) = arguments else { return Err("the answer's arguments".to_owned()) };
            ("answer", arguments)
        }
        Step::Key { .. }
        | Step::QuickSearch { .. }
        | Step::Setting { .. }
        | Step::Bind { .. }
        | Step::Unbind { .. }
        | Step::ResetKeys {}
        | Step::SaveCommand { .. }
        | Step::RunCommand { .. }
        | Step::ZoneAct { .. }
        | Step::Unplug { .. }
        | Step::Plug { .. }
        | Step::Unlock { .. }
        | Step::AllowAccess { .. }
        | Step::UnplugDisk { .. }
        | Step::PlugDisk { .. } => return Ok(None),
    };
    Ok(Some(call_line(tool, &arguments, id)))
}

/// The line a step sends before its own, as the step does: the `activate_panel` of a `command` step whose panel is not
/// the active one, and the `put_cursor` of a `view` step.
fn first_call(step: &Step, snapshot: &Snapshot, id: u64) -> Option<Vec<u8>> {
    let on = |panel: &Side| Map::from_iter([("panel".to_owned(), json!(side_word(*panel)))]);
    match step {
        Step::Command { panel, .. } => {
            (snapshot.active != panel_of(*panel)).then(|| call_line("activate_panel", &on(panel), id))
        }
        Step::View { panel, name } => {
            let mut arguments = on(panel);
            arguments.insert("name".to_owned(), json!(name));
            Some(call_line("put_cursor", &arguments, id))
        }
        _ => None,
    }
}

fn call_line(tool: &str, arguments: &Map<String, Value>, id: u64) -> Vec<u8> {
    let message = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": { "name": tool, "arguments": arguments },
    });
    message.to_string().into_bytes()
}

/// The report line an agent's answer to an operation's question adds, and the operation's id: `None` for a step that
/// is no answer, or an answer while no operation runs.
fn counted_answer(
    step: &Step,
    snapshot: &Snapshot,
    question: Option<&QuestionView>,
) -> Result<Option<(OperationId, Text)>, String> {
    let (Step::Answer { answer, .. }, Some(operation), Some(question)) = (step, &snapshot.operation, question) else {
        return Ok(None);
    };
    let answer = key(answer)?;
    let label = question.answers.iter().find(|offered| offered.key == answer).map(|offered| offered.label.clone());
    Ok(label.map(|label| (operation.id, answered_by_agent(&question.title, label))))
}

/// The text of a report's `answered-by-agent` line.
fn answered_by_agent(title: &Text, label: Text) -> Text {
    core_text(REPORT_ANSWERED_BY_AGENT)
        .with("question", TextArg::List(vec![title.clone()]))
        .with("answer", TextArg::List(vec![label]))
}

/// The agent's accepted answers to the questions of each running operation, in order, each with the report line it
/// adds; taken out by the operation's `OperationFinished`.
pub(crate) struct AgentAnswers {
    case: String,
    counted: Vec<(OperationId, Text)>,
}

impl AgentAnswers {
    /// None counted yet, for the case named `case`.
    pub(crate) fn new(case: &str) -> Self {
        Self { case: case.to_owned(), counted: Vec::new() }
    }

    fn count(&mut self, operation: OperationId, line: Text) {
        self.counted.push((operation, line));
    }

    /// The last answer counted was refused: it adds no line.
    fn uncount(&mut self) {
        self.counted.pop();
    }

    /// `event` with the `answered-by-agent` lines of its report taken out, once each was checked to be one of the
    /// answers counted for its operation, in order; why not, naming the case, when a line has no answer or an answer
    /// no line.
    pub(crate) fn taken_out(&mut self, event: &Event) -> Result<Event, String> {
        let Event::OperationFinished { operation, outcome, summary, display } = event else { return Ok(event.clone()) };
        let (mine, others) = std::mem::take(&mut self.counted).into_iter().partition(|(of, _)| of == operation);
        self.counted = others;
        let expected: Vec<Text> = mine.into_iter().map(|(_, line)| line).collect();
        let mut outcome = outcome.clone();
        let found: Vec<Text> = match &mut outcome {
            OperationOutcome::Done { report }
            | OperationOutcome::Cancelled { report }
            | OperationOutcome::Failed { report, .. } => {
                let (agents, kept) = std::mem::take(&mut report.lines)
                    .into_iter()
                    .partition(|line| line.text.key().as_str() == REPORT_ANSWERED_BY_AGENT.as_str());
                report.lines = kept;
                agents.into_iter().map(|line: ReportLine| line.text).collect()
            }
            OperationOutcome::Refused { .. } => Vec::new(),
        };
        if found != expected {
            return Err(format!(
                "case `{}`: the report of operation {} says the agent answered {found:?}, the agent's answers were \
                 {expected:?}",
                self.case,
                operation.get()
            ));
        }
        Ok(Event::OperationFinished { operation: *operation, outcome, summary: summary.clone(), display: *display })
    }

    /// Why the case fails when an answer counted was never reported.
    pub(super) fn left(&self) -> Result<(), String> {
        match self.counted.first() {
            None => Ok(()),
            Some((operation, line)) => Err(format!(
                "case `{}`: the agent's answer {line:?} to operation {} has no line in its report",
                self.case,
                operation.get()
            )),
        }
    }
}

impl Recorder<'_> {
    /// The event as the direct run writes it: `None` for the agent's own events; an `OperationFinished` with its
    /// `answered-by-agent` lines checked and taken out (a mismatch kept as the case's failure); a bar with the check
    /// of "Let an agent control this window" off, as the direct run has it.
    pub(super) fn as_direct<'e>(&mut self, event: &'e Event) -> Option<Cow<'e, Event>> {
        let Some(answers) = &mut self.agent else { return Some(Cow::Borrowed(event)) };
        match event {
            Event::AgentConnected { .. } | Event::AgentCommand { .. } | Event::AgentDisconnected { .. } => None,
            Event::OperationFinished { .. } => match answers.taken_out(event) {
                Ok(taken) => Some(Cow::Owned(taken)),
                Err(failure) => {
                    self.failure.get_or_insert(failure);
                    Some(Cow::Borrowed(event))
                }
            },
            Event::KeymapChanged { keymap, viewer_keymap, actions, menu } => Some(Cow::Owned(Event::KeymapChanged {
                viewer_keymap: viewer_keymap.clone(),
                keymap: keymap.clone(),
                actions: actions.clone(),
                menu: control_off(menu),
            })),
            Event::MenuChanged { menu } => Some(Cow::Owned(Event::MenuChanged { menu: control_off(menu) })),
            _ => Some(Cow::Borrowed(event)),
        }
    }

    fn agent_answers(&mut self) -> Result<&mut AgentAnswers, String> {
        self.agent.as_mut().ok_or_else(|| "the recorder is not in agent mode".to_owned())
    }
}

/// `menu` with the check of "Let an agent control this window" off, in its menus and their submenus.
fn control_off(menu: &MenuBar) -> MenuBar {
    let mut menu = menu.clone();
    for bar in &mut menu.menus {
        switch_off(&mut bar.items);
    }
    menu
}

fn switch_off(items: &mut [MenuItem]) {
    for item in items {
        match item {
            MenuItem::Command { command: KeyCommand::ToggleAgentControl, checked, .. } => *checked = Some(false),
            MenuItem::Submenu { items, .. } => switch_off(items),
            _ => {}
        }
    }
}
