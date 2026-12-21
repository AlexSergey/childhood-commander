//! What is listed of the disks, and which mount is the one seen before: pure rules on the mount table and on what
//! `DiskArbitration` said.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use commander_core::{DiskId, DiskInfo, VolumeKind};

use crate::ffi::disks::{Described, Mount, Notice};

/// The type of an EFI partition, in the two ways the system writes it.
const EFI: [&str; 2] = ["EFI", "C12A7328-F81F-11D2-BA4B-00A0C93EC93B"];
/// The APFS volumes the system makes for itself.
const SYSTEM_VOLUMES: [&str; 4] = ["Preboot", "Recovery", "VM", "Update"];
/// The content of an APFS container the system makes of a partition: a whole disk of its own, on no disk of its own.
const SYNTHESIZED: &str = "EF57347C-0000-11AA-AA11-00306543ECAC";

/// What is known of the disks: the mounts, the descriptions, the list made of both.
#[derive(Debug, Default)]
pub(crate) struct Table {
    /// The last one read, one mount a root.
    mounts: Vec<Mount>,
    described: BTreeMap<String, Described>,
    startup_name: Option<String>,
    /// The disks that left or were described at another path since the last look.
    moved: BTreeSet<String>,
    at_roots: BTreeMap<PathBuf, Seen>,
    /// The volumes not mounted, by id, listed or not yet.
    not_mounted: BTreeMap<String, NotMounted>,
    /// How long a volume stays not mounted before it is listed: one just plugged in, or unmounted on its way to an
    /// eject, is so for a moment, and its tab would come and go.
    settle: Duration,
    /// The volumes whose unmount was asked for here: listed as soon as they are not mounted, before the notice that
    /// takes their path away, until mounted again.
    unmounted_here: BTreeSet<String>,
    /// When a volume not listed yet for the settle is due; `None` when none waits.
    due: Option<Instant>,
    last_epoch: u64,
    list: Vec<DiskInfo>,
}

/// A volume not mounted as the last look found it.
#[derive(Clone, Copy, Debug)]
struct NotMounted {
    epoch: u64,
    /// Since when it is not mounted.
    since: Instant,
}

/// A mount as the last look found it.
#[derive(Debug)]
struct Seen {
    epoch: u64,
    device: i32,
    /// The disk it was joined to; `None` while nothing was said of it.
    disk: Option<String>,
}

impl Table {
    /// The list of the mounts alone, kinds by their flags, at `now`; a volume not mounted is listed once it stayed so
    /// for `settle`. `None` when no mount is the startup disk (`MNT_ROOTFS`).
    pub(crate) fn of(
        mounts: Vec<Mount>,
        startup_name: Option<String>,
        settle: Duration,
        now: Instant,
    ) -> Option<Table> {
        let mut table = Table { startup_name, settle, ..Table::default() };
        table.look(mounts, now).then_some(table)
    }

    /// Keeps what a notice says; the list changes with the next `look`.
    pub(crate) fn hear(&mut self, notice: Notice) {
        match notice {
            Notice::There(now) => {
                let before = self.described.get(&now.id).and_then(|before| before.path.as_ref());
                // The path that an unmount asked for here took away: the volume is listed as not mounted since.
                let unmounted_here = now.path.is_none() && self.unmounted_here.contains(&now.id);
                if !unmounted_here && before.is_some_and(|before| now.path.as_ref() != Some(before)) {
                    self.moved.insert(now.id.clone());
                }
                self.described.insert(now.id.clone(), now);
            }
            Notice::Left { id } => {
                self.described.remove(&id);
                self.moved.insert(id);
            }
        }
    }

