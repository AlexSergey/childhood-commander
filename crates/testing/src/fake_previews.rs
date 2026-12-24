//! A maker of pictures that makes none.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use commander_core::{CancelToken, Picture, PreviewError, Previews};

use crate::Gate;
use crate::lock::locked;

/// A grey PNG of 1 × 1.
const PNG: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x00\x00\x00\x00:~\x9bU\x00\x00\x00\x0aIDATx\xdach\x00\x00\x00\x82\x00\x81\xdaE\x08;\x00\x00\x00\x00IEND\xaeB`\x82";

/// A PNG of 1 × 1 for a picture of the size given, or a refusal, whether bytes are to be decoded or a file has a
/// thumbnail; it keeps what it was asked with.
pub struct FakePreviews {
    answer: Answer,
    gate: Option<Arc<Gate>>,
    is_deaf: bool,
    asked: Mutex<Vec<(usize, u32)>>,
    thumbnails: Mutex<Vec<PathBuf>>,
    more_asked: Condvar,
    at_once: Mutex<AtOnce>,
}

/// How long `wait_until_asked` waits before it gives up: a guard, never a timing assumption.
const ASKED_GUARD: Duration = Duration::from_secs(10);

/// How many pictures are being decoded, and the most there were.
#[derive(Default)]
struct AtOnce {
    now: usize,
    most: usize,
}

/// Counted as one that is being decoded, until it is dropped: also by a panic.
struct Counted<'a>(&'a Mutex<AtOnce>);

impl<'a> Counted<'a> {
    fn enter(at_once: &'a Mutex<AtOnce>) -> Self {
        let mut counts = locked(at_once);
        counts.now += 1;
        counts.most = counts.most.max(counts.now);
        drop(counts);
        Self(at_once)
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        locked(self.0).now -= 1;
    }
}

#[derive(Clone, Copy, Debug)]
enum Answer {
    Of(u32, u32),
    Refused(PreviewError),
    Panic,
}

impl fmt::Debug for FakePreviews {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakePreviews").field("answer", &self.answer).finish_non_exhaustive()
    }
}

impl FakePreviews {
    /// Every picture and every thumbnail is one of `width` × `height`.
    pub fn of(width: u32, height: u32) -> Self {
        Self::answering(Answer::Of(width, height))
    }

    /// Every picture and every thumbnail is refused.
    pub fn refusing(error: PreviewError) -> Self {
        Self::answering(Answer::Refused(error))
    }

    /// Every picture and every thumbnail makes it panic, once it is recorded.
    pub fn panicking() -> Self {
        Self::answering(Answer::Panic)
    }

    /// Every answer waits until the gate opens. As the real ones do, a picture knows of no cancel, and a thumbnail that
    /// is cancelled is `Silent` at once.
    #[must_use]
    pub fn held(mut self) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.gate = Some(Arc::clone(&gate));
        (self, gate)
    }

    /// A thumbnail knows of no cancel either: it is answered once the gate opens, after a cancel too.
    #[must_use]
    pub fn deaf(mut self) -> Self {
        self.is_deaf = true;
        self
    }

    /// The files it was asked for a thumbnail of so far, in order.
    pub fn thumbnails(&self) -> Vec<PathBuf> {
        locked(&self.thumbnails).clone()
    }

    /// How many bytes and which side it was asked with so far, in order.
    pub fn asked(&self) -> Vec<(usize, u32)> {
        locked(&self.asked).clone()
    }

    /// Waits until it was asked `count` times; `false` when it was not within the guard.
    pub fn wait_until_asked(&self, count: usize) -> bool {
        let fewer = |asked: &mut Vec<_>| asked.len() < count;
        let waited = self.more_asked.wait_timeout_while(locked(&self.asked), ASKED_GUARD, fewer);
        waited.unwrap_or_else(PoisonError::into_inner).0.len() >= count
    }

    /// The most it was decoding at the same time.
    pub fn most_at_once(&self) -> usize {
        locked(&self.at_once).most
    }

    fn answering(answer: Answer) -> Self {
        Self {
            answer,
            gate: None,
            is_deaf: false,
            asked: Mutex::default(),
            thumbnails: Mutex::default(),
            more_asked: Condvar::new(),
            at_once: Mutex::default(),
        }
    }

    /// Waits at the gate, then answers; `Silent` when `cancel` ended the wait.
    fn answer(&self, cancel: &CancelToken) -> Result<Picture, PreviewError> {
        if self.gate.as_ref().is_some_and(|gate| !gate.wait_or_cancel(cancel)) {
            return Err(PreviewError::Silent);
        }
        match self.answer {
            Answer::Of(width, height) => Ok(Picture { png: PNG.to_vec(), width, height }),
            Answer::Refused(error) => Err(error),
            Answer::Panic => std::panic::resume_unwind(Box::new("the decoder breaks")),
        }
    }
}

impl Previews for FakePreviews {
    fn picture(&self, bytes: &[u8], side: u32) -> Result<Picture, PreviewError> {
        let _counted = Counted::enter(&self.at_once);
        locked(&self.asked).push((bytes.len(), side));
        self.more_asked.notify_all();
        self.answer(&CancelToken::new())
    }

    fn thumbnail(&self, path: &Path, _: u32, cancel: &CancelToken) -> Result<Picture, PreviewError> {
        let _counted = Counted::enter(&self.at_once);
        locked(&self.thumbnails).push(path.to_path_buf());
        if self.is_deaf { self.answer(&CancelToken::new()) } else { self.answer(cancel) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn a_held_thumbnail_ends_with_its_token_unless_it_is_deaf() {
            let cancel = CancelToken::new();
            cancel.cancel();
            let (previews, gate) = FakePreviews::of(4, 3).held();
            assert_eq!(previews.thumbnail(Path::new("/a"), 7, &cancel), Err(PreviewError::Silent));

            let previews = Arc::new(previews.deaf());
            let asked = Arc::clone(&previews);
            let waits = std::thread::spawn(move || asked.thumbnail(Path::new("/a"), 7, &cancel));
            gate.open();

            assert!(waits.join().unwrap().is_ok());
        }

        #[test]
        fn a_refusal_is_recorded_too() {
            let previews = FakePreviews::refusing(PreviewError::TooLarge);

            assert_eq!(previews.picture(b"abc", 7), Err(PreviewError::TooLarge));

            assert_eq!(previews.asked(), [(3, 7)]);
            assert_eq!(previews.thumbnail(Path::new("/a"), 7, &CancelToken::new()), Err(PreviewError::TooLarge));
            assert_eq!(previews.thumbnails(), [Path::new("/a")]);
        }

        #[test]
        fn a_panicking_one_panics() {
            let previews = FakePreviews::panicking();

            let asked = std::panic::AssertUnwindSafe(|| previews.picture(b"a", 1));

            assert!(std::panic::catch_unwind(asked).is_err());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_most_at_once_are_counted_also_after_a_panic() {
            let previews = FakePreviews::panicking();
            for _ in 0..2 {
                let asked = std::panic::AssertUnwindSafe(|| previews.picture(b"a", 1));
                assert!(std::panic::catch_unwind(asked).is_err());
            }

            assert_eq!(previews.most_at_once(), 1);
        }

        #[test]
        fn a_held_one_answers_once_its_gate_opens() {
            let (previews, gate) = FakePreviews::of(30, 20).held();
            std::thread::scope(|scope| {
                let asked = scope.spawn(|| previews.picture(b"ab", 9));
                assert!(previews.wait_until_asked(1));
                assert!(gate.wait_until_reached());
                gate.open();

                let picture = asked.join().unwrap().unwrap();

                assert_eq!((picture.png.as_slice(), picture.width, picture.height), (PNG, 30, 20));
            });
        }
    }
}
