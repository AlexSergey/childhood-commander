//! What an act on a disk asks of macOS, and how long its answer is waited for.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use commander_core::{CancelToken, DiskError, DiskId, DiskInfo, VolumeKind, ZoneAct};

use super::errors::unmount_error;
use crate::ffi::acts::{UnmountFailure, program_name};

/// How long an act may take: a stick writes its cache first.
const ACT: Duration = Duration::from_secs(60);
/// How often a waiting act looks at its token.
pub(super) const LOOK: Duration = Duration::from_millis(250);

/// The looks an act has left.
pub(super) struct Patience<'a> {
    looks: u32,
    cancel: &'a CancelToken,
}

impl<'a> Patience<'a> {
    /// The looks of `ACT`, `LOOK` apart.
    pub(super) fn new(cancel: &'a CancelToken) -> Self {
        let looks = u32::try_from(ACT.as_millis() / LOOK.as_millis()).unwrap_or(u32::MAX);
        Self { looks, cancel }
    }

    /// `Cancelled` once the token is set, `NoAnswer` with no look left; else one look is taken.
    pub(super) fn look(&mut self) -> Result<(), DiskError> {
        self.heard()?;
        self.looks = self.looks.checked_sub(1).ok_or(DiskError::NoAnswer)?;
        Ok(())
    }

    /// `Cancelled` once the token is set; takes no look.
    pub(super) fn heard(&self) -> Result<(), DiskError> {
        if self.cancel.is_cancelled() { Err(DiskError::Cancelled) } else { Ok(()) }
    }
}

/// What an act needs of macOS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    /// The volume at `root`; with `whole_disk` every volume of its disk, and then the disk's eject.
    Unmount { root: PathBuf, whole_disk: bool },
    /// The volume of this short name.
    Mount { disk: String },
    /// Mounted already.
    Nothing,
}

/// Pure: what `act` on `disk` asks for, from the list of now. The Mac's own disks are never asked for, nor for an eject
/// a disk one of whose volumes is.
pub(super) fn asked(list: &[DiskInfo], disk: &DiskId, act: ZoneAct) -> Result<Asked, DiskError> {
    let info = list.iter().find(|info| info.id == *disk).ok_or(DiskError::Gone)?;
    let is_macs = |info: &DiskInfo| info.startup || info.kind == VolumeKind::Internal;
    let of_its_device = || list.iter().filter(|other| other.device == info.device);
    if is_macs(info) || (act == ZoneAct::Eject && of_its_device().any(is_macs)) {
        return Err(DiskError::Unsupported);
    }
    match (act, &info.root) {
        (ZoneAct::Eject, Some(root)) => {
            Ok(Asked::Unmount { root: root.clone(), whole_disk: info.kind != VolumeKind::Network })
        }
        (ZoneAct::Unmount, Some(root)) => Ok(Asked::Unmount { root: root.clone(), whole_disk: false }),
        (ZoneAct::Eject | ZoneAct::Unmount, None) => Err(DiskError::Gone),
        (ZoneAct::Mount, None) => Ok(Asked::Mount { disk: disk.as_str().to_owned() }),
        (ZoneAct::Mount, Some(_)) => Ok(Asked::Nothing),
    }
}

