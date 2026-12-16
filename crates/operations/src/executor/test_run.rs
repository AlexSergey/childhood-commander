//! A run over a test sandbox, for the executor's unit tests.

use std::sync::Arc;

use commander_core::{CancelToken, NullTrace, OperationReport, RunPolicies, RunTrace};
use commander_testing::{FakeCopier, FakeTrash, FakeVolumes, ScriptedQuestions, ScriptedReply, apfs_volume};

use super::Run;
use crate::deletion::Renames;
use crate::same_disk::SameDisk;
use crate::system::MacSystem;
use crate::test_sandbox::TestSandbox;
use crate::{DiskCopier, DiskPorts, Reach};

/// Runs `act` on a run over the sandbox, its volumes `apfs_volume(1)` and its writes planned for device 1, answering with
/// `replies`.
pub(crate) fn with_run<T>(
    sandbox: &TestSandbox,
    replies: Vec<ScriptedReply>,
    act: impl FnOnce(&mut Run<'_>) -> T,
) -> T {
    with_run_renaming(sandbox, &Renames::System, replies, act)
}

/// The same, on a disk that renames as `renames` says.
pub(crate) fn with_run_renaming<T>(
    sandbox: &TestSandbox,
    renames: &Renames,
    replies: Vec<ScriptedReply>,
    act: impl FnOnce(&mut Run<'_>) -> T,
) -> T {
    let reach = Reach::Sandbox(sandbox.root.clone());
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
        volumes: Arc::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1))),
        trace: Arc::new(NullTrace),
    };
    let cancel = CancelToken::new();
    let mut progress = Vec::new();
    let questions = ScriptedQuestions::new(replies);
    let mut run = Run {
        number: 1,
        reach: &reach,
        ports: &ports,
        system: &MacSystem,
        renames,
        cancel: &cancel,
        progress: &mut progress,
        questions: &questions,
        report: OperationReport::default(),
        has_changed: false,
        said_by_the_disk: Vec::new(),
        sidecars: crate::sidecar::SidecarVolumes::default(),
        policies: RunPolicies::default(),
        items_total: None,
        bytes_total: None,
        device: Some(SameDisk::on(ports.volumes.as_ref(), 1)),
        trace: RunTrace::off(),
    };
    act(&mut run)
}
