//! The selection's requests: what `select` does to a panel's selection, and which folders a sizing takes.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::entry::EntryKind;
use crate::ids::EntryId;
use crate::panel::CursorMove;
use crate::size::ByteSize;
use crate::text::{Text, TextArg};
use crate::texts::{PANEL_COUNTED, PANEL_COUNTED_PARTIAL, core_text};

/// What `select` does to a panel's selection; the parent row is never selected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SelectRequest {
    /// Selects the entry, or unselects it (a click, later).
    Toggle {
        /// The entry.
        entry: EntryId,
    },
    /// Space: `Toggle`, then, as the settings say, sizes the entry when the toggle selected a folder of unknown size
    /// (`core.panels.space-sizes-folder`) and moves the cursor to the next row (`core.panels.space-advances`).
    ToggleByKey {
        /// The entry under the cursor.
        entry: EntryId,
    },
    /// Shift with an arrow: the cursor moves as `to` says; the rows it leaves, from where it was up to the row it lands
    /// on (that one excluded), take the state the first of them did not have. A cursor that cannot move toggles its
    /// own row.
    Sweep {
        /// Where the cursor goes.
        to: CursorMove,
    },
    /// Selects every entry.
    All,
    /// Unselects every entry.
    None,
    /// Selects what is not selected and unselects what is.
    Invert,
    /// Adds every file with the extension of the cursor's file (case ignored); nothing for a folder or no extension.
    SameExtension,
    /// Selects again the names kept before the panel's last operation, those still listed, when the panel shows the
    /// folder they were kept in.
    Restore,
}

/// The selection commands a key can run: `SelectRequest` without an entry, the same tags on the wire, so the UI
/// sends `how` as the request.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SelectHow {
    /// Shift with an arrow: as `SelectRequest::Sweep`.
    Sweep {
        /// Where the cursor goes.
        to: CursorMove,
    },
    /// Selects every entry.
    All,
    /// Unselects every entry.
    None,
    /// Selects what is not selected and unselects what is.
    Invert,
    /// Adds every file with the extension of the cursor's file.
    SameExtension,
    /// Selects again the names kept before the panel's last operation.
    Restore,
}

impl From<SelectHow> for SelectRequest {
    /// Tag for tag: `Sweep { to }` is `Sweep { to }`, `All` is `All`, and so on.
    fn from(how: SelectHow) -> Self {
        match how {
            SelectHow::Sweep { to } => Self::Sweep { to },
            SelectHow::All => Self::All,
            SelectHow::None => Self::None,
            SelectHow::Invert => Self::Invert,
            SelectHow::SameExtension => Self::SameExtension,
            SelectHow::Restore => Self::Restore,
        }
    }
}

/// Which folders `size_folders` sizes: the selected ones (the cursor's when nothing is selected), or every folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum SizeScope {
    /// The selected folders, or the cursor's when nothing is selected.
    Selection,
    /// Every folder of the panel.
    All,
}

/// What a walk found: files, folders and links below the top items (the top items counted too), their logical
/// bytes (a link counts as itself), and the folders that could not be read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// The files counted.
    pub files: u64,
    /// The folders counted.
    pub folders: u64,
    /// The links counted, each as itself.
    pub links: u64,
    /// The logical bytes of the files and links.
    pub bytes: ByteSize,
    /// The folders that could not be read.
    pub unreadable: u64,
}

impl Tally {
    /// Adds one listed entry (saturating): a file or a link adds one to its count and `size` to `bytes`; a folder adds
    /// one to `folders` and no bytes; the parent row nothing.
    pub fn add(&mut self, kind: EntryKind, size: u64) {
        let count = match kind {
            EntryKind::File => &mut self.files,
            EntryKind::Link => &mut self.links,
            EntryKind::Folder => {
                self.folders = self.folders.saturating_add(1);
                return;
            }
            EntryKind::Parent => return,
        };
        *count = count.saturating_add(1);
        self.bytes = ByteSize::new(self.bytes.get().saturating_add(size));
    }

