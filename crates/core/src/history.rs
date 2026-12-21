//! A panel's back and forward: the folders it left by the user's commands. No IO.

/// How many folders back, and forward, each keep.
pub const HISTORY_DEPTH: usize = 64;

/// One panel's back and forward, newest last. Pure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History<T> {
    back: Vec<T>,
    forward: Vec<T>,
}

/// Empty, for any `T` (a derived default would ask `T: Default`, which a folder's place is not).
impl<T> Default for History<T> {
    fn default() -> Self {
        Self { back: Vec::new(), forward: Vec::new() }
    }
}

impl<T: Clone + PartialEq> History<T> {
    /// `from` was left for another folder by a user's command: pushed on back (an equal top is not pushed twice),
    /// forward emptied; the oldest past `HISTORY_DEPTH` dropped.
    pub fn left(&mut self, from: T) {
        self.forward.clear();
        if self.back.last() != Some(&from) {
            push(&mut self.back, from);
        }
    }

    /// The folder back goes to (back's top, taken off), `current` pushed on forward (the oldest past
    /// `HISTORY_DEPTH` dropped); `None`, and nothing changes, when back is empty.
    pub fn back(&mut self, current: T) -> Option<T> {
        let target = self.back.pop()?;
        push(&mut self.forward, current);
        Some(target)
    }

    /// The mirror of `back`.
    pub fn forward(&mut self, current: T) -> Option<T> {
        let target = self.forward.pop()?;
        push(&mut self.back, current);
        Some(target)
    }

    /// Drops back's newest folder alone, the one `back` would go to: a folder equal to the one shown, met once a gone
    /// one between them was forgotten. An older visit of it stays.
    pub fn drop_back(&mut self) {
        self.back.pop();
    }

    /// The mirror of `drop_back`.
    pub fn drop_forward(&mut self) {
        self.forward.pop();
    }

    /// Drops a folder found gone, wherever it is, in back and in forward.
    pub fn forget(&mut self, gone: &T) {
        self.back.retain(|folder| folder != gone);
        self.forward.retain(|folder| folder != gone);
    }

    /// Oldest first.
    pub fn back_list(&self) -> &[T] {
        &self.back
    }

    /// The next folder forward last.
    pub fn forward_list(&self) -> &[T] {
        &self.forward
    }

    /// A history read back: `back` and `forward` as `back_list` and `forward_list` give them (newest last), each cut to
    /// its newest `HISTORY_DEPTH`.
    pub fn from_lists(back: Vec<T>, forward: Vec<T>) -> Self {
        Self { back: newest(back), forward: newest(forward) }
    }

    /// Empties back and forward.
    pub fn clear(&mut self) {
        self.back.clear();
        self.forward.clear();
    }
}

/// How many folders the recent folders keep.
pub const RECENT_FOLDERS: usize = 100;

/// Puts `folder` first, dropping an equal one and the oldest past `RECENT_FOLDERS`. Pure.
pub fn remember_folder<T: PartialEq>(recent: &mut Vec<T>, folder: T) {
    recent.retain(|kept| kept != &folder);
    recent.insert(0, folder);
    recent.truncate(RECENT_FOLDERS);
}

/// `list` without its oldest past `HISTORY_DEPTH`.
fn newest<T>(mut list: Vec<T>) -> Vec<T> {
    let past = list.len().saturating_sub(HISTORY_DEPTH);
    list.drain(..past);
    list
}

