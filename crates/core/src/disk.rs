//! The executor's ports on the disk: the Trash and the copier, with what a copy keeps.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::cancel::CancelToken;
use crate::size::Timestamp;
use crate::text::{Text, TextArg};
use crate::texts::{self, CoreKey, core_text};
use crate::volume::VolumeKeeps;

/// Moves an item to the system's Trash; implemented by commander-macos, the sandbox's Trash and the fakes.
pub trait Trash: Send + Sync {
    /// Where the item went. Never deletes: a volume without a Trash answers `Unavailable`.
    fn trash(&self, item: &Path) -> Result<PathBuf, TrashError>;
}

/// Why an item did not go to the Trash.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TrashError {
    /// The system has no Trash for this item's volume; `detail` is the system's own words, kept in the report.
    #[error("the Trash cannot take the item: {detail}")]
    Unavailable {
        /// The system's words.
        detail: String,
    },
    /// This build has no Trash (a development build outside a sandbox).
    #[error("this build has no Trash")]
    Refused,
    /// The move failed (`kind` is the IO error's kind name, never a path's content).
    #[error("the move to the Trash failed: {kind}")]
    Failed {
        /// The kind of the failure, in kebab case.
        kind: String,
    },
}

impl TrashError {
    /// The report's words for the item `name`: `core.report.trash-unavailable` (`name`, `detail`),
    /// `core.report.failed.failed` (`name`, `kind`), or `core.operation.unavailable`.
    pub fn text(&self, name: &str) -> Text {
        let name = TextArg::Text(name.to_owned());
        match self {
            Self::Unavailable { detail } => core_text(texts::REPORT_TRASH_UNAVAILABLE)
                .with("name", name)
                .with("detail", TextArg::Text(detail.clone())),
            Self::Refused => core_text(texts::OPERATION_UNAVAILABLE),
            Self::Failed { kind } => {
                core_text(texts::REPORT_FAILED_FAILED).with("name", name).with("kind", TextArg::Text(kind.clone()))
            }
        }
    }
}

/// The copy primitives the executor needs beyond plain IO; implemented by `DiskCopier`, faked in tests.
pub trait Copier: Send + Sync {
    /// An instant copy (APFS clone) of the file or link `from` to the new path `to`; `to` must not exist.
    fn clone_file(&self, from: &Path, to: &Path) -> Result<(), CopyError>;
    /// The bytes of `from` into `to` as `into` says (a file created exclusively, or appended to after its first
    /// bytes), in blocks of 1 MiB, `cancel` checked between blocks, `written` told after each block, and with 0 right
    /// after `to` was created: before that nothing at `to` is of this call.
    fn copy_data(
        &self,
        from: &Path,
        to: &Path,
        into: DataTarget,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<(), CopyError>;
    /// Copies what `keep` names from `from` to `to` (permissions, owner, ACL, extended attributes, dates), the
    /// immutable flags excepted (they are set after the rename into place).
    fn copy_metadata(&self, from: &Path, to: &Path, keep: &[Metadata]) -> Result<(), CopyError>;
    /// Sets the flags of `from` (locked, hidden) on `to`.
    fn copy_flags(&self, from: &Path, to: &Path) -> Result<(), CopyError>;
    /// What can be compared after a copy, read without following a link.
    fn read_metadata(&self, path: &Path) -> Result<MetadataFacts, CopyError>;
    /// The file synced, then a reader past the system's cache (`F_NOCACHE`), for the verify.
    fn open_uncached(&self, path: &Path) -> Result<Box<dyn Read + Send>, CopyError>;
}

/// Where `Copier::copy_data` writes the bytes of its source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataTarget {
    /// A file created for them, exclusively, from the source's first byte.
    New,
    /// The existing file that holds the source's first `offset` bytes, appended to from there. It is written to only
    /// when, opened, it is a file of that size on `device`: on another one, another disk came at its path
    /// (`CopyError::Gone`). This is the device's second look: the number alone does not tell two disks apart, as the
    /// system gives it to the next one. A run tells its disk by device and epoch (`SameDisk`) before it appends.
    Append {
        /// The bytes the file holds already.
        offset: u64,
        /// The device it was looked at on.
        device: u64,
    },
}

impl DataTarget {
    /// The bytes of the source that are not copied: 0 for a new file.
    pub fn offset(self) -> u64 {
        match self {
            Self::New => 0,
            Self::Append { offset, .. } => offset,
        }
    }
}

