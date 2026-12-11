//! The size column of one row.

use serde::Serialize;
use ts_rs::TS;

use crate::size::ByteSize;

/// The size column of one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SizeView {
    /// A file's or a link's size, from the listing.
    Bytes {
        /// The size.
        bytes: ByteSize,
    },
    /// A folder not sized, or whose sizing was cancelled; the parent row.
    Unknown,
    /// A folder being sized.
    Counting,
    /// A folder sized; `partial` when a folder below it could not be read.
    Counted {
        /// What was counted.
        bytes: ByteSize,
        /// A folder below it could not be read: the size is at least `bytes`.
        partial: bool,
    },
}

impl SizeView {
    /// The size when it is whole: `Bytes`, or `Counted` not partial; for `EntryRef.size` and the status line.
    pub fn known(self) -> Option<ByteSize> {
        match self {
            Self::Bytes { bytes } | Self::Counted { bytes, partial: false } => Some(bytes),
            Self::Unknown | Self::Counting | Self::Counted { partial: true, .. } => None,
        }
    }

    /// What plan 007 sorts by: `Bytes` and `Counted` (partial too); `None` sorts after every size.
    pub fn sort_bytes(self) -> Option<ByteSize> {
        match self {
            Self::Bytes { bytes } | Self::Counted { bytes, .. } => Some(bytes),
            Self::Unknown | Self::Counting => None,
        }
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::SizeView;
        use crate::size::ByteSize;

        #[test]
        fn an_unknown_or_counting_size_is_not_known() {
            for size in [SizeView::Unknown, SizeView::Counting] {
                assert_eq!((size.known(), size.sort_bytes()), (None, None));
            }
        }

        #[test]
        fn a_partial_count_is_not_known_but_sorts() {
            let size = SizeView::Counted { bytes: ByteSize::new(4096), partial: true };
            assert_eq!((size.known(), size.sort_bytes()), (None, Some(ByteSize::new(4096))));
        }
    }

    mod positive {
        use super::super::SizeView;
        use crate::size::ByteSize;

        #[test]
        fn bytes_and_a_whole_count_are_known() {
            let file = SizeView::Bytes { bytes: ByteSize::new(120) };
            assert_eq!((file.known(), file.sort_bytes()), (Some(ByteSize::new(120)), Some(ByteSize::new(120))));
            let folder = SizeView::Counted { bytes: ByteSize::new(4096), partial: false };
            assert_eq!((folder.known(), folder.sort_bytes()), (Some(ByteSize::new(4096)), Some(ByteSize::new(4096))));
        }

        #[test]
        fn size_view_is_tagged_kebab_case_on_the_wire() {
            let wire = |size: SizeView| serde_json::to_string(&size).unwrap();
            assert_eq!(wire(SizeView::Bytes { bytes: ByteSize::new(120) }), r#"{"kind":"bytes","bytes":120}"#);
            assert_eq!(wire(SizeView::Unknown), r#"{"kind":"unknown"}"#);
            assert_eq!(wire(SizeView::Counting), r#"{"kind":"counting"}"#);
            assert_eq!(
                wire(SizeView::Counted { bytes: ByteSize::new(4096), partial: false }),
                r#"{"kind":"counted","bytes":4096,"partial":false}"#
            );
        }
    }
}