    /// The list made anew at `now`; whether it differs from the one before. Mounts without a startup disk change
    /// nothing.
    pub(crate) fn look(&mut self, mounts: Vec<Mount>, now: Instant) -> bool {
        if !mounts.iter().any(is_startup) {
            self.not_read(now);
            return false;
        }
        self.mounts = topmost(mounts);
        // A volume known by its path alone is gone with its mount, and the next one there is another.
        self.described.retain(|id, _| !id.starts_with('/') || self.mounts.iter().any(|mount| mount.root == *id));
        let mounted = self.mounted_ids();
        let described = &self.described;
        self.unmounted_here.retain(|id| described.contains_key(id) && !mounted.contains(id));
        let mut last_epoch = self.last_epoch;
        let (mut list, at_roots) = self.mounted(&mut last_epoch);
        let (others, not_mounted, due) = self.others(&mounted, &mut last_epoch, now);
        list.extend(others);
        let differs = list != self.list;
        self.moved.clear();
        (self.last_epoch, self.at_roots, self.not_mounted, self.due, self.list) =
            (last_epoch, at_roots, not_mounted, due, list);
        differs
    }

    pub(crate) fn list(&self) -> &[DiskInfo] {
        &self.list
    }

    /// How long from `now` until a volume not listed yet for the settle is due; `None` when none waits.
    pub(crate) fn wait(&self, now: Instant) -> Option<Duration> {
        self.due.map(|due| due.saturating_duration_since(now))
    }

    /// The mount table could not be read at `now`: what is due is looked at again no sooner than the settle.
    pub(crate) fn not_read(&mut self, now: Instant) {
        self.due = put_off(self.due, now, self.settle);
    }

    /// Its unmount was asked for here: the volume is listed as soon as it is not mounted, which is what was asked.
    pub(crate) fn unmounted_here(&mut self, id: &DiskId) {
        self.unmounted_here.insert(id.as_str().to_owned());
    }

    /// The epoch of the listed mount whose file system has the device number `device`, as `st_dev` gives it. A mount
    /// left out of the list, and one gone, has none.
    pub(crate) fn epoch_of(&self, device: u64) -> Option<u64> {
        let is_on = |seen: &&Seen| i64::from(seen.device).cast_unsigned() == device;
        self.at_roots.values().find(is_on).map(|seen| seen.epoch)
    }

    /// The mount the listed disk `id` was made of.
    pub(crate) fn mount_of(&self, id: &DiskId) -> Option<&Mount> {
        let root = self.list.iter().find(|disk| disk.id == *id)?.root.as_ref()?;
        at_root(&self.mounts, root)
    }

    #[cfg(test)]
    pub(super) fn mounts(&self) -> &[Mount] {
        &self.mounts
    }

    #[cfg(test)]
    pub(super) fn described(&self) -> impl Iterator<Item = &Described> {
        self.described.values()
    }

    /// The startup disk, then the other mounts by path.
    fn mounted(&self, last_epoch: &mut u64) -> (Vec<DiskInfo>, BTreeMap<PathBuf, Seen>) {
        let mut seen = BTreeMap::new();
        let mut list = Vec::new();
        for mount in self.mounts.iter().filter(|mount| !is_hidden(mount)) {
            let described = self.described_at(mount);
            let disk = described.map(|described| described.id.clone());
            let same = self.at_roots.get(&mount.root).filter(|seen| seen.is_still(mount, disk.as_ref(), &self.moved));
            let epoch = same.map_or_else(|| next(last_epoch), |seen| seen.epoch);
            list.push(self.mounted_info(mount, described, epoch));
            seen.insert(mount.root.clone(), Seen { epoch, device: mount.device, disk });
        }
        list.sort_by(|one, other| other.startup.cmp(&one.startup).then_with(|| one.root.cmp(&other.root)));
        (list, seen)
    }

    /// The ids of the described volumes that are mounted; the hidden mounts too: what is mounted out of sight is not
    /// offered as one that is not.
    fn mounted_ids(&self) -> BTreeSet<String> {
        self.mounts.iter().filter_map(|mount| Some(self.described_at(mount)?.id.clone())).collect()
    }