/// Why a copy primitive failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CopyError {
    /// The cancel token was set between two blocks.
    #[error("the copy was cancelled")]
    Cancelled,
    /// The file system cannot clone; the executor copies the data instead.
    #[error("the file system cannot clone")]
    CloneUnsupported,
    /// The new path is taken: nothing was replaced.
    #[error("the destination exists")]
    Exists,
    /// The disk or the user's quota is full.
    #[error("the disk is full")]
    NoSpace,
    /// The system refused the access.
    #[error("permission denied")]
    PermissionDenied,
    /// The file appended to is on another device than the one it was looked at on: another disk is at its path. Only
    /// a Resume gets it and the executor ends that run as one whose disk went, so a report of a disk never shows its
    /// text, which names the phone and the server.
    #[error("another disk is at the path")]
    Gone,
    /// Any other failure (`kind` in kebab case, never a path's content).
    #[error("the copy failed: {kind}")]
    Failed {
        /// The kind of the failure, in kebab case.
        kind: String,
    },
}

impl CopyError {
    /// The report's words for the item `name`: `core.report.failed.<kebab>` (`name`), or `core.report.failed.failed`
    /// (`name`, `kind`) for `Failed` and `CloneUnsupported` (`kind` `clone-unsupported`).
    pub fn text(&self, name: &str) -> Text {
        let key = match self {
            Self::Cancelled => texts::REPORT_FAILED_CANCELLED,
            Self::Exists => texts::REPORT_FAILED_EXISTS,
            Self::NoSpace => texts::REPORT_FAILED_NO_SPACE,
            Self::PermissionDenied => texts::REPORT_FAILED_PERMISSION_DENIED,
            Self::Gone => texts::REPORT_FAILED_GONE,
            Self::CloneUnsupported | Self::Failed { .. } => texts::REPORT_FAILED_FAILED,
        };
        let text = core_text(key).with("name", TextArg::Text(name.to_owned()));
        match self {
            Self::CloneUnsupported => text.with("kind", TextArg::Text("clone-unsupported".to_owned())),
            Self::Failed { kind } => text.with("kind", TextArg::Text(kind.clone())),
            Self::Cancelled | Self::Exists | Self::NoSpace | Self::PermissionDenied | Self::Gone => text,
        }
    }
}

/// What a copy keeps; a loss is reported per item. Not on the wire: a loss travels as a `Text`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Metadata {
    /// The modification date.
    Modified,
    /// The creation date.
    Created,
    /// The permissions (`mode & 0o7777`).
    Permissions,
    /// The owner and the group.
    Owner,
    /// The access control list.
    Acl,
    /// Every extended attribute but the tags and the quarantine mark.
    ExtendedAttributes,
    /// The Finder tags (`com.apple.metadata:_kMDItemUserTags`).
    Tags,
    /// The downloaded-file mark (`com.apple.quarantine`).
    Quarantine,
    /// The locked and hidden flags.
    Flags,
}

/// The extended attribute of the Finder tags.
const TAGS_ATTRIBUTE: &str = "com.apple.metadata:_kMDItemUserTags";
/// The extended attribute of the downloaded-file mark.
const QUARANTINE_ATTRIBUTE: &str = "com.apple.quarantine";
/// The attributes the system owns (it ignores a request to set them): never copied, never compared.
const SYSTEM_ATTRIBUTES: [&str; 1] = ["com.apple.provenance"];

impl Metadata {
    /// Every kind, in order.
    pub const ALL: [Metadata; 9] = [
        Metadata::Modified,
        Metadata::Created,
        Metadata::Permissions,
        Metadata::Owner,
        Metadata::Acl,
        Metadata::ExtendedAttributes,
        Metadata::Tags,
        Metadata::Quarantine,
        Metadata::Flags,
    ];

    /// The kind an extended attribute belongs to: `Tags`, `Quarantine`, else `ExtendedAttributes`; `None` for an
    /// attribute the system owns (`com.apple.provenance`), which a copy neither copies nor compares.
    pub fn of_attribute(name: &str) -> Option<Metadata> {
        match name {
            TAGS_ATTRIBUTE => Some(Metadata::Tags),
            QUARANTINE_ATTRIBUTE => Some(Metadata::Quarantine),
            _ if SYSTEM_ATTRIBUTES.contains(&name) => None,
            _ => Some(Metadata::ExtendedAttributes),
        }
    }

    /// The kinds a volume that keeps no permissions keeps of no file: the permissions, the owner, the ACL, the flags.
    fn is_permissions(self) -> bool {
        matches!(self, Self::Permissions | Self::Owner | Self::Acl | Self::Flags)
    }

