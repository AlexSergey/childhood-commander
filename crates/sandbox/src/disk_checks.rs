//! The checks of a case's disks, and of the steps about them.

use crate::case_file::{Case, CaseFile, CaseFileError, Step};
use crate::case_path::plain_name;
use crate::disk_spec::{DiskAct, DiskSpec};
use crate::phone_checks::{above, wrong_path};

/// Each disk can be simulated as it is written.
pub(crate) fn check_disks(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        for disk in &case.disks {
            if let Some(reason) = wrong_disk(case, disk) {
                return Err(bad_disk(case, &disk.name, reason));
            }
        }
    }
    Ok(())
}

/// Each step about a disk names one of the case, and each step about a zone names one a phone or a disk shows.
pub(crate) fn check_disk_steps(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        for step in &case.steps {
            match step {
                Step::UnplugDisk { disk } | Step::PlugDisk { disk } => check_named(case, disk)?,
                Step::ZoneAct { zone, act, .. } => {
                    check_zone(case, zone)?;
                    if *act == DiskAct::Mount {
                        check_has_root(case, zone)?;
                    }
                }
                Step::OpenZone { zone, .. } => check_zone(case, zone)?,
                _ => {}
            }
        }
    }
    Ok(())
}

fn check_named(case: &Case, name: &str) -> Result<(), CaseFileError> {
    let mut named = case.disks.iter().filter(|disk| disk.name == name);
    let Some(disk) = named.next() else {
        return Err(CaseFileError::UnknownDisk { case: case.name.clone(), disk: name.to_owned() });
    };
    if named.next().is_some() {
        return Err(bad_disk(case, name, format!("two disks are named `{name}`")));
    }
    check_root_of(case, disk)
}

fn check_root_of(case: &Case, disk: &DiskSpec) -> Result<(), CaseFileError> {
    if disk.root.is_none() {
        return Err(bad_disk(case, &disk.name, NO_ROOT.to_owned()));
    }
    Ok(())
}

fn check_has_root(case: &Case, zone: &str) -> Result<(), CaseFileError> {
    match case.disks.iter().find(|disk| disk.shows(zone, &case.disks)) {
        Some(disk) => check_root_of(case, disk),
        None => Ok(()),
    }
}

const NO_ROOT: &str = "a disk without a root is never mounted or plugged by a step";

/// A step names a zone of the case: a phone's or a disk's.
fn check_zone(case: &Case, zone: &str) -> Result<(), CaseFileError> {
    let is_known = case.phones.iter().any(|phone| phone.shows(zone))
        || case.disks.iter().any(|disk| disk.shows(zone, &case.disks));
    if is_known { Ok(()) } else { Err(CaseFileError::UnknownZone { case: case.name.clone(), zone: zone.to_owned() }) }
}

fn bad_disk(case: &Case, disk: &str, reason: String) -> CaseFileError {
    CaseFileError::BadDisk { case: case.name.clone(), disk: disk.to_owned(), reason }
}

fn wrong_disk(case: &Case, disk: &DiskSpec) -> Option<String> {
    if !plain_name(&disk.name) {
        return Some(format!("`{}` is not a plain name", disk.name));
    }
    if let Some(root) = &disk.root {
        if let Some(reason) = wrong_root(case, root) {
            return Some(reason);
        }
    } else if disk.read_only {
        return Some("a disk that is not mounted is not read only".to_owned());
    } else if disk.space.is_some() {
        return Some("a disk that is not mounted has no space".to_owned());
    }
    if disk.space.is_some_and(|space| space.free > space.total) {
        return Some("`free` is more than `total`".to_owned());
    }
    wrong_among_disks(case, disk)
}

/// The root is a plain relative path to a folder the case lays out.
fn wrong_root(case: &Case, root: &str) -> Option<String> {
    if let Some(reason) = wrong_path(root) {
        return Some(reason);
    }
    (!is_laid_out(case, root)).then(|| format!("the root `{root}` is no folder of the case"))
}

/// Whether `root` below `home/` is a folder the case makes, or one above what it lays out.
fn is_laid_out(case: &Case, root: &str) -> bool {
    let wanted = format!("home/{root}");
    let laid_out = case
        .dirs
        .iter()
        .map(|dir| dir.path.as_str())
        .chain(case.files.iter().map(|file| file.path.as_str()))
        .chain(case.links.iter().map(|link| link.path.as_str()))
        .chain(case.fifos.iter().map(|fifo| fifo.path.as_str()));
    let made = case.dirs.iter().map(|dir| dir.path.as_str());
    laid_out.flat_map(above).chain(made).any(|folder| folder == wanted)
}

/// What the disk's name and root say against the other disks of the case.
fn wrong_among_disks(case: &Case, disk: &DiskSpec) -> Option<String> {
    for other in case.disks.iter().filter(|other| !std::ptr::eq(*other, disk)) {
        if let (Some(root), Some(other_root)) = (&disk.root, &other.root) {
            if root == other_root {
                return Some(format!("two disks have the root `{root}`"));
            }
            if other_root.starts_with(&format!("{root}/")) {
                return Some(format!("the root `{other_root}` is inside the root `{root}`"));
            }
        }
        if let Some(act) = disk.refuses.keys().find(|act| other.refuses.contains_key(act)) {
            return Some(format!("two disks refuse the act `{}`", format!("{act:?}").to_lowercase()));
        }
        if other.name == disk.name {
            if disk.root.is_none() || other.root.is_none() {
                return Some(format!("two disks named `{}` are not both mounted", disk.name));
            }
            if disk.last_part() == other.last_part() {
                let last = disk.last_part().unwrap_or_default();
                return Some(format!("two disks named `{}` have one last part of their roots, `{last}`", disk.name));
            }
        }
    }
    None
}
