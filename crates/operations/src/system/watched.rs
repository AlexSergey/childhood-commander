//! The system of the tests: it syncs nothing, but notes every sync with the tree as it was then.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rustix::fs::getpath;
use rustix::io::Errno;

use super::{MacSystem, System};
use crate::deletion::Renames;
use crate::executor::walk::Itself;

/// A file of more bytes is shown as `large`.
const LARGE: u64 = 1 << 20;

/// One sync: how, of what, and every file there was then, with its text.
pub(crate) type Sync = (String, Vec<String>);

/// What a test answers a sync with, by how and of what it is.
pub(crate) type Answer = Box<dyn Fn(&str) -> Option<Errno> + Send + std::marker::Sync>;

/// The Mac's system without its syncs: it notes each, and answers what the test says.
pub(crate) struct Watched {
    home: PathBuf,
    answer: Answer,
    /// The disk it is on, where the flags of an empty file may give it another inode.
    renames: Renames,
    seen: Mutex<Vec<Sync>>,
}

impl Watched {
    /// Over the files below `home`, which is written without a `/` at its end.
    pub(crate) fn new(home: PathBuf, answer: Answer) -> Arc<Watched> {
        Watched::on(Renames::System, home, answer)
    }

    /// The same on the disk that renames as `renames` says.
    pub(crate) fn on(renames: Renames, home: PathBuf, answer: Answer) -> Arc<Watched> {
        Arc::new(Watched { home, answer, renames, seen: Mutex::new(Vec::new()) })
    }

    fn flags_set(&self, path: &Path) {
        if let Renames::Plain(plain) = &self.renames {
            plain.flags_set(path);
        }
    }

    /// Every sync so far.
    pub(crate) fn seen(&self) -> Vec<Sync> {
        self.seen.lock().unwrap().clone()
    }

    fn sync(&self, how: &str, file: &File) -> io::Result<()> {
        let path = PathBuf::from(getpath(file)?.into_string().unwrap());
        let what = format!("{how} {}", path.strip_prefix(&self.home).unwrap().display());
        self.seen.lock().unwrap().push((what.clone(), files(&self.home)));
        (self.answer)(&what).map_or(Ok(()), |errno| Err(errno.into()))
    }
}

impl System for Watched {
    fn full_sync(&self, file: &File) -> io::Result<()> {
        self.sync("full", file)
    }

    fn plain_sync(&self, file: &File) -> io::Result<()> {
        self.sync("plain", file)
    }

    fn clear_lock(&self, path: &Path, was: &Itself) -> io::Result<Option<u32>> {
        let flags = MacSystem.clear_lock(path, was)?;
        if flags.is_some() {
            self.flags_set(path);
        }
        Ok(flags)
    }

    fn restore_flags(&self, path: &Path, flags: u32) -> io::Result<()> {
        MacSystem.restore_flags(path, flags)?;
        self.flags_set(path);
        Ok(())
    }
}

/// Every file below `home`, as `path=text`, sorted.
pub(crate) fn files(home: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![home.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() && !path.is_symlink() {
                folders.push(path);
            } else {
                let size = fs::symlink_metadata(&path).unwrap().len();
                let text = if size > LARGE { "large".to_owned() } else { fs::read_to_string(&path).unwrap() };
                found.push(format!("{}={text}", path.strip_prefix(home).unwrap().display()));
            }
        }
    }
    found.sort();
    found
}

/// Every sync is done.
pub(crate) fn well() -> Answer {
    Box::new(|_| None)
}

/// The sync `what` fails as a broken disk does.
pub(crate) fn broken(what: &'static str) -> Answer {
    Box::new(move |asked| (asked == what).then_some(Errno::IO))
}

pub(crate) fn sync(what: &str, files: &[&str]) -> Sync {
    (what.to_owned(), files.iter().map(|file| (*file).to_owned()).collect())
}
