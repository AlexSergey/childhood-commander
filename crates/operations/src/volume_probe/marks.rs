//! What a disk keeps of a file but its bytes: dates, permissions, flags, attributes.

use std::fs::File;
use std::io;
use std::os::fd::AsFd;

use commander_macos::{UF_IMMUTABLE, set_flags};
use rustix::fs::{
    Mode, Stat, Timespec, Timestamps, XattrFlags, fchmod, fcntl_fullfsync, fgetxattr, flistxattr, fsetxattr, fsync,
    futimens,
};

use super::answers::{Answer, Question, say};
use super::ground::OwnFolder;
use super::names::PLAIN;

/// An odd second with a fraction: each step a disk rounds to is seen.
const DATE: Timespec = Timespec { tv_sec: 1_700_000_001, tv_nsec: 123_456_789 };
/// `chflags`'s "hidden".
const UF_HIDDEN: u32 = 0x8000;
const ATTRIBUTE: &str = "commander.probe";
const VALUE: &[u8] = b"value";
/// What the system itself puts on the files of some programs.
const PROVENANCE: &[u8] = b"com.apple.provenance";

pub(crate) const MARKS: &[Question] = &[
    ("dates", dates),
    ("a date across an act", dates_across),
    ("a new item's attributes", of_a_new_item),
    ("permissions", permissions),
    ("flags", flags),
    ("an attribute", attribute),
    ("an attribute on the empty file", on_the_empty_file),
];

/// Sets the probe's attribute.
pub(crate) fn mark(file: &File) -> Result<(), rustix::io::Errno> {
    mark_as(file, VALUE)
}

/// As `mark`, with a value of its own.
pub(crate) fn mark_as(file: &File, value: &[u8]) -> Result<(), rustix::io::Errno> {
    fsetxattr(file, ATTRIBUTE, value, XattrFlags::empty())
}

/// Whether a file has the probe's attribute, whole.
fn is_marked(file: &File) -> bool {
    let mut value = [0_u8; 16];
    fgetxattr(file, ATTRIBUTE, &mut value).is_ok_and(|read| value.get(..read) == Some(VALUE))
}

/// The names of the attributes of a file.
pub(crate) fn attributes(file: impl AsFd) -> io::Result<Vec<Vec<u8>>> {
    let mut names = [0_u8; 4096];
    let read = flistxattr(file, &mut names)?;
    let all = names.get(..read).unwrap_or_default().split(|byte| *byte == 0);
    Ok(all.filter(|name| !name.is_empty()).map(<[u8]>::to_vec).collect())
}

fn date_of(found: &Stat) -> (i64, i64) {
    (found.st_mtime, found.st_mtime_nsec)
}

fn set_date(file: &File) -> Result<(), rustix::io::Errno> {
    futimens(file, &Timestamps { last_access: DATE, last_modification: DATE })
}

fn dates(own: &OwnFolder) -> io::Result<()> {
    let file = own.file("a", b"a")?;
    say(&["a date set"], &Answer::of(&set_date(&file)));
    let (secs, nanos) = date_of(&own.look("a")?);
    let off = i128::from(secs - DATE.tv_sec) * 1_000_000_000 + i128::from(nanos - DATE.tv_nsec);
    say(&["a date set", "read back, off by nanoseconds"], &Answer::Number(off));
    Ok(())
}

/// The date of a full and of an empty file, one that was set and the one the disk gave, across each act.
fn dates_across(own: &OwnFolder) -> io::Result<()> {
    for (index, (whose, is_set, bytes)) in [
        ("a date set", true, b"a".as_slice()),
        ("the disk's own date", false, b"a"),
        ("the disk's own date of an empty file", false, b""),
    ]
    .into_iter()
    .enumerate()
    {
        let names = [format!("a{index}"), format!("b{index}")];
        let [from, to] = names.each_ref().map(String::as_str);
        let file = own.file(from, bytes)?;
        if is_set {
            set_date(&file)?;
        }
        let before = date_of(&own.look(from)?);
        if !is_set {
            say(&[whose, "its second is even"], &Answer::YesNo(before.0 % 2 == 0));
            say(&[whose, "its nanoseconds"], &Answer::Number(before.1.into()));
        }
        let same = |name, across| -> io::Result<()> {
            say(&[whose, "the same", across], &Answer::YesNo(date_of(&own.look(name)?) == before));
            Ok(())
        };
        fsync(&file)?;
        same(from, "after a plain sync")?;
        fcntl_fullfsync(&file)?;
        same(from, "after a full sync")?;
        drop(file);
        same(from, "after it is closed")?;
        own.rename(from, to, PLAIN)?;
        same(to, "after a rename")?;
        fcntl_fullfsync(own.as_file())?;
        same(to, "after a full sync of its folder")?;
    }
    Ok(())
}

