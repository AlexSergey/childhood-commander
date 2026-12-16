//! What became of a rename, or of a swap, that answered an error: it may have been done all the same, so nothing
//! follows from its answer alone. The places of the items are looked at, and only what is surely there is taken for it.

use std::path::Path;

use commander_core::{RunTrace, TraceAct, TraceResult, TraceStep};

use super::walk::Itself;

/// What is at a place: an item, nothing, or a look that failed.
type There<E> = Result<Option<Itself>, E>;

/// What became of one rename.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Became {
    /// The item is at its new place.
    Done,
    /// It is not there.
    NotDone,
    /// Nothing is at the old place, and at the new one is another item.
    Another,
    /// The new place cannot be looked at, and the item is not seen at the old one.
    Unknown,
}

impl Became {
    /// Its word in the debug journal.
    fn way(self) -> &'static str {
        match self {
            Became::Done => "done",
            Became::NotDone => "not-done",
            Became::Another => "another",
            Became::Unknown => "unknown",
        }
    }

    /// `self`, written to `trace` as the look `look` at `paths`.
    fn written(self, trace: &RunTrace, look: &'static str, paths: &[&Path]) -> Became {
        let result = TraceResult::Chose { way: self.way(), why: "after-an-error" };
        trace.step(|| {
            TraceStep::new(TraceAct::Look(look), paths.iter().map(|path| path.to_path_buf()).collect(), result)
        });
        self
    }
}

/// `at_old` and `at_new` are looks, after the failed rename, at the two places of `item`, which was at the first one.
/// The caller wrote the rename's paths right before.
pub(crate) fn what_became<E>(trace: &RunTrace, at_old: &There<E>, at_new: &There<E>, item: &Itself) -> Became {
    judged(at_old, at_new, item).written(trace, "became", &[])
}

/// What `what_became` tells, unwritten.
fn judged<E>(at_old: &There<E>, at_new: &There<E>, item: &Itself) -> Became {
    let is = |now: &Itself| now.identity() == item.identity();
    match (at_old, at_new) {
        (Ok(Some(now)), _) if is(now) => Became::NotDone,
        (_, Ok(Some(now))) if is(now) || now.is_renamed_from(item) => Became::Done,
        (Ok(Some(now)), _) if now.is_renamed_from(item) => Became::NotDone,
        (_, Err(_)) => Became::Unknown,
        (Ok(None), Ok(Some(_))) => Became::Another,
        _ => Became::NotDone,
    }
}

/// `what_became` of the rename of `item` from `old` to `new`, by their paths. By them a disk that went away shows nothing
/// at either: then nobody knows.
pub(crate) fn became(trace: &RunTrace, old: &Path, new: &Path, item: &Itself) -> Became {
    let (at_old, at_new) = (Itself::there(old), Itself::there(new));
    let became = if matches!((&at_old, &at_new), (Ok(None) | Err(_), Ok(None))) {
        Became::Unknown
    } else {
        judged(&at_old, &at_new, item)
    };
    became.written(trace, "became", &[old, new])
}

/// What became of a swap of `new` at `from` with `old` at `to` that answered an error. `NotDone`: what is at `from` is
/// not the old item. `Unknown`: it may be, so it is never called a part of the new one. Never `Another`.
pub(crate) fn swap_became(trace: &RunTrace, (from, new): (&Path, &Itself), (to, old): (&Path, &Itself)) -> Became {
    swap_judged((from, new), (to, old)).written(trace, "swap-became", &[from, to])
}

