//! A copier that wraps another to lose, corrupt, fail or refuse on demand, and records every call.

use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use commander_core::{CancelToken, Copier, CopyError, DataTarget, Metadata, MetadataFacts};
use rustix::fs::{llistxattr, llistxattr_query, lremovexattr};

use crate::lock::locked;

/// One call of the port, by its first path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopierCall {
    /// `clone_file(from, _)`.
    Clone(PathBuf),
    /// `copy_data(from, ..)`.
    Data(PathBuf),
    /// `copy_metadata(from, ..)`.
    Metadata(PathBuf),
    /// `copy_flags(from, _)`.
    Flags(PathBuf),
    /// `read_metadata(path)`.
    Read(PathBuf),
    /// `open_uncached(path)`.
    Uncached(PathBuf),
}

/// The core's `Copier` for tests: passes every call to `inner` (tests pass `Arc::new(DiskCopier)`, which this crate
/// cannot name) unless told to lose a kind of metadata, corrupt a byte, fail at a byte, refuse to clone or answer a
/// foreign owner; records every call.
pub struct FakeCopier {
    inner: Arc<dyn Copier>,
    losing: Vec<Metadata>,
    corrupting: Option<u64>,
    failing: Option<(u64, CopyError)>,
    no_clones: bool,
    owners: Vec<(PathBuf, u32)>,
    calls: Mutex<Vec<CopierCall>>,
}

impl fmt::Debug for FakeCopier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeCopier")
            .field("losing", &self.losing)
            .field("corrupting", &self.corrupting)
            .field("failing", &self.failing)
            .field("no_clones", &self.no_clones)
            .field("owners", &self.owners)
            .finish_non_exhaustive()
    }
}

impl FakeCopier {
    /// A copier that passes every call to `inner`.
    pub fn new(inner: Arc<dyn Copier>) -> FakeCopier {
        FakeCopier {
            inner,
            losing: Vec::new(),
            corrupting: None,
            failing: None,
            no_clones: false,
            owners: Vec::new(),
            calls: Mutex::new(Vec::new()),
        }
    }

    /// `copy_metadata` passes `keep` without `metadata` and removes its extended attributes from the copy, which the
    /// inner copier may set unasked (`fcopyfile` carries the quarantine mark); `Flags`: `copy_flags` does nothing.
    #[must_use]
    pub fn losing(mut self, metadata: Metadata) -> FakeCopier {
        self.losing.push(metadata);
        self
    }

    /// After a successful `copy_data`, the byte at `offset` of `to` is inverted (when the file is that long).
    #[must_use]
    pub fn corrupting_byte(mut self, offset: u64) -> FakeCopier {
        self.corrupting = Some(offset);
        self
    }

    /// `copy_data` writes the first `bytes` bytes to `to` itself (created new, or appended after an offset, `std::fs`)
    /// and answers `error`. Not the real copier's checks: it follows links, and an `Append` is not checked for its
    /// device, its size or its kind (`create_new` where the offset is 0).
    #[must_use]
    pub fn failing_at(mut self, bytes: u64, error: CopyError) -> FakeCopier {
        self.failing = Some((bytes, error));
        self
    }

    /// `clone_file` answers `CloneUnsupported`.
    #[must_use]
    pub fn no_clones(mut self) -> FakeCopier {
        self.no_clones = true;
        self
    }

    /// `read_metadata(path)` answers the inner facts with `owner.0 = uid` (a foreign owner without root).
    #[must_use]
    pub fn owned_by(mut self, path: &Path, uid: u32) -> FakeCopier {
        self.owners.push((path.to_path_buf(), uid));
        self
    }

    /// Every call made, in order (the paths as given).
    pub fn calls(&self) -> Vec<CopierCall> {
        locked(&self.calls).clone()
    }

    fn record(&self, call: CopierCall) {
        locked(&self.calls).push(call);
    }
}

impl Copier for FakeCopier {
    fn clone_file(&self, from: &Path, to: &Path) -> Result<(), CopyError> {
        self.record(CopierCall::Clone(from.to_path_buf()));
        if self.no_clones {
            return Err(CopyError::CloneUnsupported);
        }
        self.inner.clone_file(from, to)
    }

