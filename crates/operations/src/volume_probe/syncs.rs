//! The syncs, and the time they take.

use std::io;
use std::time::Instant;

use rustix::fs::{fcntl_fullfsync, fsync};

use super::answers::{Answer, Question, say};
use super::ground::OwnFolder;
use crate::system::{MacSystem, settled};

const FILES: usize = 1000;
const BYTES: [u8; 4096] = [7; 4096];
/// The most copies that wait for one full sync (`GROUP` of `executor/copy/settle.rs`).
const GROUP: usize = 128;

pub(crate) const SYNCS: &[Question] = &[("the syncs", syncs), ("the times", times)];

fn syncs(own: &OwnFolder) -> io::Result<()> {
    let file = own.file("a", b"a")?;
    for (what, opened) in [("a file", &file), ("a folder", own.as_file())] {
        say(&["full sync", what], &Answer::of(&fcntl_fullfsync(opened)));
        say(&["plain sync", what], &Answer::of(&fsync(opened)));
    }
    Ok(())
}

/// Each time starts on a disk with nothing left to write.
fn times(own: &OwnFolder) -> io::Result<()> {
    let alone = timed(own, "alone", |_, _| Ok(()))?;
    say(&["1000 files written, ms"], &alone);
    let full = timed(own, "full", |_, file| settled(&MacSystem, file))?;
    say(&["1000 files written, each with a full sync, ms"], &full);
    let grouped = timed(own, "grouped", |index, file| {
        fsync(file)?;
        if (index + 1) % GROUP == 0 || index + 1 == FILES { settled(&MacSystem, file) } else { Ok(()) }
    })?;
    say(&["1000 files written, each with a plain sync and a full one for every 128, ms"], &grouped);

    let folder = own.inner("folder")?;
    folder.file("a", &BYTES)?;
    let start = Instant::now();
    settled(&MacSystem, folder.as_file())?;
    say(&["one full sync of a folder with a new file, ms"], &since(start));
    Ok(())
}

fn timed(own: &OwnFolder, name: &str, after: impl Fn(usize, &std::fs::File) -> io::Result<()>) -> io::Result<Answer> {
    let folder = own.inner(name)?;
    settled(&MacSystem, folder.as_file())?;
    let start = Instant::now();
    for index in 0..FILES {
        after(index, &folder.file(&format!("file-{index}"), &BYTES)?)?;
    }
    let took = since(start);
    settled(&MacSystem, folder.as_file())?;
    Ok(took)
}

fn since(start: Instant) -> Answer {
    Answer::Number(i128::try_from(start.elapsed().as_millis()).unwrap_or(i128::MAX))
}
