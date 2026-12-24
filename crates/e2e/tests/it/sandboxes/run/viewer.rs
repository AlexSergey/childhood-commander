//! What a case expects of the viewers, waited for on the snapshot after its last step: their events are no line, as
//! how many come depends on how fast a file is read, and no step sleeps for the quick view's rest.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use commander_control::Player;
use commander_core::{ViewerBody, ViewerView};
use commander_engine::Engine;
use commander_sandbox::{Expect, Step, ViewerExpected};

use super::Recorder;
use crate::lines::kebab;

/// What the key of a viewer's note begins with.
const NOTE: &str = "core.viewer.note.";

/// The line a `command quick-view` step ends with: the command says nothing itself, and whether the quick view is on
/// does not depend on how fast its file is read.
pub(super) fn switched(step: &Step, engine: &Engine) -> Result<Option<String>, String> {
    if !matches!(step, Step::Command { command, .. } if command == "quick-view") {
        return Ok(None);
    }
    let on = engine.snapshot().map_err(|error| error.to_string())?.quick_view.is_some();
    Ok(Some(format!("    quick-view {}", if on { "on" } else { "off" })))
}

/// Receives events until each viewer is as `expect` says, at most `guard` for them all, then writes a line of what each
/// is; what it is instead, when it does not come.
pub(super) fn check(
    player: &mut Player<'_>,
    recorder: &mut Recorder<'_>,
    expect: &Expect,
    guard: Duration,
) -> Result<(), String> {
    let started = Instant::now();
    for (which, expected) in [("viewer", &expect.viewer), ("quick-view", &expect.quick_view)] {
        let Some(expected) = expected else { continue };
        loop {
            let snapshot = player.engine().snapshot().map_err(|error| error.to_string())?;
            let shown = if which == "viewer" { snapshot.viewer } else { snapshot.quick_view };
            if holds(expected, shown.as_ref()) {
                recorder.lines.push(format!("  {which} {}: ok", described(shown.as_ref())));
                break;
            }
            let wrong = || format!("expected the {which} {expected:?}, found {}", described(shown.as_ref()));
            let left = guard.checked_sub(started.elapsed()).filter(|left| !left.is_zero()).ok_or_else(wrong)?;
            player.next_within(left, recorder).map_err(|_| wrong())?;
        }
    }
    Ok(())
}

/// Whether `shown` is as `expected` says, its file looked at.
fn holds(expected: &ViewerExpected, shown: Option<&ViewerView>) -> bool {
    let Some(view) = shown else { return expected.closed == Some(true) };
    let is = |said: &Option<String>, found: &str| said.as_ref().is_none_or(|said| said == found);
    expected.closed.is_none()
        && view.body != ViewerBody::Opening
        && is(&expected.name, &view.name)
        && is(&expected.mode, &kebab(&view.mode))
        && expected.modes.as_ref().is_none_or(|modes| *modes == modes_of(view))
        && expected.notes.as_ref().is_none_or(|notes| *notes == notes_of(view))
        && expected.failed.as_ref().is_none_or(|failed| failed_of(view) == Some(failed))
        && expected.at.is_none_or(|at| view.browse.is_some_and(|browse| browse.at == at))
        && expected.of.is_none_or(|of| view.browse.is_some_and(|browse| browse.of == of))
}

fn modes_of(view: &ViewerView) -> Vec<String> {
    view.modes.iter().map(kebab).collect()
}

fn notes_of(view: &ViewerView) -> Vec<String> {
    let keys = view.notes.iter().map(|note| note.key().as_str());
    keys.map(|key| key.strip_prefix(NOTE).unwrap_or(key).to_owned()).collect()
}

fn failed_of(view: &ViewerView) -> Option<&str> {
    match &view.body {
        ViewerBody::Failed { reason } => Some(reason.key().as_str()),
        _ => None,
    }
}

/// `a.md mode=markdown modes=markdown,text,hex,info notes=none`, then ` failed=<key>` and ` at=2 of=3`; `closed` with
/// none shown. Nothing of a body but why it failed.
fn described(shown: Option<&ViewerView>) -> String {
    let Some(view) = shown else { return "closed".to_owned() };
    let notes = notes_of(view);
    let notes = if notes.is_empty() { "none".to_owned() } else { notes.join(",") };
    let mut words =
        format!("{} mode={} modes={} notes={notes}", view.name, kebab(&view.mode), modes_of(view).join(","));
    if let Some(failed) = failed_of(view) {
        let _ = write!(words, " failed={failed}");
    }
    if let Some(browse) = view.browse {
        let _ = write!(words, " at={} of={}", browse.at, browse.of);
    }
    words
}
