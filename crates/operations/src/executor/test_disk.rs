//! A disk of two volumes in a sandbox, for the tests of whole runs: every sync is seen and answered, every rename done
//! as the test says.

use std::fs::{self, File, FileTimes};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use commander_core::{
    AnswerKey, CancelToken, Copier, CopyError, CopyOptions, DataTarget, Destination, LineKind, Location, Metadata,
    MetadataFacts, NullTrace, Operation, OperationError, OperationReport, Operations, Questions, REPORT_KEPT_REPLACED,
    REPORT_KEPT_SOURCE_NOT_REMOVED, REPORT_WHY_NOT_SETTLED, ReportLine, Text, TextArg, Trace, VolumeFacts, VolumeKeeps,
    ZoneId, core_text,
};
use commander_testing::{FakeTrash, FakeVolumes, ScriptedQuestions, ScriptedReply, apfs_volume};

use super::said;
use crate::deletion::Renames;
use crate::system::watched::{Answer, Sync, Watched, files};
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{DiskCopier, DiskPorts, Executor, Reach};

/// A sandbox whose `home` holds only what the test puts there, `dst` on another volume.
pub(super) struct Disk {
    pub(super) sandbox: TestSandbox,
    /// `dst` is on the volume of the rest: a copy clones.
    pub(super) same_volume: bool,
    /// How it renames.
    pub(super) renames: Renames,
    /// The facts of the volume of `dst`, on the device given; what its copies keep is done as they say.
    pub(super) far: fn(u64) -> VolumeFacts,
    /// The facts of the volume of the rest of `home`, on device 1.
    pub(super) near: fn(u64) -> VolumeFacts,
    /// The folders below `home` at which another volume is mounted.
    pub(super) mounted: Vec<&'static str>,
    /// The debug journal's writer of its runs.
    pub(super) trace: Arc<dyn Trace>,
}

/// `texts` below `home`, and the folder `dst`.
pub(super) fn disk(texts: &[(&str, &str)]) -> Disk {
    let disk = Disk {
        sandbox: test_sandbox(),
        same_volume: false,
        renames: Renames::System,
        far: apfs_volume,
        near: apfs_volume,
        mounted: Vec::new(),
        trace: Arc::new(NullTrace),
    };
    let aside = |name: &str| disk.sandbox.tree.rename(&format!("sandbox/home/{name}"), &format!("sandbox/{name}"));
    aside("a.txt").unwrap();
    aside("docs").unwrap();
    fs::create_dir(disk.path("dst")).unwrap();
    for (path, text) in texts {
        disk.write(path, text);
    }
    disk
}

/// How a run ended and what it synced.
pub(super) struct Ran {
    pub(super) result: Result<OperationReport, OperationError>,
    pub(super) syncs: Vec<Sync>,
}

impl Ran {
    pub(super) fn report(&self) -> &OperationReport {
        self.result.as_ref().unwrap()
    }

    /// The syncs alone.
    pub(super) fn order(&self) -> Vec<&str> {
        self.syncs.iter().map(|(what, _)| what.as_str()).collect()
    }
}

impl Disk {
    /// The same disk, renaming as `renames` says.
    pub(super) fn renaming(self, renames: Renames) -> Disk {
        Disk { renames, ..self }
    }

    /// The same disk, its runs written to `trace`.
    pub(super) fn tracing(self, trace: Arc<dyn Trace>) -> Disk {
        Disk { trace, ..self }
    }

    pub(super) fn path(&self, relative: &str) -> PathBuf {
        self.sandbox.path("home").join(relative)
    }

    pub(super) fn write(&self, relative: &str, text: &str) {
        fs::create_dir_all(self.path(relative).parent().unwrap()).unwrap();
        fs::write(self.path(relative), text).unwrap();
    }

    pub(super) fn at(&self, relative: &str) -> Location {
        Location { zone: ZoneId::new(1), path: self.path(relative) }
    }

    pub(super) fn files(&self) -> Vec<String> {
        files(&self.path(""))
    }

    pub(super) fn copy(&self, items: &[&str]) -> Operation {
        let items = items.iter().map(|item| self.at(item)).collect();
        Operation::Copy { items, to: Destination::Into(self.at("dst")), options: CopyOptions::default() }
    }

    pub(super) fn moving(&self, items: &[&str]) -> Operation {
        let items = items.iter().map(|item| self.at(item)).collect();
        Operation::Move { items, to: Destination::Into(self.at("dst")), options: CopyOptions::default() }
    }

    /// Runs `operation`, each sync answered by `answer`.
    pub(super) fn run(&self, operation: &Operation, questions: &dyn Questions, answer: Answer) -> Ran {
        self.run_until(operation, questions, answer, &CancelToken::new())
    }

    pub(super) fn run_until(
        &self,
        operation: &Operation,
        questions: &dyn Questions,
        answer: Answer,
        cancel: &CancelToken,
    ) -> Ran {
        self.run_on(&self.volumes(), operation, questions, answer, cancel)
    }

    /// The facts of the volume of `dst`.
    fn far(&self) -> VolumeFacts {
        (self.far)(if self.same_volume { 1 } else { 2 })
    }

    /// The volumes of the sandbox: `home` on device 1, `dst` on the device of `far`, another one mounted at each of
    /// `mounted`. A test that puts a folder on another device during a run (`FakeVolumes::now_on`) runs on them.
    pub(super) fn volumes(&self) -> Arc<FakeVolumes> {
        let volumes = FakeVolumes::new()
            .with(self.sandbox.root.path(), apfs_volume(1))
            .with(&self.path(""), (self.near)(1))
            .with(&self.path("dst"), self.far());
        Arc::new(self.mounted.iter().fold(volumes, |volumes, folder| volumes.mounted(&self.path(folder))))
    }

