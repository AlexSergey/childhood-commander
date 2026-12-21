//! The disks of one case: simulated in memory, acted on by its steps, and what the zones must say of each.

use std::path::Path;
use std::sync::Arc;

use commander_core::{
    ByteSize, DiskError, DiskId, DiskInfo, Disks, Space, SpaceProbe, VolumeKind, ZoneAct, ZoneKind, ZoneView,
};
use commander_sandbox::{Case, DiskAct, DiskKind, DiskRefusal, DiskSpec, Step};
use commander_testing::{FakeDisks, FakeSpace, startup_volume};

use crate::support::spaces;

/// The folder the disks' roots are below.
const HOME: &str = "home";

/// Free and in all, of a disk that does not say them.
const FREE: u64 = 1_000_000_000;
const TOTAL: u64 = 2_000_000_000;

/// The program a disk of `in-use-by` says holds it, and the words of one of `refused`.
const HOLDER: &str = "Preview";
const REASON: &str = "the system refused";

/// How the id and the device of a fake disk begin, and how the key of a zone that is not mounted does: none of them may
/// reach a golden.
const ID: &str = "fakedisk";
const DEVICE: &str = "fakedevice";
const UNMOUNTED: &str = "unmounted:";

/// The disks of one case on their list: the startup disk, whose root is the sandbox, and those of the case file.
pub(crate) struct CaseDisks {
    disks: Arc<FakeDisks>,
    space: Arc<FakeSpace>,
    entries: Vec<Entry>,
    /// The last epoch a disk was plugged with.
    epoch: u64,
}

struct Entry {
    spec: DiskSpec,
    info: DiskInfo,
    /// The name of its zone once it is mounted.
    zone: String,
    shows: Shows,
    /// What the zone says of its space once it is mounted.
    space: Space,
}

/// What the zones say of a disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    /// A zone of its own.
    Mounted,
    /// A zone that says it is not mounted.
    NotMounted,
    /// Nothing: it is not plugged in.
    Gone,
}

impl Entry {
    fn of(index: usize, spec: &DiskSpec, case: &Case, home: &Path) -> Self {
        let device = spec.device.as_ref().map_or_else(|| format!("{DEVICE}{index}"), |name| format!("{DEVICE}-{name}"));
        let info = DiskInfo {
            id: DiskId::new(format!("{ID}{index}")),
            device,
            label: spec.name.clone(),
            kind: kind_of(spec.kind),
            root: spec.root.as_ref().map(|root| home.join(root)),
            epoch: 1,
            read_only: spec.read_only,
            startup: false,
            uuid: None,
        };
        let space = spec.space.map_or((FREE, TOTAL), |space| (space.free, space.total));
        Self {
            zone: spec.zone_in(&case.disks),
            shows: if info.root.is_some() { Shows::Mounted } else { Shows::NotMounted },
            space: Space { free: ByteSize::new(space.0), total: ByteSize::new(space.1) },
            spec: spec.clone(),
            info,
        }
    }

    /// The name its zone has now.
    fn shown_as(&self) -> &str {
        if self.shows == Shows::NotMounted { &self.spec.name } else { &self.zone }
    }

    /// Whether `zones` say of it what it shows.
    fn is_told_by(&self, zones: &[&ZoneView]) -> bool {
        let zone = zones.iter().find(|zone| zone.name == self.shown_as());
        match (self.shows, zone) {
            (Shows::Gone, zone) => zone.is_none(),
            (Shows::NotMounted, Some(zone)) => zone.volume.as_ref().is_some_and(|volume| !volume.mounted),
            (Shows::Mounted, Some(zone)) => {
                zone.notice.is_none()
                    && zone.space == Some(self.space)
                    && zone.volume.as_ref().is_some_and(|volume| volume.mounted)
            }
            (_, None) => false,
        }
    }
}

impl CaseDisks {
    /// The startup disk and every disk of the case, their roots below the sandbox's `home`.
    pub(crate) fn of(case: &Case, sandbox: &Path) -> Self {
        let home = sandbox.join(HOME);
        let entries: Vec<Entry> =
            case.disks.iter().enumerate().map(|(index, spec)| Entry::of(index, spec, case, &home)).collect();
        let mut disks = FakeDisks::new().with(startup_volume(sandbox, &sandbox.to_string_lossy()));
        let mut space = spaces();
        for entry in &entries {
            disks = disks.with(entry.info.clone());
            for (act, refusal) in &entry.spec.refuses {
                disks = disks.refusing(zone_act(*act), error_of(*refusal));
            }
            if let Some(root) = &entry.info.root {
                space = space.with(root, entry.space);
            }
        }
        Self { disks: Arc::new(disks), space: Arc::new(space), entries, epoch: 1 }
    }