    /// The tally as the status line says it: `core.panel.counted` (`files`, `folders`, `links` as counts, `size` as a
    /// size) or, with an unreadable folder, `core.panel.counted.partial` (the same and `unreadable`).
    #[must_use]
    pub fn text(&self) -> Text {
        let key = if self.unreadable > 0 { PANEL_COUNTED_PARTIAL } else { PANEL_COUNTED };
        let text = core_text(key)
            .with("files", TextArg::Count(self.files))
            .with("folders", TextArg::Count(self.folders))
            .with("links", TextArg::Count(self.links))
            .with("size", TextArg::Size(self.bytes));
        if self.unreadable > 0 { text.with("unreadable", TextArg::Count(self.unreadable)) } else { text }
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;
        use crate::entry::EntryKind;
        use crate::size::ByteSize;

        #[test]
        fn a_request_without_its_entry_does_not_deserialize() {
            assert!(serde_json::from_str::<SelectRequest>(r#"{"kind":"toggle"}"#).is_err());
        }

        #[test]
        fn an_unknown_kind_does_not_deserialize() {
            assert!(serde_json::from_str::<SelectRequest>(r#"{"kind":"select-everything"}"#).is_err());
        }

        #[test]
        fn the_parent_row_adds_nothing() {
            let mut tally = Tally::default();
            tally.add(EntryKind::Parent, 40);
            assert_eq!(tally, Tally::default());
        }

        #[test]
        fn an_unreadable_folder_makes_the_text_partial() {
            let tally = Tally { files: 3, folders: 2, links: 1, bytes: ByteSize::new(311), unreadable: 2 };
            let expected = core_text(PANEL_COUNTED_PARTIAL)
                .with("files", TextArg::Count(3))
                .with("folders", TextArg::Count(2))
                .with("links", TextArg::Count(1))
                .with("size", TextArg::Size(ByteSize::new(311)))
                .with("unreadable", TextArg::Count(2));
            assert_eq!(tally.text(), expected);
        }

        #[test]
        fn a_tally_saturates() {
            let mut tally = Tally { bytes: ByteSize::new(u64::MAX - 1), files: u64::MAX, ..Tally::default() };
            tally.add(EntryKind::File, 5);
            assert_eq!(tally.bytes, ByteSize::new(u64::MAX));
            assert_eq!(tally.files, u64::MAX);
        }
    }

    mod positive {
        use super::super::*;
        use crate::entry::EntryKind;
        use crate::ids::EntryId;
        use crate::panel::CursorMove;
        use crate::size::ByteSize;

        fn json(request: &SelectRequest) -> String {
            serde_json::to_string(request).unwrap()
        }

        #[test]
        fn the_requests_are_tagged_on_the_wire() {
            let entry = EntryId::new(4);
            let cases = [
                (SelectRequest::Toggle { entry }, r#"{"kind":"toggle","entry":4}"#),
                (SelectRequest::ToggleByKey { entry }, r#"{"kind":"toggle-by-key","entry":4}"#),
                (SelectRequest::Sweep { to: CursorMove::Next }, r#"{"kind":"sweep","to":{"kind":"next"}}"#),
                (SelectRequest::All, r#"{"kind":"all"}"#),
                (SelectRequest::None, r#"{"kind":"none"}"#),
                (SelectRequest::Invert, r#"{"kind":"invert"}"#),
                (SelectRequest::SameExtension, r#"{"kind":"same-extension"}"#),
                (SelectRequest::Restore, r#"{"kind":"restore"}"#),
            ];
            for (request, expected) in cases {
                assert_eq!(json(&request), expected);
                assert_eq!(serde_json::from_str::<SelectRequest>(expected).unwrap(), request);
            }
        }

        #[test]
        fn select_how_has_the_requests_tags() {
            let hows = [
                SelectHow::Sweep { to: CursorMove::Previous },
                SelectHow::All,
                SelectHow::None,
                SelectHow::Invert,
                SelectHow::SameExtension,
                SelectHow::Restore,
            ];
            for how in hows {
                let request = SelectRequest::from(how.clone());
                assert_eq!(serde_json::to_string(&how).unwrap(), json(&request));
            }
        }

        #[test]
        fn files_links_and_folders_are_counted_apart() {
            let mut tally = Tally::default();
            tally.add(EntryKind::File, 3);
            tally.add(EntryKind::Link, 9);
            tally.add(EntryKind::Folder, 4096);
            assert_eq!(tally, Tally { files: 1, links: 1, folders: 1, bytes: ByteSize::new(12), unreadable: 0 });
        }

        #[test]
        fn the_text_says_files_folders_links_and_size() {
            let tally = Tally { files: 3, folders: 2, links: 1, bytes: ByteSize::new(311), unreadable: 0 };
            let expected: Text = core_text(PANEL_COUNTED)
                .with("files", TextArg::Count(3))
                .with("folders", TextArg::Count(2))
                .with("links", TextArg::Count(1))
                .with("size", TextArg::Size(ByteSize::new(311)));
            assert_eq!(tally.text(), expected);
        }

        #[test]
        fn size_scope_is_kebab_case_on_the_wire() {
            assert_eq!(serde_json::to_string(&SizeScope::Selection).unwrap(), r#""selection""#);
            assert_eq!(serde_json::to_string(&SizeScope::All).unwrap(), r#""all""#);
            assert_eq!(serde_json::from_str::<SizeScope>(r#""selection""#).unwrap(), SizeScope::Selection);
            assert_eq!(serde_json::from_str::<SizeScope>(r#""all""#).unwrap(), SizeScope::All);
        }
    }
}
