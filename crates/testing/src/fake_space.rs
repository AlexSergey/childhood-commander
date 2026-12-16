//! Volumes whose space a test names.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use commander_core::{CancelToken, Space, SpaceProbe};

use crate::Gate;
use crate::lock::locked;

/// `SpaceProbe` by prefix: every path under a prefix has the space given for it; the longest one wins, a path under
/// none has no space.
#[derive(Debug, Default)]
pub struct FakeSpace {
    spaces: Mutex<Vec<(PathBuf, Option<Space>)>>,
    held: Vec<(PathBuf, Arc<Gate>)>,
    asked: Mutex<Vec<PathBuf>>,
}

impl FakeSpace {
    /// No path has a space.
    pub fn new() -> Self {
        Self::default()
    }

    /// Every path under `prefix` (by components) has `space`.
    #[must_use]
    pub fn with(self, prefix: &Path, space: Space) -> Self {
        self.set(prefix, Some(space));
        self
    }

    /// The answers under `prefix` wait at the gate, whatever is cancelled. Each is of the moment it was asked: what is
    /// `set` while it waits does not change it.
    #[must_use]
    pub fn held(mut self, prefix: &Path) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.held.push((prefix.to_path_buf(), Arc::clone(&gate)));
        (self, gate)
    }

    /// From now on every path under `prefix` has `space`; `None`: it cannot be read.
    pub fn set(&self, prefix: &Path, space: Option<Space>) {
        let mut spaces = locked(&self.spaces);
        spaces.retain(|(known, _)| known != prefix);
        spaces.push((prefix.to_path_buf(), space));
    }

    /// The roots asked about so far, in order.
    pub fn asked(&self) -> Vec<PathBuf> {
        locked(&self.asked).clone()
    }
}

/// What the longest prefix of `root` was given.
fn longest<'a, T>(given: &'a [(PathBuf, T)], root: &Path) -> Option<&'a T> {
    given
        .iter()
        .filter(|(prefix, _)| root.starts_with(prefix))
        .max_by_key(|(prefix, _)| prefix.components().count())
        .map(|(_, of)| of)
}

impl SpaceProbe for FakeSpace {
    fn space(&self, root: &Path) -> Option<Space> {
        locked(&self.asked).push(root.to_path_buf());
        let answer = longest(&locked(&self.spaces), root).copied().flatten();
        if let Some(gate) = longest(&self.held, root) {
            gate.wait_or_cancel(&CancelToken::new());
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;
    use std::thread;

    use commander_core::{ByteSize, Space, SpaceProbe};

    use super::FakeSpace;

    fn space(free: u64) -> Space {
        Space { free: ByteSize::new(free), total: ByteSize::new(10) }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_path_under_no_prefix_has_no_space() {
            let spaces = FakeSpace::new().with(Path::new("/a/b"), space(1));

            assert_eq!(spaces.space(Path::new("/a")), None);
            assert_eq!(spaces.space(Path::new("/a/bc")), None);
        }

        #[test]
        fn a_space_set_to_none_is_none_under_its_prefix_alone() {
            let spaces = FakeSpace::new().with(Path::new("/"), space(2)).with(Path::new("/a"), space(1));

            spaces.set(Path::new("/a"), None);

            assert_eq!(spaces.space(Path::new("/a/b")), None);
            assert_eq!(spaces.space(Path::new("/b")), Some(space(2)));
        }

        #[test]
        fn a_held_answer_waits_and_is_of_the_moment_it_was_asked() {
            let (spaces, gate) = FakeSpace::new().with(Path::new("/"), space(1)).held(Path::new("/a"));
            let spaces = Arc::new(spaces);
            let asked = Arc::clone(&spaces);
            let waiting = thread::spawn(move || asked.space(Path::new("/a")));
            assert!(gate.wait_until_reached());

            spaces.set(Path::new("/"), Some(space(2)));
            assert_eq!(spaces.space(Path::new("/b")), Some(space(2)), "what is not under the prefix does not wait");
            gate.open();

            assert_eq!(waiting.join().unwrap(), Some(space(1)));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_longest_prefix_wins() {
            let spaces = FakeSpace::new().with(Path::new("/a/b"), space(1)).with(Path::new("/"), space(2));

            assert_eq!(spaces.space(Path::new("/a/b/c")), Some(space(1)));
            assert_eq!(spaces.space(Path::new("/a")), Some(space(2)));
        }

        #[test]
        fn a_space_set_anew_replaces_the_earlier() {
            let spaces = FakeSpace::new().with(Path::new("/a"), space(1));

            spaces.set(Path::new("/a"), Some(space(2)));

            assert_eq!(spaces.space(Path::new("/a")), Some(space(2)));
        }
    }
}