    /// `core.metadata.<kebab>`, a part of the report's sentence.
    pub fn text(self) -> Text {
        let key: CoreKey = match self {
            Self::Modified => texts::METADATA_MODIFIED,
            Self::Created => texts::METADATA_CREATED,
            Self::Permissions => texts::METADATA_PERMISSIONS,
            Self::Owner => texts::METADATA_OWNER,
            Self::Acl => texts::METADATA_ACL,
            Self::ExtendedAttributes => texts::METADATA_EXTENDED_ATTRIBUTES,
            Self::Tags => texts::METADATA_TAGS,
            Self::Quarantine => texts::METADATA_QUARANTINE,
            Self::Flags => texts::METADATA_FLAGS,
        };
        core_text(key)
    }
}

/// What was read back of an item; `Kept::of` compares two of them (no IO). The access date is not here: reading a
/// file changes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataFacts {
    /// The modification date, to the second.
    pub modified: Option<Timestamp>,
    /// The creation date, to the second.
    pub created: Option<Timestamp>,
    /// `st_mode`: the type and the permissions.
    pub mode: u32,
    /// The user and the group ids.
    pub owner: (u32, u32),
    /// The ACL; `None` without an extended ACL.
    pub acl: Option<Acl>,
    /// Every extended attribute by name.
    pub xattrs: BTreeMap<String, Vec<u8>>,
    /// `st_flags`.
    pub flags: u32,
}

impl MetadataFacts {
    /// The permission bits of `mode`.
    pub const PERMISSION_BITS: u32 = 0o7777;
    /// The locked flag, `UF_IMMUTABLE`.
    pub const LOCKED: u32 = 0x0000_0002;
    /// The hidden flag, `UF_HIDDEN`.
    pub const HIDDEN: u32 = 0x0000_8000;
    /// The user-settable flags (`0x0000_ffff`) a copy keeps: all but `UF_COMPRESSED`, `UF_TRACKED` and
    /// `UF_DATAVAULT` (`0xe0`), which say how the system stores the file, not what the user set (the system
    /// ignores a request to set the first).
    pub const USER_FLAGS: u32 = 0x0000_ff1f;
}

/// An item's extended ACL, as read back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Acl {
    /// The ACL's text.
    Text(String),
    /// The ACL could not be read: always reported lost by `Kept::of`, so the item is not failed for it.
    Unreadable,
}

/// What a copy kept of its source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    /// Every kind of metadata compared is the same.
    All,
    /// These kinds were lost, in `Metadata` order, each once.
    Partly {
        /// The kinds lost by this file.
        lost: Vec<Metadata>,
        /// The kinds this file lost that the disk keeps of no file, in `Metadata` order.
        by_disk: Vec<Metadata>,
        /// The user flags (`MetadataFacts::USER_FLAGS`) the source has and the copy has not; 0 when nobody knows
        /// which.
        flags: u32,
    },
}

