//! One operation of the parity table and its run by either executor.

use std::fs::{self, File, FileTimes, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use commander_core::{AnswerKey, DeleteMode, Location, Operation, OperationProgress, VolumeFacts};
use commander_testing::{MemoryZoneFiles, Node, ScriptedReply, apfs_volume};

use super::super::support::{copy_of, sides, volume};
use super::facts::Facts;
use crate::copying::{Unlock, temporary_names};
use crate::support::{Meanwhile, Sandbox, confirm, run_cancelling};

/// What is done to the tree at some moment of a run.
pub(super) type Change = fn(&Sandbox);

/// Files of `home`, with their text.
pub(super) type Files = &'static [(&'static str, &'static str)];

/// An operation on these items and the folder `dst`.
pub(super) type Does = fn(Vec<Location>, Location) -> Operation;

/// One operation, a copy into `dst` if nothing else is said, as a user would make it, and what it comes to.
pub(super) struct Row {
    pub(super) name: &'static str,
    /// Those in `dst` are older.
    pub(super) files: Files,
    pub(super) items: &'static [&'static str],
    pub(super) does: Does,
    /// The answers, the first question's first: as many as there are questions, each one taken.
    pub(super) answers: Vec<ScriptedReply>,
    /// How the disk's executor ends it: `Facts::end`.
    pub(super) end: &'static str,
    /// Done before the run.
    pub(super) before: Change,
    /// Done while question number so is asked, from 0.
    pub(super) meanwhile: (usize, Change),
    /// At each progress; `true` cancels the run.
    pub(super) told: fn(&Sandbox, &OperationProgress) -> bool,
    /// The volume of `dst`.
    pub(super) volume: fn() -> VolumeFacts,
}

/// A copy whose only question is the transfer's, which is confirmed.
pub(super) fn row(name: &'static str, files: Files, items: &'static [&'static str], end: &'static str) -> Row {
    Row {
        name,
        files,
        items,
        does: copy_of,
        answers: vec![confirm(&[])],
        end,
        before: |_| {},
        meanwhile: (0, |_| {}),
        told: |_, _| false,
        volume: || apfs_volume(2),
    }
}

/// `a.txt` and an older `dst/a.txt`, `replies` to what is asked after the transfer question.
pub(super) fn conflict(name: &'static str, replies: Vec<ScriptedReply>, end: &'static str) -> Row {
    Row { answers: then(replies), ..row(name, &[("a.txt", "new"), ("dst/a.txt", "old one")], &["a.txt"], end) }
}

/// A permanent delete, its question confirmed.
pub(super) fn deletion(name: &'static str, files: Files, items: &'static [&'static str], end: &'static str) -> Row {
    Row { does: |items, _| Operation::Delete { items, mode: DeleteMode::Permanent }, ..row(name, files, items, end) }
}

/// The transfer question confirmed, then `replies`.
pub(super) fn then(replies: Vec<ScriptedReply>) -> Vec<ScriptedReply> {
    [vec![confirm(&[])], replies].concat()
}

pub(super) fn for_all(answer: AnswerKey) -> ScriptedReply {
    ScriptedReply::Answer { answer, for_all: true, values: Vec::new() }
}

/// Gives `path` the date `secs`.
pub(super) fn date(path: &Path, secs: u64) {
    dated(path, Duration::from_secs(secs));
}

/// Gives `path` the date `since` 1970.
pub(super) fn dated(path: &Path, since: Duration) {
    let times = FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + since);
    File::open(path).unwrap().set_times(times).unwrap();
}

/// Gives `path` of `home` these permissions.
pub(super) fn mode(sandbox: &Sandbox, path: &str, mode: u32) {
    fs::set_permissions(sandbox.home(path), Permissions::from_mode(mode)).unwrap();
}

/// `text` at `path` of `home`, dated.
pub(super) fn write(sandbox: &Sandbox, path: &str, text: &str) {
    let secs = if path.starts_with("dst") { 1_500_000_000 } else { 1_600_000_000 };
    let path = sandbox.home(path);
    fs::write(&path, text).unwrap();
    date(&path, secs);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Who {
    Disk,
    Zones,
}

/// What `who` makes of `row` with these answers, in a sandbox of its own; or why the row is none: an answer that its
/// question refused, or not as many questions as answers.
pub(super) fn made(row: &Row, who: Who, answers: &[ScriptedReply]) -> Result<Facts, String> {
    let sides = sides(&[Node::Folder("dst")], MemoryZoneFiles::new(&[])).on_volume("dst", (row.volume)());
    let sandbox = &sides.sandbox;
    for (path, text) in row.files {
        fs::create_dir_all(sandbox.home(path).parent().unwrap()).unwrap();
        write(sandbox, path, text);
    }
    (row.before)(sandbox);
    let lockable = ["dst/a.txt", "dst/a (2).txt", "a.txt"].map(|path| sandbox.home(path));
    let _unlocked = Unlock(lockable.to_vec());
    let (at, change) = row.meanwhile;
    let questions = Meanwhile::new(answers.to_vec(), at, || change(sandbox));
    let items: Vec<Location> = row.items.iter().map(|item| sandbox.at(item)).collect();
    let mut to = sandbox.at("dst");
    let ran = match who {
        Who::Disk => {
            let executor = sandbox.executor(sides.ports());
            run_cancelling(&executor, &(row.does)(items, to), &questions, |told| (row.told)(sandbox, told))
        }
        Who::Zones => {
            to.zone = volume();
            sides.run_told(&(row.does)(items, to), &questions, |told, token| {
                if (row.told)(sandbox, told) {
                    token.cancel();
                }
            })
        }
    };
    assert_eq!(temporary_names(sandbox), Vec::<PathBuf>::new(), "{}", row.name);
    let asked = questions.questions();
    let facts = Facts::of(sandbox, &ran, &asked);
    if !questions.refused().is_empty() {
        return Err(format!("{who:?}: an answer was refused: {:?}", questions.refused()));
    }
    if asked.len() != answers.len() {
        return Err(format!("{who:?}: {} questions, {} answers; {}", asked.len(), answers.len(), facts.end()));
    }
    Ok(facts)
}

/// Runs `row` by both and says what is not as stated: what the disk's comes to, and what the zones' does otherwise,
/// with these answers. `None` when all is.
pub(super) fn judged(row: &Row, to_the_zones: &[ScriptedReply], unlike: &[&str]) -> Option<String> {
    let wrong = |what: String| Some(format!("{}:\n{what}", row.name));
    let (disk, zones) = match (made(row, Who::Disk, &row.answers), made(row, Who::Zones, to_the_zones)) {
        (Ok(disk), Ok(zones)) => (disk, zones),
        (disk, zones) => {
            return wrong([disk.err(), zones.err()].into_iter().flatten().collect::<Vec<_>>().join("\n"));
        }
    };
    if disk.end() != row.end {
        return wrong(format!("the disk's end: {}\n        stated: {}", disk.end(), row.end));
    }
    let found = disk.unlike(&zones);
    (found != unlike)
        .then(|| format!("{}: differs so:\n{}\nstated:\n{}", row.name, found.join("\n"), unlike.join("\n")))
}
