//! What the zones ask of the system about a volume: its space.

use std::path::Path;

use commander_core::{ByteSize, Space, SpaceProbe};

/// The system's answer: what macOS calls available where it says, else `statfs`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemSpace;

impl SpaceProbe for SystemSpace {
    /// Free is what macOS calls available, else the blocks an ordinary user may still take; total is all the blocks.
    /// Without a `statfs` there is no space, and so does an overflow.
    fn space(&self, root: &Path) -> Option<Space> {
        let stat = rustix::fs::statfs(root).ok()?;
        let block = u64::from(stat.f_bsize);
        let free = statfs_bytes(stat.f_bavail, block)?;
        let total = statfs_bytes(stat.f_blocks, block)?;
        Some(space_of(commander_macos::available(root), free, total))
    }
}

/// The space of a volume from what the system said: `available` where it is there, else what `statfs` calls free, and
/// never above the total; the total always `statfs`'s.
pub(crate) fn space_of(available: Option<u64>, free: u64, total: u64) -> Space {
    Space { free: ByteSize::new(free_from(available, free, total)), total: ByteSize::new(total) }
}

/// What an ordinary user may still take on the volume that holds `path`: the one rule of the tab and of the question.
/// Without a `statfs` (`None`, an overflow) there is nothing, and `available` is not asked.
pub(crate) fn free_on(path: &Path, statfs_free: Option<u64>, statfs_total: Option<u64>) -> Option<u64> {
    let (free, total) = (statfs_free?, statfs_total?);
    Some(free_from(commander_macos::available(path), free, total))
}

/// The rule itself: `available` where it is there, else `statfs`'s free, never above the total.
pub(crate) fn free_from(available: Option<u64>, statfs_free: u64, total: u64) -> u64 {
    available.unwrap_or(statfs_free).min(total)
}

/// `blocks` of `block` bytes, `None` on an overflow.
pub(crate) fn statfs_bytes(blocks: u64, block: u64) -> Option<u64> {
    blocks.checked_mul(block)
}

#[cfg(test)]
mod tests {
    use commander_core::SpaceProbe;
    use commander_testing::{FixtureTree, Node};

    use super::{SystemSpace, free_from, free_on, space_of, statfs_bytes};

    mod negative {
        use super::*;

        #[test]
        fn without_an_available_capacity_the_free_space_is_statfs() {
            assert_eq!(space_of(None, 40, 100).free.get(), 40);
            assert_eq!(free_from(None, 40, 100), 40);
        }

        #[test]
        fn a_free_space_above_the_total_is_cut_to_the_total() {
            assert_eq!(space_of(Some(900), 40, 100).free.get(), 100);
            assert_eq!(free_from(Some(900), 40, 100), 100);
            assert_eq!(free_from(None, 400, 100), 100);
        }

        #[test]
        fn without_a_statfs_there_is_no_free_space_on_a_path() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert_eq!(free_on(tree.root(), None, Some(100)), None);
            assert_eq!(free_on(tree.root(), Some(40), None), None);
        }

        #[test]
        fn an_overflow_is_no_space() {
            assert_eq!(statfs_bytes(u64::MAX, 2), None);
            assert_eq!(statfs_bytes(2, u64::MAX), None);
        }

        #[test]
        fn a_missing_path_has_no_space() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert_eq!(SystemSpace.space(&tree.root().join("missing")), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_available_capacity_wins_over_statfs() {
            assert_eq!(space_of(Some(70), 40, 100).free.get(), 70);
            assert_eq!(free_from(Some(70), 40, 100), 70);
        }

        #[test]
        fn a_path_with_no_available_capacity_has_its_statfs_free_space() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            assert_eq!(free_on(&tree.root().join("missing"), Some(40), Some(100)), Some(40));
        }

        #[test]
        fn the_total_is_always_statfs() {
            assert_eq!(space_of(Some(70), 40, 100).total.get(), 100);
            assert_eq!(space_of(None, 40, 100).total.get(), 100);
        }

        #[test]
        fn a_temporary_folder_has_a_space() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();

            let space = SystemSpace.space(tree.root()).unwrap();

            assert!(space.free <= space.total, "{space:?}");
        }
    }
}
