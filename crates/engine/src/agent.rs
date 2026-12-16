//! An agent's session: the two switches, the session the window lists, and the agent's answers in the report.

use std::collections::VecDeque;

use commander_core::{
    AGENT_LINES, AgentLine, AgentOutcome, AgentPlace, AgentSessionId, AgentView, AnswerKey, Answerer, CommandError,
    Event, LineKind, OperationId, OperationOutcome, QuestionId, REPORT_ANSWERED_BY_AGENT, ReportLine, Text, TextArg,
    agent_may_answer, agent_text, core_text,
};

use crate::engine::Inner;
use crate::menus::menu_bar_of;
use crate::questions::Asker;
use crate::state::State;

/// The agent's side of the state: nothing of it is stored, a new engine starts with both switches off.
#[derive(Debug, Default)]
pub(crate) struct AgentState {
    /// The app's socket listens: "Let an agent control this window" is checked.
    pub(crate) listening: bool,
    /// The debug journal is on: "Write a debug journal of operations" is checked. Off in a new engine; set only by
    /// `Engine::set_debug_journal`, from the journal's own answer.
    pub(crate) journal: bool,
    /// The number the next session takes; 0 until the first (`AgentSessionId` counts from 1).
    pub(crate) next: u32,
    pub(crate) session: Option<Session>,
    /// The agent's accepted answers to the questions of a running operation, in order: its id, the question's title,
    /// the answer's label. Taken out when that operation ends; kept when the session ends first.
    pub(crate) answered: Vec<(OperationId, Text, Text)>,
}

/// The open session: its lines, the newest last, at most `AGENT_LINES`.
#[derive(Debug)]
pub(crate) struct Session {
    pub(crate) id: AgentSessionId,
    pub(crate) place: AgentPlace,
    pub(crate) lines: VecDeque<AgentLine>,
    /// How many older lines went past `AGENT_LINES`.
    pub(crate) dropped: u32,
}

impl Session {
    /// The session as the window shows it.
    pub(crate) fn view(&self) -> AgentView {
        AgentView {
            session: self.id,
            place: self.place,
            lines: self.lines.iter().cloned().collect(),
            dropped: self.dropped,
        }
    }
}

/// See `Engine::set_agent_listening`.
pub(crate) fn set_listening(inner: &Inner, on: bool) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    let changed = state.agent.listening != on;
    state.agent.listening = on;
    if !on && let Some(open) = state.agent.session.as_ref().map(|session| session.id) {
        end_session(&mut state, open);
    }
    if changed {
        let menu = menu_bar_of(&inner.registry, &state);
        state.queue(Event::MenuChanged { menu });
    }
    drop(state);
    inner.send_events();
    Ok(())
}

/// See `Engine::agent_connected`.
pub(crate) fn connected(inner: &Inner, place: AgentPlace) -> Result<AgentSessionId, CommandError> {
    let mut state = inner.state.lock()?;
    let agent = &mut state.agent;
    if !agent.listening {
        return Err(CommandError::ControlOff);
    }
    if agent.session.is_some() {
        return Err(CommandError::AgentConnected);
    }
    let number = agent.next.checked_add(1).ok_or(CommandError::Internal)?;
    agent.next = number;
    let session = Session { id: AgentSessionId::new(number), place, lines: VecDeque::new(), dropped: 0 };
    let view = session.view();
    agent.session = Some(session);
    state.queue(Event::AgentConnected { agent: view });
    drop(state);
    inner.send_events();
    Ok(AgentSessionId::new(number))
}

/// See `Engine::agent_disconnected`.
pub(crate) fn disconnected(inner: &Inner, session: AgentSessionId) {
    let mut state = inner.state.lock_lenient();
    end_session(&mut state, session);
    drop(state);
    inner.send_events();
}

/// Ends `session` when it is the open one: `AgentDisconnected`. `answered` stays for the operation that runs on.
fn end_session(state: &mut State, session: AgentSessionId) {
    if state.agent.session.take_if(|open| open.id == session).is_some() {
        state.queue(Event::AgentDisconnected { session });
    }
}

