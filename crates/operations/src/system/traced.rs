//! The run's system: each call passed to the system under it and written to the run's debug journal.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use commander_core::{Operation, RunTrace, TraceAct, TraceResult, TraceStep};
use rustix::fs::getpath;

use super::System;
use crate::executor::walk::Itself;
use crate::steps::of_io;

/// The run's system: each call made by the system under it and written to the run's journal.
pub(crate) struct Traced<'a> {
    system: &'a dyn System,
    trace: RunTrace,
    within: Within<'a>,
    /// The run's places as the system spells a path (`resolved`): made at the first sync the journal writes.
    resolved: OnceLock<Vec<PathBuf>>,
}

/// The run's own places: a synced file's path is written only below one of them.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Within<'a> {
    /// Each location of the operation, and the folder that holds it.
    Run(&'a Operation),
    /// One folder of a disk's files, and the folder that holds it.
    Folder(&'a Path),
}

impl<'a> Within<'a> {
    /// The places as the run was given them.
    fn places(self) -> Vec<&'a Path> {
        match self {
            Within::Run(operation) => operation.locations().iter().map(|location| location.path.as_path()).collect(),
            Within::Folder(folder) => vec![folder],
        }
    }
}

/// `place` as the system gives a path back (`/tmp/x` is `/private/tmp/x`): its folder resolved and its own name kept,
/// so an item that is a link is not followed; as given when its folder cannot be resolved.
fn resolved(place: &Path) -> PathBuf {
    match (place.parent(), place.file_name()) {
        (Some(folder), Some(name)) => {
            fs::canonicalize(folder).map_or_else(|_| place.to_path_buf(), |real| real.join(name))
        }
        _ => place.to_path_buf(),
    }
}

impl<'a> Traced<'a> {
    pub(crate) fn new(system: &'a dyn System, trace: RunTrace, within: Within<'a>) -> Traced<'a> {
        Traced { system, trace, within, resolved: OnceLock::new() }
    }

    /// Whether `path` is one of the run's places, as given or resolved, or lies below one, or holds one.
    fn holds(&self, path: &Path) -> bool {
        let at = |place: &Path| path.starts_with(place) || place.parent() == Some(path);
        let given = self.within.places();
        given.iter().any(|place| at(place))
            || self
                .resolved
                .get_or_init(|| given.iter().map(|place| resolved(place)).collect())
                .iter()
                .any(|place| at(place))
    }

    /// The sync `how` of `file`, written with the file's path when it lies within the run, none when it cannot be read.
    /// One that another program moved out of the run is written without its path, then `Look("elsewhere")`.
    fn sync(&self, how: &'static str, file: &File, answer: io::Result<()>) -> io::Result<()> {
        let mut elsewhere = false;
        self.trace.step(|| {
            let path = getpath(file).ok().map(|path| PathBuf::from(path.to_string_lossy().into_owned()));
            elsewhere = path.as_ref().is_some_and(|path| !self.holds(path));
            let paths = if elsewhere { Vec::new() } else { path.into_iter().collect() };
            TraceStep::new(TraceAct::Sync(how), paths, of_io(&answer))
        });
        if elsewhere {
            let result = TraceResult::Chose { way: "elsewhere", why: "outside-the-run" };
            self.trace.step(|| TraceStep::new(TraceAct::Look("elsewhere"), Vec::new(), result));
        }
        answer
    }

    fn call<T>(&self, call: &'static str, path: &Path, answer: io::Result<T>) -> io::Result<T> {
        self.trace.step(|| TraceStep::new(TraceAct::Call(call), vec![path.to_path_buf()], of_io(&answer)));
        answer
    }
}

impl System for Traced<'_> {
    fn full_sync(&self, file: &File) -> io::Result<()> {
        self.sync("full", file, self.system.full_sync(file))
    }

    fn plain_sync(&self, file: &File) -> io::Result<()> {
        self.sync("plain", file, self.system.plain_sync(file))
    }

    fn clear_lock(&self, path: &Path, was: &Itself) -> io::Result<Option<u32>> {
        self.call("clear-lock", path, self.system.clear_lock(path, was))
    }

    fn restore_flags(&self, path: &Path, flags: u32) -> io::Result<()> {
        self.call("restore-flags", path, self.system.restore_flags(path, flags))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;

    use commander_core::{OperationKind, Trace, TraceResult};
    use commander_testing::RecordingTrace;

    use super::*;
    use crate::system::MacSystem;
    use crate::test_sandbox::test_sandbox;

    /// Syncs the file at `path` through a `Traced` that holds `folder`; every step written.
    fn synced(folder: &Path, path: &Path) -> Vec<TraceStep> {
        let recording = Arc::new(RecordingTrace::new(true));
        let writer: Arc<dyn Trace> = Arc::<RecordingTrace>::clone(&recording);
        let trace = RunTrace::begin(&writer, OperationKind::Copy, 1);
        let file = File::open(path).unwrap();
        Traced::new(&MacSystem, trace, Within::Folder(folder)).full_sync(&file).unwrap();
        recording.steps().into_iter().map(|(_, step)| step).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_file_synced_outside_the_run_is_written_elsewhere_without_its_path() {
            let sandbox = test_sandbox();
            fs::write(sandbox.path("outside.txt"), "his").unwrap();

            let steps = synced(&sandbox.path("home/docs"), &sandbox.path("outside.txt"));

            assert_eq!(
                steps,
                [
                    TraceStep::new(TraceAct::Sync("full"), Vec::new(), TraceResult::Ok),
                    TraceStep::new(
                        TraceAct::Look("elsewhere"),
                        Vec::new(),
                        TraceResult::Chose { way: "elsewhere", why: "outside-the-run" }
                    ),
                ]
            );
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_file_synced_in_the_run_is_written_with_its_path() {
            let sandbox = test_sandbox();
            let (folder, file) = (sandbox.path("home/docs"), sandbox.path("home/docs/b.txt"));

            assert_eq!(
                (synced(&folder, &file), synced(&folder, &folder)),
                (
                    vec![TraceStep::new(TraceAct::Sync("full"), vec![file], TraceResult::Ok)],
                    vec![TraceStep::new(TraceAct::Sync("full"), vec![folder.clone()], TraceResult::Ok)],
                )
            );
        }

        #[test]
        fn a_file_synced_in_a_run_spelled_through_a_link_is_written_with_its_path() {
            let sandbox = test_sandbox();
            // As `/tmp` is a link to `/private/tmp`: the run's place is spelled through it, the system gives it resolved.
            std::os::unix::fs::symlink(sandbox.path("home"), sandbox.path("spelled")).unwrap();
            let (place, file) = (sandbox.path("spelled/docs"), sandbox.path("spelled/docs/b.txt"));

            let steps = synced(&place, &file);

            let resolved = fs::canonicalize(&file).unwrap();
            assert_eq!(steps, [TraceStep::new(TraceAct::Sync("full"), vec![resolved], TraceResult::Ok)]);
        }
    }
}
