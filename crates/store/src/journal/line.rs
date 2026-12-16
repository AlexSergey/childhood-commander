//! A line of the journal: one JSON object, `n` counting from 1 in the file, never a time.

use commander_core::{OperationKind, TraceEnd, TraceRun, TraceStep};
use serde::Serialize;

#[derive(Serialize)]
struct Line<'a> {
    n: u64,
    #[serde(flatten)]
    body: &'a Body<'a>,
}

/// What a line says.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(super) enum Body<'a> {
    Begin { run: TraceRun, operation: OperationKind, items: u64 },
    Step(&'a TraceStep),
    End { outcome: TraceEnd },
    Cut,
}

/// Line `n` with its `\n`.
pub(super) fn encode(n: u64, body: &Body<'_>) -> serde_json::Result<Vec<u8>> {
    let mut line = serde_json::to_vec(&Line { n, body })?;
    line.push(b'\n');
    Ok(line)
}
