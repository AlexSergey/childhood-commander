//! The bytes the writing probe sends: a counter's, so that any of them can be checked by its place.

use std::io::{Error, Read};
use std::time::Duration;

/// The byte at `offset` of the file `seed`.
pub(super) fn byte(seed: u8, offset: u64) -> u8 {
    let word = (offset / 8).to_le_bytes();
    word.get(usize::try_from(offset % 8).unwrap_or(0)).copied().unwrap_or(0) ^ seed
}

/// The first `length` bytes of the file `seed`.
pub(super) fn bytes(seed: u8, length: u64) -> Vec<u8> {
    (0..length).map(|offset| byte(seed, offset)).collect()
}

/// The file `seed` from its start, without an end.
pub(super) struct Counter {
    seed: u8,
    offset: u64,
}

impl Counter {
    pub(super) fn new(seed: u8) -> Self {
        Self { seed, offset: 0 }
    }
}

impl Read for Counter {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        for (slot, offset) in into.iter_mut().zip(self.offset..) {
            *slot = byte(self.seed, offset);
        }
        self.offset += into.len() as u64;
        Ok(into.len())
    }
}

/// A source that stops by itself, the way the app's own cancel will: `at` is when it did.
pub(super) struct Stopped<'a> {
    pub(super) source: Counter,
    pub(super) after: u64,
    pub(super) clock: &'a dyn Fn() -> Duration,
    pub(super) at: Option<Duration>,
}

impl Read for Stopped<'_> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        if self.source.offset >= self.after {
            self.at = Some((self.clock)());
            return Err(Error::other("stopped"));
        }
        self.source.read(into)
    }
}

/// `source` until the run's time is over.
pub(super) struct Timed<'a> {
    pub(super) source: &'a mut dyn Read,
    pub(super) clock: &'a dyn Fn() -> Duration,
    pub(super) end: Duration,
}

impl Read for Timed<'_> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        if (self.clock)() >= self.end { Err(Error::other("the time is over")) } else { self.source.read(into) }
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use std::io::Read;

        use crate::probe::counter::{Counter, bytes};

        #[test]
        fn the_source_gives_the_files_bytes_however_it_is_read() {
            let mut counter = Counter::new(3);
            let (mut first, mut second) = ([0; 13], [0; 3000]);
            counter.read_exact(&mut first).unwrap();
            counter.read_exact(&mut second).unwrap();

            assert_eq!([&first[..], &second].concat(), bytes(3, 3013));
            assert_ne!(bytes(3, 16), bytes(4, 16));
            assert_ne!(bytes(3, 16)[..8], bytes(3, 16)[8..]);
        }
    }
}