/// What `swap_became` tells, unwritten.
fn swap_judged((from, new): (&Path, &Itself), (to, old): (&Path, &Itself)) -> Became {
    let (at_from, at_to) = (Itself::there(from), Itself::there(to));
    if matches!(&at_from, Ok(Some(now)) if now.identity() == new.identity()) {
        return Became::NotDone;
    }
    if judged(&at_to, &at_from, old) == Became::Done {
        return Became::Done;
    }
    let is_at_its_name = matches!(&at_to, Ok(Some(now)) if now.identity() == old.identity());
    match judged(&at_from, &at_to, new) {
        // The new one has the name, so the old one was put aside.
        Became::Done | Became::Unknown => Became::Unknown,
        // A disk that went away shows nothing at either.
        _ if matches!((&at_from, &at_to), (Ok(None), Ok(None))) => Became::Unknown,
        _ if at_from.is_err() && !is_at_its_name => Became::Unknown,
        _ => Became::NotDone,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test_sandbox::{TestSandbox, test_sandbox};

    /// A full and an empty file, another of each, and a full one as it is after a rename.
    fn items(sandbox: &TestSandbox) -> [Itself; 4] {
        [("full", "1"), ("empty", ""), ("other", "other"), ("longer", "another")].map(|(name, text)| {
            let path = sandbox.path("home").join(name);
            fs::write(&path, text).unwrap();
            Itself::at(&path).unwrap()
        })
    }

    mod negative {
        use super::*;

        #[test]
        fn a_rename_is_never_called_done_when_its_item_is_not_seen_there() {
            let [full, empty, other, _] = items(&test_sandbox());
            for item in [full, empty] {
                for (old, new, expected) in [
                    (Ok(Some(item)), Ok(None), Became::NotDone),
                    (Ok(Some(item)), Ok(Some(other)), Became::NotDone),
                    (Ok(Some(item)), Err(()), Became::NotDone),
                    (Ok(None), Ok(None), Became::NotDone),
                    (Err(()), Ok(None), Became::NotDone),
                    (Err(()), Ok(Some(other)), Became::NotDone),
                    (Ok(None), Ok(Some(other)), Became::Another),
                    (Ok(None), Err(()), Became::Unknown),
                    (Ok(Some(other)), Err(()), Became::Unknown),
                    (Err(()), Err(()), Became::Unknown),
                ] {
                    assert_eq!(what_became(&RunTrace::off(), &old, &new, &item), expected, "{old:?} {new:?}");
                }
            }
        }

        #[test]
        fn a_rename_of_which_nothing_is_seen_is_not_called_undone() {
            let sandbox = test_sandbox();
            let [item, ..] = items(&sandbox);
            let at = |name: &str| sandbox.path("home").join(name);

            // As a disk that went away shows both.
            assert_eq!(became(&RunTrace::off(), &at("none"), &at("nothing"), &item), Became::Unknown);
            assert_eq!(became(&RunTrace::off(), &at("full"), &at("nothing"), &item), Became::NotDone);
            assert_eq!(became(&RunTrace::off(), &at("none"), &at("full"), &item), Became::Done);
            assert_eq!(became(&RunTrace::off(), &at("none"), &at("other"), &item), Became::Another);
        }

        #[test]
        fn an_old_item_that_may_be_aside_is_never_called_not_swapped() {
            let sandbox = test_sandbox();
            let [new, _, old, _] = items(&sandbox);
            let at = |name: &str| sandbox.path("home").join(name);
            // The new one has the name, and nobody sees the old one; nothing is seen at all.
            for (from, to) in [("none", "full"), ("none", "nothing")] {
                assert_eq!(
                    swap_became(&RunTrace::off(), (&at(from), &new), (&at(to), &old)),
                    Became::Unknown,
                    "{from} {to}"
                );
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_item_at_its_new_place_was_renamed() {
            let [full, empty, other, _] = items(&test_sandbox());
            for item in [full, empty] {
                for old in [Ok(None), Ok(Some(other)), Err(())] {
                    assert_eq!(what_became(&RunTrace::off(), &old, &Ok(Some(item)), &item), Became::Done, "{old:?}");
                }
            }
        }

        #[test]
        fn both_items_tell_whether_they_were_swapped() {
            let sandbox = test_sandbox();
            let [new, _, old, other] = items(&sandbox);
            let at = |name: &str| sandbox.path("home").join(name);

            for (from, to, expected) in [
                ("other", "full", Became::Done),
                ("other", "nothing", Became::Done),
                ("full", "other", Became::NotDone),
                ("full", "nothing", Became::NotDone),
                ("full", "longer", Became::NotDone),
                ("longer", "other", Became::NotDone),
            ] {
                assert_eq!(swap_became(&RunTrace::off(), (&at(from), &new), (&at(to), &old)), expected, "{from} {to}");
            }
            assert_ne!(other, old);
        }
    }
}
