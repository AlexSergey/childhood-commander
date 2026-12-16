//! A `Trace` and a `Journal` in memory, for the tests of what writes the journal.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use commander_core::{
    Journal, JournalError, JournalPage, JournalRead, OperationKind, Trace, TraceEnd, TraceRun, TraceStep,
};

/// A `Trace` and a `Journal` in memory: on or off, every step kept with its run.
#[derive(Debug, Default)]
pub struct RecordingTrace {
    on: AtomicBool,
    /// When given, `set_on(true)` answers `Unreadable` with it and the trace stays off.
    refused: Option<String>,
    kept: Mutex<Kept>,
}

#[derive(Debug, Default)]
struct Kept {
    runs: Vec<(TraceRun, OperationKind, u64, Option<TraceEnd>)>,
    steps: Vec<(TraceRun, TraceStep)>,
}

impl RecordingTrace {
    /// The trace, on or off.
    pub fn new(on: bool) -> RecordingTrace {
        RecordingTrace { on: AtomicBool::new(on), refused: None, kept: Mutex::default() }
    }

    /// The same, whose `set_on(true)` answers `JournalError::Unreadable { detail }` and stays off.
    #[must_use]
    pub fn refusing(self, detail: &str) -> RecordingTrace {
        RecordingTrace { refused: Some(detail.to_owned()), ..self }
    }

    /// Every step kept, in order, with its run.
    pub fn steps(&self) -> Vec<(TraceRun, TraceStep)> {
        self.kept().steps.clone()
    }

    /// Every run begun: its kind, its items and its end, once ended.
    pub fn runs(&self) -> Vec<(TraceRun, OperationKind, u64, Option<TraceEnd>)> {
        self.kept().runs.clone()
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Kept {
    /// The run, when it was begun and is not ended.
    fn open(&mut self, run: TraceRun) -> Option<&mut Option<TraceEnd>> {
        self.runs.iter_mut().find(|(begun, ..)| *begun == run).map(|(.., end)| end).filter(|end| end.is_none())
    }
}

impl Trace for RecordingTrace {
    fn begin(&self, kind: OperationKind, items: u64) -> Option<TraceRun> {
        if !self.is_on() {
            return None;
        }
        let mut kept = self.kept();
        let run = TraceRun::new(kept.runs.len() as u64 + 1);
        kept.runs.push((run, kind, items, None));
        Some(run)
    }

    fn step(&self, run: TraceRun, step: TraceStep) {
        let mut kept = self.kept();
        if self.is_on() && kept.open(run).is_some() {
            kept.steps.push((run, step));
        }
    }

    fn end(&self, run: TraceRun, end: TraceEnd) {
        if self.is_on()
            && let Some(open) = self.kept().open(run)
        {
            *open = Some(end);
        }
    }
}

impl Journal for RecordingTrace {
    fn set_on(&self, on: bool) -> Result<(), JournalError> {
        if on && let Some(detail) = &self.refused {
            return Err(JournalError::Unreadable { detail: detail.clone() });
        }
        self.on.store(on, Ordering::SeqCst);
        Ok(())
    }

    fn is_on(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }

    /// The steps of the run as `serde_json` lines, from `from`, at most `limit`.
    fn read(&self, read: JournalRead) -> Result<JournalPage, JournalError> {
        let kept = self.kept();
        let runs: Vec<u64> = kept.runs.iter().map(|(run, ..)| run.get()).collect();
        let run = match read.run {
            Some(run) if !runs.contains(&run) => return Err(JournalError::NoRun { run }),
            Some(run) => run,
            None => match runs.last() {
                Some(newest) => *newest,
                None => return Ok(JournalPage { on: self.is_on(), ..JournalPage::default() }),
            },
        };
        let all: Vec<String> = kept
            .steps
            .iter()
            .filter(|(of, _)| of.get() == run)
            .map(|(_, step)| {
                serde_json::to_string(step).map_err(|error| JournalError::Unreadable { detail: error.to_string() })
            })
            .collect::<Result<_, _>>()?;
        let first = usize::try_from(read.from.max(1) - 1).unwrap_or(usize::MAX);
        let lines: Vec<String> = all.iter().skip(first).take(read.limit.max(1) as usize).cloned().collect();
        let last = first + lines.len();
        let next = (last < all.len()).then_some(last as u64 + 1);
        Ok(JournalPage { on: self.is_on(), runs, run: Some(run), lines, next })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use commander_core::{
        Journal, JournalError, JournalRead, OperationKind, Trace, TraceAct, TraceEnd, TraceResult, TraceRun, TraceStep,
    };

    use super::RecordingTrace;

    fn step() -> TraceStep {
        TraceStep::new(TraceAct::Look("same"), vec![PathBuf::from("/s/a.txt")], TraceResult::Same { same: true })
    }

    mod negative {
        use super::*;

        #[test]
        fn nothing_is_recorded_while_off() {
            let trace = RecordingTrace::new(false);

            assert_eq!(trace.begin(OperationKind::Copy, 1), None);
            trace.step(TraceRun::new(1), step());
            trace.end(TraceRun::new(1), TraceEnd::Done);

            assert_eq!(trace.steps(), Vec::new());
            assert_eq!(trace.runs(), Vec::new());
            assert!(!trace.is_on());
        }

        #[test]
        fn a_refusing_trace_stays_off() {
            let trace = RecordingTrace::new(false).refusing("permission-denied");

            assert_eq!(trace.set_on(true), Err(JournalError::Unreadable { detail: "permission-denied".to_owned() }));
            assert!(!trace.is_on());
            assert_eq!(trace.set_on(false), Ok(()));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn each_step_is_kept_with_its_run() {
            let trace = RecordingTrace::new(true);
            let first = trace.begin(OperationKind::Copy, 2).unwrap();
            let second = trace.begin(OperationKind::Trash, 1).unwrap();
            trace.step(first, step());
            trace.step(second, step());
            trace.end(first, TraceEnd::Done);

            assert_eq!((first, second), (TraceRun::new(1), TraceRun::new(2)));
            assert_eq!(trace.steps(), vec![(first, step()), (second, step())]);
            assert_eq!(
                trace.runs(),
                vec![(first, OperationKind::Copy, 2, Some(TraceEnd::Done)), (second, OperationKind::Trash, 1, None)]
            );
            let page = trace.read(JournalRead { run: Some(1), from: 0, limit: 500 }).unwrap();
            assert_eq!((page.on, page.runs, page.run, page.next), (true, vec![1, 2], Some(1), None));
            assert_eq!(page.lines, vec![serde_json::to_string(&step()).unwrap()]);
        }
    }
}
