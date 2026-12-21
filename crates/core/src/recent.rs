//! The lists the app remembers between sessions, and where they are kept.

use crate::settings::StoreError;

/// How many masks are kept.
pub const RECENT_MASKS: usize = 10;

/// The lists the app remembers between sessions; plan 012 adds its own, plan 010 keeps its lists in `session.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentLists {
    /// The masks applied, newest first, at most `RECENT_MASKS`.
    pub masks: Vec<String>,
}

impl RecentLists {
    /// Puts `mask` first, dropping an equal one and the oldest past `RECENT_MASKS`.
    pub fn remember_mask(&mut self, mask: &str) {
        self.masks.retain(|kept| kept != mask);
        self.masks.insert(0, mask.to_owned());
        self.masks.truncate(RECENT_MASKS);
    }
}

/// Where the remembered lists are kept; `commander-store` keeps them in a file, `commander-testing` in memory.
pub trait RecentStore: Send + Sync {
    /// The lists; a missing file is empty lists.
    fn load(&self) -> Result<RecentLists, StoreError>;
    /// Writes the lists; a file of a newer version is never written over (`NewerVersion`).
    fn save(&self, lists: &RecentLists) -> Result<(), StoreError>;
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
        fn remembering_an_eleventh_mask_drops_the_oldest() {
            let mut recent = lists(&["9", "8", "7", "6", "5", "4", "3", "2", "1", "0"]);
            recent.remember_mask("new");
            assert_eq!(recent.masks.len(), RECENT_MASKS);
            assert_eq!(recent.masks.first().map(String::as_str), Some("new"));
            assert_eq!(recent.masks.last().map(String::as_str), Some("1"));
        }

        #[test]
        fn remembering_a_mask_again_keeps_one_copy() {
            let mut recent = lists(&["*.md", "*.jpg", "*.txt"]);
            recent.remember_mask("*.jpg");
            assert_eq!(recent, lists(&["*.jpg", "*.md", "*.txt"]));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn remember_mask_puts_it_first() {
            let mut recent = lists(&["*.md"]);
            recent.remember_mask("*.txt");
            assert_eq!(recent, lists(&["*.txt", "*.md"]));
        }
    }
}
