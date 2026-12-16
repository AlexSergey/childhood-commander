//! The names the volumes' zones are shown by.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::Path;

use commander_core::DiskInfo;

/// The name of each of `disks`, in their order: the label. Where several have one name, each of them shows the last
/// part of its mount point, which the system keeps apart (`CARD`, `CARD 1`); where names are equal then too, its whole
/// mount point. One without a last part (`/`) keeps its label.
pub(super) fn names_of(disks: &[DiskInfo]) -> Vec<String> {
    let labels = disks.iter().map(|disk| disk.label.clone()).collect();
    let by_last_part = told_apart(labels, disks, |root| root.file_name().map(OsStr::to_string_lossy));
    told_apart(by_last_part, disks, |root| root.file_name().map(|_| root.to_string_lossy()))
}

/// The name of each of `not_mounted`, in their order: the label; where another of `disks` has that label too, the label
/// and the system's short name (`CARD (disk4s1)`), as nothing else tells them apart.
pub(super) fn names_of_not_mounted(not_mounted: &[DiskInfo], disks: &[DiskInfo]) -> Vec<String> {
    let is_shared = |one: &DiskInfo| disks.iter().any(|other| other.id != one.id && other.label == one.label);
    let name = |disk: &DiskInfo| {
        if is_shared(disk) { format!("{} ({})", disk.label, disk.id.as_str()) } else { disk.label.clone() }
    };
    not_mounted.iter().map(name).collect()
}

/// `names`, each that stands there more than once put in the words of `say`, where it has some.
fn told_apart(names: Vec<String>, disks: &[DiskInfo], say: impl Fn(&Path) -> Option<Cow<'_, str>>) -> Vec<String> {
    let mut times: BTreeMap<String, usize> = BTreeMap::new();
    for name in &names {
        *times.entry(name.clone()).or_default() += 1;
    }
    let is_shared = |name: &String| times.get(name).is_some_and(|times| *times > 1);
    let shown = |(name, disk): (String, &DiskInfo)| {
        let said = disk.root.as_deref().filter(|_| is_shared(&name)).and_then(&say).map(Cow::into_owned);
        said.unwrap_or(name)
    };
    names.into_iter().zip(disks).map(shown).collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use commander_core::{DiskId, DiskInfo, VolumeKind};
    use commander_testing::{disk, startup_volume};

    use super::names_of;

    /// A volume of `label` at `root`, with an id of its own.
    fn volume(root: &str, label: &str) -> DiskInfo {
        DiskInfo { id: DiskId::new(root), ..disk(Path::new(root), label, VolumeKind::Removable) }
    }

    mod negative {
        use super::*;

        #[test]
        fn two_of_one_label_show_their_mount_points() {
            let disks = [volume("/Volumes/CARD", "CARD"), volume("/Volumes/CARD 1", "CARD"), volume("/Volumes/X", "X")];

            assert_eq!(names_of(&disks), ["CARD", "CARD 1", "X"]);
        }

        #[test]
        fn the_startup_disk_keeps_its_label_beside_one_of_the_same() {
            let startup = startup_volume(Path::new("/"), "Macintosh HD");
            let beside = [startup.clone(), volume("/Volumes/Macintosh HD 1", "Macintosh HD")];
            let in_the_home = [startup, volume("/Users/me/Macintosh HD", "Macintosh HD")];

            assert_eq!(names_of(&beside), ["Macintosh HD", "Macintosh HD 1"]);
            assert_eq!(names_of(&in_the_home), ["Macintosh HD", "/Users/me/Macintosh HD"]);
        }

        #[test]
        fn one_label_and_one_last_part_show_the_whole_path() {
            let disks = [volume("/Volumes/CARD", "CARD"), volume("/Users/me/CARD", "CARD"), volume("/Volumes/X", "X")];

            assert_eq!(names_of(&disks), ["/Volumes/CARD", "/Users/me/CARD", "X"]);
        }

        #[test]
        fn a_last_part_that_is_the_label_of_another_shows_the_whole_path() {
            let disks = [
                volume("/Volumes/CARD", "CARD"),
                volume("/Volumes/CARD 1", "CARD"),
                volume("/Volumes/CARD 1 1", "CARD 1"),
            ];

            assert_eq!(names_of(&disks), ["CARD", "/Volumes/CARD 1", "/Volumes/CARD 1 1"]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_label_alone_is_the_name() {
            let disks = [startup_volume(Path::new("/"), "Macintosh HD"), volume("/Users/me/mnt", "CARD")];

            assert_eq!(names_of(&disks), ["Macintosh HD", "CARD"]);
        }
    }
}