    /// The volumes a connected disk has and nobody mounted, by id, those that stayed so for the settle; all of them as
    /// they are known now, and when the first of those not listed yet is due.
    fn others(
        &self,
        mounted: &BTreeSet<String>,
        last_epoch: &mut u64,
        now: Instant,
    ) -> (Vec<DiskInfo>, BTreeMap<String, NotMounted>, Option<Instant>) {
        let mut known = BTreeMap::new();
        let mut list = Vec::new();
        let mut due: Option<Instant> = None;
        for described in self.described.values() {
            let id = &described.id;
            if !can_be_mounted(described, self.unmounted_here.contains(id)) {
                continue;
            }
            if mounted.contains(id) {
                continue;
            }
            let same = self.not_mounted.get(id).copied().filter(|_| !self.moved.contains(id));
            let not_mounted = same.unwrap_or_else(|| NotMounted { epoch: next(last_epoch), since: now });
            known.insert(id.clone(), not_mounted);
            let NotMounted { epoch, since } = not_mounted;
            if !self.unmounted_here.contains(id) && !is_told(since, now, self.settle) {
                if let Some(at) = since.checked_add(self.settle) {
                    due = Some(due.map_or(at, |due| due.min(at)));
                }
                continue;
            }
            list.push(DiskInfo {
                id: DiskId::new(id),
                device: self.device_of(described),
                label: name_of(described).unwrap_or(id).to_owned(),
                kind: described.description.kind(),
                root: None,
                epoch,
                read_only: false,
                startup: false,
                uuid: described.uuid.clone(),
            });
        }
        (list, known, due)
    }

    /// What the system said of `mount`, joined by the path, else by the short name: what a file system of the user
    /// space writes as its source is not sure to be `/dev/...`.
    pub(super) fn described_at(&self, mount: &Mount) -> Option<&Described> {
        let named = mount.disk.as_ref().and_then(|disk| self.described.get(disk));
        let is_there = |described: &&Described| described.path.as_ref() == Some(&mount.root);
        named.filter(is_there).or_else(|| self.described.values().find(is_there)).or(named)
    }

    /// The physical whole disk `described` is on, which an eject takes with every partition on it: of an APFS volume
    /// the disk that holds its container, not the container. Told by the device the system says each disk is on; the
    /// whole disk of its own where that disk is not described, or nothing is said of the device.
    fn device_of(&self, described: &Described) -> String {
        let is_physical = |other: &&Described| {
            other.on_device.is_some()
                && other.on_device == described.on_device
                && other.whole.as_ref() == Some(&other.id)
                && other.content.as_deref() != Some(SYNTHESIZED)
        };
        let physical = self.described.values().filter(is_physical).map(|other| other.id.as_str()).min();
        physical.map_or_else(|| whole_of(described), str::to_owned)
    }

    fn mounted_info(&self, mount: &Mount, described: Option<&Described>, epoch: u64) -> DiskInfo {
        let root = mount.root.to_string_lossy();
        let id = described.map(|described| &described.id).or(mount.disk.as_ref()).map_or(&*root, String::as_str);
        let startup = is_startup(mount);
        let own_name = if startup { self.startup_name.as_deref() } else { None };
        let label = described
            .and_then(name_of)
            .or(own_name)
            .or_else(|| mount.root.file_name().and_then(OsStr::to_str))
            .unwrap_or(id);
        DiskInfo {
            id: DiskId::new(id),
            device: described.map_or_else(|| id.to_owned(), |described| self.device_of(described)),
            label: label.to_owned(),
            kind: kind_of(mount, described),
            root: Some(mount.root.clone()),
            epoch,
            // The system's own volume is sealed, the user's files under it are not.
            read_only: has(mount, libc::MNT_RDONLY) && !startup,
            startup,
            // The startup disk is told by its key, `/`.
            uuid: described.filter(|_| !startup).and_then(|described| described.uuid.clone()),
        }
    }
}

impl Seen {
    /// Whether `mount`, joined to `disk`, is the one seen at its root: on one device, and its disk neither another one
    /// nor gone in between. A first description makes it no other.
    fn is_still(&self, mount: &Mount, disk: Option<&String>, moved: &BTreeSet<String>) -> bool {
        let gone = |disk: Option<&String>| disk.is_some_and(|disk| moved.contains(disk));
        let one_disk = self.disk.is_none() || self.disk.as_ref() == disk;
        self.device == mount.device && one_disk && !gone(disk) && !gone(mount.disk.as_ref())
    }
}

