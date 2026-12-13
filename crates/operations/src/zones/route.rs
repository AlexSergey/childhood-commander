//! How the items of a copy or a move get from one side to the other: chosen once, before the question.

use commander_core::ZoneFacts;

/// How the items of a run get from one side to the other; chosen once, before the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    /// The bytes are read from one side and written to the other.
    Stream,
    /// The device copies within itself.
    Within,
    /// The zone moves the item itself.
    Move,
}

/// `None` when the device can do neither. Two zones of one device are never `Stream`: the reader of the one would wait
/// for the turn that the writer of the other holds. A side without a device, as the Mac, waits for nobody.
pub(crate) fn route(from: &ZoneFacts, to: &ZoneFacts, same_zone: bool, moving: bool) -> Option<Route> {
    if from.device.is_none() || from.device != to.device {
        return Some(Route::Stream);
    }
    if same_zone && moving && from.moves {
        return Some(Route::Move);
    }
    // The zone that gets the copy makes it.
    to.copies_within.then_some(Route::Within)
}

#[cfg(test)]
mod tests {
    use commander_core::ZoneFiles;
    use commander_testing::MemoryZoneFiles;

    use super::*;

    /// A zone of `device` that moves and copies within, or not.
    fn facts(device: Option<&str>, moves: bool, copies_within: bool) -> ZoneFacts {
        let facts = MemoryZoneFiles::new(&[]).facts().unwrap();
        ZoneFacts { device: device.map(str::to_owned), moves, copies_within, ..facts }
    }

    /// The route of a copy and of a move between `facts` and the same facts.
    fn both(facts: &ZoneFacts, same_zone: bool) -> [Option<Route>; 2] {
        [false, true].map(|moving| route(facts, facts, same_zone, moving))
    }

    mod negative {
        use super::*;

        #[test]
        fn two_storages_of_one_phone_never_stream() {
            for moves in [false, true] {
                assert_eq!(both(&facts(Some("one"), moves, true), false), [Some(Route::Within); 2]);
                assert_eq!(both(&facts(Some("one"), moves, false), false), [None; 2]);
            }
        }

        #[test]
        fn a_phone_that_can_do_neither_is_refused() {
            assert_eq!(both(&facts(Some("one"), false, false), true), [None; 2]);
            // It can move and not copy.
            assert_eq!(both(&facts(Some("one"), true, false), true)[0], None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn each_pair_of_sides_has_its_route() {
            let (one, two, mac) =
                (facts(Some("one"), true, true), facts(Some("two"), true, true), facts(None, false, false));
            for (from, to) in [(&one, &two), (&one, &mac), (&mac, &one), (&mac, &mac)] {
                for moving in [false, true] {
                    assert_eq!(route(from, to, false, moving), Some(Route::Stream), "{from:?} {to:?}");
                }
            }
            assert_eq!(both(&one, true), [Some(Route::Within), Some(Route::Move)]);
            assert_eq!(both(&facts(Some("one"), false, true), true), [Some(Route::Within); 2]);
            assert_eq!(both(&facts(Some("one"), true, false), true), [None, Some(Route::Move)]);
        }
    }
}