    /// No disk but the startup one.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// For the app's host, simulated.
    pub(crate) fn disks(&self) -> Arc<dyn Disks> {
        Arc::clone(&self.disks) as Arc<dyn Disks>
    }

    /// For the app's host.
    pub(crate) fn space(&self) -> Arc<dyn SpaceProbe> {
        Arc::clone(&self.space) as Arc<dyn SpaceProbe>
    }

    /// The list as the system gives it now.
    pub(crate) fn listed(&self) -> Vec<DiskInfo> {
        self.disks.list()
    }

    /// Whether `zones` say of every disk what it shows now, with its space and no one leaving, and of no other.
    pub(crate) fn are_told_by(&self, zones: &[ZoneView]) -> bool {
        let volumes: Vec<&ZoneView> = zones.iter().filter(|zone| zone.kind == ZoneKind::Volume).collect();
        let shown = self.entries.iter().filter(|entry| entry.shows != Shows::Gone).count();
        volumes.len() == shown && self.entries.iter().all(|entry| entry.is_told_by(&volumes))
    }

    /// Plays `unplug-disk` or `plug-disk`. One that changes nothing would be waited for in vain: it is the case's
    /// mistake.
    pub(crate) fn play(&mut self, step: &Step) -> Result<(), String> {
        let (name, plugs) = match step {
            Step::UnplugDisk { disk } => (disk, false),
            Step::PlugDisk { disk } => (disk, true),
            _ => return Err("the step is about no disk".to_owned()),
        };
        let device = self.entries.iter().find(|entry| entry.spec.name == *name).map(|entry| entry.info.device.clone());
        let device = device.ok_or_else(|| format!("no disk is named `{name}`"))?;
        let is_changed = |entry: &&mut Entry| entry.info.device == device && (entry.shows == Shows::Gone) == plugs;
        if plugs {
            self.epoch += 1;
        }
        let epoch = self.epoch;
        let changed: Vec<&mut Entry> = self.entries.iter_mut().filter(is_changed).collect();
        if changed.is_empty() {
            return Err(format!("`{name}` is so already"));
        }
        for entry in changed {
            if plugs {
                entry.info.epoch = epoch;
                entry.shows = if entry.spec.root.is_some() { Shows::Mounted } else { Shows::NotMounted };
                self.disks.plug(entry.info.clone());
            } else {
                entry.shows = Shows::Gone;
                self.disks.unplug(&entry.info.id);
            }
        }
        Ok(())
    }

    /// An accepted act ended well: what the disks show from now on.
    pub(crate) fn acted(&mut self, zone: &str, act: DiskAct) {
        let Some(at) = self.entries.iter().position(|entry| entry.shows != Shows::Gone && entry.shown_as() == zone)
        else {
            return;
        };
        match act {
            DiskAct::Eject => {
                let device = self.entries[at].info.device.clone();
                self.entries
                    .iter_mut()
                    .filter(|entry| entry.info.device == device)
                    .for_each(|entry| entry.shows = Shows::Gone);
            }
            DiskAct::Unmount => self.entries[at].shows = Shows::NotMounted,
            DiskAct::Mount => self.entries[at].shows = Shows::Mounted,
        }
    }

    /// `FakeDisks::assert_kept`: a case fails when a refusal was never asked for.
    #[track_caller]
    pub(crate) fn assert_kept(&self) {
        self.disks.assert_kept();
    }
}

/// Whether `text` holds what no golden may: the id or the device of a fake disk, or the key of a zone not mounted.
pub(crate) fn holds_a_key(text: &str) -> bool {
    text.contains(UNMOUNTED) || text.contains(ID) || text.contains(DEVICE)
}

/// `ZoneAct` for a step's `DiskAct`.
pub(crate) fn zone_act(act: DiskAct) -> ZoneAct {
    match act {
        DiskAct::Eject => ZoneAct::Eject,
        DiskAct::Unmount => ZoneAct::Unmount,
        DiskAct::Mount => ZoneAct::Mount,
    }
}

fn kind_of(kind: DiskKind) -> VolumeKind {
    match kind {
        DiskKind::Internal => VolumeKind::Internal,
        DiskKind::External => VolumeKind::External,
        DiskKind::Removable => VolumeKind::Removable,
        DiskKind::Network => VolumeKind::Network,
        DiskKind::DiskImage => VolumeKind::DiskImage,
    }
}

/// What the system answers for `refusal`.
fn error_of(refusal: DiskRefusal) -> DiskError {
    match refusal {
        DiskRefusal::InUse => DiskError::InUse { program: None },
        DiskRefusal::InUseBy => DiskError::InUse { program: Some(HOLDER.to_owned()) },
        DiskRefusal::Refused => DiskError::Refused { detail: REASON.to_owned() },
        DiskRefusal::NoAnswer => DiskError::NoAnswer,
    }
}
