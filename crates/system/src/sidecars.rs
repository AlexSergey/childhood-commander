//! The files `._x` that hold the marks of their `x` on a volume with `._` files (FAT, exFAT, one that does not say):
//! the system's, never listed, also with hidden files shown. A lone `._x`, or one that holds no marks, is listed.

use std::fs::File;
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use commander_core::{Entry, EntryKind, NameSet, file_holds_marks, is_beside_its_file, sidecar_owner};
use rustix::fs::OFlags;

use crate::local_volumes::has_sidecars;

/// One listing's files `._x`, held back until every name of the folder is known: `x` may come after its `._x`.
#[derive(Debug)]
pub(crate) struct Sidecars {
    folder: PathBuf,
    names: NameSet,
    held: Vec<Entry>,
}

impl Sidecars {
    /// For the folder `folder` where its volume has `._` files (`has_sidecars`); `None` where it keeps the marks
    /// itself. A folder that cannot be opened is taken for one with them, as the operations take it.
    pub(crate) fn of(folder: &Path) -> Option<Sidecars> {
        let said =
            File::open(folder).ok().and_then(|opened| commander_macos::keeps_extended_attributes(opened.as_fd()));
        has_sidecars(said).then(|| Sidecars::at(folder))
    }

    /// For the folder `folder`, whatever its volume.
    pub(crate) fn at(folder: &Path) -> Sidecars {
        Sidecars { folder: folder.to_path_buf(), names: NameSet::default(), held: Vec::new() }
    }

    /// `entry` when it is listed now; `None` when it is a file `._x`, held back for `left`.
    pub(crate) fn pass(&mut self, entry: Entry) -> Option<Entry> {
        self.names.insert(&entry.name);
        if entry.kind != EntryKind::File || sidecar_owner(entry.os_name()).is_none() {
            return Some(entry);
        }
        self.held.push(entry);
        None
    }

    /// The held files `._x` that are listed: those whose `x` is not in the folder (case ignored, `is_beside_its_file`),
    /// or that hold no marks. An entry the listing could not read is not passed and has no name here, so a `._x` of it
    /// stays listed: a doubt shows one file more, never one less.
    pub(crate) fn left(self) -> Vec<Entry> {
        let Sidecars { folder, names, held } = self;
        let is_marks_of_its_file =
            |entry: &Entry| is_beside_its_file(entry.os_name(), &names) && holds_marks(&folder.join(entry.os_name()));
        held.into_iter().filter(|entry| !is_marks_of_its_file(entry)).collect()
    }
}

