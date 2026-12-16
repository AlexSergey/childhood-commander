//! The probe's own folder: everything it writes, renames and removes is in it.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process;
use std::rc::Rc;

use commander_core::RunTrace;
use rustix::fs::{
    AtFlags, Dir, FileType, Mode, OFlags, RenameFlags, Stat, fstatfs, mkdirat, open, openat, renameat_with, statat,
};
use rustix::io::Errno;

use super::Stop;
use super::fence::{is_plain, may_swap};
use crate::deletion::{self, Removal, RemoveError};
use crate::{Reach, Role};

/// The probe's own folder, `commander-probe-<process>`, or one in it, opened once. Every name below it is plain and goes
/// by its descriptor, so nothing outside is ever named.
#[derive(Debug)]
pub(crate) struct OwnFolder {
    path: PathBuf,
    folder: File,
    device: u64,
    /// Every name the probe gave, in any of its folders: nothing else is removed.
    given: Rc<RefCell<BTreeSet<String>>>,
}

impl OwnFolder {
    /// In `given`, which is on `device` still; else nothing is made.
    pub(crate) fn make(given: &Path, device: u64) -> Result<Self, Stop> {
        let name = format!("commander-probe-{}", process::id());
        let path = given.join(&name);
        // Before anything is written: a removal would be refused through a link on the way.
        Reach::RealDisk.admit(&path, Role::New).map_err(|refusal| Stop::Refused(refusal.code()))?;
        let not_made = |error: io::Error| Stop::NotMade(error.kind());
        let above = File::from(open(given, FOLDER, Mode::empty()).map_err(|errno| not_made(errno.into()))?);
        if above.metadata().map_err(not_made)?.dev() != device {
            return Err(Stop::AnotherDisk);
        }
        mkdirat(&above, &name, Mode::RWXU).map_err(|errno| not_made(errno.into()))?;
        Self::opened(&above, path, &name, Rc::default()).map_err(not_made)
    }

    /// A new folder in this one.
    pub(crate) fn inner(&self, name: &str) -> io::Result<Self> {
        self.may_write(name)?;
        mkdirat(&self.folder, name, Mode::RWXU)?;
        self.given.borrow_mut().insert(name.to_owned());
        self.within(name)
    }

    /// A folder that is in this one, never one where another disk is mounted.
    pub(crate) fn within(&self, name: &str) -> io::Result<Self> {
        let inner = Self::opened(&self.folder, self.path.join(name), plain(name)?, Rc::clone(&self.given))?;
        if inner.device == self.device { Ok(inner) } else { Err(Errno::XDEV.into()) }
    }

