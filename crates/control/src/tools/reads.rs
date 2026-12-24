//! The reads: the window, the last report, the session's own list, the debug journal and the commands, in the window's
//! words.

#[cfg(test)]
mod tests;

use commander_core::{
    AgentOutcome, ByteSize, CommandError, Event, FieldView, FieldViewKind, JournalRead, KeyChord, KeyCommand,
    KeyContext, OperationOutcome, OperationView, PanelId, PanelView, PickerView, QuestionBody, QuestionView, Refusal,
    Snapshot, Text, Timestamp, ViewerBody, ViewerView, ZoneView, core_commands,
};
use commander_engine::Engine;
use serde::Serialize;
use serde_json::{Value, json};

use super::NOT_EXPOSED;
use crate::player::plays;
use crate::session::Session;
use crate::words::{
    AgentRead, AnswerRead, CommandRead, CommandsRead, CountRead, CursorRead, FavouriteRead, FieldRead, FilterRead,
    LineRead, LogLineRead, LogRead, OperationRead, OptionRead, OutcomeRead, PanelRead, PanelsRead, PickerItemRead,
    PickerRead, ProblemRead, QuestionRead, ReportRead, RowRead, RowsRead, SpaceRead, ViewerRead, WindowRead, Words,
    ZoneRead,
};

/// The rows `read_window` reads unless `count` is given.
pub(super) const ROWS: u32 = 100;

/// The lines `read_trace` reads unless `limit` is given.
pub(super) const TRACE_LINES: u32 = 200;

/// What a read answers, or the engine's refusal.
type Read = Result<Value, Refusal>;

/// `read_window`: both panels, or only `panel`, their rows from `first`.
pub(super) fn window(session: &Session<'_>, panel: Option<PanelId>, first: u32, count: u32) -> Read {
    let engine = session.engine();
    let snapshot = engine.peek().map_err(refused)?;
    let words = Words::of(engine).map_err(refused)?;
    let panel_read = |which: PanelId| -> Result<Option<PanelRead>, Refusal> {
        if panel.is_some_and(|panel| panel != which) {
            return Ok(None);
        }
        let view = if which == PanelId::Left { &snapshot.left } else { &snapshot.right };
        panel_of(session, &snapshot, &words, which, view, first, count).map(Some).map_err(refused)
    };
    let question = match &snapshot.question {
        Some(question) => Some(question_of(session, &words, question)?),
        None => None,
    };
    to_value(&WindowRead {
        active: snapshot.active,
        panels: PanelsRead { left: panel_read(PanelId::Left)?, right: panel_read(PanelId::Right)? },
        zones: snapshot.zones.iter().map(|zone| zone_of(&words, zone)).collect(),
        favourites: snapshot
            .favourites
            .tabs
            .iter()
            .map(|tab| FavouriteRead { name: tab.name.clone(), kind: tab.kind, available: tab.available })
            .collect(),
        question,
        picker: snapshot.picker.as_ref().map(|picker| picker_of(&words, picker)),
        viewer: snapshot.viewer.as_ref().map(|viewer| viewer_of(&words, viewer)),
        quick_view: snapshot.quick_view.as_ref().map(|viewer| viewer_of(&words, viewer)),
        operation: snapshot.operation.as_ref().map(|operation| operation_of(&words, operation)),
        agent: snapshot.agent.as_ref().map(|agent| AgentRead { session: agent.session, place: agent.place }),
        linked: snapshot.linked,
    })
}

/// The open picker in the window's words: its title and its items' labels as `pick` is given them.
fn picker_of(words: &Words, picker: &PickerView) -> PickerRead {
    PickerRead {
        kind: picker.kind,
        panel: picker.panel,
        title: words.text(&picker.title),
        group: picker.group.clone(),
        typed: picker.typed.clone(),
        items: picker
            .items
            .iter()
            .map(|item| PickerItemRead {
                label: words.text(&item.label),
                detail: item.detail.clone(),
                letter: item.letter,
                state: item.state,
                kind: item.kind,
                current: item.current,
            })
            .collect(),
    }
}

/// A viewer without what is in its file: of a body nothing is taken but why it failed. Every kind of body is named, so
/// that a new one is decided here.
fn viewer_of(words: &Words, view: &ViewerView) -> ViewerRead {
    let failed = match &view.body {
        ViewerBody::Failed { reason } => Some(words.text(reason)),
        ViewerBody::Opening
        | ViewerBody::Info { .. }
        | ViewerBody::Image { .. }
        | ViewerBody::Text(_)
        | ViewerBody::Hex(_)
        | ViewerBody::Table(_)
        | ViewerBody::Tree(_)
        | ViewerBody::Markdown { .. }
        | ViewerBody::Html { .. } => None,
    };
    ViewerRead {
        name: view.name.clone(),
        mode: view.mode,
        modes: view.modes.clone(),
        notes: view.notes.iter().map(|note| words.text(note)).collect(),
        failed,
        at: view.browse.map(|browse| browse.at),
        of: view.browse.map(|browse| browse.of),
    }
}