/// Pushes `folder` on `list`, dropping the oldest past `HISTORY_DEPTH`.
fn push<T>(list: &mut Vec<T>, folder: T) {
    list.push(folder);
    if list.len() > HISTORY_DEPTH {
        list.remove(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A history that left `0`, then `1`, … up to `count - 1`.
    fn walked(count: usize) -> History<usize> {
        let mut history = History::default();
        for folder in 0..count {
            history.left(folder);
        }
        history
    }

    mod negative {
        use super::*;

        #[test]
        fn back_at_the_start_is_none() {
            let mut history = History::<usize>::default();
            assert_eq!(history.back(7), None);
            assert_eq!(history, History::default(), "nothing changes");
        }

        #[test]
        fn forward_at_the_end_is_none() {
            let mut history = walked(2);
            assert_eq!(history.forward(9), None);
            assert_eq!(history, walked(2), "nothing changes");
        }

        #[test]
        fn the_oldest_past_64_is_dropped() {
            let mut history = walked(HISTORY_DEPTH + 1);
            assert_eq!(history.back_list().len(), HISTORY_DEPTH);
            assert_eq!(history.back_list().first(), Some(&1));
            for current in 100..=100 + HISTORY_DEPTH {
                history.back(current);
            }
            assert_eq!(history.back_list(), [0_usize; 0]);
            assert_eq!(history.forward_list().len(), HISTORY_DEPTH);
        }

        #[test]
        fn a_folder_left_twice_is_one_entry() {
            let mut history = walked(1);
            history.left(0);
            assert_eq!(history.back_list(), [0]);
        }

        #[test]
        fn from_lists_keeps_the_newest_64_of_each() {
            let long: Vec<usize> = (0..=HISTORY_DEPTH).collect();
            let history = History::from_lists(long.clone(), long);
            let newest: Vec<usize> = (1..=HISTORY_DEPTH).collect();
            assert_eq!(history.back_list(), newest.as_slice());
            assert_eq!(history.forward_list(), newest.as_slice());
        }

        #[test]
        fn the_oldest_past_100_recent_folders_is_dropped() {
            let mut recent = Vec::new();
            for folder in 0..=RECENT_FOLDERS {
                remember_folder(&mut recent, folder);
            }
            assert_eq!(recent.len(), RECENT_FOLDERS);
            assert_eq!(recent.first(), Some(&RECENT_FOLDERS));
            assert_eq!(recent.last(), Some(&1), "0 is the oldest and gone");
        }

        #[test]
        fn a_folder_remembered_twice_is_one_entry() {
            let mut recent = vec![2, 1, 0];
            remember_folder(&mut recent, 0);
            remember_folder(&mut recent, 0);
            assert_eq!(recent, [0, 2, 1]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_newest_folder_is_first() {
            let mut recent = vec![1, 0];
            remember_folder(&mut recent, 2);
            assert_eq!(recent, [2, 1, 0]);
        }

        #[test]
        fn left_empties_forward() {
            let mut history = walked(2);
            assert_eq!(history.back(2), Some(1));
            assert_eq!(history.forward_list(), [2]);
            history.left(1);
            assert_eq!((history.back_list(), history.forward_list()), (&[0, 1][..], &[][..]));
        }

        #[test]
        fn back_then_forward_returns() {
            let mut history = walked(2);
            assert_eq!(history.back(2), Some(1));
            assert_eq!(history.back(1), Some(0));
            assert_eq!(history.forward_list(), [2, 1]);
            assert_eq!(history.forward(0), Some(1));
            assert_eq!(history.forward(1), Some(2));
            assert_eq!((history.back_list(), history.forward_list()), (&[0, 1][..], &[][..]));
        }

        #[test]
        fn drop_takes_off_the_newest_alone() {
            let mut history = History { back: vec![1, 0, 1], forward: vec![2, 3, 2] };
            history.drop_back();
            history.drop_forward();
            assert_eq!((history.back_list(), history.forward_list()), (&[1, 0][..], &[2, 3][..]));
        }

        #[test]
        fn from_lists_reads_back_what_the_lists_give() {
            let mut history = walked(3);
            assert_eq!(history.back(3), Some(2));
            let read = History::from_lists(history.back_list().to_vec(), history.forward_list().to_vec());
            assert_eq!(read, history);
            assert_eq!((read.back_list(), read.forward_list()), (&[0, 1][..], &[3][..]));
        }

        #[test]
        fn forget_drops_a_folder_wherever_it_is() {
            let mut history = History { back: vec![1, 0, 1, 2], forward: vec![3, 1, 4] };
            history.forget(&1);
            assert_eq!((history.back_list(), history.forward_list()), (&[0, 2][..], &[3, 4][..]));
        }
    }
}