    /// As `run_until`, on `volumes`.
    pub(super) fn run_on(
        &self,
        volumes: &Arc<FakeVolumes>,
        operation: &Operation,
        questions: &dyn Questions,
        answer: Answer,
        cancel: &CancelToken,
    ) -> Ran {
        let home = self.sandbox.path("home");
        let far = self.far();
        let keeps = far.keeps;
        // A volume without a Trash: every item a delete names there answers so.
        let mut trash = FakeTrash::new();
        if let Operation::Delete { items, .. } = operation
            && !far.trash
        {
            let paths: Vec<&Path> = items.iter().map(|item| item.path.as_path()).collect();
            trash = trash.unavailable_for(&paths, "no Trash");
        }
        let ports = DiskPorts {
            trash: Arc::new(trash),
            copier: Arc::new(OnDisk { renames: self.renames.clone(), keeps }),
            volumes: Arc::<FakeVolumes>::clone(volumes),
            trace: Arc::clone(&self.trace),
        };
        let watched = Watched::on(self.renames.clone(), home, answer);
        let reach = Reach::Sandbox(self.sandbox.root.clone());
        let executor = Executor::new(reach, ports).over(Arc::<Watched>::clone(&watched)).renaming(self.renames.clone());
        let result = executor.run(operation, cancel, &mut Vec::new(), questions);
        let syncs = watched.seen();
        Ran { result, syncs }
    }
}

/// The copy primitives on a disk that renames as `renames` says and keeps what `keeps` says: without permissions every
/// file and folder is `0700`, and a file's date is rounded down to the step.
struct OnDisk {
    renames: Renames,
    keeps: VolumeKeeps,
}

impl Copier for OnDisk {
    fn clone_file(&self, from: &Path, to: &Path) -> Result<(), CopyError> {
        DiskCopier.clone_file(from, to)
    }

    fn copy_data(
        &self,
        from: &Path,
        to: &Path,
        into: DataTarget,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<(), CopyError> {
        DiskCopier.copy_data(from, to, into, cancel, written)
    }

    fn copy_metadata(&self, from: &Path, to: &Path, keep: &[Metadata]) -> Result<(), CopyError> {
        DiskCopier.copy_metadata(from, to, keep)?;
        let now = fs::symlink_metadata(to).unwrap();
        if now.is_symlink() {
            return Ok(());
        }
        if !self.keeps.permissions {
            fs::set_permissions(to, fs::Permissions::from_mode(0o700)).unwrap();
        }
        if now.is_file() && self.keeps.date_step > 1 {
            let secs = now.modified().unwrap().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
            let rounded = secs - secs % u64::from(self.keeps.date_step);
            let date = FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(rounded));
            File::open(to).unwrap().set_times(date).unwrap();
        }
        Ok(())
    }

    fn copy_flags(&self, from: &Path, to: &Path) -> Result<(), CopyError> {
        DiskCopier.copy_flags(from, to)?;
        if let Renames::Plain(plain) = &self.renames {
            plain.flags_set(to);
        }
        Ok(())
    }

    fn read_metadata(&self, path: &Path) -> Result<MetadataFacts, CopyError> {
        DiskCopier.read_metadata(path)
    }

    fn open_uncached(&self, path: &Path) -> Result<Box<dyn Read + Send>, CopyError> {
        DiskCopier.open_uncached(path)
    }
}

/// The transfer question confirmed, then `replies`.
pub(super) fn answers(replies: &[ScriptedReply]) -> ScriptedQuestions {
    ScriptedQuestions::new([&[ScriptedReply::key(AnswerKey::Confirm)], replies].concat())
}

pub(super) fn replace() -> ScriptedReply {
    ScriptedReply::key(AnswerKey::Replace)
}

pub(super) fn replace_all() -> ScriptedReply {
    ScriptedReply::Answer { answer: AnswerKey::Replace, for_all: true, values: Vec::new() }
}

pub(super) fn failed(text: Text) -> ReportLine {
    ReportLine { kind: LineKind::Failed, text }
}

/// The old item of `target` was kept at `at`.
pub(super) fn old_kept(target: &Path, at: &Path) -> ReportLine {
    let at = TextArg::Path(at.to_string_lossy().into_owned());
    failed(said(REPORT_KEPT_REPLACED, target).with("kept", at))
}

/// The source `name` was kept, as its copy may not be on the disk for good.
pub(super) fn source_kept(name: &str) -> ReportLine {
    let why = TextArg::List(vec![core_text(REPORT_WHY_NOT_SETTLED)]);
    failed(said(REPORT_KEPT_SOURCE_NOT_REMOVED, Path::new(name)).with("why", why))
}

/// At the sync `at`, `act` is done to the tree.
pub(super) fn at(at: &'static str, act: impl Fn() + Send + std::marker::Sync + 'static) -> Answer {
    Box::new(move |what| {
        if what == at {
            act();
        }
        None
    })
}

/// `from` of the fixture's `home` is at `to` by then.
pub(super) fn renamed(disk: &Disk, from: &str, to: &str) -> impl Fn() + Send + std::marker::Sync + 'static {
    let (from, to) = (disk.path(from), disk.path(to));
    move || {
        let moved = std::process::Command::new("/bin/mv").arg(&from).arg(&to).status().unwrap();
        assert!(moved.success());
    }
}
