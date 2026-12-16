//! The debug journal of the operations: its writer, its switch and its reader. Pure: no IO, no clock.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Serialize, Serializer};

use crate::{OperationError, OperationKind, OperationReport};

/// The journal's writer. `begin` is `None` when it is off: nothing of that run is ever written.
pub trait Trace: Send + Sync {
    /// A run of `kind` on `items` items begins; `None` when the journal is off or cannot take it.
    fn begin(&self, kind: OperationKind, items: u64) -> Option<TraceRun>;
    /// A step of `run`; nothing when `run` is not open.
    fn step(&self, run: TraceRun, step: TraceStep);
    /// `run` ends; nothing when it is not open.
    fn end(&self, run: TraceRun, end: TraceEnd);
}

/// The number of a run in the journal: the number of its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct TraceRun(u64);

impl TraceRun {
    /// The run numbered `number`.
    pub fn new(number: u64) -> TraceRun {
        TraceRun(number)
    }

    /// Its number.
    pub fn get(self) -> u64 {
        self.0
    }
}

/// One step of a run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceStep {
    /// The item at hand, from 1 in the run (`RunTrace::next_item`); `None` before the first item and for a step of the
    /// whole run. `RunTrace::step` sets it: the caller leaves it `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<u64>,
    /// What the step is.
    pub act: TraceAct,
    /// The run's own paths, as admitted; written as UTF-8, a byte that is not replaced (`to_string_lossy`).
    #[serde(serialize_with = "lossy_paths")]
    pub paths: Vec<PathBuf>,
    /// What it answered.
    pub result: TraceResult,
}

impl TraceStep {
    /// `act` on `paths`, answered `result`; `item` `None`.
    pub fn new(act: TraceAct, paths: Vec<PathBuf>, result: TraceResult) -> TraceStep {
        TraceStep { item: None, act, paths, result }
    }
}

/// What a step is: a call of the system, a way chosen, a look at an item, a sync. Each name is one of the lists of
/// 05/02 and 05/03, in kebab case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TraceAct {
    /// A call of the system.
    Call(&'static str),
    /// A way chosen.
    Way(&'static str),
    /// A look at an item.
    Look(&'static str),
    /// A sync.
    Sync(&'static str),
}

/// What a step answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum TraceResult {
    /// It succeeded.
    Ok,
    /// The system's error number.
    Errno {
        /// The number.
        errno: i32,
    },
    /// An error without a number: its kind in kebab case (`permission-denied`, `unavailable`, `gone`), never a message
    /// or a path.
    Failed {
        /// Its kind.
        error: String,
    },
    /// A way was chosen.
    Chose {
        /// The way.
        way: &'static str,
        /// Why.
        why: &'static str,
    },
    /// An identity look's answer.
    Same {
        /// Whether it is the same item.
        same: bool,
    },
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TraceEnd {
    /// It finished.
    Done,
    /// A failure ended it.
    Failed,
    /// It was cancelled.
    Cancelled,
    /// It was refused before anything was done.
    Refused,
}

impl TraceEnd {
    /// `Ok` → `Done`; `OperationError::Failed` (and `Unavailable`) → `Failed`, `Cancelled` → `Cancelled`, `Refused` →
    /// `Refused`.
    pub fn of(result: &Result<OperationReport, OperationError>) -> TraceEnd {
        match result {
            Ok(_) => TraceEnd::Done,
            Err(OperationError::Failed { .. } | OperationError::Unavailable) => TraceEnd::Failed,
            Err(OperationError::Cancelled { .. }) => TraceEnd::Cancelled,
            Err(OperationError::Refused { .. }) => TraceEnd::Refused,
        }
    }
}

/// One run's handle, held by the run. Off, it builds no step. Its clones are the same run (a disk's files in a zones'
/// run hold one); only the executor that began it calls `end`.
#[derive(Clone)]
pub struct RunTrace {
    on: Option<Arc<OnRun>>,
}

struct OnRun {
    trace: Arc<dyn Trace>,
    run: TraceRun,
    /// The item at hand; 0 before the first.
    item: AtomicU64,
}

impl RunTrace {
    /// `trace.begin(kind, items)`: `off()` when it answers `None`.
    pub fn begin(trace: &Arc<dyn Trace>, kind: OperationKind, items: u64) -> RunTrace {
        let on = trace
            .begin(kind, items)
            .map(|run| Arc::new(OnRun { trace: Arc::clone(trace), run, item: AtomicU64::new(0) }));
        RunTrace { on }
    }

    /// A run the journal does not write.
    pub fn off() -> RunTrace {
        RunTrace { on: None }
    }

    /// The next item of the run begins: the steps from here carry its number (1 for the first).
    pub fn next_item(&self) {
        if let Some(on) = &self.on {
            on.item.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Calls `step` only when on, sets its `item`, and hands it to the trace.
    pub fn step(&self, step: impl FnOnce() -> TraceStep) {
        if let Some(on) = &self.on {
            let item = on.item.load(Ordering::Relaxed);
            on.trace.step(on.run, TraceStep { item: (item > 0).then_some(item), ..step() });
        }
    }

    /// The run ends `end`; off, nothing.
    pub fn end(self, end: TraceEnd) {
        if let Some(on) = self.on {
            on.trace.end(on.run, end);
        }
    }
}

impl fmt::Debug for RunTrace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.on {
            None => write!(f, "RunTrace(off)"),
            Some(on) => write!(f, "RunTrace({})", on.run.get()),
        }
    }
}

fn lossy_paths<S: Serializer>(paths: &[PathBuf], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(paths.iter().map(|path| path.to_string_lossy()))
}

/// The debug journal's switch and reader.
pub trait Journal: Send + Sync {
    /// Turns the journal on or off for this launch; nothing of it is stored.
    fn set_on(&self, on: bool) -> Result<(), JournalError>;
    /// Whether the journal is on.
    fn is_on(&self) -> bool;
    /// A page of the journal: `read.limit` lines of `read.run` (the newest run when `None`) from line `read.from`.
    fn read(&self, read: JournalRead) -> Result<JournalPage, JournalError>;
}

/// Which page of the journal to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JournalRead {
    /// The run; the newest when `None`.
    pub run: Option<u64>,
    /// The first line to read; lines count from 1, and 0 reads from the first line too.
    pub from: u64,
    /// The most lines.
    pub limit: u32,
}

/// A page of the journal.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalPage {
    /// Whether the journal is on.
    pub on: bool,
    /// The runs the journal holds, oldest first.
    pub runs: Vec<u64>,
    /// The run read; `None` when the journal holds none.
    pub run: Option<u64>,
    /// Its lines from the asked one.
    pub lines: Vec<String>,
    /// The line to read next, when there are more.
    pub next: Option<u64>,
}

/// Why the journal cannot be turned on or read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum JournalError {
    /// Its folder or a file of it cannot be used.
    #[error("the journal cannot be used: {detail}")]
    Unreadable {
        /// What failed, in the system's words.
        detail: String,
    },
    /// The asked run is not in the journal.
    #[error("no run {run} in the journal")]
    NoRun {
        /// The asked run.
        run: u64,
    },
}