/// The unmount's answer, waited for with `patience`, a look before each slice: an answer that comes after the last
/// look is not taken.
pub(super) fn answer_of(
    answers: &Receiver<Result<(), UnmountFailure>>,
    slice: Duration,
    patience: &mut Patience<'_>,
) -> Result<(), DiskError> {
    loop {
        patience.look()?;
        match answers.recv_timeout(slice) {
            Ok(said) => return said.map_err(|failure| unmount_error(failure, program_name)),
            Err(RecvTimeoutError::Timeout) => {}
            // The system let go of the block without a word: it may still do it.
            Err(RecvTimeoutError::Disconnected) => return Err(DiskError::NoAnswer),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::time::Duration;

    use commander_core::{CancelToken, DiskError, DiskId, DiskInfo, VolumeKind, ZoneAct};
    use commander_testing::{disk, startup_volume};

    use super::{Asked, Patience, answer_of, asked};

    const ACTS: [ZoneAct; 3] = [ZoneAct::Eject, ZoneAct::Unmount, ZoneAct::Mount];

    fn startup() -> DiskInfo {
        startup_volume(Path::new("/"), "Macintosh")
    }

    /// A volume of the whole disk `device`, mounted at `/Volumes/<id>`.
    fn volume(id: &str, device: &str, kind: VolumeKind) -> DiskInfo {
        let root = PathBuf::from("/Volumes").join(id);
        DiskInfo { device: device.to_owned(), ..disk(&root, id, kind) }
    }

    fn not_mounted(info: DiskInfo) -> DiskInfo {
        DiskInfo { root: None, ..info }
    }

    fn unmount(root: &str, whole_disk: bool) -> Asked {
        Asked::Unmount { root: PathBuf::from(root), whole_disk }
    }

    fn patience(looks: u32, cancel: &CancelToken) -> Patience<'_> {
        Patience { looks, cancel }
    }

    mod negative {
        use super::*;

        #[test]
        fn the_startup_disk_is_never_asked_for() {
            let list = [startup()];
            for act in ACTS {
                assert_eq!(asked(&list, &startup().id, act), Err(DiskError::Unsupported), "{act:?}");
            }
        }

        #[test]
        fn an_internal_disk_is_never_asked_for() {
            let inside = volume("disk1s1", "disk1", VolumeKind::Internal);
            let list = [startup(), inside.clone(), not_mounted(volume("disk1s2", "disk1", VolumeKind::Internal))];
            for act in ACTS {
                assert_eq!(asked(&list, &inside.id, act), Err(DiskError::Unsupported), "{act:?}");
                assert_eq!(asked(&list, &DiskId::new("disk1s2"), act), Err(DiskError::Unsupported), "{act:?}");
            }
        }

        #[test]
        fn an_eject_is_refused_when_one_volume_of_the_disk_is_internal() {
            let outside = volume("disk4s1", "disk4", VolumeKind::External);
            let list = [startup(), outside.clone(), volume("disk4s2", "disk4", VolumeKind::Internal)];

            assert_eq!(asked(&list, &outside.id, ZoneAct::Eject), Err(DiskError::Unsupported));
            assert_eq!(asked(&list, &outside.id, ZoneAct::Unmount), Ok(unmount("/Volumes/disk4s1", false)));
        }

        #[test]
        fn a_disk_not_listed_is_gone() {
            let list = [startup(), volume("disk4s1", "disk4", VolumeKind::Removable)];
            for act in ACTS {
                assert_eq!(asked(&list, &DiskId::new("disk5s1"), act), Err(DiskError::Gone), "{act:?}");
            }
        }

        #[test]
        fn an_eject_of_a_volume_not_mounted_is_gone() {
            let stick = not_mounted(volume("disk4s1", "disk4", VolumeKind::Removable));
            let list = [startup(), stick.clone()];

            assert_eq!(asked(&list, &stick.id, ZoneAct::Eject), Err(DiskError::Gone));
            assert_eq!(asked(&list, &stick.id, ZoneAct::Unmount), Err(DiskError::Gone));
        }

        #[test]
        fn a_cancelled_act_is_heard_at_the_next_look() {
            let cancel = CancelToken::new();
            let mut patience = patience(u32::MAX, &cancel);
            assert_eq!(patience.look(), Ok(()));
            let (_answer, answers) = mpsc::channel();

            cancel.cancel();

            assert_eq!(patience.look(), Err(DiskError::Cancelled));
            assert_eq!(answer_of(&answers, Duration::ZERO, &mut patience), Err(DiskError::Cancelled));
        }

        #[test]
        fn a_cancel_is_heard_between_looks_without_taking_one() {
            let cancel = CancelToken::new();
            let patience = patience(1, &cancel);
            assert_eq!(patience.heard(), Ok(()));
            assert_eq!(patience.looks, 1);

            cancel.cancel();

            assert_eq!(patience.heard(), Err(DiskError::Cancelled));
            assert_eq!(patience.looks, 1);
        }

        #[test]
        fn an_act_without_an_answer_ends_after_its_looks() {
            let cancel = CancelToken::new();
            let (_answer, answers) = mpsc::channel();

            assert_eq!(answer_of(&answers, Duration::ZERO, &mut patience(0, &cancel)), Err(DiskError::NoAnswer));
            let mut three = patience(3, &cancel);
            assert_eq!(answer_of(&answers, Duration::ZERO, &mut three), Err(DiskError::NoAnswer));
            assert_eq!(three.looks, 0);
        }

        #[test]
        fn a_late_answer_is_dropped() {
            let cancel = CancelToken::new();
            let (answer, answers) = mpsc::channel();
            answer.send(Ok(())).unwrap();

            assert_eq!(answer_of(&answers, Duration::ZERO, &mut patience(0, &cancel)), Err(DiskError::NoAnswer));
            drop(answers);
            // What the block does with an answer nobody waits for: nothing.
            assert!(answer.send(Ok(())).is_err());
        }
    }

    mod positive {
        use super::*;
        use crate::ffi::acts::UnmountFailure;

        #[test]
        fn an_eject_asks_for_the_whole_disk() {
            let stick = volume("disk4s1", "disk4", VolumeKind::Removable);
            let list = [startup(), stick.clone(), volume("disk4s2", "disk4", VolumeKind::Removable)];

            assert_eq!(asked(&list, &stick.id, ZoneAct::Eject), Ok(unmount("/Volumes/disk4s1", true)));
        }

        #[test]
        fn an_eject_of_a_network_volume_asks_for_it_alone() {
            let share = volume("/Volumes/share", "/Volumes/share", VolumeKind::Network);
            let list = [startup(), share.clone()];

            assert_eq!(asked(&list, &share.id, ZoneAct::Eject), Ok(unmount("/Volumes/share", false)));
        }

        #[test]
        fn an_unmount_asks_for_the_volume_alone() {
            let image = volume("disk6s1", "disk6", VolumeKind::DiskImage);
            let list = [startup(), image.clone()];

            assert_eq!(asked(&list, &image.id, ZoneAct::Unmount), Ok(unmount("/Volumes/disk6s1", false)));
        }

        #[test]
        fn a_mount_asks_by_the_short_name() {
            let stick = not_mounted(volume("disk4s1", "disk4", VolumeKind::Removable));
            let list = [startup(), stick.clone()];

            assert_eq!(asked(&list, &stick.id, ZoneAct::Mount), Ok(Asked::Mount { disk: "disk4s1".to_owned() }));
        }

        #[test]
        fn a_volume_mounted_already_needs_nothing() {
            let stick = volume("disk4s1", "disk4", VolumeKind::Removable);
            let list = [startup(), stick.clone()];

            assert_eq!(asked(&list, &stick.id, ZoneAct::Mount), Ok(Asked::Nothing));
        }

        #[test]
        fn an_answer_in_time_is_taken() {
            let cancel = CancelToken::new();
            let (answer, answers) = mpsc::channel();
            answer.send(Ok(())).unwrap();
            let refused = UnmountFailure {
                domain: "NSCocoaErrorDomain".to_owned(),
                code: 768,
                process: None,
                detail: "No.".to_owned(),
            };
            answer.send(Err(refused)).unwrap();

            assert_eq!(answer_of(&answers, Duration::ZERO, &mut patience(1, &cancel)), Ok(()));
            let refused = DiskError::Refused { detail: "No.".to_owned() };
            assert_eq!(answer_of(&answers, Duration::ZERO, &mut patience(1, &cancel)), Err(refused));
        }
    }
}
