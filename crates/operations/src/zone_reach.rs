//! How far an operation may reach when a side of it is not on the disk, and the token of one zone and one item.

use std::fmt;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    OPERATION_REFUSED_DEVELOPMENT, Text, TextArg, ZoneFiles, ZoneItem, ZoneKey, ZonePlace, core_text,
};

use crate::reach::plain;
use crate::{Reach, ReachError, Role};

/// How far an operation may reach when a side of it is not on the disk.
#[derive(Clone, Debug)]
pub struct ZoneReach {
    disk: Reach,
    zones: ZoneRule,
}

/// Which zones off the disk may be changed. It never says anything of a path of the Mac's.
#[derive(Clone)]
pub enum ZoneRule {
    /// No zone off the disk may be changed; reading it is allowed.
    ReadOnly,
    /// Only the zones the closure names: the tests' own phone.
    Only(Arc<dyn Fn(&ZoneKey) -> bool + Send + Sync>),
    /// Every zone. The variant exists only in a release build.
    #[cfg(not(debug_assertions))]
    All,
}

/// The variant's name alone.
impl fmt::Debug for ZoneRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ZoneRule::ReadOnly => "ReadOnly",
            ZoneRule::Only(_) => "Only",
            #[cfg(not(debug_assertions))]
            ZoneRule::All => "All",
        })
    }
}

/// A zone of a run and its files, bound once: what is admitted for one zone never acts on another.
#[derive(Clone)]
pub(crate) struct ZoneSide {
    pub(crate) place: ZonePlace,
    pub(crate) files: Arc<dyn ZoneFiles>,
}

/// A zone and an item (or a new path) admitted for one act. Not `Clone`.
pub(crate) struct ZoneAdmitted {
    key: ZoneKey,
    files: Arc<dyn ZoneFiles>,
    target: Target,
}

enum Target {
    /// An item that is there.
    Item(ZoneItem),
    /// A name to be made or taken.
    New(PathBuf),
}

impl ZoneAdmitted {
    /// The admitted path.
    pub(crate) fn path(&self) -> &Path {
        match &self.target {
            Target::Item(item) => &item.path,
            Target::New(path) => path,
        }
    }

    /// The files of the token's own zone.
    pub(crate) fn files(&self) -> &dyn ZoneFiles {
        self.files.as_ref()
    }

    /// The item, when it was admitted as one that is there.
    pub(crate) fn item(&self) -> Option<&ZoneItem> {
        match &self.target {
            Target::Item(item) => Some(item),
            Target::New(_) => None,
        }
    }

    /// The path, when it was admitted as a new one.
    pub(crate) fn new_path(&self) -> Option<&Path> {
        match &self.target {
            Target::Item(_) => None,
            Target::New(path) => Some(path),
        }
    }

    /// Whether both tokens are of one zone.
    pub(crate) fn same_zone(&self, other: &ZoneAdmitted) -> bool {
        self.key == other.key
    }
}

/// Why the reach refuses a path of a side.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ZoneReachError {
    /// The disk's reach refused a path of the Mac's.
    #[error(transparent)]
    Disk(#[from] ReachError),
    /// The path is not plain, or it is the zone's root.
    #[error("{path} is not a plain path of a zone")]
    NotPlain {
        /// The path.
        path: PathBuf,
    },
    /// This build does not change the zone.
    #[error("this build does not change the zone {zone}")]
    Development {
        /// The zone's name.
        zone: String,
    },
}

impl ZoneReachError {
    /// The refusal's stable code.
    pub(crate) fn code(&self) -> &'static str {
        match self {
            ZoneReachError::Disk(error) => error.code(),
            ZoneReachError::NotPlain { .. } => "not-plain",
            ZoneReachError::Development { .. } => "development",
        }
    }

    /// The refusal's text, with the path or the zone's name where it has one.
    pub(crate) fn text(&self) -> Text {
        match self {
            ZoneReachError::Disk(error) => error.text(),
            // The same words for both sides.
            ZoneReachError::NotPlain { path } => ReachError::NotPlain { path: path.clone() }.text(),
            ZoneReachError::Development { zone } => {
                core_text(OPERATION_REFUSED_DEVELOPMENT).with("zone", TextArg::Text(zone.clone()))
            }
        }
    }
}

impl ZoneReach {
    /// The disk's reach and the rule of the zones off the disk.
    pub fn new(disk: Reach, zones: ZoneRule) -> ZoneReach {
        ZoneReach { disk, zones }
    }

    /// The disk's own reach.
    pub(crate) fn disk(&self) -> &Reach {
        &self.disk
    }

    /// Whether anything on `side` may be changed at all: asked before a plan, so a refused run asks nothing. On the
    /// disk its reach judges each path; a dry run changes nothing on any side.
    pub(crate) fn may_change(&self, side: &ZoneSide) -> Result<(), ZoneReachError> {
        if matches!(self.disk, Reach::DryRun(_)) {
            return Err(ZoneReachError::Disk(ReachError::DryRun));
        }
        if side.place.kind.is_on_disk() {
            return Ok(());
        }
        let may = match &self.zones {
            ZoneRule::ReadOnly => false,
            ZoneRule::Only(named) => named(&side.place.key),
            #[cfg(not(debug_assertions))]
            ZoneRule::All => true,
        };
        if may { Ok(()) } else { Err(ZoneReachError::Development { zone: side.place.name.clone() }) }
    }

    /// What can be said of `path` in `place` without a change, whatever the rule of the zones says: on the disk the
    /// checks of its reach, off it its spelling alone; such a zone is asked nothing.
    pub(crate) fn check(&self, place: &ZonePlace, path: &Path, role: Role) -> Result<(), ZoneReachError> {
        if place.kind.is_on_disk() { Ok(self.disk.check(path, role)?) } else { plain_in_zone(path) }
    }

    /// `item`, there now, admitted for one act.
    pub(crate) fn admit_item(&self, side: &ZoneSide, item: &ZoneItem) -> Result<ZoneAdmitted, ZoneReachError> {
        self.admit(side, &item.path, Role::Existing)?;
        Ok(ZoneAdmitted::of(side, Target::Item(item.clone())))
    }

    /// `path`, a name to be made or taken, admitted for one act.
    pub(crate) fn admit_new(&self, side: &ZoneSide, path: &Path) -> Result<ZoneAdmitted, ZoneReachError> {
        self.admit(side, path, Role::New)?;
        Ok(ZoneAdmitted::of(side, Target::New(path.to_path_buf())))
    }

    /// On the disk its reach alone; off it the rule of the zones, then a plain path with a name and no NUL. The zone is
    /// asked nothing: that the item is still itself is the adapter's check, inside the act.
    fn admit(&self, side: &ZoneSide, path: &Path, role: Role) -> Result<(), ZoneReachError> {
        if side.place.kind.is_on_disk() {
            self.disk.admit(path, role)?;
            return Ok(());
        }
        self.may_change(side)?;
        plain_in_zone(path)
    }
}

/// A plain path of a zone off the disk with a name and no NUL: never the zone's root.
fn plain_in_zone(path: &Path) -> Result<(), ZoneReachError> {
    let named = path.file_name().is_some() && !path.as_os_str().as_bytes().contains(&0);
    if named && plain(path).is_ok() { Ok(()) } else { Err(ZoneReachError::NotPlain { path: path.to_path_buf() }) }
}

impl ZoneAdmitted {
    fn of(side: &ZoneSide, target: Target) -> ZoneAdmitted {
        ZoneAdmitted { key: side.place.key.clone(), files: Arc::clone(&side.files), target }
    }
}

#[cfg(test)]
mod tests;
