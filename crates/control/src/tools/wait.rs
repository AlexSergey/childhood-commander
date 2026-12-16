//! `wait_until`: a wait on the player for what the agent names, at most its limit, then the barrier. It changes
//! nothing.

use std::time::Duration;

use commander_core::{AgentOutcome, CommandError, PanelId};
use serde_json::json;

use super::Answered;
use super::refused::{ToolRefusal, of_play};
use crate::player::{Until, Witness};
use crate::session::Session;

/// How long a wait lasts unless the agent says.
const LIMIT_MS: u32 = 10_000;

/// `wait_until`: `{ reached }`, its outcome `Done` or `NotReached`. `panel` is given with `panel-listed` (the
/// protocol checks it).
pub(super) fn wait_until(
    session: &mut Session<'_>,
    what: &str,
    panel: Option<PanelId>,
    limit_ms: Option<u32>,
    witness: &mut dyn Witness,
) -> Answered {
    let until = match (what, panel) {
        ("operation-ended", _) => Until::OperationEnded,
        ("question-asked", _) => Until::QuestionAsked,
        ("panel-listed", Some(panel)) => Until::PanelListed { panel },
        ("zones-changed", _) => Until::ZonesChanged,
        // The schema and the protocol's rule allow no other.
        _ => return Err(ToolRefusal::of_error(&CommandError::Internal)),
    };
    let limit = Duration::from_millis(u64::from(limit_ms.unwrap_or(LIMIT_MS)));
    let reached = session.wait(until, limit, witness).map_err(|error| of_play(&error))?;
    let outcome = if reached { AgentOutcome::Done } else { AgentOutcome::NotReached };
    Ok((json!({ "reached": reached }), outcome))
}
