//! The verify: the BLAKE3 hash of a source and of its copy read back past the system's cache.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use commander_core::{CancelToken, Copier, CopyError};

use crate::disk_copier::{io_error, regular_file};

/// The size of one block hashed: `cancel` is checked once per block.
const BLOCK: usize = 1 << 20;

/// BLAKE3 of `source` (read normally) and of `copy` (through `open_uncached`, which syncs it first), in 1 MiB blocks,
/// `cancel` between them.
pub(crate) fn same_content(
    copier: &dyn Copier,
    source: &Path,
    copy: &Path,
    cancel: &CancelToken,
) -> Result<bool, CopyError> {
    let original = hash(File::from(regular_file(source)?), cancel)?;
    let written = hash(copier.open_uncached(copy)?, cancel)?;
    Ok(original == written)
}

pub(crate) fn hash(mut reader: impl Read, cancel: &CancelToken) -> Result<blake3::Hash, CopyError> {
    let mut hasher = blake3::Hasher::new();
    let mut block = vec![0_u8; BLOCK];
    loop {
        if cancel.is_cancelled() {
            return Err(CopyError::Cancelled);
        }
        let read = match reader.read(&mut block) {
            Ok(0) => return Ok(hasher.finalize()),
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(io_error(&error)),
        };
        hasher.update(&block[..read]);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use commander_testing::{FakeCopier, FixtureTree, Node};

    use super::*;
    use crate::DiskCopier;

    fn tree() -> FixtureTree {
        let tree = FixtureTree::build(&[Node::Folder("t")]).unwrap();
        fs::write(tree.root().join("t/a"), "same bytes").unwrap();
        fs::write(tree.root().join("t/b"), "same bytes").unwrap();
        fs::write(tree.root().join("t/c"), "other byte").unwrap();
        tree
    }

    mod negative {
        use super::*;

        #[test]
        fn a_different_copy_is_not_the_same() {
            let tree = tree();

            let same =
                same_content(&DiskCopier, &tree.root().join("t/a"), &tree.root().join("t/c"), &CancelToken::new());

            assert_eq!(same, Ok(false));
        }

        #[test]
        fn a_cancelled_verify_stops() {
            let tree = tree();
            let cancel = CancelToken::new();
            cancel.cancel();

            let same = same_content(&DiskCopier, &tree.root().join("t/a"), &tree.root().join("t/b"), &cancel);

            assert_eq!(same, Err(CopyError::Cancelled));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_equal_copy_is_read_back_past_the_cache() {
            let tree = tree();
            let copier = FakeCopier::new(std::sync::Arc::new(DiskCopier));
            let copy = tree.root().join("t/b");

            let same = same_content(&copier, &tree.root().join("t/a"), &copy, &CancelToken::new());

            assert_eq!(same, Ok(true));
            assert_eq!(copier.calls(), [commander_testing::CopierCall::Uncached(copy)]);
        }
    }
}
