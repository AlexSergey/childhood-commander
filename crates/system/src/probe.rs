//! What the zones ask of the system about a folder: its device and its volume's space.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use commander_core::{ByteSize, Space};

/// What the zones ask of the system about a folder: its device and its volume's space.
pub trait VolumeProbe: Send + Sync {
    /// The device the folder at `path` lives on; `None` when it cannot be read.
    fn device(&self, path: &Path) -> Option<u64>;
    /// The free and total space of the volume holding `path`; `None` when it cannot be read.
    fn space(&self, path: &Path) -> Option<Space>;
}

/// The system's answers: the device from the folder's metadata, the space from `statfs`.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemProbe;

impl VolumeProbe for SystemProbe {
    fn device(&self, path: &Path) -> Option<u64> {
        fs::metadata(path).ok().map(|metadata| metadata.dev())
    }

    /// Free is the blocks an ordinary user may still take, total all the blocks; an overflow is `None`.
    fn space(&self, path: &Path) -> Option<Space> {
        let stat = rustix::fs::statfs(path).ok()?;
        let block = u64::from(stat.f_bsize);
        let free = stat.f_bavail.checked_mul(block)?;
        let total = stat.f_blocks.checked_mul(block)?;
        Some(Space { free: ByteSize::new(free), total: ByteSize::new(total) })
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use commander_testing::{FixtureTree, Node};

        use super::super::{SystemProbe, VolumeProbe};

        #[test]
        fn the_system_probe_has_no_device_for_a_missing_path() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();
            let missing = tree.root().join("missing");
            assert_eq!(SystemProbe.device(&missing), None);
            assert_eq!(SystemProbe.space(&missing), None);
        }
    }

    mod positive {
        use commander_testing::{FixtureTree, Node};

        use super::super::{SystemProbe, VolumeProbe};

        #[test]
        fn the_system_probe_reads_a_temporary_folder() {
            let tree = FixtureTree::build(&[Node::Folder("present")]).unwrap();
            assert!(SystemProbe.device(tree.root()).is_some());
            let space = SystemProbe.space(tree.root()).unwrap();
            assert!(space.free <= space.total, "{space:?}");
        }
    }
}