    fn copy_data(
        &self,
        from: &Path,
        to: &Path,
        into: DataTarget,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<(), CopyError> {
        self.record(CopierCall::Data(from.to_path_buf()));
        if let Some((bytes, error)) = &self.failing {
            write_start(from, to, into.offset(), *bytes).map_err(fake_failure)?;
            if into == DataTarget::New {
                written(0);
            }
            if *bytes > 0 {
                written(*bytes);
            }
            return Err(error.clone());
        }
        self.inner.copy_data(from, to, into, cancel, written)?;
        if let Some(at) = self.corrupting {
            invert_byte(to, at).map_err(fake_failure)?;
        }
        Ok(())
    }

    fn copy_metadata(&self, from: &Path, to: &Path, keep: &[Metadata]) -> Result<(), CopyError> {
        self.record(CopierCall::Metadata(from.to_path_buf()));
        let kept: Vec<Metadata> = keep.iter().copied().filter(|metadata| !self.losing.contains(metadata)).collect();
        self.inner.copy_metadata(from, to, &kept)?;
        remove_attributes(to, &self.losing).map_err(|errno| fake_failure(errno.into()))
    }

    fn copy_flags(&self, from: &Path, to: &Path) -> Result<(), CopyError> {
        self.record(CopierCall::Flags(from.to_path_buf()));
        if self.losing.contains(&Metadata::Flags) {
            return Ok(());
        }
        self.inner.copy_flags(from, to)
    }

    fn read_metadata(&self, path: &Path) -> Result<MetadataFacts, CopyError> {
        self.record(CopierCall::Read(path.to_path_buf()));
        let mut facts = self.inner.read_metadata(path)?;
        if let Some((_, uid)) = self.owners.iter().find(|(owned, _)| owned == path) {
            facts.owner.0 = *uid;
        }
        Ok(facts)
    }

    fn open_uncached(&self, path: &Path) -> Result<Box<dyn Read + Send>, CopyError> {
        self.record(CopierCall::Uncached(path.to_path_buf()));
        self.inner.open_uncached(path)
    }
}

/// The first `bytes` bytes of `from` after `offset` written to the new file `to`, or after a resume's `offset` to the
/// end of the one that is there.
fn write_start(from: &Path, to: &Path, offset: u64, bytes: u64) -> io::Result<()> {
    let mut start = Vec::new();
    let mut source = File::open(from)?;
    source.seek(SeekFrom::Start(offset))?;
    source.take(bytes).read_to_end(&mut start)?;
    let mut options = OpenOptions::new();
    if offset > 0 {
        options.append(true)
    } else {
        options.write(true).create_new(true)
    };
    options.open(to)?.write_all(&start)
}

/// Inverts the byte at `at` of `path`; a shorter file is left as is.
fn invert_byte(path: &Path, at: u64) -> io::Result<()> {
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    if file.metadata()?.len() <= at {
        return Ok(());
    }
    let mut byte = [0_u8];
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(&mut byte)?;
    file.seek(SeekFrom::Start(at))?;
    file.write_all(&[!byte[0]])
}

/// Removes from `path` every extended attribute of the kinds `losing`.
fn remove_attributes(path: &Path, losing: &[Metadata]) -> rustix::io::Result<()> {
    if losing.is_empty() {
        return Ok(());
    }
    let mut names = vec![0_u8; llistxattr_query(path)?];
    let length = llistxattr(path, &mut names)?;
    for name in names[..length].split(|byte| *byte == 0).filter(|name| !name.is_empty()) {
        if Metadata::of_attribute(&String::from_utf8_lossy(name)).is_some_and(|kind| losing.contains(&kind)) {
            lremovexattr(path, name)?;
        }
    }
    Ok(())
}

/// A failure of the fake's own IO, which a test never expects.
fn fake_failure(_: io::Error) -> CopyError {
    CopyError::Failed { kind: "fake-copier-io".to_owned() }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::io::Read;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use commander_core::{CancelToken, Copier, CopyError, DataTarget, Metadata, MetadataFacts};
    use rustix::fs::{XattrFlags, lgetxattr_query, lsetxattr};
    use rustix::io::Errno;

    use crate::lock::locked;
    use crate::{CopierCall, FakeCopier, FixtureTree};

    /// A copier of plain `std::fs` calls that remembers the `keep` it was given.
    #[derive(Default)]
    struct StdCopier {
        keeps: Mutex<Vec<Vec<Metadata>>>,
        flags: Mutex<Vec<PathBuf>>,
    }

    impl Copier for StdCopier {
        fn clone_file(&self, from: &Path, to: &Path) -> Result<(), CopyError> {
            if to.exists() {
                return Err(CopyError::Exists);
            }
            let bytes = fs::read(from).map_err(|_| CopyError::Failed { kind: "io".to_owned() })?;
            fs::write(to, bytes).map_err(|_| CopyError::Failed { kind: "io".to_owned() })
        }

        fn copy_data(
            &self,
            from: &Path,
            to: &Path,
            _into: DataTarget,
            _cancel: &CancelToken,
            written: &mut dyn FnMut(u64),
        ) -> Result<(), CopyError> {
            let bytes = fs::read(from).map_err(|_| CopyError::Failed { kind: "io".to_owned() })?;
            fs::write(to, &bytes).map_err(|_| CopyError::Failed { kind: "io".to_owned() })?;
            written(bytes.len() as u64);
            Ok(())
        }

        fn copy_metadata(&self, _from: &Path, _to: &Path, keep: &[Metadata]) -> Result<(), CopyError> {
            locked(&self.keeps).push(keep.to_vec());
            Ok(())
        }

        fn copy_flags(&self, _from: &Path, to: &Path) -> Result<(), CopyError> {
            locked(&self.flags).push(to.to_path_buf());
            Ok(())
        }

        fn read_metadata(&self, _path: &Path) -> Result<MetadataFacts, CopyError> {
            Ok(MetadataFacts {
                modified: None,
                created: None,
                mode: 0o100_644,
                owner: (501, 20),
                acl: None,
                xattrs: BTreeMap::new(),
                flags: 0,
            })
        }

        fn open_uncached(&self, path: &Path) -> Result<Box<dyn Read + Send>, CopyError> {
            let file = fs::File::open(path).map_err(|_| CopyError::Failed { kind: "io".to_owned() })?;
            Ok(Box::new(file))
        }
    }

    fn tree() -> (FixtureTree, PathBuf, PathBuf) {
        let tree = FixtureTree::build(&[]).unwrap();
        let from = tree.root().join("from.txt");
        fs::write(&from, "0123456789").unwrap();
        let to = tree.root().join("to.txt");
        (tree, from, to)
    }

    fn copy_data(copier: &FakeCopier, from: &Path, to: &Path) -> (Result<(), CopyError>, Vec<u64>) {
        let mut blocks = Vec::new();
        let result = copier.copy_data(from, to, DataTarget::New, &CancelToken::new(), &mut |n| blocks.push(n));
        (result, blocks)
    }

    mod negative {
        use super::*;

        #[test]
        fn losing_drops_one_kind_from_keep() {
            let (_tree, from, to) = tree();
            fs::write(&to, "").unwrap();
            let inner = Arc::new(StdCopier::default());
            let copier =
                FakeCopier::new(Arc::clone(&inner) as Arc<dyn Copier>).losing(Metadata::Tags).losing(Metadata::Flags);

            copier.copy_metadata(&from, &to, &Metadata::ALL).unwrap();
            copier.copy_flags(&from, &to).unwrap();

            let expected: Vec<Metadata> =
                Metadata::ALL.into_iter().filter(|kind| ![Metadata::Tags, Metadata::Flags].contains(kind)).collect();
            assert_eq!(*locked(&inner.keeps), vec![expected]);
            assert!(locked(&inner.flags).is_empty());
        }

        #[test]
        fn losing_removes_an_attribute_set_unasked() {
            let (_tree, from, to) = tree();
            fs::write(&to, "").unwrap();
            for name in ["com.apple.quarantine", "user.note"] {
                lsetxattr(&to, name, b"0081;5f000000;Test;", XattrFlags::empty()).unwrap();
            }
            let copier = FakeCopier::new(Arc::new(StdCopier::default())).losing(Metadata::Quarantine);

            copier.copy_metadata(&from, &to, &Metadata::ALL).unwrap();

            assert_eq!(lgetxattr_query(&to, "com.apple.quarantine"), Err(Errno::NOATTR));
            assert_eq!(lgetxattr_query(&to, "user.note"), Ok(19));
        }

        #[test]
        fn failing_at_leaves_a_partial_file_and_its_error() {
            let (_tree, from, to) = tree();
            let copier = FakeCopier::new(Arc::new(StdCopier::default())).failing_at(4, CopyError::NoSpace);

            let (result, blocks) = copy_data(&copier, &from, &to);

            assert_eq!(result, Err(CopyError::NoSpace));
            assert_eq!(blocks, vec![0, 4]);
            assert_eq!(fs::read_to_string(&to).unwrap(), "0123");
        }

        #[test]
        fn no_clones_refuses_to_clone() {
            let (_tree, from, to) = tree();
            let copier = FakeCopier::new(Arc::new(StdCopier::default())).no_clones();

            assert_eq!(copier.clone_file(&from, &to), Err(CopyError::CloneUnsupported));
            assert!(!to.exists());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn corrupting_byte_inverts_one_byte() {
            let (_tree, from, to) = tree();
            let copier = FakeCopier::new(Arc::new(StdCopier::default())).corrupting_byte(2);

            copy_data(&copier, &from, &to).0.unwrap();

            let copy = fs::read(&to).unwrap();
            assert_eq!(copy[2], !b'2');
            assert_eq!([&copy[..2], &copy[3..]].concat(), b"013456789");
        }

        #[test]
        fn an_untouched_fake_passes_every_call_through() {
            let (_tree, from, to) = tree();
            let inner = Arc::new(StdCopier::default());
            let copier = FakeCopier::new(Arc::clone(&inner) as Arc<dyn Copier>);

            copier.clone_file(&from, &to).unwrap();
            copier.copy_metadata(&from, &to, &Metadata::ALL).unwrap();
            copier.copy_flags(&from, &to).unwrap();
            let mut read = String::new();
            copier.open_uncached(&to).unwrap().read_to_string(&mut read).unwrap();

            assert_eq!(read, "0123456789");
            assert_eq!(*locked(&inner.keeps), vec![Metadata::ALL.to_vec()]);
            assert_eq!(*locked(&inner.flags), vec![to.clone()]);
            assert_eq!(copier.read_metadata(&to).unwrap().owner, (501, 20));
        }

        #[test]
        fn owned_by_answers_the_given_owner_for_that_path_only() {
            let (_tree, from, to) = tree();
            let copier = FakeCopier::new(Arc::new(StdCopier::default())).owned_by(&to, 0);

            assert_eq!(copier.read_metadata(&to).unwrap().owner, (0, 20));
            assert_eq!(copier.read_metadata(&from).unwrap().owner, (501, 20));
        }

        #[test]
        fn calls_are_recorded_in_order() {
            let (_tree, from, to) = tree();
            let copier = FakeCopier::new(Arc::new(StdCopier::default())).no_clones();

            let _ = copier.clone_file(&from, &to);
            copy_data(&copier, &from, &to).0.unwrap();
            copier.copy_metadata(&from, &to, &[]).unwrap();
            copier.copy_flags(&from, &to).unwrap();
            copier.read_metadata(&to).unwrap();
            let _ = copier.open_uncached(&to).unwrap();

            assert_eq!(
                copier.calls(),
                vec![
                    CopierCall::Clone(from.clone()),
                    CopierCall::Data(from.clone()),
                    CopierCall::Metadata(from.clone()),
                    CopierCall::Flags(from),
                    CopierCall::Read(to.clone()),
                    CopierCall::Uncached(to),
                ]
            );
        }
    }
}