/// Whether the file at `path` holds marks (`file_holds_marks`: a regular file alone is read); never through a link,
/// never waiting on a pipe.
fn holds_marks(path: &Path) -> bool {
    let flags = (OFlags::NOFOLLOW | OFlags::NONBLOCK).bits().cast_signed();
    File::options().read(true).custom_flags(flags).open(path).is_ok_and(|file| file_holds_marks(&file))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use commander_core::{CancelToken, Entry, EntryKind, FolderSource, SIDECAR_MARKS};
    use commander_testing::FixtureTree;

    use super::Sidecars;
    use crate::local_source::Pages;

    fn marks() -> Vec<u8> {
        [&SIDECAR_MARKS[..], b"the marks"].concat()
    }

    /// The names a listing of `folder` in pages of two gives, `._` files taken as on FAT, in name order.
    fn listed_as_on_fat(folder: &Path) -> Vec<String> {
        let mut listed: Vec<Entry> = Vec::new();
        let pages = Pages { size: 2, strict: false };
        pages.list_with(folder, |folder| Some(Sidecars::at(folder)), &CancelToken::new(), &mut listed).unwrap();
        let mut names: Vec<String> = listed.into_iter().map(|entry| entry.name).collect();
        names.sort();
        names
    }

    mod negative {
        use super::*;

        #[test]
        fn a_lone_sidecar_is_listed() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("._x"), marks()).unwrap();
            fs::write(tree.root().join("y"), "y").unwrap();

            assert_eq!(listed_as_on_fat(tree.root()), ["._x", "y"]);
        }

        #[test]
        fn a_sidecar_that_holds_no_marks_is_the_users_and_is_listed() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("x"), "x").unwrap();
            fs::write(tree.root().join("._x"), "a file of the user's").unwrap();

            assert_eq!(listed_as_on_fat(tree.root()), ["._x", "x"]);
        }

        #[test]
        fn a_folder_named_as_a_sidecar_is_listed() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("x"), "x").unwrap();
            fs::create_dir(tree.root().join("._x")).unwrap();

            assert_eq!(listed_as_on_fat(tree.root()), ["._x", "x"]);
        }

        #[test]
        fn a_sidecar_of_an_entry_that_could_not_be_read_is_listed() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("._x"), marks()).unwrap();
            let read = vec![
                Ok(Err(std::io::ErrorKind::PermissionDenied.into())),
                Ok(Ok(Entry::new("._x", EntryKind::File, 13))),
            ];
            let mut listed: Vec<Entry> = Vec::new();

            let sidecars = Some(Sidecars::at(tree.root()));
            Pages { size: 2, strict: false }
                .send(read.into_iter(), sidecars, &CancelToken::new(), &mut listed)
                .unwrap();

            assert_eq!(listed.into_iter().map(|entry| entry.name).collect::<Vec<_>>(), ["._x"]);
        }

        #[test]
        fn a_pipe_named_as_a_sidecar_is_listed_without_a_wait() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("x"), "x").unwrap();
            tree.fifo("._x").unwrap();

            assert_eq!(listed_as_on_fat(tree.root()), ["._x", "x"]);
        }

        #[test]
        fn a_pipe_that_holds_the_bytes_of_marks_is_listed_and_never_read() {
            use std::io::{Read as _, Write as _};

            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("x"), "x").unwrap();
            let pipe = tree.fifo("._x").unwrap();
            let mut held = fs::File::options().read(true).write(true).open(&pipe).unwrap();
            held.write_all(&marks()).unwrap();

            assert_eq!(listed_as_on_fat(tree.root()), ["._x", "x"]);
            let mut left = vec![0; marks().len()];
            held.read_exact(&mut left).unwrap();
            assert_eq!(left, marks());
        }

        #[test]
        fn a_volume_that_keeps_the_marks_itself_lists_every_sidecar() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("x"), "x").unwrap();
            fs::write(tree.root().join("._x"), marks()).unwrap();
            let mut listed: Vec<Entry> = Vec::new();

            crate::LocalFolderSource.list(tree.root(), &CancelToken::new(), &mut listed).unwrap();

            assert_eq!(listed.len(), 2);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_sidecar_beside_its_file_is_never_listed() {
            let tree = FixtureTree::build(&[]).unwrap();
            for name in ["a", "x", "z"] {
                fs::write(tree.root().join(name), name).unwrap();
            }
            fs::write(tree.root().join("._x"), marks()).unwrap();
            fs::write(tree.root().join("._a"), marks()).unwrap();

            assert_eq!(listed_as_on_fat(tree.root()), ["a", "x", "z"]);
        }

        #[test]
        fn the_case_of_the_name_is_ignored() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::write(tree.root().join("x.TXT"), "x").unwrap();
            fs::write(tree.root().join("._X.txt"), marks()).unwrap();

            assert_eq!(listed_as_on_fat(tree.root()), ["x.TXT"]);
        }

        #[test]
        fn a_sidecar_of_a_folder_is_never_listed() {
            let tree = FixtureTree::build(&[]).unwrap();
            fs::create_dir(tree.root().join("thousand")).unwrap();
            fs::write(tree.root().join("._thousand"), marks()).unwrap();

            assert_eq!(listed_as_on_fat(tree.root()), ["thousand"]);
        }
    }
}