impl Kept {
    /// Compares the source's facts with the copy's on a volume that keeps `keeps`. The owner counts only when
    /// `owner_settable`; an attribute only the copy has is no loss; a date is kept when it is no later than the
    /// source's and earlier by less than `keeps.date_step` seconds, the access date never compared. Where the volume
    /// keeps no permissions, a loss of the permissions, the owner, the ACL or the flags is the disk's (`by_disk`), not
    /// the file's.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "the signature the design names, beside the facts it compares"
    )]
    pub fn of(source: &MetadataFacts, copy: &MetadataFacts, owner_settable: bool, keeps: &VolumeKeeps) -> Kept {
        let mut lost = Vec::new();
        if !keeps.keeps_date(source.modified, copy.modified) {
            lost.push(Metadata::Modified);
        }
        if !keeps.keeps_date(source.created, copy.created) {
            lost.push(Metadata::Created);
        }
        if source.mode & MetadataFacts::PERMISSION_BITS != copy.mode & MetadataFacts::PERMISSION_BITS {
            lost.push(Metadata::Permissions);
        }
        if owner_settable && source.owner != copy.owner {
            lost.push(Metadata::Owner);
        }
        let unreadable = |acl: &Option<Acl>| *acl == Some(Acl::Unreadable);
        if source.acl != copy.acl || unreadable(&source.acl) || unreadable(&copy.acl) {
            lost.push(Metadata::Acl);
        }
        for (name, value) in &source.xattrs {
            if let Some(kind) = Metadata::of_attribute(name)
                && copy.xattrs.get(name) != Some(value)
            {
                lost.push(kind);
            }
        }
        // A flag the copy gained is no loss.
        let flags = source.flags & !copy.flags & MetadataFacts::USER_FLAGS;
        if flags != 0 {
            lost.push(Metadata::Flags);
        }
        lost.sort_unstable();
        lost.dedup();
        if lost.is_empty() {
            return Kept::All;
        }
        let by_disk = if keeps.permissions {
            Vec::new()
        } else {
            let (by_disk, own) = lost.into_iter().partition(|metadata: &Metadata| metadata.is_permissions());
            lost = own;
            by_disk
        };
        Kept::Partly { lost, by_disk, flags }
    }

    /// The line of the run that names what the disk keeps of no file and this copy lost, of that not in `said` yet,
    /// which it joins; `None` when nothing is new.
    pub fn disk_text(&self, said: &mut Vec<Text>) -> Option<Text> {
        let Self::Partly { by_disk, flags, .. } = self else { return None };
        let words = |metadata: &Metadata| -> Vec<CoreKey> {
            match metadata {
                Metadata::Permissions => vec![texts::DISK_KEEPS_PERMISSIONS],
                Metadata::Owner => vec![texts::DISK_KEEPS_OWNERS],
                Metadata::Acl => vec![texts::DISK_KEEPS_ACL],
                Metadata::Flags => {
                    let named = [texts::DISK_KEEPS_LOCKED, texts::DISK_KEEPS_HIDDEN, texts::DISK_KEEPS_OTHER_FLAGS];
                    flag_words(*flags, named).unwrap_or_else(|| vec![texts::DISK_KEEPS_FLAGS])
                }
                // Only the kinds `is_permissions` names are the disk's.
                _ => Vec::new(),
            }
        };
        let new: Vec<Text> =
            by_disk.iter().flat_map(words).map(core_text).filter(|word| !said.contains(word)).collect();
        if new.is_empty() {
            return None;
        }
        said.extend(new.iter().cloned());
        Some(core_text(texts::REPORT_KEPT_PARTLY_DISK).with("lost", TextArg::List(new)))
    }

    /// The file lost `lost`, none of it by the disk, which flags nobody knows.
    pub fn lost(lost: Vec<Metadata>) -> Kept {
        Kept::Partly { lost, by_disk: Vec::new(), flags: 0 }
    }

    /// `core.report.kept-partly` (`name`, `lost`: a list of `core.metadata.*` texts); `None` when `lost` is empty,
    /// whatever the disk does not keep.
    pub fn text(&self, name: &str) -> Option<Text> {
        let Self::Partly { lost, flags, .. } = self else { return None };
        if lost.is_empty() {
            return None;
        }
        let named = [texts::METADATA_LOCKED, texts::METADATA_HIDDEN, texts::METADATA_OTHER_FLAGS];
        let words = |metadata: &Metadata| match (metadata, flag_words(*flags, named)) {
            (Metadata::Flags, Some(words)) => words.into_iter().map(core_text).collect(),
            _ => vec![metadata.text()],
        };
        Some(
            core_text(texts::REPORT_KEPT_PARTLY)
                .with("name", TextArg::Text(name.to_owned()))
                .with("lost", TextArg::List(lost.iter().flat_map(words).collect())),
        )
    }
}

