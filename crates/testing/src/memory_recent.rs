//! The remembered lists kept in memory: no file is written.

use std::sync::Mutex;

use commander_core::{RecentLists, RecentStore, StoreError};

use crate::lock::locked;

/// The core's `RecentStore` for tests: starts from given lists, keeps each save, may fail every save.
#[derive(Debug, Default)]
pub struct MemoryRecent {
    start: RecentLists,
    failure: Option<StoreError>,
    saves: Mutex<Vec<RecentLists>>,
}

impl MemoryRecent {
    /// Empty lists that take every save.
    pub fn new() -> Self {
        Self::default()
    }

    /// `load` answers `lists`.
    pub fn with(lists: RecentLists) -> Self {
        Self { start: lists, ..Self::default() }
    }

    /// Every `save` fails with `error` and keeps nothing.
    pub fn failing(error: StoreError) -> Self {
        Self { failure: Some(error), ..Self::default() }
    }

    /// Every saved lists, in order.
    pub fn saves(&self) -> Vec<RecentLists> {
        locked(&self.saves).clone()
    }
}

impl RecentStore for MemoryRecent {
    fn load(&self) -> Result<RecentLists, StoreError> {
        Ok(locked(&self.saves).last().cloned().unwrap_or_else(|| self.start.clone()))
    }

    fn save(&self, lists: &RecentLists) -> Result<(), StoreError> {
        if let Some(error) = &self.failure {
            return Err(error.clone());
        }
        locked(&self.saves).push(lists.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists(masks: &[&str]) -> RecentLists {
        RecentLists { masks: masks.iter().map(|mask| (*mask).to_owned()).collect() }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_failing_store_keeps_nothing() {
            let recent = MemoryRecent::failing(StoreError::Broken);
            assert_eq!(recent.save(&lists(&["*.md"])), Err(StoreError::Broken));
            assert_eq!(recent.saves(), Vec::<RecentLists>::new());
            assert_eq!(recent.load(), Ok(RecentLists::default()));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn load_answers_the_start_then_the_last_save() {
            let recent = MemoryRecent::with(lists(&["*.md"]));
            assert_eq!(recent.load(), Ok(lists(&["*.md"])));
            recent.save(&lists(&["*.txt", "*.md"])).unwrap();
            assert_eq!(recent.load(), Ok(lists(&["*.txt", "*.md"])));
            assert_eq!(recent.saves(), [lists(&["*.txt", "*.md"])]);
        }
    }
}