/// The question the window shows now, as `read_window` gives it; `None` when none is shown.
pub(super) fn shown_question(session: &Session<'_>) -> Result<Option<Value>, Refusal> {
    let engine = session.engine();
    let Some(question) = engine.peek().map_err(refused)?.question else { return Ok(None) };
    let words = Words::of(engine).map_err(refused)?;
    to_value(&question_of(session, &words, &question)?).map(Some)
}

fn panel_of(
    session: &Session<'_>,
    snapshot: &Snapshot,
    words: &Words,
    panel: PanelId,
    view: &PanelView,
    first: u32,
    count: u32,
) -> Result<PanelRead, CommandError> {
    let engine = session.engine();
    let window = engine.rows(panel, first, count)?;
    let entries = (window.first..)
        .zip(window.entries)
        .map(|(row, entry)| RowRead {
            name: entry.name,
            row,
            kind: entry.kind,
            size: entry.size.sort_bytes().map(ByteSize::get),
            modified: entry.modified.map(Timestamp::secs),
            selected: entry.selected,
            hidden: entry.hidden,
        })
        .collect();
    let cursor = match view.cursor {
        Some(at) => engine
            .rows(panel, at.index, 1)?
            .entries
            .into_iter()
            .next()
            .map(|entry| CursorRead { name: entry.name, row: at.index }),
        None => None,
    };
    let zone = snapshot.zones.iter().find(|zone| zone.id == view.zone).map(|zone| zone.name.clone());
    Ok(PanelRead {
        zone: zone.unwrap_or_default(),
        folder: view.folder.segments.clone(),
        rows: RowsRead { first: window.first, total: view.total, entries },
        cursor,
        selected: view.selected,
        status: words.text(&view.status),
        notice: session.notices().of_panel(panel).map(|reason| words.text(reason)),
        stale: view.stale,
        filter: FilterRead {
            quick: view.filter.quick.clone(),
            mask: view.filter.mask.clone(),
            left_out: view.filter.left_out,
        },
    })
}

fn zone_of(words: &Words, zone: &ZoneView) -> ZoneRead {
    ZoneRead {
        name: zone.name.clone(),
        kind: zone.kind,
        space: zone.space.map(|space| SpaceRead { free: space.free.get(), total: space.total.get() }),
        notice: zone.notice.as_ref().map(|notice| words.text(notice)),
        read_only: zone.volume.as_ref().is_some_and(|volume| volume.read_only),
        mounted: zone.volume.as_ref().is_none_or(|volume| volume.mounted),
    }
}

/// The question shown, without the address of a question about one: it is the content of a file. Each answer with
/// whether the agent may give it (`Engine::agent_may`; a question gone since the snapshot is one the agent may not
/// answer).
fn question_of(session: &Session<'_>, words: &Words, question: &QuestionView) -> Result<QuestionRead, Refusal> {
    let engine = session.engine();
    let answers = question
        .answers
        .iter()
        .map(|answer| AnswerRead {
            key: answer.key,
            label: words.text(&answer.label),
            agent_may: engine.agent_may(question.id, answer.key, session.place()).unwrap_or(false),
        })
        .collect();
    let has_words = !matches!(question.body, QuestionBody::Address { .. });
    let told = |text: &Option<Text>| text.as_ref().filter(|_| has_words).map(|text| words.text(text));
    Ok(QuestionRead {
        id: question.id,
        title: words.text(&question.title),
        message: told(&question.message),
        danger: told(&question.danger),
        body: words.value(serde_json::to_value(&question.body).map_err(|_| refused(CommandError::Internal))?),
        answers,
        for_all: question.for_all.as_ref().map(|for_all| words.text(&for_all.label)),
        fields: question.fields.iter().map(|field| field_of(words, field)).collect(),
        problems: question
            .problems
            .iter()
            .map(|problem| ProblemRead { field: problem.field.clone(), text: words.text(&problem.text) })
            .collect(),
    })
}

fn field_of(words: &Words, field: &FieldView) -> FieldRead {
    let (kind, value, options) = match &field.kind {
        FieldViewKind::Text { value, .. } => ("text", json!(value), None),
        FieldViewKind::Choice { options, selected } => {
            let options = options
                .iter()
                .map(|option| OptionRead { value: option.value.clone(), label: words.text(&option.label) })
                .collect();
            ("choice", json!(selected), Some(options))
        }
        FieldViewKind::Secret => ("secret", Value::Null, None),
        FieldViewKind::Check { on } => ("check", json!(on), None),
    };
    FieldRead { id: field.id.clone(), kind, label: words.text(&field.label), value, options }
}

