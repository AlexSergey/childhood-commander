//! What a test makes go wrong in a zone in memory, and at which call.

use std::collections::BTreeMap;
use std::path::PathBuf;

use commander_core::ZoneError;

use super::{LeftBehind, MemoryNode, ZoneCallKind};

pub(super) type Watcher = Box<dyn Fn() + Send + Sync>;

/// What happens right before a call, with no lock held.
pub(super) enum Before {
    Adds(PathBuf, MemoryNode),
    Runs(Watcher),
}

/// What becomes of a call.
#[derive(Debug)]
pub(super) enum Fault {
    LosesTheAnswer,
    Unplugs,
    Refuses(ZoneError),
    ChangesTheListAlone,
    ChangesTheListAloneAndEmptiesIt,
    ChangesTheDiskAlone,
    IsWrittenOver(MemoryNode),
}

/// How a rename or a move is done.
pub(super) enum Goes {
    Whole,
    InTheListAlone,
    /// And a folder lists nothing any more.
    InTheListAloneEmptied,
    OnTheDiskAlone,
    /// Done, and the file has these bytes before the answer.
    ThenWrittenOver(MemoryNode),
}

/// Where a write stops.
#[derive(Debug)]
pub(super) struct Stop {
    pub(super) bytes: u64,
    pub(super) error: ZoneError,
    pub(super) left: LeftBehind,
}

/// What waits for its call. A number is that of the call among those of its kind, from 1.
#[derive(Default)]
pub(super) struct Cues {
    came: BTreeMap<ZoneCallKind, usize>,
    before: Vec<(ZoneCallKind, usize, Before)>,
    faults: Vec<(ZoneCallKind, usize, Fault)>,
    /// Each waits for the next call of its kind that nothing else happens to.
    refusals: Vec<(ZoneCallKind, ZoneError)>,
    /// Each waits for so many writes to begin, from 1, once those before it happened.
    stops: Vec<(usize, Stop)>,
    /// What came and changed nothing, and what can not be, in words.
    unkept: Vec<String>,
}

/// The first of `cues` that `matches`, taken out.
fn take<T>(cues: &mut Vec<T>, matches: impl Fn(&T) -> bool) -> Option<T> {
    let at = cues.iter().position(matches)?;
    Some(cues.remove(at))
}

impl Cues {
    pub(super) fn before(&mut self, kind: ZoneCallKind, nth: usize, what: Before) {
        self.before.push((kind, nth, what));
    }

    pub(super) fn fault(&mut self, kind: ZoneCallKind, nth: usize, fault: Fault) {
        self.faults.push((kind, nth, fault));
    }

    pub(super) fn refuse(&mut self, kind: ZoneCallKind, error: ZoneError) {
        self.refusals.push((kind, error));
    }

    pub(super) fn stop(&mut self, nth: usize, stop: Stop) {
        self.stops.push((nth, stop));
    }

    /// A call of `kind` came: its number, and what happens right before it, in the order the test asked for it.
    pub(super) fn arrive(&mut self, kind: ZoneCallKind) -> (usize, Vec<Before>) {
        let came = self.came.entry(kind).or_default();
        *came += 1;
        let nth = *came;
        let (due, waiting) =
            std::mem::take(&mut self.before).into_iter().partition(|(of, at, _)| *of == kind && *at == nth);
        self.before = waiting;
        (nth, Vec::into_iter(due).map(|(_, _, what)| what).collect())
    }

    /// The fault of call number `nth` of `kind`; a second one for the same call never happens, and is told at the end.
    pub(super) fn due(&mut self, kind: ZoneCallKind, nth: usize) -> Option<Fault> {
        take(&mut self.faults, |(of, at, _)| *of == kind && *at == nth).map(|(_, _, fault)| fault)
    }

    pub(super) fn refusal(&mut self, kind: ZoneCallKind) -> Option<ZoneError> {
        take(&mut self.refusals, |(of, _)| *of == kind).map(|(_, error)| error)
    }

    pub(super) fn stop_due(&mut self) -> Option<Stop> {
        let (waits, _) = self.stops.first_mut()?;
        *waits -= 1;
        if *waits > 0 { None } else { Some(self.stops.remove(0).1) }
    }

    pub(super) fn unkept(&mut self, words: String) {
        self.unkept.push(words);
    }

    /// Every cue that still waits, and what happened to no effect.
    pub(super) fn unused(&self) -> Vec<String> {
        let before = self.before.iter().map(|(kind, nth, what)| match what {
            Before::Adds(path, _) => format!("adding {} waits for {kind:?} {nth}", path.display()),
            Before::Runs(_) => format!("watching waits for {kind:?} {nth}"),
        });
        let faults = self.faults.iter().map(|(kind, nth, fault)| format!("{fault:?} waits for {kind:?} {nth}"));
        let refusals = self.refusals.iter().map(|(kind, error)| format!("{error:?} waits for the next {kind:?}"));
        let stops = self.stops.iter().map(|(nth, stop)| format!("{stop:?} waits for write {nth}"));
        before.chain(faults).chain(refusals).chain(stops).chain(self.unkept.iter().cloned()).collect()
    }

    /// Nothing waits any more; the calls are counted on.
    pub(super) fn forget(&mut self) {
        let came = std::mem::take(&mut self.came);
        *self = Self { came, ..Self::default() };
    }
}
