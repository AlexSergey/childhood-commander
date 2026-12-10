//! A program runner that records what it is given and starts nothing.

use std::sync::{Arc, Mutex};

use commander_core::{CancelToken, Invocation, ProgramEnd, ProgramError, Programs};

use crate::gate::Gate;
use crate::lock::locked;

/// The core's `Programs` for tests: records each invocation and answers a scripted end; by default
/// `ProgramEnd { code: Some(0), output: None, dry_run: false }`. Starts no program.
#[derive(Debug)]
pub struct FakePrograms {
    end: Result<ProgramEnd, ProgramError>,
    gate: Option<Arc<Gate>>,
    panics: bool,
    invocations: Mutex<Vec<Invocation>>,
}

impl Default for FakePrograms {
    fn default() -> Self {
        Self {
            end: Ok(ProgramEnd { code: Some(0), output: None, dry_run: false }),
            gate: None,
            panics: false,
            invocations: Mutex::new(Vec::new()),
        }
    }
}

impl FakePrograms {
    /// A runner whose every run ends with code 0.
    pub fn new() -> Self {
        Self::default()
    }

    /// Every run answers `end`.
    #[must_use]
    pub fn answering(mut self, end: Result<ProgramEnd, ProgramError>) -> Self {
        self.end = end;
        self
    }

    /// Each run waits on the gate before it answers (after it is recorded).
    #[must_use]
    pub fn held(mut self) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.gate = Some(Arc::clone(&gate));
        (self, gate)
    }

    /// Every run panics (unwinds without the panic hook's report) after it is recorded: a broken adapter.
    #[must_use]
    pub fn panicking(mut self) -> Self {
        self.panics = true;
        self
    }

    /// Every invocation given, in order.
    pub fn invocations(&self) -> Vec<Invocation> {
        locked(&self.invocations).clone()
    }
}

impl Programs for FakePrograms {
    fn run(&self, invocation: &Invocation) -> Result<ProgramEnd, ProgramError> {
        locked(&self.invocations).push(invocation.clone());
        if let Some(gate) = &self.gate {
            gate.wait_or_cancel(&CancelToken::new());
        }
        if self.panics {
            std::panic::resume_unwind(Box::new("a program runner fails"));
        }
        self.end.clone()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc;
    use std::thread;

    use commander_core::{InvocationArg, Output};

    use super::*;

    fn invocation(arg: &str) -> Invocation {
        Invocation {
            program: PathBuf::from("/bin/tool"),
            args: vec![InvocationArg::Literal(arg.into())],
            folder: PathBuf::from("/work"),
            env: Vec::new(),
            output: Output::Hidden,
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_scripted_failure_is_answered() {
            let programs = FakePrograms::new().answering(Err(ProgramError::NotFound));
            assert_eq!(programs.run(&invocation("a")), Err(ProgramError::NotFound));
            assert_eq!(programs.invocations().len(), 1);
        }

        #[test]
        fn a_panicking_runner_unwinds_after_recording() {
            let programs = FakePrograms::new().panicking();
            let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| programs.run(&invocation("a"))));
            assert!(unwound.is_err());
            assert_eq!(programs.invocations(), [invocation("a")]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn each_invocation_is_recorded() {
            let programs = FakePrograms::new();
            let end = programs.run(&invocation("a")).unwrap();
            programs.run(&invocation("b")).unwrap();
            assert_eq!(end, ProgramEnd { code: Some(0), output: None, dry_run: false });
            assert_eq!(programs.invocations(), [invocation("a"), invocation("b")]);
        }

        #[test]
        fn a_held_run_answers_after_the_gate_opens() {
            let (programs, gate) = FakePrograms::new().held();
            let programs = Arc::new(programs);
            let (done, finished) = mpsc::channel();
            let runner = Arc::clone(&programs);
            let worker = thread::spawn(move || {
                let _ = done.send(runner.run(&invocation("a")));
            });
            gate.open();
            assert_eq!(finished.recv().unwrap().unwrap().code, Some(0));
            worker.join().unwrap();
        }
    }
}
