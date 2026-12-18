//! An entry of a folder as a panel lists it, and the panel's default order.

use std::ffi::{OsStr, OsString};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::order::name_key;
use crate::size::Timestamp;

/// What an entry of a folder is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum EntryKind {
    /// A folder.
    Folder,
    /// A regular file.
    File,
    /// A symbolic link; it is listed as itself and never followed.
    Link,
    /// The row `..` that a panel adds above the entries of a folder below its zone's root; never read from a source.
    Parent,
}

/// One entry of a folder: its name, what it is, its size in bytes (0 for a folder), its last change, whether it is
/// hidden and whether it is a folder on another volume.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    /// The name within its folder, for display: lossy (`U+FFFD`) when the system's name is not valid UTF-8.
    pub name: String,
    /// The system's exact name, set only when `name` differs from it.
    pub exact: Option<OsString>,
    /// What it is.
    pub kind: EntryKind,
    /// The size in bytes; 0 for a folder.
    pub size: u64,
    /// The last change; `None` when the source does not know it.
    pub modified: Option<Timestamp>,
    /// Whether the entry is hidden: its name starts with a dot, or the source marks it so.
    pub hidden: bool,
    /// A folder on another volume than the folder that lists it: a volume is mounted at it.
    pub other_volume: bool,
}

impl Entry {
    /// An entry with the given name, kind and size, of unknown date; a name that starts with a dot is hidden.
    pub fn new(name: impl Into<String>, kind: EntryKind, size: u64) -> Self {
        let name = name.into();
        let hidden = name.starts_with('.');
        Self { name, exact: None, kind, size, modified: None, hidden, other_volume: false }
    }

    /// An entry named by the system's exact name; `exact` is kept only when the name is not valid UTF-8. A name that
    /// starts with a dot byte is hidden, as in `new`.
    pub fn from_os(name: &OsStr, kind: EntryKind, size: u64) -> Self {
        let hidden = name.as_encoded_bytes().starts_with(b".");
        let exact = name.to_str().is_none().then(|| name.to_os_string());
        Self {
            name: name.to_string_lossy().into_owned(),
            exact,
            kind,
            size,
            modified: None,
            hidden,
            other_volume: false,
        }
    }

    /// The system's exact name: `exact`, else `name`. Every path to the entry is joined from it.
    pub fn os_name(&self) -> &OsStr {
        self.exact.as_deref().unwrap_or_else(|| OsStr::new(&self.name))
    }

    /// The same entry with its last change set.
    #[must_use]
    pub fn with_modified(mut self, modified: Timestamp) -> Self {
        self.modified = Some(modified);
        self
    }

    /// The same entry, hidden when `hidden` is set; an entry already hidden stays hidden.
    #[must_use]
    pub fn with_hidden(mut self, hidden: bool) -> Self {
        self.hidden |= hidden;
        self
    }

    /// The same entry marked as a folder on another volume than the folder that lists it.
    #[must_use]
    pub fn with_other_volume(mut self) -> Self {
        self.other_volume = true;
        self
    }
}

/// The extension of a file name: the part after its last dot. A folder, a link, a name without a dot, a name whose only
/// dot is the first character (`.zshrc`) and a name ending with a dot have none.
pub fn extension_of(name: &str, kind: EntryKind) -> Option<&str> {
    split_extension(name, kind).1
}

/// A name cut at its extension's dot: the stem (the whole name when there is no extension) and the extension, by the
/// rule of `extension_of`, the one place that rule lives.
pub(crate) fn split_extension(name: &str, kind: EntryKind) -> (&str, Option<&str>) {
    if kind != EntryKind::File {
        return (name, None);
    }
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && !extension.is_empty() => (stem, Some(extension)),
        _ => (name, None),
    }
}

/// Sorts entries the way a panel lists them by default: folders first, then everything else; within each group by
/// name (`name_key`: case ignored, numbers by value, accents as their base letter, the exact bytes last), computed once
/// per entry, so the order never depends on the input's.
pub fn sort_for_panel(entries: &mut [Entry]) {
    entries.sort_by_cached_key(|entry| (entry.kind != EntryKind::Folder, name_key(&entry.name, entry.os_name())));
}

#[cfg(test)]
mod tests {
    use super::{Entry, EntryKind, sort_for_panel, split_extension};

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    mod negative {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        use super::{Entry, EntryKind, names, sort_for_panel, split_extension};

        #[test]
        fn a_lossy_name_keeps_its_exact_bytes() {
            let bytes = OsStr::from_bytes(b"bad\xff.txt");

            let entry = Entry::from_os(bytes, EntryKind::File, 1);

            assert!(entry.name.contains('\u{FFFD}'));
            assert_eq!(entry.os_name(), bytes);
        }

        #[test]
        fn a_name_without_an_extension_is_its_own_stem() {
            for name in [".profile", "photo.", "README", "my.photos"] {
                let kind = if name == "my.photos" { EntryKind::Folder } else { EntryKind::File };
                assert_eq!(split_extension(name, kind), (name, None));
            }
            assert_eq!(split_extension("photo.jpg", EntryKind::Link), ("photo.jpg", None));
        }

        use crate::entry::extension_of;

        #[test]
        fn a_dot_name_without_another_dot_has_no_extension() {
            assert_eq!(extension_of(".zshrc", EntryKind::File), None);
        }

        #[test]
        fn a_trailing_dot_is_no_extension() {
            assert_eq!(extension_of("name.", EntryKind::File), None);
        }

        #[test]
        fn a_folder_has_no_extension() {
            assert_eq!(extension_of("a.b", EntryKind::Folder), None);
        }

        #[test]
        fn a_link_has_no_extension() {
            assert_eq!(extension_of("a.b", EntryKind::Link), None);
        }

        #[test]
        fn a_name_without_a_dot_has_none() {
            assert_eq!(extension_of("README", EntryKind::File), None);
        }

        #[test]
        fn with_hidden_false_never_unhides_a_dot_name() {
            assert!(Entry::new(".git", EntryKind::Folder, 0).with_hidden(false).hidden);
        }

        #[test]
        fn leaves_an_empty_list_empty() {
            let mut entries: Vec<Entry> = Vec::new();

            sort_for_panel(&mut entries);

            assert_eq!(entries, []);
        }

        #[test]
        fn never_puts_a_file_before_a_folder_whatever_their_names() {
            let mut entries = vec![Entry::new("a.txt", EntryKind::File, 1), Entry::new("zeta", EntryKind::Folder, 0)];

            sort_for_panel(&mut entries);

            assert_eq!(names(&entries), ["zeta", "a.txt"]);
        }

        #[test]
        fn never_puts_a_link_among_the_folders() {
            let mut entries = vec![Entry::new("b", EntryKind::Link, 0), Entry::new("c", EntryKind::Folder, 0)];

            sort_for_panel(&mut entries);

            assert_eq!(names(&entries), ["c", "b"]);
        }
    }