/// The journal that is never on: `begin` is `None`, `set_on(true)` refuses (`Unreadable`), a read is an empty page.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullTrace;

impl Trace for NullTrace {
    fn begin(&self, _kind: OperationKind, _items: u64) -> Option<TraceRun> {
        None
    }

    fn step(&self, _run: TraceRun, _step: TraceStep) {}

    fn end(&self, _run: TraceRun, _end: TraceEnd) {}
}

impl Journal for NullTrace {
    fn set_on(&self, on: bool) -> Result<(), JournalError> {
        if on {
            return Err(JournalError::Unreadable { detail: "no journal".to_owned() });
        }
        Ok(())
    }

    fn is_on(&self) -> bool {
        false
    }

    fn read(&self, _read: JournalRead) -> Result<JournalPage, JournalError> {
        Ok(JournalPage::default())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Mutex;

    use super::*;

    const FIRST_PAGE: JournalRead = JournalRead { run: None, from: 0, limit: 500 };

    /// A `Trace` that is always on and keeps what it is handed.
    #[derive(Default)]
    struct Kept {
        steps: Mutex<Vec<(TraceRun, TraceStep)>>,
        ends: Mutex<Vec<(TraceRun, TraceEnd)>>,
    }

    impl Trace for Kept {
        fn begin(&self, _kind: OperationKind, _items: u64) -> Option<TraceRun> {
            Some(TraceRun::new(12))
        }

        fn step(&self, run: TraceRun, step: TraceStep) {
            self.steps.lock().unwrap().push((run, step));
        }

        fn end(&self, run: TraceRun, end: TraceEnd) {
            self.ends.lock().unwrap().push((run, end));
        }
    }

    fn ok_step() -> TraceStep {
        TraceStep::new(TraceAct::Look("same"), Vec::new(), TraceResult::Same { same: true })
    }

    mod negative {
        use super::*;

        #[test]
        fn a_run_trace_that_is_off_builds_no_step() {
            let built = Cell::new(false);
            let run = RunTrace::off();
            run.next_item();
            run.step(|| {
                built.set(true);
                ok_step()
            });
            run.end(TraceEnd::Done);
            assert!(!built.get());
            assert_eq!(format!("{:?}", RunTrace::off()), "RunTrace(off)");
        }

        #[test]
        fn a_trace_that_is_off_begins_no_run() {
            let trace: Arc<dyn Trace> = Arc::new(NullTrace);
            assert_eq!(trace.begin(OperationKind::Copy, 2), None);
            let built = Cell::new(false);
            let run = RunTrace::begin(&trace, OperationKind::Copy, 2);
            run.step(|| {
                built.set(true);
                ok_step()
            });
            assert!(!built.get());
            assert_eq!(format!("{run:?}"), "RunTrace(off)");
        }

        #[test]
        fn the_null_journal_cannot_be_turned_on() {
            assert_eq!(NullTrace.set_on(true), Err(JournalError::Unreadable { detail: "no journal".to_owned() }));
            assert!(!NullTrace.is_on());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_step_carries_the_item_at_hand() {
            let kept = Arc::new(Kept::default());
            let trace: Arc<dyn Trace> = Arc::<Kept>::clone(&kept);
            let run = RunTrace::begin(&trace, OperationKind::Move, 2);
            assert_eq!(format!("{run:?}"), "RunTrace(12)");
            run.step(ok_step);
            run.next_item();
            run.clone().step(ok_step);
            run.next_item();
            run.step(ok_step);
            run.end(TraceEnd::Done);

            let items: Vec<_> = kept.steps.lock().unwrap().iter().map(|(run, step)| (run.get(), step.item)).collect();
            assert_eq!(items, vec![(12, None), (12, Some(1)), (12, Some(2))]);
            assert_eq!(*kept.ends.lock().unwrap(), vec![(TraceRun::new(12), TraceEnd::Done)]);
        }

        #[test]
        fn a_step_is_written_in_its_wire_form() {
            let swap = TraceStep {
                item: Some(1),
                ..TraceStep::new(
                    TraceAct::Call("rename-swap"),
                    vec![PathBuf::from("/s/a.txt"), PathBuf::from("/s/.a.txt.ccpart-1-1")],
                    TraceResult::Errno { errno: 45 },
                )
            };
            assert_eq!(
                serde_json::to_value(&swap).unwrap(),
                serde_json::json!({"item":1,"act":{"call":"rename-swap"},"paths":["/s/a.txt","/s/.a.txt.ccpart-1-1"],
                    "result":{"kind":"errno","errno":45}})
            );
            let way = TraceStep {
                item: Some(1),
                ..TraceStep::new(
                    TraceAct::Way("three-renames"),
                    Vec::new(),
                    TraceResult::Chose { way: "three-renames", why: "swap-unsupported" },
                )
            };
            assert_eq!(
                serde_json::to_value(&way).unwrap(),
                serde_json::json!({"item":1,"act":{"way":"three-renames"},"paths":[],
                    "result":{"kind":"chose","way":"three-renames","why":"swap-unsupported"}})
            );
            let not_utf8 = PathBuf::from(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(b"/s/a\xffb"));
            let failed = TraceStep::new(
                TraceAct::Sync("full-sync"),
                vec![not_utf8],
                TraceResult::Failed { error: "permission-denied".to_owned() },
            );
            assert_eq!(
                serde_json::to_value(&failed).unwrap(),
                serde_json::json!({"act":{"sync":"full-sync"},"paths":["/s/a\u{fffd}b"],
                    "result":{"kind":"failed","error":"permission-denied"}})
            );
            assert_eq!(serde_json::to_value(TraceResult::Ok).unwrap(), serde_json::json!({"kind":"ok"}));
            assert_eq!(serde_json::to_value(TraceRun::new(7)).unwrap(), serde_json::json!(7));
        }

        #[test]
        fn the_end_follows_the_operations_result() {
            let reason = crate::core_text(crate::OPERATION_STOPPED);
            assert_eq!(TraceEnd::of(&Ok(OperationReport::default())), TraceEnd::Done);
            let failed = OperationError::Failed { reason: reason.clone(), report: Box::default() };
            assert_eq!(TraceEnd::of(&Err(failed)), TraceEnd::Failed);
            assert_eq!(TraceEnd::of(&Err(OperationError::Unavailable)), TraceEnd::Failed);
            let cancelled = OperationError::Cancelled { report: OperationReport::default() };
            assert_eq!(TraceEnd::of(&Err(cancelled)), TraceEnd::Cancelled);
            assert_eq!(TraceEnd::of(&Err(OperationError::Refused { reason })), TraceEnd::Refused);
            assert_eq!(serde_json::to_value(TraceEnd::Cancelled).unwrap(), serde_json::json!("cancelled"));
        }

        #[test]
        fn the_null_journal_reads_an_empty_page() {
            assert_eq!(NullTrace.set_on(false), Ok(()));
            assert_eq!(NullTrace.read(FIRST_PAGE), Ok(JournalPage::default()));
            assert_eq!(NullTrace.read(JournalRead { run: Some(3), ..FIRST_PAGE }), Ok(JournalPage::default()));
        }
    }
}