fn operation_of(words: &Words, operation: &OperationView) -> OperationRead {
    let progress = operation.progress.as_ref();
    OperationRead {
        id: operation.id,
        title: words.text(&operation.title),
        phase: progress.map(|progress| progress.phase),
        items: CountRead {
            done: progress.map_or(0, |progress| progress.items_done),
            total: progress.and_then(|progress| progress.items_total),
        },
        bytes: CountRead {
            done: progress.map_or(0, |progress| progress.bytes_done.get()),
            total: progress.and_then(|progress| progress.bytes_total.map(ByteSize::get)),
        },
    }
}

/// `read_report`: the last operation's end the session saw, or `{ "none": true }`.
pub(super) fn report(session: &Session<'_>) -> Read {
    let Some(Event::OperationFinished { operation, outcome, summary, .. }) = session.player_ref().last_report() else {
        return Ok(json!({ "none": true }));
    };
    let words = Words::of(session.engine()).map_err(refused)?;
    let (name, report, reason) = match outcome {
        OperationOutcome::Done { report } => ("done", Some(report), None),
        OperationOutcome::Cancelled { report } => ("cancelled", Some(report), None),
        OperationOutcome::Failed { reason, report } => ("failed", Some(report), Some(reason)),
        OperationOutcome::Refused { reason } => ("refused", None, Some(reason)),
    };
    let lines = report.map_or_else(Vec::new, |report| {
        report.lines.iter().map(|line| LineRead { kind: line.kind, text: words.text(&line.text) }).collect()
    });
    to_value(&ReportRead {
        operation: *operation,
        outcome: name,
        summary: words.text(summary),
        lines,
        reason: reason.map(|reason| words.text(reason)),
    })
}

/// `read_log`: the session's lines numbered `from` and after.
pub(super) fn log(engine: &Engine, from: u32) -> Read {
    let snapshot = engine.peek().map_err(refused)?;
    let words = Words::of(engine).map_err(refused)?;
    let Some(agent) = snapshot.agent else { return to_value(&LogRead { lines: Vec::new(), dropped: 0 }) };
    let lines = agent
        .lines
        .iter()
        .filter(|line| line.number >= from)
        .map(|line| LogLineRead {
            number: line.number,
            tool: words.text(&line.tool),
            details: line.details.clone(),
            outcome: match &line.outcome {
                AgentOutcome::Done => OutcomeRead::Done,
                AgentOutcome::Refused { reason } => OutcomeRead::Refused { reason: words.text(reason) },
                AgentOutcome::Running => OutcomeRead::Running,
                AgentOutcome::NotReached => OutcomeRead::NotReached,
            },
        })
        .collect();
    to_value(&LogRead { lines, dropped: agent.dropped })
}

/// `read_trace`: a page of the debug journal, read on or off; the agent never turns it on.
pub(super) fn trace(engine: &Engine, read: JournalRead) -> Read {
    to_value(&engine.journal(read).map_err(refused)?)
}

/// `list_commands`: the palette's lines for `query`, in its order, then the viewer's commands, keeping what
/// `run_command` runs.
pub(super) fn commands(engine: &Engine, query: &str) -> Read {
    let words = Words::of(engine).map_err(refused)?;
    let core = core_commands();
    let mut found = engine.find_commands(query).map_err(refused)?;
    // The viewer's commands are in no palette; `run_command` runs them all the same.
    found.extend(engine.find_commands_in(KeyContext::Viewer, query).map_err(refused)?);
    let commands = found
        .into_iter()
        .filter_map(|entry| {
            let id = match &entry.command {
                KeyCommand::RunAction { action } => String::from(action.clone()),
                KeyCommand::RunUserCommand { .. } => return None,
                command => {
                    let id = core.iter().find(|core| &core.command == command)?.id;
                    // The one command that does not `play` an agent runs: `run_command` plays it on the panel's zone.
                    let runs = *command == KeyCommand::EjectZone || (plays(command) && !NOT_EXPOSED.contains(&id));
                    if !runs {
                        return None;
                    }
                    id.to_owned()
                }
            };
            Some(CommandRead {
                id,
                title: words.text(&entry.title),
                keys: entry.chord.iter().map(KeyChord::label).collect(),
                menu: entry.place.iter().map(|place| words.text(place)).collect(),
                enabled: entry.enabled,
            })
        })
        .collect();
    to_value(&CommandsRead { commands })
}

#[expect(clippy::needless_pass_by_value, reason = "it is `map_err`'s function, which takes the error")]
fn refused(error: CommandError) -> Refusal {
    error.refusal()
}

fn to_value(read: &impl Serialize) -> Read {
    serde_json::to_value(read).map_err(|_| refused(CommandError::Internal))
}
