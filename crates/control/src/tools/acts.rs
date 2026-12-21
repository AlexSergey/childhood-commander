//! The acts on the panels and the places, each played as a person would and closed by its end and the barrier, so a
//! read after it sees its effect. A name is looked up in the panel's listing before the engine is asked anything.

use commander_core::{ActionId, AgentOutcome, Event, KeyCommand, OperationId, PanelId, ZoneAct, core_commands};
use serde_json::{Value, json};

use super::refused::{self, ToolRefusal, of_play};
use super::{Answered, NOT_EXPOSED, reads};
use crate::player::{Call, PlayError, Played, Witness, plays};
use crate::session::Session;

/// `run_command`: a module's action (an id with a dot, one the window lists), the eject on the panel's zone, or a
/// core command that calls the core. The ids an agent never runs are refused before any lookup; an id nothing lists
/// is refused `unknown-command` before the engine is asked.
pub(super) fn run_command(session: &mut Session<'_>, panel: PanelId, id: &str, witness: &mut dyn Witness) -> Answered {
    if NOT_EXPOSED.contains(&id) {
        return Err(refused::not_exposed());
    }
    if id.contains('.') {
        let action = ActionId::parse(id).map_err(|_| refused::unknown_command(id))?;
        let snapshot = session.engine().peek().map_err(|error| ToolRefusal::of_error(&error))?;
        if !snapshot.actions.iter().any(|listed| listed.id == action) {
            return Err(refused::unknown_command(id));
        }
        return play(session, Call::Command { panel, command: &KeyCommand::RunAction { action } }, witness);
    }
    let core = core_commands().into_iter().find(|core| core.id == id).ok_or_else(|| refused::unknown_command(id))?;
    if core.command == KeyCommand::EjectZone {
        let snapshot = session.engine().peek().map_err(|error| ToolRefusal::of_error(&error))?;
        let zone = if panel == PanelId::Left { snapshot.left.zone } else { snapshot.right.zone };
        return play(session, Call::ZoneAct { zone, act: ZoneAct::Eject }, witness);
    }
    if !plays(&core.command) {
        return Err(refused::not_exposed());
    }
    play(session, Call::Command { panel, command: &core.command }, witness)
}

/// `open_zone`: the place whose tab shows `name`.
pub(super) fn open_zone(session: &mut Session<'_>, panel: PanelId, name: &str, witness: &mut dyn Witness) -> Answered {
    let zone = session.player_ref().zone(name).map_err(|error| of_play(&error))?;
    play(session, Call::OpenZone { panel, zone }, witness)
}

/// `open`: the folder `name` (at `row`).
pub(super) fn open(
    session: &mut Session<'_>,
    panel: PanelId,
    name: &str,
    row: Option<u32>,
    witness: &mut dyn Witness,
) -> Answered {
    let entry = session.player_ref().entry(panel, name, row).map_err(|error| of_play(&error))?;
    play(session, Call::Open { panel, entry }, witness)
}

/// `put_cursor`: on the entry `name` (at `row`).
pub(super) fn put_cursor(
    session: &mut Session<'_>,
    panel: PanelId,
    name: &str,
    row: Option<u32>,
    witness: &mut dyn Witness,
) -> Answered {
    let entry = session.player_ref().entry(panel, name, row).map_err(|error| of_play(&error))?;
    play(session, Call::Cursor { panel, entry }, witness)
}

/// `select`: every name looked up first, none toggled when one is refused; then each toggled in order, as a click
/// does; a refusal stops there.
pub(super) fn select(
    session: &mut Session<'_>,
    panel: PanelId,
    names: &[(String, Option<u32>)],
    witness: &mut dyn Witness,
) -> Answered {
    let entries = names
        .iter()
        .map(|(name, row)| session.player_ref().entry(panel, name, *row))
        .collect::<Result<Vec<_>, PlayError>>()
        .map_err(|error| of_play(&error))?;
    let before = last_operation(session);
    let mut played = Played::Done;
    for entry in entries {
        played = session.play(Call::Toggle { panel, entry }, witness).map_err(|error| of_play(&error))?;
        if matches!(played, Played::Refused(_)) {
            break;
        }
    }
    acted(session, played, before)
}

/// `pick`: the item `label` of the open picker, for the other panel when `other`.
pub(super) fn pick(session: &mut Session<'_>, label: &str, other: bool, witness: &mut dyn Witness) -> Answered {
    let call = session.player_ref().pick_call(label, other).map_err(|error| of_play(&error))?;
    play(session, call, witness)
}

/// `filter`: the panel's quick filter set to `text`; an empty one clears it.
pub(super) fn filter(session: &mut Session<'_>, panel: PanelId, text: &str, witness: &mut dyn Witness) -> Answered {
    play(session, Call::Filter { panel, text }, witness)
}

/// `cancel_operation`: the running operation, if one runs.
pub(super) fn cancel_operation(session: &mut Session<'_>, witness: &mut dyn Witness) -> Answered {
    let snapshot = session.engine().peek().map_err(|error| ToolRefusal::of_error(&error))?;
    let operation = snapshot.operation.ok_or_else(refused::no_operation)?.id;
    play(session, Call::Cancel { operation }, witness)
}

/// Plays `call` and answers with the acted result.
pub(super) fn play(session: &mut Session<'_>, call: Call<'_>, witness: &mut dyn Witness) -> Answered {
    let before = last_operation(session);
    let played = session.play(call, witness).map_err(|error| of_play(&error))?;
    acted(session, played, before)
}

/// The acted result: `done` or `running`, the question shown after it, and the report of an operation that ended
/// during it (the last one seen is another than `before`).
fn acted(session: &Session<'_>, played: Played, before: Option<OperationId>) -> Answered {
    let (word, outcome) = match played {
        Played::Done => ("done", AgentOutcome::Done),
        Played::Running => ("running", AgentOutcome::Running),
        Played::Refused(refusal) => return Err(ToolRefusal::of_refusal(refusal)),
    };
    let mut result = json!({ "outcome": word });
    if let Some(question) = reads::shown_question(session).map_err(ToolRefusal::of_refusal)? {
        result["question"] = question;
    }
    if last_operation(session) != before {
        result["report"] = reads::report(session).map_err(ToolRefusal::of_refusal)?;
    }
    Ok((result, outcome))
}

/// The operation of the last `OperationFinished` the session saw.
fn last_operation(session: &Session<'_>) -> Option<OperationId> {
    match session.player_ref().last_report() {
        Some(Event::OperationFinished { operation, .. }) => Some(*operation),
        _ => None,
    }
}

/// The names of `select`: each a string, or `{ name, row }`; the schema allows no other.
pub(super) fn names(value: Option<&Value>) -> Vec<(String, Option<u32>)> {
    let Some(Value::Array(names)) = value else { return Vec::new() };
    names
        .iter()
        .filter_map(|name| match name {
            Value::String(name) => Some((name.clone(), None)),
            Value::Object(given) => {
                let row = given.get("row").and_then(Value::as_u64).and_then(|row| u32::try_from(row).ok());
                Some((given.get("name")?.as_str()?.to_owned(), row))
            }
            _ => None,
        })
        .collect()
}