    fn opened(above: &File, path: PathBuf, name: &str, given: Rc<RefCell<BTreeSet<String>>>) -> io::Result<Self> {
        let folder = File::from(openat(above, name, FOLDER, Mode::empty())?);
        let device = folder.metadata()?.dev();
        Ok(Self { path, folder, device, given })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The folder itself, for what is asked of a folder.
    pub(crate) fn as_file(&self) -> &File {
        &self.folder
    }

    /// Whether its path still leads to this folder on its disk, and not to a folder the mount point left behind.
    pub(crate) fn is_still_there(&self) -> bool {
        let Ok(opened) = self.folder.metadata() else { return false };
        fs::symlink_metadata(&self.path)
            .is_ok_and(|now| now.is_dir() && now.dev() == self.device && now.ino() == opened.ino())
    }

    /// A new file with these bytes, open for both; a name that is there is refused.
    pub(crate) fn file(&self, name: &str, bytes: &[u8]) -> io::Result<File> {
        self.may_write(name)?;
        let flags = OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let mut file = File::from(openat(&self.folder, name, flags, Mode::RUSR | Mode::WUSR)?);
        self.given.borrow_mut().insert(name.to_owned());
        file.write_all(bytes)?;
        Ok(file)
    }

    /// A file that is there, open for both.
    pub(crate) fn open(&self, name: &str) -> io::Result<File> {
        let flags = OFlags::RDWR | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        Ok(File::from(openat(&self.folder, plain(name)?, flags, Mode::empty())?))
    }

    pub(crate) fn look(&self, name: &str) -> io::Result<Stat> {
        Ok(statat(&self.folder, plain(name)?, AtFlags::SYMLINK_NOFOLLOW)?)
    }

    /// Every name in it, as the system lists them.
    pub(crate) fn list(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in Dir::read_from(&self.folder)? {
            let name = entry?.file_name().to_string_lossy().into_owned();
            if name != "." && name != ".." {
                names.push(name);
            }
        }
        Ok(names)
    }

    /// Whether `name` is listed, spelled so.
    pub(crate) fn lists(&self, name: &str) -> io::Result<bool> {
        Ok(self.list()?.iter().any(|listed| listed == name))
    }

    /// The bytes of a file; `None` when it is not listed.
    pub(crate) fn bytes(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        if !self.lists(name)? {
            return Ok(None);
        }
        let mut bytes = Vec::new();
        self.open(name)?.read_to_end(&mut bytes)?;
        Ok(Some(bytes))
    }

    /// The name of its file system.
    pub(crate) fn file_system(&self) -> Result<Vec<u8>, Errno> {
        let name = fstatfs(&self.folder)?.f_fstypename.map(i8::cast_unsigned);
        Ok(name.split(|byte| *byte == 0).next().unwrap_or_default().to_vec())
    }

    /// The system's own swap, the one way to it; `None` where it is not asked for (`may_swap`).
    pub(crate) fn swap(&self, one: &str, other: &str) -> Result<Option<Result<(), Errno>>, Errno> {
        let may_ask = may_swap(&self.file_system()?);
        Ok(may_ask.then(|| self.rename_into(one, self, other, RenameFlags::EXCHANGE)))
    }

    /// The system's own rename, its answer as it is: `NOREPLACE` or no flag.
    pub(crate) fn rename(&self, from: &str, to: &str, flags: RenameFlags) -> Result<(), Errno> {
        self.rename_into(from, self, to, flags)
    }

    /// As `rename`, into another folder of the probe's. The one banned call here.
    pub(crate) fn rename_into(&self, from: &str, other: &Self, to: &str, flags: RenameFlags) -> Result<(), Errno> {
        self.may_write(from)?;
        other.may_write(to)?;
        other.given.borrow_mut().insert(to.to_owned());
        #[expect(clippy::disallowed_methods, reason = "the probe asks for the system's own answer, in its own folder")]
        let renamed = renameat_with(&self.folder, from, &other.folder, to, flags);
        renamed
    }

    /// Removes one item it made, through `deletion::remove`.
    pub(crate) fn remove(&self, name: &str, removal: Removal) -> io::Result<()> {
        self.may_write(name)?;
        remove_at(&self.path.join(name), removal)
    }

    /// Removes what is left, then itself; how many items stayed.
    pub(crate) fn clear(self) -> usize {
        let inside = self.empty_out();
        if inside > 0 || !self.is_still_there() {
            return inside + 1;
        }
        usize::from(remove_at(&self.path, Removal::EmptyFolder).is_err())
    }

    /// Removes all in it that has a name the probe gave; how many items stayed. A removal that fails is seen by the list
    /// after it: the system takes a `._x` away with its `x`.
    fn empty_out(&self) -> usize {
        let mut deeper = 0;
        if self.is_still_there() {
            for name in self.list().unwrap_or_default() {
                if !self.is_given(&name) {
                    continue;
                }
                let Ok(found) = self.look(&name) else { continue };
                let removal = if FileType::from_raw_mode(found.st_mode) == FileType::Directory {
                    deeper += self.within(&name).map_or(0, |inner| inner.empty_out());
                    Removal::EmptyFolder
                } else {
                    Removal::File
                };
                let _ = self.remove(&name, removal);
            }
        }
        deeper + self.list().map_or(1, |left| left.len())
    }

    fn is_given(&self, name: &str) -> bool {
        let given = self.given.borrow();
        given.contains(name) || name.strip_prefix("._").is_some_and(|of| given.contains(of))
    }

    /// `name` is plain and the folder is where it was.
    fn may_write(&self, name: &str) -> Result<(), Errno> {
        plain(name)?;
        if self.is_still_there() { Ok(()) } else { Err(Errno::NODEV) }
    }
}

const FOLDER: OFlags = OFlags::RDONLY.union(OFlags::DIRECTORY).union(OFlags::NOFOLLOW).union(OFlags::CLOEXEC);

fn plain(name: &str) -> Result<&str, Errno> {
    if is_plain(name) { Ok(name) } else { Err(Errno::INVAL) }
}

/// Removes the probe's own `path` through the single deletion point.
fn remove_at(path: &Path, removal: Removal) -> io::Result<()> {
    let admitted = Reach::RealDisk.admit(path, Role::Existing).map_err(io::Error::other)?;
    deletion::remove(&RunTrace::off(), &admitted, removal).map_err(|error| match error {
        RemoveError::NotEmpty => Errno::NOTEMPTY.into(),
        RemoveError::Locked => Errno::PERM.into(),
        RemoveError::Io(error) => error,
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::MetadataExt;

    use commander_testing::{FixtureTree, Node};

    use super::OwnFolder;

    /// A tree of the user's with the probe's folder in it, which holds a file, and a folder with a file.
    fn filled() -> (FixtureTree, OwnFolder) {
        let tree = FixtureTree::build(&[Node::Folder("user"), Node::File("user/x", 3), Node::File("x", 3)]).unwrap();
        let root = tree.root().canonicalize().unwrap();
        let own = OwnFolder::make(&root, root.metadata().unwrap().dev()).unwrap();
        own.file("x", b"1").unwrap();
        own.inner("f").unwrap().file("x", b"2").unwrap();
        (tree, own)
    }

    mod negative {
        use std::fs;
        use std::io::ErrorKind;

        use super::filled;

        #[test]
        fn a_folder_on_another_device_is_not_cleared() {
            let (tree, mut own) = filled();
            own.device += 1;
            let path = own.path.clone();

            assert!(own.file("y", b"").is_err());
            assert!(own.clear() > 0);

            assert_eq!(fs::read(path.join("x")).unwrap(), b"1");
            assert_eq!(fs::read(path.join("f/x")).unwrap(), b"2");
            assert_eq!(fs::read_dir(tree.root()).unwrap().count(), 3);
        }

        #[test]
        fn another_folder_at_its_path_is_not_cleared() {
            let (tree, own) = filled();
            let path = own.path.clone();
            tree.rename(path.file_name().unwrap().to_str().unwrap(), "moved").unwrap();
            fs::create_dir(&path).unwrap();
            fs::write(path.join("x"), b"another").unwrap();

            assert!(own.file("y", b"").is_err());
            assert!(own.clear() > 0);

            assert_eq!(fs::read(path.join("x")).unwrap(), b"another");
            assert_eq!(fs::read(tree.root().join("moved/x")).unwrap(), b"1");
        }

        #[test]
        fn a_file_of_another_program_stays_and_is_counted() {
            let (_tree, own) = filled();
            let path = own.path.clone();
            fs::write(path.join("f/another"), b"3").unwrap();

            assert!(own.clear() > 0);

            assert_eq!(fs::read(path.join("f/another")).unwrap(), b"3");
            assert!(!path.join("x").exists());
        }

        #[test]
        fn a_name_outside_is_refused() {
            let (tree, own) = filled();

            assert_eq!(own.file("../y", b"").unwrap_err().kind(), ErrorKind::InvalidInput);
            assert!(own.remove("../x", crate::deletion::Removal::File).is_err());

            assert!(tree.root().join("x").exists() && !tree.root().join("y").exists());
        }
    }

    mod positive {
        use std::fs;

        use super::filled;

        #[test]
        fn clearing_removes_only_what_the_probe_made() {
            let (tree, own) = filled();

            assert_eq!(own.clear(), 0);

            let mut left: Vec<_> = fs::read_dir(tree.root()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
            left.sort();
            assert_eq!(left, ["user", "x"]);
            assert!(tree.root().join("user/x").exists());
        }
    }
}
