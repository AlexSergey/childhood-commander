//! The least room a transfer needs at its destination, one rule for both executors.

use std::path::Path;

/// The bytes of `acts` (each its source's path, its size and whether it meets an item there) with every conflict
/// answered Skip: a conflicting act writes nothing, nor does any act below it (a folder over a file of its name).
pub(crate) fn least_bytes<'a>(acts: impl Iterator<Item = (&'a Path, u64, bool)> + Clone) -> u64 {
    let skipped: Vec<&Path> = acts.clone().filter(|(_, _, conflict)| *conflict).map(|(path, _, _)| path).collect();
    let written = acts.filter(|(path, _, _)| !skipped.iter().any(|skipped| path.starts_with(skipped)));
    written.map(|(_, size, _)| size).fold(0, u64::saturating_add)
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn nothing_below_a_conflict_is_counted() {
            let acts = [(Path::new("/t"), 0, true), (Path::new("/t/a"), 3, false), (Path::new("/t/b/c"), 5, false)];

            assert_eq!(least_bytes(acts.iter().copied()), 0);
        }

        #[test]
        fn a_sibling_whose_name_begins_as_a_conflict_is_counted() {
            let acts = [(Path::new("/t"), 1, true), (Path::new("/tt"), 2, false), (Path::new("/t.txt"), 4, false)];

            assert_eq!(least_bytes(acts.iter().copied()), 6);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn every_act_without_a_conflict_is_counted() {
            let acts = [(Path::new("/a"), 1, false), (Path::new("/d"), 0, false), (Path::new("/d/b"), 2, false)];

            assert_eq!(least_bytes(acts.iter().copied()), 3);
        }
    }
}
