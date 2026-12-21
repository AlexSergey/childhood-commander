//! A sandbox's folder, opened once.

use std::ffi::OsStr;
use std::fs::{self, File, Metadata};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use commander_core::{MarkerError, SANDBOX_MARKER, SANDBOX_MARKER_LIMIT, SandboxMarker};

const HOME: &str = "home";
const DATA_FOLDER: &str = ".commander-data";
const APPLICATIONS: &str = "Applications";
const TRASH: &str = ".Trash";

/// A sandbox's folder, opened once: canonical, a folder, not a link, holding a valid marker.
#[derive(Clone, Debug)]
pub struct SandboxRoot {
    root: PathBuf,
}

/// Why a folder is not a sandbox.
#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    /// The path is relative.
    #[error("{path} is not an absolute path")]
    NotAbsolute {
        /// The path.
        path: PathBuf,
    },
    /// The path is not a folder.
    #[error("{path} is not a folder")]
    NotAFolder {
        /// The path.
        path: PathBuf,
    },
    /// The path is a link.
    #[error("{path} is a link")]
    IsALink {
        /// The path.
        path: PathBuf,
    },
    /// The folder holds no marker: none, a link, not a regular file, too big or not UTF-8.
    #[error("{path} holds no sandbox marker")]
    NoMarker {
        /// The sandbox's folder.
        path: PathBuf,
    },
    /// The marker does not parse.
    #[error("the marker of {path} is damaged: {error}")]
    Marker {
        /// The sandbox's folder.
        path: PathBuf,
        /// Why it does not parse.
        error: MarkerError,
    },
    /// The folder or its marker could not be read.
    #[error("cannot read {path}: {source}")]
    Unreadable {
        /// What could not be read.
        path: PathBuf,
        /// The error.
        source: std::io::Error,
    },
}

impl SandboxRoot {
    /// Opens a sandbox's folder: absolute, a folder and not a link itself, made canonical once, with a valid marker.
    pub fn open(path: &Path) -> Result<SandboxRoot, SandboxError> {
        if !path.is_absolute() {
            return Err(SandboxError::NotAbsolute { path: path.to_path_buf() });
        }
        let unreadable = |source| SandboxError::Unreadable { path: path.to_path_buf(), source };
        let metadata = fs::symlink_metadata(path).map_err(unreadable)?;
        if metadata.file_type().is_symlink() {
            return Err(SandboxError::IsALink { path: path.to_path_buf() });
        }
        if !metadata.is_dir() {
            return Err(SandboxError::NotAFolder { path: path.to_path_buf() });
        }
        // A link above the folder (`/var` for `/private/var`) is resolved here, once.
        let root = SandboxRoot { root: fs::canonicalize(path).map_err(unreadable)? };
        root.check_marker()?;
        Ok(root)
    }

    /// The sandbox's canonical folder.
    pub fn path(&self) -> &Path {
        &self.root
    }

    /// `<root>/home`, the only place the operations may act in.
    pub fn home(&self) -> PathBuf {
        self.root.join(HOME)
    }

    /// `<root>/home/Applications`, the sandbox's Applications folder (a case file makes it as `home/Applications`).
    pub fn applications(&self) -> PathBuf {
        self.home().join(APPLICATIONS)
    }

    /// `<root>/.commander-data`, the app's data folder in the sandbox.
    pub fn data_folder(&self) -> PathBuf {
        self.root.join(DATA_FOLDER)
    }

    /// `<root>/home/.Trash`, the sandbox's Trash.
    pub fn trash(&self) -> PathBuf {
        self.home().join(TRASH)
    }

    /// Reads the marker again: a regular file (not a link) of at most `SANDBOX_MARKER_LIMIT` bytes that parses.
    pub fn check_marker(&self) -> Result<SandboxMarker, SandboxError> {
        let marker = self.root.join(SANDBOX_MARKER);
        let no_marker = || SandboxError::NoMarker { path: self.root.clone() };
        let unreadable = |source| SandboxError::Unreadable { path: marker.clone(), source };
        let metadata = match fs::symlink_metadata(&marker) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return Err(no_marker()),
            Err(error) => return Err(unreadable(error)),
        };
        if !metadata.file_type().is_file() || metadata.len() > SANDBOX_MARKER_LIMIT {
            return Err(no_marker());
        }
        let file = File::open(&marker).map_err(unreadable)?;
        // A link or another file swapped in since `symlink_metadata` is not the marker that was looked at.
        if !same_file(&metadata, &file.metadata().map_err(unreadable)?) {
            return Err(no_marker());
        }
        let mut bytes = Vec::new();
        file.take(SANDBOX_MARKER_LIMIT + 1).read_to_end(&mut bytes).map_err(unreadable)?;
        if bytes.len() as u64 > SANDBOX_MARKER_LIMIT {
            return Err(no_marker());
        }
        let text = String::from_utf8(bytes).map_err(|_| no_marker())?;
        SandboxMarker::parse(&text).map_err(|error| SandboxError::Marker { path: self.root.clone(), error })
    }
}

/// Whether `name` is the name of the sandbox's Trash, ASCII case ignored: the volume may not tell `.TRASH` from
/// `.Trash`.
pub(crate) fn names_the_trash(name: &OsStr) -> bool {
    name.eq_ignore_ascii_case(TRASH)
}

