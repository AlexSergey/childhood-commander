//! The writing probe: what the file system of a folder answers to the calls the operations rest on, run by hand
//! (docs/testing.md, "Measurements").
//!
//! Nothing is asked unless the environment names the folder, which has to be empty and on another disk than the Mac's
//! own. The probe itself exists in a release build alone.

#[cfg(not(debug_assertions))]
mod answers;
mod fence;
#[cfg(not(debug_assertions))]
mod ground;
#[cfg(not(debug_assertions))]
mod marks;
#[cfg(not(debug_assertions))]
mod names;
#[cfg(not(debug_assertions))]
mod sidecars;
#[cfg(not(debug_assertions))]
mod syncs;

use std::ffi::OsString;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use fence::{Ground, Unfit, fits};

#[cfg(not(debug_assertions))]
const WORD: &str = "COMMANDER_VOLUME_PROBE";
/// How to run it, said when the folder is missing.
const HOW: &str = "this test writes to the disk it is given. Run it by hand, in release, with \
    COMMANDER_VOLUME_PROBE=<an empty folder on that disk> (docs/testing.md, \"Measurements\")";

/// Why nothing was written. No variant takes a path: it would name the disk.
#[derive(Debug, PartialEq, Eq)]
enum Stop {
    NotAsked,
    Unfit(Unfit),
    Unreadable(io::ErrorKind),
    /// The reach refuses the probe's own folder there, by its code.
    #[cfg(not(debug_assertions))]
    Refused(&'static str),
    /// The folder is on another disk than when it was looked at.
    #[cfg(not(debug_assertions))]
    AnotherDisk,
    #[cfg(not(debug_assertions))]
    NotMade(io::ErrorKind),
}

impl Stop {
    fn said(&self) -> String {
        match self {
            Self::NotAsked => HOW.to_owned(),
            Self::Unfit(unfit) => format!("the folder does not fit: {unfit:?}. {HOW}"),
            Self::Unreadable(kind) => format!("the folder cannot be looked at: {kind:?}. {HOW}"),
            #[cfg(not(debug_assertions))]
            Self::Refused(code) => format!("the folder is refused: {code}. {HOW}"),
            #[cfg(not(debug_assertions))]
            Self::AnotherDisk => "the folder is on another disk by now: nothing was made".to_owned(),
            #[cfg(not(debug_assertions))]
            Self::NotMade(kind) => format!("the probe's own folder cannot be made: {kind:?}"),
        }
    }
}

/// The folder the environment names, with its device, when the probe may take it. Only looks.
fn asked(word: Option<OsString>) -> Result<(PathBuf, u64), Stop> {
    let given = word.filter(|word| !word.is_empty()).map(PathBuf::from).ok_or(Stop::NotAsked)?;
    let ground = ground_of(&given).map_err(|error| Stop::Unreadable(error.kind()))?;
    fits(&ground).map_err(Stop::Unfit)?;
    Ok((given, ground.device))
}

fn ground_of(given: &Path) -> io::Result<Ground> {
    let device = |path: &Path| fs::metadata(path).map(|metadata| metadata.dev());
    let found = fs::symlink_metadata(given)?;
    Ok(Ground {
        is_absolute: given.is_absolute(),
        is_folder: found.is_dir(),
        is_link: found.is_symlink(),
        is_empty: found.is_dir() && fs::read_dir(given)?.next().is_none(),
        device: found.dev(),
        of_the_mac: [
            device(Path::new("/"))?,
            device(&env::temp_dir())?,
            device(Path::new(env!("CARGO_MANIFEST_DIR")))?,
        ],
    })
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "writes to the disk it is given; run by hand, in release"]
fn asks_a_disk() {
    let started = asked(env::var_os(WORD)).and_then(|(given, device)| ground::OwnFolder::make(&given, device));
    let own = started.map_err(|stop| stop.said()).unwrap();
    let is_whole = answers::ask_all(&own);
    let left = own.clear();
    println!("left: {left}");
    assert!(is_whole, "the folder is on another disk than at the start: the run ended early");
    assert_eq!(left, 0, "some of what the probe made stayed");
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::fs;
        #[cfg(not(debug_assertions))]
        use std::os::unix::fs::{MetadataExt, symlink};

        use commander_testing::{FixtureTree, Node};

        #[cfg(not(debug_assertions))]
        use super::super::ground::OwnFolder;
        use super::super::{HOW, Stop, Unfit, asked};

        #[test]
        fn without_its_word_nothing_is_asked() {
            assert_eq!(asked(None), Err(Stop::NotAsked));
            assert_eq!(asked(Some("".into())), Err(Stop::NotAsked));
            assert_eq!(Stop::NotAsked.said(), HOW);
        }

        #[test]
        fn a_folder_of_the_temporary_disk_is_refused_and_stays_as_it_was() {
            let tree = FixtureTree::build(&[Node::Folder("ours")]).unwrap();
            let folder = tree.root().join("ours");

            assert_eq!(asked(Some(folder.clone().into())), Err(Stop::Unfit(Unfit::OnTheMacsDisk)));

            assert_eq!(fs::read_dir(folder).unwrap().count(), 0);
            assert_eq!(fs::read_dir(tree.root()).unwrap().count(), 1);
        }

        #[cfg(not(debug_assertions))]
        #[test]
        fn a_refused_start_never_says_the_path() {
            let tree = FixtureTree::build(&[Node::Folder("LABEL/ours")]).unwrap();
            let root = tree.root().canonicalize().unwrap();
            symlink(root.join("LABEL"), root.join("LINK")).unwrap();
            let device = fs::metadata(&root).unwrap().dev();

            for (given, word) in
                [("LINK/ours", "through-link"), ("LABEL/../LABEL/ours", "not-plain"), ("LABEL/gone", "missing")]
            {
                let said = OwnFolder::make(&root.join(given), device).unwrap_err().said();

                assert!(!said.contains("LABEL") && !said.contains("LINK") && !said.contains(root.to_str().unwrap()));
                assert!(said.contains(word), "{word}");
            }
            assert_eq!(fs::read_dir(root.join("LABEL/ours")).unwrap().count(), 0);
        }

        #[cfg(not(debug_assertions))]
        #[test]
        fn nothing_is_made_where_the_disk_is_another_by_then() {
            let tree = FixtureTree::build(&[Node::Folder("ours")]).unwrap();
            let given = tree.root().canonicalize().unwrap().join("ours");
            let device = fs::metadata(&given).unwrap().dev();

            assert_eq!(OwnFolder::make(&given, device + 1).unwrap_err(), Stop::AnotherDisk);
            assert_eq!(fs::read_dir(given).unwrap().count(), 0);
        }
    }
}
