//! The facts of the disk, the renames and the inodes.

use std::io::{self, Seek, SeekFrom, Write};

use commander_macos::path_limits;
use rustix::fs::{RenameFlags, fstat};

use super::answers::{Answer, Question, say};
use super::ground::OwnFolder;

/// Said where no swap is asked for.
pub(crate) const NO_SWAP: Answer = Answer::Word("not asked: on FAT a refused swap makes the next one hang for good");

pub(crate) const PLAIN: RenameFlags = RenameFlags::empty();

/// The file systems with a word of their own.
const FILE_SYSTEMS: [&str; 7] = ["apfs", "hfs", "msdos", "exfat", "ntfs", "smbfs", "webdav"];

pub(crate) const FACTS: &[Question] = &[("the disk", facts)];
pub(crate) const NAMES: &[Question] = &[
    ("exclusive rename", exclusive),
    ("swap", swap),
    ("plain rename onto an empty file", onto_an_empty_file),
    ("plain rename of a folder", of_a_folder),
    ("another case of its own name", another_case),
];
pub(crate) const INODES: &[Question] = &[
    ("the inode of a full file", of_a_full_file),
    ("the inode of an empty file", of_an_empty_file),
    ("the inode of a folder", of_a_folders_inode),
];

fn facts(own: &OwnFolder) -> io::Result<()> {
    let name = own.file_system()?;
    let known = FILE_SYSTEMS.into_iter().find(|known| known.as_bytes() == name);
    say(&["file system"], &Answer::Word(known.unwrap_or("another")));
    say(&["limits"], &Answer::Limits(path_limits(own.path())?));
    Ok(())
}

fn exclusive(own: &OwnFolder) -> io::Result<()> {
    let exclusive = |from, to| Answer::of(&own.rename(from, to, RenameFlags::NOREPLACE));
    for name in ["a", "b", "taken"] {
        own.file(name, name.as_bytes())?;
    }
    for name in ["f", "g", "taken-folder"] {
        own.inner(name)?;
    }
    say(&["exclusive rename of a file", "onto a free name"], &exclusive("a", "free"));
    say(&["exclusive rename of a file", "onto a taken name"], &exclusive("b", "taken"));
    say(&["exclusive rename of a folder", "onto a free name"], &exclusive("f", "free-folder"));
    say(&["exclusive rename of a folder", "onto a taken name"], &exclusive("g", "taken-folder"));
    Ok(())
}

fn swap(own: &OwnFolder) -> io::Result<()> {
    own.file("a", b"a")?;
    own.file("b", b"b")?;
    let Some(answer) = own.swap("a", "b")? else {
        say(&["swap of two files"], &NO_SWAP);
        return Ok(());
    };
    say(&["swap of two files"], &Answer::of(&answer));
    let is_swapped = own.bytes("a")?.as_deref() == Some(b"b") && own.bytes("b")?.as_deref() == Some(b"a");
    say(&["swap of two files", "they changed places"], &Answer::YesNo(is_swapped));
    Ok(())
}

fn onto_an_empty_file(own: &OwnFolder) -> io::Result<()> {
    for (which, from, to, bytes) in
        [("of a full file", "a", "to-a", b"full".as_slice()), ("of an empty file", "b", "to-b", b"")]
    {
        let question = "plain rename onto an empty file";
        own.file(from, bytes)?;
        own.file(to, b"")?;
        say(&[question, which], &Answer::of(&own.rename(from, to, PLAIN)));
        say(&[question, which, "the old name is gone"], &Answer::YesNo(!own.lists(from)?));
        let is_whole = own.bytes(to)?.as_deref() == Some(bytes);
        say(&[question, which, "its bytes are whole"], &Answer::YesNo(is_whole));
    }
    Ok(())
}

fn of_a_folder(own: &OwnFolder) -> io::Result<()> {
    let question = "plain rename of a folder";
    own.inner("a")?.file("in", b"a")?;
    own.file("file", b"file")?;
    own.inner("full")?.file("other", b"full")?;
    own.inner("empty")?;
    say(&[question, "onto a file"], &Answer::of(&own.rename("a", "file", PLAIN)));
    say(&[question, "onto a full folder"], &Answer::of(&own.rename("a", "full", PLAIN)));
    say(&[question, "onto a free name"], &Answer::of(&own.rename("a", "free", PLAIN)));
    say(&[question, "onto an empty folder"], &Answer::of(&own.rename("free", "empty", PLAIN)));
    say(&[question, "what was in it is there"], &Answer::YesNo(own.within("empty")?.lists("in")?));
    Ok(())
}

fn another_case(own: &OwnFolder) -> io::Result<()> {
    for (which, from, to, flags) in
        [("plain", "Name", "name", PLAIN), ("exclusive", "Other", "other", RenameFlags::NOREPLACE)]
    {
        let question = "another case of its own name";
        own.file(from, b"a")?;
        say(&[question, which], &Answer::of(&own.rename(from, to, flags)));
        say(&[question, which, "listed so"], &Answer::YesNo(own.lists(to)?));
    }
    Ok(())
}

fn of_a_full_file(own: &OwnFolder) -> io::Result<()> {
    let question = "the inode of a full file is the same";
    own.file("a", b"a")?;
    let before = own.look("a")?.st_ino;
    own.rename("a", "b", PLAIN)?;
    say(&[question, "after a rename"], &Answer::YesNo(own.look("b")?.st_ino == before));
    let mut file = own.open("b")?;
    file.seek(SeekFrom::End(0))?;
    file.write_all(&vec![1; 200_000])?;
    drop(file);
    say(&[question, "after an append"], &Answer::YesNo(own.look("b")?.st_ino == before));
    Ok(())
}

fn of_an_empty_file(own: &OwnFolder) -> io::Result<()> {
    let question = "the inode of an empty file is the same";
    let same = |before, name| own.look(name).map(|now| Answer::YesNo(now.st_ino == before));
    let opened = own.file("a", b"")?;
    let before = own.look("a")?.st_ino;
    for other in ["c", "d", "e"] {
        own.file(other, b"")?;
    }
    own.list()?;
    say(&[question, "while nothing happens"], &same(before, "a")?);
    own.rename("a", "b", PLAIN)?;
    say(&[question, "after a rename"], &same(before, "b")?);
    say(&[question, "by a descriptor opened before the rename"], &Answer::YesNo(fstat(&opened)?.st_ino == before));
    drop(opened);

    let before = own.look("c")?.st_ino;
    own.open("c")?.write_all(b"c")?;
    say(&[question, "after the first write"], &same(before, "c")?);
    let full = own.look("c")?.st_ino;
    own.open("c")?.set_len(0)?;
    say(&["the inode of a full file is the same", "after a cut to nothing"], &same(full, "c")?);
    Ok(())
}

fn of_a_folders_inode(own: &OwnFolder) -> io::Result<()> {
    own.inner("a")?;
    let before = own.look("a")?.st_ino;
    own.rename("a", "b", PLAIN)?;
    own.within("b")?.file("in", b"b")?;
    say(
        &["the inode of a folder is the same", "after a rename and a file in it"],
        &Answer::YesNo(own.look("b")?.st_ino == before),
    );
    Ok(())
}