/// What the system gives by itself.
fn of_a_new_item(own: &OwnFolder) -> io::Result<()> {
    let full = own.file("full", b"a")?;
    let empty = own.file("empty", b"")?;
    let folder = own.inner("folder")?;
    for (what, file, name, sidecar) in [
        ("a new full file", &full, "full", "._full"),
        ("a new empty file", &empty, "empty", "._empty"),
        ("a new folder", folder.as_file(), "folder", "._folder"),
    ] {
        let found = attributes(file)?;
        own.look(name)?;
        say(&[what, "attributes by itself"], &Answer::Number(found.len() as i128));
        let is_the_systems = found.iter().any(|name| name == PROVENANCE);
        say(&[what, "the system's provenance among them"], &Answer::YesNo(is_the_systems));
        say(&[what, "a `._` file by itself"], &Answer::YesNo(own.lists(sidecar)?));
    }
    Ok(())
}

fn permissions(own: &OwnFolder) -> io::Result<()> {
    let file = own.file("a", b"a")?;
    for (which, mode) in [("0600", 0o600), ("0755", 0o755)] {
        say(&["permissions set", which], &Answer::of(&fchmod(&file, Mode::from_raw_mode(mode))));
        say(&["permissions set", which, "read back"], &Answer::Mode(own.look("a")?.st_mode & 0o777));
    }
    Ok(())
}

fn flags(own: &OwnFolder) -> io::Result<()> {
    let file = own.file("a", b"a")?;
    for (which, flag) in [("the lock", UF_IMMUTABLE), ("hidden", UF_HIDDEN)] {
        let set = set_flags(file.as_fd(), flag);
        let kept = own.look("a").map(|found| found.st_flags & flag == flag);
        // Off again before anything else can end the question.
        let taken_off = set_flags(file.as_fd(), 0);
        say(&[which, "set"], &Answer::of_io(&set));
        say(&[which, "kept"], &Answer::YesNo(kept?));
        say(&[which, "taken off"], &Answer::of_io(&taken_off));
    }
    Ok(())
}

fn attribute(own: &OwnFolder) -> io::Result<()> {
    let question = "an attribute";
    let file = own.file("a", b"a")?;
    say(&[question, "set"], &Answer::of(&mark(&file)));
    drop(file);
    say(&[question, "a `._` file beside"], &Answer::YesNo(own.lists("._a")?));
    own.rename("a", "b", PLAIN)?;
    say(&[question, "whole after a rename"], &Answer::YesNo(is_marked(&own.open("b")?)));
    own.file("c", b"")?;
    own.rename("b", "c", PLAIN)?;
    say(&[question, "whole after a rename onto an empty file"], &Answer::YesNo(is_marked(&own.open("c")?)));
    let beside = own.list()?.iter().filter(|name| name.starts_with("._")).count();
    say(&[question, "`._` files in the folder after both"], &Answer::Number(beside as i128));
    Ok(())
}

/// Whose marks the finished file has: its own, or those of the empty file it was renamed onto.
fn on_the_empty_file(own: &OwnFolder) -> io::Result<()> {
    let question = "an attribute on the empty file, a file without one renamed onto it";
    mark(&own.file("to", b"")?)?;
    own.file("from", b"finished")?;
    say(&[question], &Answer::of(&own.rename("from", "to", PLAIN)));
    let finished = own.open("to")?;
    say(&[question, "the finished file has it"], &Answer::YesNo(is_marked(&finished)));
    say(&[question, "a `._` file beside it"], &Answer::YesNo(own.lists("._to")?));
    say(&[question, "its bytes are whole"], &Answer::YesNo(own.bytes("to")?.as_deref() == Some(b"finished")));
    Ok(())
}