/// See `Engine::agent_note`.
pub(crate) fn note(
    inner: &Inner,
    session: AgentSessionId,
    tool: Text,
    details: Vec<String>,
    outcome: AgentOutcome,
) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    let open = open_session(&mut state, session)?;
    let kept = u32::try_from(open.lines.len()).map_err(|_| CommandError::Internal)?;
    let number = open.dropped.saturating_add(kept).saturating_add(1);
    let details = details.into_iter().map(agent_text).collect();
    let line = AgentLine { number, tool, details, outcome };
    open.lines.push_back(line.clone());
    if open.lines.len() > AGENT_LINES {
        open.lines.pop_front();
        open.dropped = open.dropped.saturating_add(1);
    }
    state.queue(Event::AgentCommand { line });
    drop(state);
    inner.send_events();
    Ok(())
}

/// The open session when it is `session`; `NoAgent` otherwise.
fn open_session(state: &mut State, session: AgentSessionId) -> Result<&mut Session, CommandError> {
    state.agent.session.as_mut().filter(|open| open.id == session).ok_or(CommandError::NoAgent)
}

/// See `Engine::agent_may`.
pub(crate) fn may(inner: &Inner, id: QuestionId, answer: AnswerKey, place: AgentPlace) -> Result<bool, CommandError> {
    let state = inner.state.lock()?;
    let Some((_, question, asker)) = state.questions.shown().filter(|(shown, ..)| *shown == id) else {
        return Err(CommandError::UnknownQuestion { question: id });
    };
    Ok(agent_may_answer(question, asker.asked_by(), answer, place))
}

/// An answer of the agent to keep for the report once the queue accepts it: the operation, the title, the label.
pub(crate) type KeptAnswer = (OperationId, Text, Text);

/// Whether `by` may give `answer` to the question `id`, before anything changes. The user always may; an agent:
/// `NoAgent` for a session not open, `UnknownQuestion` for a question not shown, `NeedsTheUser` when
/// `agent_may_answer` refuses. For an agent's answer to an operation's question, what the report is to say of it.
pub(crate) fn check_answer(
    state: &mut State,
    by: Answerer,
    id: QuestionId,
    answer: AnswerKey,
) -> Result<Option<KeptAnswer>, CommandError> {
    let Answerer::Agent { session } = by else {
        return Ok(None);
    };
    let place = open_session(state, session)?.place;
    let Some((shown, question, asker)) = state.questions.shown().filter(|(shown, ..)| *shown == id) else {
        return Err(CommandError::UnknownQuestion { question: id });
    };
    if !agent_may_answer(question, asker.asked_by(), answer, place) {
        return Err(CommandError::NeedsTheUser { question: id });
    }
    let Asker::Operation(operation) = asker else {
        return Ok(None);
    };
    let label = question.answers().iter().find(|offered| offered.key == answer).map(|offered| offered.label.clone());
    Ok(label.map(|label| (*operation, question.view(shown).title, label)))
}

/// Adds to the report of the operation `id` a line for each of the agent's answers to its questions, in order.
pub(crate) fn report_answers(state: &mut State, id: OperationId, outcome: &mut OperationOutcome) {
    let (mine, others): (Vec<KeptAnswer>, Vec<KeptAnswer>) =
        std::mem::take(&mut state.agent.answered).into_iter().partition(|(of, ..)| *of == id);
    state.agent.answered = others;
    let report = match outcome {
        OperationOutcome::Done { report }
        | OperationOutcome::Cancelled { report }
        | OperationOutcome::Failed { report, .. } => report,
        OperationOutcome::Refused { .. } => return,
    };
    report.lines.extend(mine.into_iter().map(|(_, title, label)| {
        ReportLine {
            kind: LineKind::Note,
            text: core_text(REPORT_ANSWERED_BY_AGENT)
                .with("question", TextArg::List(vec![title]))
                .with("answer", TextArg::List(vec![label])),
        }
    }));
}
