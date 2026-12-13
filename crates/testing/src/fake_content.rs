//! The content of files in memory: scripted bytes and errors, and a gate that holds every read.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use commander_core::{CancelToken, ContentError, ContentSource, Head};

use crate::gate::Gate;
use crate::lock::locked;

/// Files by path in memory, scripted errors, a gate that holds every read.
#[derive(Debug, Default)]
pub struct FakeContent {
    files: Mutex<BTreeMap<PathBuf, Result<Vec<u8>, ContentError>>>,
    reads: Mutex<Vec<(PathBuf, u64)>>,
    gate: Option<Arc<Gate>>,
    panics: bool,
}

impl FakeContent {
    /// No file: every read is `NotFound`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The file `path` holds `bytes` from now on.
    pub fn put(&self, path: &Path, bytes: &[u8]) {
        locked(&self.files).insert(path.to_path_buf(), Ok(bytes.to_vec()));
    }

    /// A read of `path` fails with `error` from now on.
    pub fn fail(&self, path: &Path, error: ContentError) {
        locked(&self.files).insert(path.to_path_buf(), Err(error));
    }

    /// Every read held until the gate opens.
    #[must_use]
    pub fn held(mut self) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.gate = Some(Arc::clone(&gate));
        (self, gate)
    }

    /// Every read panics after it is recorded.
    #[must_use]
    pub fn panicking(mut self) -> Self {
        self.panics = true;
        self
    }

    /// The reads so far: path and limit.
    pub fn reads(&self) -> Vec<(PathBuf, u64)> {
        locked(&self.reads).clone()
    }
}

impl ContentSource for FakeContent {
    fn read_head(&self, path: &Path, limit: u64) -> Result<Head, ContentError> {
        locked(&self.reads).push((path.to_path_buf(), limit));
        if self.panics {
            std::panic::resume_unwind(Box::new("the content was told to panic"));
        }
        if let Some(gate) = &self.gate {
            gate.wait_or_cancel(&CancelToken::new());
        }
        let file = locked(&self.files).get(path).cloned().unwrap_or(Err(ContentError::NotFound))?;
        let wanted = usize::try_from(limit).unwrap_or(usize::MAX);
        let whole = file.len() <= wanted;
        Ok(Head { bytes: file.into_iter().take(wanted).collect(), whole })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::thread;

    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn a_panicking_read_unwinds_after_recording() {
            let content = FakeContent::new().panicking();

            let read = std::panic::AssertUnwindSafe(|| content.read_head(Path::new("/a"), 1));

            assert!(std::panic::catch_unwind(read).is_err());
            assert_eq!(content.reads(), [(PathBuf::from("/a"), 1)]);
        }

        #[test]
        fn an_unknown_path_is_not_found() {
            assert_eq!(FakeContent::new().read_head(Path::new("/a"), 10), Err(ContentError::NotFound));
        }

        #[test]
        fn a_failing_path_gives_its_error() {
            let content = FakeContent::new();
            content.put(Path::new("/a"), b"x");
            content.fail(Path::new("/a"), ContentError::PermissionDenied);
            assert_eq!(content.read_head(Path::new("/a"), 10), Err(ContentError::PermissionDenied));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn gives_at_most_the_limit() {
            let content = FakeContent::new();
            content.put(Path::new("/a"), b"01234");
            assert_eq!(content.read_head(Path::new("/a"), 3), Ok(Head { bytes: b"012".to_vec(), whole: false }));
            assert_eq!(content.read_head(Path::new("/a"), 5), Ok(Head { bytes: b"01234".to_vec(), whole: true }));
            assert_eq!(content.reads(), [(PathBuf::from("/a"), 3), (PathBuf::from("/a"), 5)]);
        }

        #[test]
        fn the_gate_holds_a_read() {
            let (content, gate) = FakeContent::new().held();
            content.put(Path::new("/a"), b"x");
            let content = Arc::new(content);
            let (done, ended) = channel();
            let reader = Arc::clone(&content);
            let handle = thread::spawn(move || {
                let _ = done.send(reader.read_head(Path::new("/a"), 10));
            });
            assert!(ended.try_recv().is_err());
            gate.open();
            assert_eq!(ended.recv().unwrap(), Ok(Head { bytes: b"x".to_vec(), whole: true }));
            handle.join().unwrap();
        }
    }
}
