//! Helpers of the executor's integration tests, on the crate's public API and the fakes: a sandbox in a fixture tree,
//! the executor with its fakes, one run with a recording sink, and the questions that change the tree meanwhile.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use commander_core::{
    AnswerError, AnswerKey, CancelToken, FieldAnswer, FieldId, FieldValue, Location, NullTrace, Operation,
    OperationError, OperationProgress, OperationReport, Operations, ProgressSink, Question, Questions, Reply,
    SANDBOX_MARKER, SandboxMarker, Timestamp, Unanswered, VolumeError, VolumeFacts, Volumes, ZoneId,
};
use commander_operations::{DiskCopier, DiskPorts, Executor, Reach, SandboxRoot};
use commander_testing::{
    FakeCopier, FakeTrash, FakeVolumes, FixtureTree, Node, ScriptedQuestions, ScriptedReply, apfs_volume,
};

/// A sandbox in a fixture tree, opened.
pub(crate) struct Sandbox {
    /// The fixture tree holding `sandbox/`.
    pub(crate) tree: FixtureTree,
    /// The sandbox, opened.
    pub(crate) root: SandboxRoot,
}

/// `<tree>/sandbox` with a valid marker, `home/`, `home/.Trash/`, `.commander-data/`, then `nodes` under `home/`.
pub(crate) fn sandbox(nodes: &[Node<'_>]) -> Sandbox {
    let paths: Vec<String> = nodes
        .iter()
        .map(|node| match node {
            Node::Folder(path) | Node::File(path, _) => format!("sandbox/home/{path}"),
        })
        .collect();
    let mut all = vec![Node::Folder("sandbox/home/.Trash"), Node::Folder("sandbox/.commander-data")];
    for (node, path) in nodes.iter().zip(&paths) {
        all.push(match node {
            Node::Folder(_) => Node::Folder(path),
            Node::File(_, size) => Node::File(path, *size),
        });
    }
    let tree = FixtureTree::build(&all).unwrap();
    let marker = SandboxMarker::new(Timestamp::from_secs(1_700_000_000), ["demo".to_owned()]).unwrap();
    fs::write(tree.root().join("sandbox").join(SANDBOX_MARKER), marker.render()).unwrap();
    let root = SandboxRoot::open(&tree.root().join("sandbox")).unwrap();
    Sandbox { tree, root }
}

impl Sandbox {
    /// `relative` under the canonical root's `home`; `home` itself for "".
    pub(crate) fn home(&self, relative: &str) -> PathBuf {
        let home = self.root.home();
        if relative.is_empty() { home } else { home.join(relative) }
    }

    /// `home(relative)` in zone 1.
    pub(crate) fn at(&self, relative: &str) -> Location {
        Location { zone: ZoneId::new(1), path: self.home(relative) }
    }

    /// The executor on this sandbox's reach.
    pub(crate) fn executor(&self, ports: DiskPorts) -> Executor {
        Executor::new(Reach::Sandbox(self.root.clone()), ports)
    }
}

/// The volumes of the sandbox, counting how often the facts of a folder are read.
pub(crate) struct Counting {
    inner: FakeVolumes,
    facts: AtomicUsize,
}

impl Counting {
    pub(crate) fn new(inner: FakeVolumes) -> Counting {
        Counting { inner, facts: AtomicUsize::new(0) }
    }

    /// How often the facts were read so far.
    pub(crate) fn read(&self) -> usize {
        self.facts.load(Ordering::SeqCst)
    }
}

impl Volumes for Counting {
    fn device(&self, path: &Path) -> Result<u64, VolumeError> {
        self.inner.device(path)
    }

    fn is_mounted_at(&self, folder: &Path, device: u64, above: u64) -> bool {
        self.inner.is_mounted_at(folder, device, above)
    }

    fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError> {
        self.facts.fetch_add(1, Ordering::SeqCst);
        self.inner.facts(path)
    }
}

/// `FakeTrash::new()`, `FakeCopier::new(Arc::new(DiskCopier))`, `FakeVolumes` answering `apfs_volume(1)` for the
/// sandbox.
pub(crate) fn fakes(sandbox: &Sandbox) -> (DiskPorts, Arc<FakeTrash>, Arc<FakeCopier>) {
    let trash = Arc::new(FakeTrash::new());
    let copier = Arc::new(FakeCopier::new(Arc::new(DiskCopier)));
    let volumes = Arc::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)));
    (
        DiskPorts {
            trash: Arc::<FakeTrash>::clone(&trash),
            copier: Arc::<FakeCopier>::clone(&copier),
            volumes,
            trace: Arc::new(NullTrace),
        },
        trash,
        copier,
    )
}

