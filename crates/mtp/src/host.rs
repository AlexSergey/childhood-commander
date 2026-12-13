//! What the crate needs of the Mac, injected by the app.

use std::time::Duration;

use commander_core::{LocalTime, Timestamp, UsbError, UsbEvents};

/// What the crate needs of the Mac, injected; no `unsafe` and no clock here.
#[derive(Clone, Copy, Debug)]
pub struct HostRules {
    /// A name in its composed form (NFC).
    pub composed: fn(&str) -> String,
    /// Local time of this Mac as a moment; `None` when there is no such time.
    pub utc_of: fn(LocalTime) -> Option<Timestamp>,
    /// Waits for a phone's event for at most the limit. The app's is `UsbEvents::next`; a test's takes the event that
    /// is there, or none, and never waits. `commander-phones` pauses by it too, on events that never come.
    #[expect(clippy::type_complexity, reason = "the form of `UsbEvents::next`, named in this one field")]
    pub wait_event: fn(&mut dyn UsbEvents, Duration) -> Result<Option<Vec<u8>>, UsbError>,
}

#[cfg(test)]
pub(crate) mod testing {
    use std::time::Duration;

    use commander_core::LocalTime;

    use super::HostRules;

    /// Every pair of characters that comes up when the two cases of any one character are composed, and one more accent.
    /// Each is the first character, the mark after it, and the two as one.
    const COMPOSED: [(char, char, char); 26] = [
        ('e', '\u{301}', '\u{E9}'),
        ('\u{68}', '\u{331}', '\u{1E96}'),
        ('\u{6A}', '\u{30C}', '\u{1F0}'),
        ('\u{74}', '\u{308}', '\u{1E97}'),
        ('\u{77}', '\u{30A}', '\u{1E98}'),
        ('\u{79}', '\u{30A}', '\u{1E99}'),
        ('\u{399}', '\u{308}', '\u{3AA}'),
        ('\u{3A5}', '\u{308}', '\u{3AB}'),
        ('\u{3B1}', '\u{342}', '\u{1FB6}'),
        ('\u{3B7}', '\u{342}', '\u{1FC6}'),
        ('\u{3B9}', '\u{308}', '\u{3CA}'),
        ('\u{3B9}', '\u{342}', '\u{1FD6}'),
        ('\u{3C1}', '\u{313}', '\u{1FE4}'),
        ('\u{3C5}', '\u{308}', '\u{3CB}'),
        ('\u{3C5}', '\u{313}', '\u{1F50}'),
        ('\u{3C5}', '\u{342}', '\u{1FE6}'),
        ('\u{3C9}', '\u{342}', '\u{1FF6}'),
        ('\u{3CA}', '\u{300}', '\u{1FD2}'),
        ('\u{3CA}', '\u{301}', '\u{390}'),
        ('\u{3CA}', '\u{342}', '\u{1FD7}'),
        ('\u{3CB}', '\u{300}', '\u{1FE2}'),
        ('\u{3CB}', '\u{301}', '\u{3B0}'),
        ('\u{3CB}', '\u{342}', '\u{1FE7}'),
        ('\u{1F50}', '\u{300}', '\u{1F52}'),
        ('\u{1F50}', '\u{301}', '\u{1F54}'),
        ('\u{1F50}', '\u{342}', '\u{1F56}'),
    ];

    /// Composes the pairs of `COMPOSED` and no others.
    fn composed(name: &str) -> String {
        let mut characters: Vec<char> = Vec::new();
        for next in name.chars() {
            let pair =
                characters.last().and_then(|last| COMPOSED.iter().find(|pair| (pair.0, pair.1) == (*last, next)));
            match pair {
                Some((_, _, whole)) => {
                    characters.pop();
                    characters.push(*whole);
                }
                None => characters.push(next),
            }
        }
        characters.into_iter().collect()
    }

    /// Rules that know the accents of `COMPOSED`, read local time as UTC and never wait.
    pub(crate) fn rules() -> HostRules {
        HostRules { composed, utc_of: LocalTime::as_utc, wait_event: |events, _limit| events.next(Duration::ZERO) }
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use std::time::Duration;

        use commander_core::{UsbError, UsbEvents};

        use crate::host::testing::rules;

        /// Says how long it was asked to wait.
        struct Asked(Vec<Duration>);

        impl UsbEvents for Asked {
            fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, UsbError> {
                self.0.push(limit);
                Ok(None)
            }
        }

        #[test]
        fn the_rules_of_the_tests_never_wait() {
            let mut events = Asked(Vec::new());

            assert_eq!((rules().wait_event)(&mut events, Duration::from_secs(5)), Ok(None));
            assert_eq!(events.0, [Duration::ZERO]);
        }
    }
}