    mod positive {
        use proptest::prelude::*;

        use super::{Entry, EntryKind, names, sort_for_panel, split_extension};
        use crate::entry::extension_of;

        #[test]
        fn a_utf8_name_has_no_exact() {
            let entry = Entry::from_os(std::ffi::OsStr::new("a.txt"), EntryKind::File, 1);

            assert_eq!(entry.exact, None);
            assert_eq!(entry.os_name(), std::ffi::OsStr::new("a.txt"));
            assert_eq!(entry, Entry::new("a.txt", EntryKind::File, 1));
        }

        #[test]
        fn from_os_hides_a_dot_name() {
            assert!(Entry::from_os(std::ffi::OsStr::new(".git"), EntryKind::Folder, 0).hidden);
        }

        #[test]
        fn split_extension_cuts_at_the_last_dot() {
            assert_eq!(split_extension("a.tar.gz", EntryKind::File), ("a.tar", Some("gz")));
            assert_eq!(split_extension("photo.jpg", EntryKind::File), ("photo", Some("jpg")));
        }
        use crate::size::Timestamp;

        #[test]
        fn entry_kind_parent_is_kebab_case() {
            assert_eq!(serde_json::to_string(&EntryKind::Parent).unwrap(), r#""parent""#);
            assert_eq!(extension_of("a.b", EntryKind::Parent), None);
        }

        #[test]
        fn the_extension_is_the_last_part() {
            assert_eq!(extension_of("archive.tar.gz", EntryKind::File), Some("gz"));
            assert_eq!(extension_of(".config.json", EntryKind::File), Some("json"));
        }

        #[test]
        fn a_dot_name_is_hidden() {
            assert!(Entry::new(".zshrc", EntryKind::File, 1).hidden);
            assert!(!Entry::new("zshrc", EntryKind::File, 1).hidden);
        }

        #[test]
        fn with_modified_and_with_hidden_set_the_fields() {
            let entry = Entry::new("a", EntryKind::File, 1).with_modified(Timestamp::from_secs(7)).with_hidden(true);
            assert_eq!((entry.modified, entry.hidden), (Some(Timestamp::from_secs(7)), true));
            assert_eq!(Entry::new("a", EntryKind::File, 1).modified, None);
        }

        #[test]
        fn with_other_volume_marks_the_entry() {
            assert!(Entry::new("disk", EntryKind::Folder, 0).with_other_volume().other_volume);
            assert!(!Entry::new("disk", EntryKind::Folder, 0).other_volume);
            assert!(!Entry::from_os(std::ffi::OsStr::new("disk"), EntryKind::Folder, 0).other_volume);
        }

        #[test]
        fn sorts_names_case_ignored() {
            let mut entries = vec![
                Entry::new("beta.txt", EntryKind::File, 2),
                Entry::new("Alpha.txt", EntryKind::File, 1),
                Entry::new("gamma.txt", EntryKind::File, 3),
            ];

            sort_for_panel(&mut entries);

            assert_eq!(names(&entries), ["Alpha.txt", "beta.txt", "gamma.txt"]);
        }

        #[test]
        fn entry_kind_serializes_as_kebab_case() {
            assert_eq!(serde_json::to_string(&EntryKind::Folder).unwrap(), "\"folder\"");
            assert_eq!(serde_json::from_str::<EntryKind>("\"link\"").unwrap(), EntryKind::Link);
        }

        #[test]
        fn breaks_a_tie_of_case_by_the_exact_name() {
            let mut entries = vec![Entry::new("readme", EntryKind::File, 0), Entry::new("README", EntryKind::File, 0)];

            sort_for_panel(&mut entries);

            assert_eq!(names(&entries), ["README", "readme"]);
        }

        /// A folder's entries: names are unique within a folder.
        fn any_folder() -> impl Strategy<Value = Vec<Entry>> {
            let kind = prop_oneof![Just(EntryKind::Folder), Just(EntryKind::File), Just(EntryKind::Link)];
            prop::collection::btree_map("[a-zA-Z0-9._ -]{1,12}", (kind, any::<u64>()), 0..32).prop_map(|entries| {
                entries.into_iter().map(|(name, (kind, size))| Entry::new(name, kind, size)).collect()
            })
        }

        proptest! {
            #[test]
            fn gives_the_same_order_whatever_the_input_order(mut entries in any_folder()) {
                let mut reversed: Vec<Entry> = entries.iter().rev().cloned().collect();

                sort_for_panel(&mut entries);
                sort_for_panel(&mut reversed);

                prop_assert_eq!(entries, reversed);
            }
        }
    }
}