/// What a run returned and every progress it told.
pub(crate) struct Ran {
    /// The run's result.
    pub(crate) result: Result<OperationReport, OperationError>,
    /// The progress told, in order.
    pub(crate) progress: Vec<OperationProgress>,
}

/// Runs `operation` with a fresh token and a recording sink, asking `questions`.
pub(crate) fn run(executor: &Executor, operation: &Operation, questions: &dyn Questions) -> Ran {
    let mut progress = Vec::new();
    let result = executor.run(operation, &CancelToken::new(), &mut progress, questions);
    Ran { result, progress }
}

/// As `run`, but the sink cancels the run's token at the first progress for which `when` holds.
pub(crate) fn run_cancelling(
    executor: &Executor,
    operation: &Operation,
    questions: &dyn Questions,
    when: impl FnMut(&OperationProgress) -> bool,
) -> Ran {
    let token = CancelToken::new();
    let mut sink = Cancelling { token: token.clone(), when, progress: Vec::new() };
    let result = executor.run(operation, &token, &mut sink, questions);
    Ran { result, progress: sink.progress }
}

/// Records each progress and cancels `token` at the first one `when` holds for.
struct Cancelling<W: FnMut(&OperationProgress) -> bool> {
    token: CancelToken,
    when: W,
    progress: Vec<OperationProgress>,
}

impl<W: FnMut(&OperationProgress) -> bool> ProgressSink for Cancelling<W> {
    fn progress(&mut self, progress: OperationProgress) {
        if !self.token.is_cancelled() && (self.when)(&progress) {
            self.token.cancel();
        }
        self.progress.push(progress);
    }
}

/// A Confirm answer with field values (`name`, `destination`, `verify`).
pub(crate) fn confirm(values: &[(&str, FieldValue)]) -> ScriptedReply {
    let values = values
        .iter()
        .map(|(field, value)| FieldAnswer { field: FieldId::new(field).unwrap(), value: value.clone() })
        .collect();
    ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
}

/// Answers by script, but first runs `change` once, when question number `at` (from 0) is asked.
pub(crate) struct Meanwhile<F: FnOnce() + Send> {
    script: ScriptedQuestions,
    at: usize,
    asked: AtomicUsize,
    change: Mutex<Option<F>>,
}

impl<F: FnOnce() + Send> Meanwhile<F> {
    /// Answers with `replies`, changing the tree with `change` when question `at` is asked.
    pub(crate) fn new(replies: Vec<ScriptedReply>, at: usize, change: F) -> Self {
        Meanwhile {
            script: ScriptedQuestions::new(replies),
            at,
            asked: AtomicUsize::new(0),
            change: Mutex::new(Some(change)),
        }
    }

    /// Every question asked, in order.
    pub(crate) fn questions(&self) -> Vec<Question> {
        self.script.questions()
    }

    /// Every scripted answer its question refused, in order.
    pub(crate) fn refused(&self) -> Vec<AnswerError> {
        self.script.refused()
    }
}

impl<F: FnOnce() + Send> Questions for Meanwhile<F> {
    fn ask(&self, question: Question) -> Result<Reply, Unanswered> {
        if self.asked.fetch_add(1, Ordering::SeqCst) == self.at
            && let Some(change) = self.change.lock().unwrap().take()
        {
            change();
        }
        self.script.ask(question)
    }
}
