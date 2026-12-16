//! The disks' guard: which disks this build may eject, unmount and mount.

use std::fmt;
use std::sync::Arc;

use commander_core::{CancelToken, DiskError, DiskId, DiskInfo, DiskJudge, Disks, DisksWatcher, VolumeKind, ZoneAct};

/// Which disks this build may eject, unmount and mount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskRule {
    /// None: a dry run.
    Nothing,
    /// Disk images alone: a sandbox on the Mac's own disks.
    ImagesOnly,
    /// Every one: the disks are a test's.
    Simulated,
    /// Every one. The variant exists only in a release build.
    #[cfg(not(debug_assertions))]
    All,
}

/// The disks with their acts behind `rule`; what is listed is not guarded.
pub struct GuardedDisks {
    rule: DiskRule,
    disks: Arc<dyn Disks>,
}

impl GuardedDisks {
    /// Puts the acts of `disks` behind `rule`.
    pub fn new(rule: DiskRule, disks: Arc<dyn Disks>) -> GuardedDisks {
        GuardedDisks { rule, disks }
    }
}

impl fmt::Debug for GuardedDisks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GuardedDisks").field("rule", &self.rule).finish_non_exhaustive()
    }
}

impl Disks for GuardedDisks {
    fn list(&self) -> Vec<DiskInfo> {
        self.disks.list()
    }

    fn watch(&self, watcher: DisksWatcher) {
        self.disks.watch(watcher);
    }

    fn epoch_of(&self, device: u64) -> Option<u64> {
        self.disks.epoch_of(device)
    }

    /// `Nothing`: `Development`. `ImagesOnly`: the list the disks' act resolves the disk on; an id not listed is
    /// `Gone`; the disk, and for an eject every volume of its `device`, is a `DiskImage`, else `Development`. Otherwise
    /// the disks' own act.
    fn act(&self, disk: &DiskId, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError> {
        self.act_if(disk, act, cancel, &|_| Ok(()))
    }

    /// The rule and `judge` both judge the list the disks' own act resolves the disk on.
    fn act_if(
        &self,
        disk: &DiskId,
        act: ZoneAct,
        cancel: &CancelToken,
        judge: &DiskJudge<'_>,
    ) -> Result<(), DiskError> {
        match self.rule {
            DiskRule::Nothing => Err(DiskError::Development),
            DiskRule::ImagesOnly => self.disks.act_if(disk, act, cancel, &|list| {
                judge(list)?;
                images_only(list, disk, act)
            }),
            DiskRule::Simulated => self.disks.act_if(disk, act, cancel, judge),
            #[cfg(not(debug_assertions))]
            DiskRule::All => self.disks.act_if(disk, act, cancel, judge),
        }
    }
}

/// Whether `act` on `disk` touches disk images alone. A kind not told yet is not an image.
fn images_only(list: &[DiskInfo], disk: &DiskId, act: ZoneAct) -> Result<(), DiskError> {
    let info = list.iter().find(|info| info.id == *disk).ok_or(DiskError::Gone)?;
    let is_image = |info: &DiskInfo| info.kind == VolumeKind::DiskImage;
    let of_its_device = || list.iter().filter(|other| other.device == info.device);
    if is_image(info) && (act != ZoneAct::Eject || of_its_device().all(is_image)) {
        Ok(())
    } else {
        Err(DiskError::Development)
    }
}

#[cfg(test)]
mod tests;
