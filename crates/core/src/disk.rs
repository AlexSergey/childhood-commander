//! The executor's ports on the disk: the Trash and the copier, with what a copy keeps.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::cancel::CancelToken;
use crate::size::Timestamp;
use crate::text::{Text, TextArg};
use crate::texts::{self, CoreKey, core_text};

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
    /// The bytes of `from` from `offset` into `to` (created exclusively when `offset` is 0, else appended), in blocks
    /// of 1 MiB, `cancel` checked between blocks, `written` told after each block.
    fn copy_data(
        &self,
        from: &Path,
        to: &Path,
        offset: u64,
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
            Self::CloneUnsupported | Self::Failed { .. } => texts::REPORT_FAILED_FAILED,
        };
        let text = core_text(key).with("name", TextArg::Text(name.to_owned()));
        match self {
            Self::CloneUnsupported => text.with("kind", TextArg::Text("clone-unsupported".to_owned())),
            Self::Failed { kind } => text.with("kind", TextArg::Text(kind.clone())),
            Self::Cancelled | Self::Exists | Self::NoSpace | Self::PermissionDenied => text,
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
        /// The kinds lost.
        lost: Vec<Metadata>,
    },
}

impl Kept {
    /// Compares the source's facts with the copy's. The owner counts only when `owner_settable`; an attribute only
    /// the copy has is no loss; the dates are compared to the second, the access date never.
    pub fn of(source: &MetadataFacts, copy: &MetadataFacts, owner_settable: bool) -> Kept {
        let mut lost = Vec::new();
        if source.modified != copy.modified {
            lost.push(Metadata::Modified);
        }
        if source.created != copy.created {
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
        if source.flags & MetadataFacts::USER_FLAGS != copy.flags & MetadataFacts::USER_FLAGS {
            lost.push(Metadata::Flags);
        }
        lost.sort_unstable();
        lost.dedup();
        if lost.is_empty() { Kept::All } else { Kept::Partly { lost } }
    }

    /// `core.report.kept-partly` (`name`, `lost`: a list of `core.metadata.*` texts); `None` when all was kept.
    pub fn text(&self, name: &str) -> Option<Text> {
        match self {
            Self::All => None,
            Self::Partly { lost } => Some(
                core_text(texts::REPORT_KEPT_PARTLY)
                    .with("name", TextArg::Text(name.to_owned()))
                    .with("lost", TextArg::List(lost.iter().map(|metadata| metadata.text()).collect())),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use std::collections::BTreeMap;

    use crate::locale::Locale;
    use crate::size::Timestamp;
    use crate::text::{Text, TextArg};
    use crate::texts::core_dictionary;
    use crate::{
        Acl, CopyError, Kept, METADATA_PERMISSIONS, METADATA_TAGS, Metadata, MetadataFacts, OPERATION_UNAVAILABLE,
        REPORT_FAILED_CANCELLED, REPORT_FAILED_EXISTS, REPORT_FAILED_FAILED, REPORT_FAILED_NO_SPACE,
        REPORT_FAILED_PERMISSION_DENIED, REPORT_KEPT_PARTLY, REPORT_TRASH_UNAVAILABLE, TrashError, core_text,
    };

    const TAGS: &str = "com.apple.metadata:_kMDItemUserTags";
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

    mod negative {
        use super::*;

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

            assert_eq!(Kept::of(&source, &facts(), true), Kept::Partly { lost: vec![Metadata::Tags] });
        }

        #[test]
        fn a_lost_quarantine_is_reported() {
            let source = with_attribute(with_attribute(facts(), QUARANTINE, b"0081;"), "user.other", b"x");
            let copy = with_attribute(facts(), QUARANTINE, b"changed");

            assert_eq!(
                Kept::of(&source, &copy, true),
                Kept::Partly { lost: vec![Metadata::ExtendedAttributes, Metadata::Quarantine] }
            );
        }

        #[test]
        fn a_foreign_owner_is_not_lost_when_unsettable() {
            let source = MetadataFacts { owner: (0, 0), ..facts() };

            assert_eq!(Kept::of(&source, &facts(), false), Kept::All);
            assert_eq!(Kept::of(&source, &facts(), true), Kept::Partly { lost: vec![Metadata::Owner] });
        }

        #[test]
        fn an_attribute_only_the_copy_has_is_no_loss() {
            let copy = with_attribute(facts(), "com.apple.lastuseddate#PS", b"x");

            assert_eq!(Kept::of(&facts(), &copy, true), Kept::All);
        }

        #[test]
        fn a_lost_flag_is_reported() {
            let source = MetadataFacts { flags: 0x8000, ..facts() };
            let system_only = MetadataFacts { flags: 0x0002_0000, ..facts() };

            assert_eq!(Kept::of(&source, &facts(), true), Kept::Partly { lost: vec![Metadata::Flags] });
            assert_eq!(Kept::of(&system_only, &facts(), true), Kept::All);
        }

        #[test]
        fn an_unreadable_acl_is_lost() {
            let unreadable = MetadataFacts { acl: Some(Acl::Unreadable), ..facts() };

            assert_eq!(Kept::of(&facts(), &unreadable, true), Kept::Partly { lost: vec![Metadata::Acl] });
            assert_eq!(Kept::of(&unreadable, &unreadable, true), Kept::Partly { lost: vec![Metadata::Acl] });
        }

        #[test]
        fn a_lost_acl_text_is_reported() {
            let source = MetadataFacts { acl: Some(Acl::Text("!#acl 1\n".to_owned())), ..facts() };

            assert_eq!(Kept::of(&source, &facts(), true), Kept::Partly { lost: vec![Metadata::Acl] });
        }

        #[test]
        fn a_provenance_difference_is_no_loss() {
            let source = with_attribute(facts(), "com.apple.provenance", b"\x01\x02");

            assert_eq!(Metadata::of_attribute("com.apple.provenance"), None);
            assert_eq!(Kept::of(&source, &facts(), true), Kept::All);
        }

        #[test]
        fn how_the_system_stores_a_file_is_no_lost_flag() {
            let compressed = MetadataFacts { flags: 0x20 | 0x40, ..facts() };

            assert_eq!(Kept::of(&compressed, &facts(), true), Kept::All);
        }
    }

    mod positive {
        use super::*;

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
        fn equal_facts_keep_all() {
            assert_eq!(Kept::of(&facts(), &facts(), true), Kept::All);
            assert_eq!(Kept::All.text("a.txt"), None);
        }

        #[test]
        fn kept_partly_lists_the_lost_kinds_in_order() {
            let source = with_attribute(facts(), TAGS, b"red");
            let copy = MetadataFacts { mode: 0o100_600, ..facts() };

            let kept = Kept::of(&source, &copy, true);

            assert_eq!(kept, Kept::Partly { lost: vec![Metadata::Permissions, Metadata::Tags] });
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
