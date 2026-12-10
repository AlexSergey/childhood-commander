//! A selection list kept in memory: no file is written.

use std::path::PathBuf;
use std::sync::Mutex;

use commander_core::{SelectionList, StoreError};

use crate::lock::locked;

/// The path `MemorySelectionList::write` answers.
pub const MEMORY_SELECTION_LIST: &str = "/memory/selection.txt";

/// The core's `SelectionList` for tests: keeps the paths of each write and answers `MEMORY_SELECTION_LIST`.
#[derive(Debug, Default)]
pub struct MemorySelectionList {
    failure: Option<StoreError>,
    writes: Mutex<Vec<Vec<PathBuf>>>,
    current: Mutex<Vec<PathBuf>>,
}

impl MemorySelectionList {
    /// A list that takes every write.
    pub fn new() -> Self {
        Self::default()
    }

    /// Every `write` fails with `error`.
    pub fn failing(error: StoreError) -> Self {
        Self { failure: Some(error), ..Self::default() }
    }

    /// The paths of every write, in order.
    pub fn writes(&self) -> Vec<Vec<PathBuf>> {
        locked(&self.writes).clone()
    }

    /// The paths in the list now: the last write's, empty after a `clear`.
    pub fn current(&self) -> Vec<PathBuf> {
        locked(&self.current).clone()
    }
}

impl SelectionList for MemorySelectionList {
    fn write(&self, paths: &[PathBuf]) -> Result<PathBuf, StoreError> {
        if let Some(error) = &self.failure {
            return Err(error.clone());
        }
        locked(&self.writes).push(paths.to_vec());
        *locked(&self.current) = paths.to_vec();
        Ok(PathBuf::from(MEMORY_SELECTION_LIST))
    }

    fn clear(&self) -> Result<(), StoreError> {
        locked(&self.current).clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn a_failing_list_refuses_the_write() {
            let list = MemorySelectionList::failing(StoreError::Broken);
            assert_eq!(list.write(&[PathBuf::from("/a")]), Err(StoreError::Broken));
            assert_eq!(list.writes(), Vec::<Vec<PathBuf>>::new());
            assert_eq!(list.current(), Vec::<PathBuf>::new());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_last_write_is_current_until_cleared() {
            let list = MemorySelectionList::new();
            list.write(&[PathBuf::from("/a")]).unwrap();
            let path = list.write(&[PathBuf::from("/b"), PathBuf::from("/c d")]).unwrap();
            assert_eq!(path, PathBuf::from(MEMORY_SELECTION_LIST));
            assert_eq!(list.current(), [PathBuf::from("/b"), PathBuf::from("/c d")]);
            assert_eq!(list.writes().len(), 2);
            list.clear().unwrap();
            assert_eq!(list.current(), Vec::<PathBuf>::new());
            assert_eq!(list.writes().len(), 2);
        }
    }
}