/// The words of the user flags `flags` that differ, from `named` (locked, hidden, any other), in that order; `None`
/// when nobody knows which (0).
fn flag_words(flags: u32, [locked, hidden, other]: [CoreKey; 3]) -> Option<Vec<CoreKey>> {
    let others = flags & !(MetadataFacts::LOCKED | MetadataFacts::HIDDEN);
    let words = [(MetadataFacts::LOCKED & flags, locked), (MetadataFacts::HIDDEN & flags, hidden), (others, other)];
    let words: Vec<CoreKey> = words.into_iter().filter(|(bits, _)| *bits != 0).map(|(_, word)| word).collect();
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use std::collections::BTreeMap;

    use crate::locale::Locale;
    use crate::size::Timestamp;
    use crate::text::{Text, TextArg};
    use crate::texts::core_dictionary;
    use crate::texts::{
        DISK_KEEPS_HIDDEN, DISK_KEEPS_LOCKED, DISK_KEEPS_OWNERS, DISK_KEEPS_PERMISSIONS, METADATA_FLAGS,
        METADATA_HIDDEN, METADATA_LOCKED, METADATA_OTHER_FLAGS, REPORT_KEPT_PARTLY_DISK,
    };
    use crate::{
        Acl, CopyError, Kept, METADATA_PERMISSIONS, METADATA_TAGS, Metadata, MetadataFacts, OPERATION_UNAVAILABLE,
        REPORT_FAILED_CANCELLED, REPORT_FAILED_EXISTS, REPORT_FAILED_FAILED, REPORT_FAILED_GONE,
        REPORT_FAILED_NO_SPACE, REPORT_FAILED_PERMISSION_DENIED, REPORT_KEPT_PARTLY, REPORT_TRASH_UNAVAILABLE,
        TrashError, VolumeKeeps, core_text,
    };

    const TAGS: &str = "com.apple.metadata:_kMDItemUserTags";
    const ALL: VolumeKeeps = VolumeKeeps::ALL;
    /// FAT: no permissions, dates to two seconds.
    const FAT: VolumeKeeps = VolumeKeeps { permissions: false, date_step: 2 };
    const QUARANTINE: &str = "com.apple.quarantine";

    fn facts() -> MetadataFacts {
        MetadataFacts {
            modified: Some(Timestamp::from_secs(1_000)),
            created: Some(Timestamp::from_secs(500)),
            mode: 0o100_644,
            owner: (501, 20),
            acl: None,
            xattrs: BTreeMap::from([("user.note".to_owned(), b"hi".to_vec())]),
            flags: 0,
        }
    }

    fn with_attribute(mut facts: MetadataFacts, name: &str, value: &[u8]) -> MetadataFacts {
        facts.xattrs.insert(name.to_owned(), value.to_vec());
        facts
    }

    fn arg_names(text: &Text) -> BTreeSet<&str> {
        text.args().keys().map(String::as_str).collect()
    }

    /// The `lost` list of a text, as its keys' texts.
    fn lost_of(text: &Text) -> Vec<Text> {
        let Some(TextArg::List(lost)) = text.args().get("lost") else { unreachable!("{text:?}") };
        lost.clone()
    }

    fn texts(keys: &[crate::texts::CoreKey]) -> Vec<Text> {
        keys.iter().map(|key| core_text(*key)).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_date_off_by_the_step_is_lost() {
            let copy = MetadataFacts {
                modified: Some(Timestamp::from_secs(998)),
                created: Some(Timestamp::from_secs(498)),
                ..facts()
            };

            let lost = vec![Metadata::Modified, Metadata::Created];
            assert_eq!(Kept::of(&facts(), &copy, true, &FAT), Kept::lost(lost));
        }

        #[test]
        fn a_date_later_than_the_source_is_lost() {
            let copy = MetadataFacts { modified: Some(Timestamp::from_secs(1_001)), ..facts() };

            let lost = vec![Metadata::Modified];
            assert_eq!(Kept::of(&facts(), &copy, true, &FAT), Kept::lost(lost));
            let unknown = MetadataFacts { modified: None, ..facts() };
            let lost = vec![Metadata::Modified];
            assert_eq!(Kept::of(&facts(), &unknown, true, &FAT), Kept::lost(lost));
        }

        #[test]
        fn a_loss_of_permissions_is_the_files_where_the_disk_keeps_them() {
            let source = MetadataFacts { flags: 0x8000, ..facts() };
            let copy = MetadataFacts { mode: 0o100_700, owner: (0, 0), ..facts() };
            let keeps = VolumeKeeps { permissions: true, date_step: 2 };

            let kept = Kept::of(&source, &copy, true, &keeps);

            let lost = vec![Metadata::Permissions, Metadata::Owner, Metadata::Flags];
            assert_eq!(kept, Kept::Partly { lost, by_disk: Vec::new(), flags: 0x8000 });
            assert!(kept.text("a.txt").is_some());
            assert_eq!(kept.disk_text(&mut Vec::new()), None);
        }

        #[test]
        fn a_lost_lock_alone_is_named_alone() {
            let source = MetadataFacts { flags: MetadataFacts::LOCKED, ..facts() };

            let kept = Kept::of(&source, &facts(), true, &ALL);

            assert_eq!(lost_of(&kept.text("a.txt").unwrap()), texts(&[METADATA_LOCKED]));
        }

        #[test]
        fn a_flag_the_copy_gained_is_never_named_lost() {
            let gained = MetadataFacts { flags: MetadataFacts::HIDDEN, ..facts() };
            let locked = MetadataFacts { flags: MetadataFacts::LOCKED, ..facts() };

            assert_eq!(Kept::of(&facts(), &gained, true, &ALL), Kept::All);
            let kept = Kept::of(&locked, &gained, true, &ALL);
            assert_eq!(lost_of(&kept.text("a.txt").unwrap()), texts(&[METADATA_LOCKED]));
        }

        #[test]
        fn a_lost_hidden_flag_alone_is_named_alone() {
            let source = MetadataFacts { flags: MetadataFacts::HIDDEN, ..facts() };

            let kept = Kept::of(&source, &facts(), true, &ALL);

            assert_eq!(lost_of(&kept.text("a.txt").unwrap()), texts(&[METADATA_HIDDEN]));
        }

        #[test]
        fn the_disk_line_names_no_marks_the_disk_kept() {
            // FAT keeps the tags in a `._` file, and the owner is the same.
            let source = with_attribute(facts(), TAGS, b"red");
            let copy = MetadataFacts { mode: 0o100_700, ..with_attribute(facts(), TAGS, b"red") };
            let kept = Kept::of(&source, &copy, true, &FAT);
            let mut said = Vec::new();

            let line = kept.disk_text(&mut said).unwrap();

            assert_eq!(line.key(), core_text(REPORT_KEPT_PARTLY_DISK).key());
            assert_eq!(lost_of(&line), texts(&[DISK_KEEPS_PERMISSIONS]));
            assert_eq!(kept.text("a.txt"), None);
            assert_eq!(kept.disk_text(&mut said), None);
        }

        #[test]
        fn a_lost_tag_is_said_also_where_the_disk_keeps_no_permissions() {
            let source = with_attribute(facts(), TAGS, b"red");
            let copy = MetadataFacts { mode: 0o100_700, ..facts() };

            let kept = Kept::of(&source, &copy, true, &FAT);

            assert_eq!(
                kept,
                Kept::Partly { lost: vec![Metadata::Tags], by_disk: vec![Metadata::Permissions], flags: 0 }
            );
            let text = kept.text("a.txt").unwrap();
            assert_eq!(text.args().get("lost"), Some(&TextArg::List(vec![core_text(METADATA_TAGS)])));
        }

        #[test]
        fn an_unavailable_trash_keeps_the_systems_words() {
            let error = TrashError::Unavailable { detail: "The volume does not support the Trash.".to_owned() };

            let text = error.text("a.txt");

            assert_eq!(text.key(), core_text(REPORT_TRASH_UNAVAILABLE).key());
            assert_eq!(
                text.args().get("detail"),
                Some(&TextArg::Text("The volume does not support the Trash.".to_owned()))
            );
            assert_eq!(text.args().get("name"), Some(&TextArg::Text("a.txt".to_owned())));
        }

        #[test]
        fn a_failure_names_its_kind_never_a_path() {
            let error = TrashError::Failed { kind: "permission-denied".to_owned() };

            let text = error.text("a.txt");

            assert_eq!(text.key(), core_text(REPORT_FAILED_FAILED).key());
            assert_eq!(arg_names(&text), BTreeSet::from(["kind", "name"]));
            assert_eq!(text.args().get("kind"), Some(&TextArg::Text("permission-denied".to_owned())));
            assert_eq!(error.to_string(), "the move to the Trash failed: permission-denied");
        }

        #[test]
        fn a_lost_tag_is_reported() {
            let source = with_attribute(facts(), TAGS, b"red");

            assert_eq!(Kept::of(&source, &facts(), true, &ALL), Kept::lost(vec![Metadata::Tags]));
        }

        #[test]
        fn a_lost_quarantine_is_reported() {
            let source = with_attribute(with_attribute(facts(), QUARANTINE, b"0081;"), "user.other", b"x");
            let copy = with_attribute(facts(), QUARANTINE, b"changed");

            assert_eq!(
                Kept::of(&source, &copy, true, &ALL),
                Kept::lost(vec![Metadata::ExtendedAttributes, Metadata::Quarantine])
            );
        }

        #[test]
        fn a_foreign_owner_is_not_lost_when_unsettable() {
            let source = MetadataFacts { owner: (0, 0), ..facts() };

            assert_eq!(Kept::of(&source, &facts(), false, &ALL), Kept::All);
            assert_eq!(Kept::of(&source, &facts(), true, &ALL), Kept::lost(vec![Metadata::Owner]));
        }

        #[test]
        fn an_attribute_only_the_copy_has_is_no_loss() {
            let copy = with_attribute(facts(), "com.apple.lastuseddate#PS", b"x");

            assert_eq!(Kept::of(&facts(), &copy, true, &ALL), Kept::All);
        }

        #[test]
        fn a_lost_flag_is_reported() {
            let source = MetadataFacts { flags: 0x8000, ..facts() };
            let system_only = MetadataFacts { flags: 0x0002_0000, ..facts() };

            let lost = vec![Metadata::Flags];
            assert_eq!(
                Kept::of(&source, &facts(), true, &ALL),
                Kept::Partly { lost, by_disk: Vec::new(), flags: 0x8000 }
            );
            assert_eq!(Kept::of(&system_only, &facts(), true, &ALL), Kept::All);
        }

        #[test]
        fn an_unreadable_acl_is_lost() {
            let unreadable = MetadataFacts { acl: Some(Acl::Unreadable), ..facts() };

            assert_eq!(Kept::of(&facts(), &unreadable, true, &ALL), Kept::lost(vec![Metadata::Acl]));
            assert_eq!(Kept::of(&unreadable, &unreadable, true, &ALL), Kept::lost(vec![Metadata::Acl]));
        }

        #[test]
        fn a_lost_acl_text_is_reported() {
            let source = MetadataFacts { acl: Some(Acl::Text("!#acl 1\n".to_owned())), ..facts() };

            assert_eq!(Kept::of(&source, &facts(), true, &ALL), Kept::lost(vec![Metadata::Acl]));
        }

        #[test]
        fn a_provenance_difference_is_no_loss() {
            let source = with_attribute(facts(), "com.apple.provenance", b"\x01\x02");

            assert_eq!(Metadata::of_attribute("com.apple.provenance"), None);
            assert_eq!(Kept::of(&source, &facts(), true, &ALL), Kept::All);
        }

        #[test]
        fn how_the_system_stores_a_file_is_no_lost_flag() {
            let compressed = MetadataFacts { flags: 0x20 | 0x40, ..facts() };

            assert_eq!(Kept::of(&compressed, &facts(), true, &ALL), Kept::All);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_date_within_the_step_is_kept() {
            let source = MetadataFacts {
                modified: Some(Timestamp::from_secs(1_001)),
                created: Some(Timestamp::from_secs(501)),
                ..facts()
            };

            assert_eq!(Kept::of(&source, &facts(), true, &FAT), Kept::All);
            assert_eq!(Kept::of(&facts(), &facts(), true, &FAT), Kept::All);
            let lost = vec![Metadata::Modified, Metadata::Created];
            assert_eq!(Kept::of(&source, &facts(), true, &ALL), Kept::lost(lost));
        }

        #[test]
        fn what_the_disk_never_keeps_is_the_disks() {
            let source = MetadataFacts { acl: Some(Acl::Text("!#acl 1\n".to_owned())), flags: 0x8000, ..facts() };
            let copy = MetadataFacts { mode: 0o100_700, owner: (0, 0), ..facts() };

            let kept = Kept::of(&source, &copy, true, &FAT);

            let by_disk = vec![Metadata::Permissions, Metadata::Owner, Metadata::Acl, Metadata::Flags];
            assert_eq!(kept, Kept::Partly { lost: Vec::new(), by_disk, flags: 0x8000 });
            assert_eq!(kept.text("a.txt"), None);
            assert_eq!(VolumeKeeps::ALL, VolumeKeeps { permissions: true, date_step: 1 });
        }

        #[test]
        fn each_error_has_its_text() {
            let english = core_dictionary(&Locale::english()).unwrap().unwrap();
            let errors = [
                (TrashError::Unavailable { detail: "no".to_owned() }, REPORT_TRASH_UNAVAILABLE),
                (TrashError::Refused, OPERATION_UNAVAILABLE),
                (TrashError::Failed { kind: "other".to_owned() }, REPORT_FAILED_FAILED),
            ];
            for (error, key) in errors {
                let text = error.text("a.txt");
                assert_eq!(text.key(), core_text(key).key(), "{error}");
                assert!(english.has(text.key()), "{error} has no English");
            }
            assert_eq!(arg_names(&TrashError::Refused.text("a.txt")), BTreeSet::new());
        }

        #[test]
        fn both_lost_flags_are_named_and_other_flags_apart() {
            let both = MetadataFacts { flags: MetadataFacts::LOCKED | MetadataFacts::HIDDEN, ..facts() };
            let other = MetadataFacts { flags: MetadataFacts::LOCKED | 0x1, ..facts() };

            let text = |source: &MetadataFacts| Kept::of(source, &facts(), true, &ALL).text("a.txt").unwrap();

            assert_eq!(lost_of(&text(&both)), texts(&[METADATA_LOCKED, METADATA_HIDDEN]));
            assert_eq!(lost_of(&text(&other)), texts(&[METADATA_LOCKED, METADATA_OTHER_FLAGS]));
            let unknown = Kept::lost(vec![Metadata::Flags]).text("a.txt").unwrap();
            assert_eq!(lost_of(&unknown), texts(&[METADATA_FLAGS]));
        }

        #[test]
        fn the_disk_line_names_what_the_disk_lost_and_later_only_what_is_new() {
            let mut said = Vec::new();
            let foreign = MetadataFacts { mode: 0o100_700, owner: (0, 0), ..facts() };
            let first = Kept::of(&facts(), &foreign, true, &FAT);
            let locked = MetadataFacts { flags: MetadataFacts::LOCKED, ..facts() };
            let second = Kept::of(&locked, &foreign, true, &FAT);

            assert_eq!(
                lost_of(&first.disk_text(&mut said).unwrap()),
                texts(&[DISK_KEEPS_PERMISSIONS, DISK_KEEPS_OWNERS])
            );
            assert_eq!(lost_of(&second.disk_text(&mut said).unwrap()), texts(&[DISK_KEEPS_LOCKED]));
            assert_eq!(second.disk_text(&mut said), None);
            let hidden = MetadataFacts { flags: MetadataFacts::HIDDEN, ..facts() };
            let third = Kept::of(&hidden, &facts(), true, &FAT);
            assert_eq!(lost_of(&third.disk_text(&mut said).unwrap()), texts(&[DISK_KEEPS_HIDDEN]));
            assert_eq!(second.text("a.txt"), None);
        }

        #[test]
        fn equal_facts_keep_all() {
            assert_eq!(Kept::of(&facts(), &facts(), true, &ALL), Kept::All);
            assert_eq!(Kept::All.text("a.txt"), None);
        }

        #[test]
        fn kept_partly_lists_the_lost_kinds_in_order() {
            let source = with_attribute(facts(), TAGS, b"red");
            let copy = MetadataFacts { mode: 0o100_600, ..facts() };

            let kept = Kept::of(&source, &copy, true, &ALL);

            assert_eq!(kept, Kept::lost(vec![Metadata::Permissions, Metadata::Tags]));
            let text = kept.text("a.txt").unwrap();
            assert_eq!(text.key(), core_text(REPORT_KEPT_PARTLY).key());
            assert_eq!(text.args().get("name"), Some(&TextArg::Text("a.txt".to_owned())));
            assert_eq!(
                text.args().get("lost"),
                Some(&TextArg::List(vec![core_text(METADATA_PERMISSIONS), core_text(METADATA_TAGS)]))
            );
        }

        #[test]
        fn every_copy_error_has_its_text() {
            let english = core_dictionary(&Locale::english()).unwrap().unwrap();
            let errors = [
                (CopyError::Cancelled, REPORT_FAILED_CANCELLED, None),
                (CopyError::Exists, REPORT_FAILED_EXISTS, None),
                (CopyError::NoSpace, REPORT_FAILED_NO_SPACE, None),
                (CopyError::PermissionDenied, REPORT_FAILED_PERMISSION_DENIED, None),
                (CopyError::Gone, REPORT_FAILED_GONE, None),
                (CopyError::CloneUnsupported, REPORT_FAILED_FAILED, Some("clone-unsupported")),
                (CopyError::Failed { kind: "special".to_owned() }, REPORT_FAILED_FAILED, Some("special")),
            ];
            for (error, key, kind) in errors {
                let text = error.text("a.txt");
                assert_eq!(text.key(), core_text(key).key(), "{error}");
                assert!(english.has(text.key()), "{error} has no English");
                assert_eq!(text.args().get("name"), Some(&TextArg::Text("a.txt".to_owned())));
                assert_eq!(text.args().get("kind"), kind.map(|kind| TextArg::Text(kind.to_owned())).as_ref());
            }
        }

        #[test]
        fn all_lists_each_metadata_once() {
            let english = core_dictionary(&Locale::english()).unwrap().unwrap();
            let unique: BTreeSet<Metadata> = Metadata::ALL.into_iter().collect();
            assert_eq!(unique.len(), Metadata::ALL.len());
            assert!(Metadata::ALL.windows(2).all(|pair| pair[0] < pair[1]));
            let keys: BTreeSet<String> =
                Metadata::ALL.iter().map(|metadata| metadata.text().key().as_str().to_owned()).collect();
            assert_eq!(keys.len(), Metadata::ALL.len());
            for metadata in Metadata::ALL {
                assert!(english.has(metadata.text().key()), "{metadata:?} has no English");
            }
        }
    }
}
