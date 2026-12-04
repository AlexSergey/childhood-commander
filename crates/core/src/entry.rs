//! An entry of a folder as a panel lists it, and the panel's default order.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
}

/// One entry of a folder: its name, what it is and its size in bytes (0 for a folder).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    /// The name within its folder.
    pub name: String,
    /// What it is.
    pub kind: EntryKind,
    /// The size in bytes; 0 for a folder.
    pub size: u64,
}

impl Entry {
    /// An entry with the given name, kind and size.
    pub fn new(name: impl Into<String>, kind: EntryKind, size: u64) -> Self {
        Self { name: name.into(), kind, size }
    }
}

/// Sorts entries the way a panel lists them by default: folders first, then everything else; within each group by
/// name, case ignored, with the exact name breaking a tie so the order never depends on the input's.
pub fn sort_for_panel(entries: &mut [Entry]) {
    entries.sort_by(panel_order);
}

fn panel_order(left: &Entry, right: &Entry) -> Ordering {
    let is_folder = |entry: &Entry| entry.kind == EntryKind::Folder;
    is_folder(right)
        .cmp(&is_folder(left))
        .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        .then_with(|| left.name.cmp(&right.name))
}

#[cfg(test)]
mod tests {
    use super::{Entry, EntryKind, sort_for_panel};

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    mod negative {
        use super::{Entry, EntryKind, names, sort_for_panel};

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

        use super::{Entry, EntryKind, names, sort_for_panel};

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