/// Pure: whether a volume not mounted `since` is listed at `now`: once it stayed so for `settle`.
fn is_told(since: Instant, now: Instant, settle: Duration) -> bool {
    now.saturating_duration_since(since) >= settle
}

/// Pure: when what is `due` is looked at after a look at `now` that could not read the mount table: not before `settle`
/// passed, so that a table that cannot be read is never read again in a spin; nothing due stays so.
fn put_off(due: Option<Instant>, now: Instant, settle: Duration) -> Option<Instant> {
    due.map(|due| now.checked_add(settle).map_or(due, |later| due.max(later)))
}

/// Pure: the list as it is shown while the disks `ejecting` are under eject: their volumes are unmounted one after the
/// other before the disk goes, and none of them is shown as not mounted for that moment.
pub(crate) fn shown(list: &[DiskInfo], ejecting: &[String]) -> Vec<DiskInfo> {
    let is_leaving = |disk: &DiskInfo| disk.root.is_none() && ejecting.contains(&disk.device);
    list.iter().filter(|disk| !is_leaving(disk)).cloned().collect()
}

/// Pure: at `was.root` is still that mount, by its `device` and its `disk`.
pub(crate) fn is_still(was: &Mount, now: &[Mount]) -> bool {
    at_root(now, &was.root).is_some_and(|mount| mount.device == was.device && mount.disk == was.disk)
}

/// The mount at `root`: the last one there covers those before.
pub(super) fn at_root<'a>(mounts: &'a [Mount], root: &Path) -> Option<&'a Mount> {
    mounts.iter().rev().find(|mount| mount.root == root)
}

/// A number not used before.
fn next(last: &mut u64) -> u64 {
    *last += 1;
    *last
}

pub(super) fn has(mount: &Mount, flag: libc::c_int) -> bool {
    mount.flags & flag.cast_unsigned() != 0
}

pub(super) fn is_startup(mount: &Mount) -> bool {
    has(mount, libc::MNT_ROOTFS)
}

/// The startup disk never is, though its mount is a snapshot.
pub(super) fn is_hidden(mount: &Mount) -> bool {
    let dotted = mount.root.file_name().is_some_and(|name| name.as_bytes().starts_with(b"."));
    !is_startup(mount) && (has(mount, libc::MNT_DONTBROWSE) || has(mount, libc::MNT_SNAPSHOT) || dotted)
}

/// One mount a root: a later one covers those before it.
fn topmost(mounts: Vec<Mount>) -> Vec<Mount> {
    let by_root: BTreeMap<PathBuf, Mount> = mounts.into_iter().map(|mount| (mount.root.clone(), mount)).collect();
    by_root.into_values().collect()
}

pub(super) fn kind_of(mount: &Mount, described: Option<&Described>) -> VolumeKind {
    if !has(mount, libc::MNT_LOCAL) {
        return VolumeKind::Network;
    }
    described.map_or(VolumeKind::Internal, |described| described.description.kind())
}

/// The whole disk `described` is on as the system says it: of an APFS volume, its container.
pub(super) fn whole_of(described: &Described) -> String {
    described.whole.as_ref().unwrap_or(&described.id).clone()
}

fn name_of(described: &Described) -> Option<&str> {
    described.description.label.as_deref().filter(|label| !label.is_empty())
}

/// Whether a volume is offered while it is not mounted: the Mac's own disk and what the system keeps for itself are
/// not. One whose unmount was asked for here is, though its description still has the path until the notice of it.
fn can_be_mounted(described: &Described, unmounted_here: bool) -> bool {
    let is_efi = described.content.as_deref().is_some_and(|content| EFI.contains(&content));
    let is_systems = described.file_system.as_deref() == Some("apfs")
        && described.description.label.as_deref().is_some_and(|label| SYSTEM_VOLUMES.contains(&label));
    described.mountable
        && (described.path.is_none() || unmounted_here)
        && described.description.internal != Some(true)
        && !is_efi
        && !is_systems
}

#[cfg(test)]
mod tests;