/// Whether two metadata describe the same file system object: the same device, inode and kind.
pub(crate) fn same_file(before: &Metadata, after: &Metadata) -> bool {
    before.dev() == after.dev() && before.ino() == after.ino() && before.file_type() == after.file_type()
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::fs;
        use std::os::unix::fs::symlink;
        use std::path::Path;

        use commander_core::{MarkerError, SANDBOX_MARKER, SANDBOX_MARKER_LIMIT, SandboxMarker};
        use commander_testing::{FixtureTree, Node};

        use crate::SandboxError;
        use crate::SandboxRoot;
        use crate::sandbox_root::same_file;
        use crate::test_sandbox::{marker_text, test_sandbox};

        #[test]
        fn refuses_a_relative_path() {
            let error = SandboxRoot::open(Path::new("sandbox")).unwrap_err();

            assert!(matches!(error, SandboxError::NotAbsolute { .. }));
        }

        #[test]
        fn refuses_a_file() {
            let sandbox = test_sandbox();

            let error = SandboxRoot::open(&sandbox.tree.root().join("sandbox/EXPECTED.md")).unwrap_err();

            assert!(matches!(error, SandboxError::NotAFolder { .. }));
        }

        #[test]
        fn refuses_a_link() {
            let sandbox = test_sandbox();
            let alias = sandbox.tree.root().join("alias");
            symlink(sandbox.tree.root().join("sandbox"), &alias).unwrap();

            let error = SandboxRoot::open(&alias).unwrap_err();

            assert!(matches!(error, SandboxError::IsALink { .. }));
        }

        #[test]
        fn refuses_a_folder_without_a_marker() {
            let sandbox = test_sandbox();

            let error = SandboxRoot::open(&sandbox.tree.root().join("sandbox/home")).unwrap_err();

            assert!(matches!(error, SandboxError::NoMarker { .. }));
        }

        #[test]
        fn refuses_a_damaged_marker() {
            let sandbox = test_sandbox();
            fs::write(sandbox.path(SANDBOX_MARKER), "broken\n").unwrap();

            let error = SandboxRoot::open(sandbox.root.path()).unwrap_err();

            assert!(matches!(error, SandboxError::Marker { error: MarkerError::Signature, .. }));
        }

        #[test]
        fn refuses_a_marker_that_is_a_link() {
            let tree = FixtureTree::build(&[Node::Folder("sandbox/home")]).unwrap();
            fs::write(tree.root().join("real-marker"), marker_text()).unwrap();
            symlink(tree.root().join("real-marker"), tree.root().join("sandbox").join(SANDBOX_MARKER)).unwrap();

            let error = SandboxRoot::open(&tree.root().join("sandbox")).unwrap_err();

            assert!(matches!(error, SandboxError::NoMarker { .. }));
        }

        #[test]
        fn refuses_a_marker_over_the_limit() {
            let sandbox = test_sandbox();
            let padding: Vec<String> = (0..200).map(|index| format!("case-file f{index:04}.toml\n")).collect();
            let padded = marker_text() + &padding.concat();
            assert!(padded.len() as u64 > SANDBOX_MARKER_LIMIT && SandboxMarker::parse(&padded).is_ok());
            fs::write(sandbox.path(SANDBOX_MARKER), padded).unwrap();

            let error = SandboxRoot::open(sandbox.root.path()).unwrap_err();

            assert!(matches!(error, SandboxError::NoMarker { .. }));
        }

        #[test]
        fn another_file_is_not_the_same_file() {
            let sandbox = test_sandbox();
            let marker = fs::symlink_metadata(sandbox.path(SANDBOX_MARKER)).unwrap();
            let other = fs::File::open(sandbox.path("EXPECTED.md")).unwrap().metadata().unwrap();

            assert!(!same_file(&marker, &other));
        }

        #[test]
        fn a_link_is_not_the_file_it_points_to() {
            let sandbox = test_sandbox();
            let link = sandbox.tree.root().join("link");
            symlink(sandbox.path(SANDBOX_MARKER), &link).unwrap();
            let before = fs::symlink_metadata(&link).unwrap();
            let opened = fs::File::open(&link).unwrap().metadata().unwrap();

            assert!(!same_file(&before, &opened));
        }
    }

    mod positive {
        use std::fs;

        use commander_core::SANDBOX_MARKER;

        use crate::SandboxRoot;
        use crate::sandbox_root::same_file;
        use crate::test_sandbox::test_sandbox;

        #[test]
        fn opens_a_generated_sandbox_canonically() {
            let sandbox = test_sandbox();
            let spelled = sandbox.tree.root().join("sandbox");

            let root = SandboxRoot::open(&spelled).unwrap();

            let canonical = fs::canonicalize(&spelled).unwrap();
            assert_eq!(root.path(), canonical);
            assert_eq!(root.home(), canonical.join("home"));
            assert_eq!(root.data_folder(), canonical.join(".commander-data"));
            assert_eq!(root.trash(), canonical.join("home/.Trash"));
            assert!(root.check_marker().is_ok());
        }

        #[test]
        fn the_applications_folder_is_in_the_sandboxs_home() {
            let sandbox = test_sandbox();

            let root = SandboxRoot::open(&sandbox.tree.root().join("sandbox")).unwrap();

            assert_eq!(root.applications(), root.home().join("Applications"));
        }

        #[test]
        fn an_opened_file_is_the_same_file_as_its_metadata() {
            let sandbox = test_sandbox();
            let before = fs::symlink_metadata(sandbox.path(SANDBOX_MARKER)).unwrap();
            let opened = fs::File::open(sandbox.path(SANDBOX_MARKER)).unwrap().metadata().unwrap();

            assert!(same_file(&before, &opened));
        }
    }
}
