//! How the probe asks and what it says: a line is made of fixed words and numbers, so nothing of a disk can be printed.

use std::{fmt, io};

use commander_macos::PathLimits;
use rustix::io::Errno;

use super::ground::OwnFolder;
use super::{marks, names, sidecars, syncs};

/// The errors with a word of their own.
const WORDS: [(Errno, &str); 19] = [
    (Errno::NOTSUP, "ENOTSUP"),
    (Errno::OPNOTSUPP, "EOPNOTSUPP"),
    (Errno::EXIST, "EEXIST"),
    (Errno::NOTEMPTY, "ENOTEMPTY"),
    (Errno::NOTDIR, "ENOTDIR"),
    (Errno::ISDIR, "EISDIR"),
    (Errno::NOENT, "ENOENT"),
    (Errno::INVAL, "EINVAL"),
    (Errno::NOATTR, "ENOATTR"),
    (Errno::PERM, "EPERM"),
    (Errno::ACCESS, "EACCES"),
    (Errno::NODEV, "ENODEV"),
    (Errno::ROFS, "EROFS"),
    (Errno::NOSPC, "ENOSPC"),
    (Errno::NOTTY, "ENOTTY"),
    (Errno::IO, "EIO"),
    (Errno::BUSY, "EBUSY"),
    (Errno::XDEV, "EXDEV"),
    (Errno::NAMETOOLONG, "ENAMETOOLONG"),
];

/// An answer: no variant takes a text that is not fixed.
pub(crate) enum Answer {
    Word(&'static str),
    YesNo(bool),
    Number(i128),
    Mode(u16),
    Limits(PathLimits),
    /// An error without a word.
    Error(i32),
}

impl Answer {
    /// `ok`, or the error's word.
    pub(crate) fn of<T>(result: &Result<T, Errno>) -> Self {
        let Err(errno) = result else { return Self::Word("ok") };
        let known = WORDS.iter().find(|(known, _)| known == errno);
        known.map_or(Self::Error(errno.raw_os_error()), |(_, word)| Self::Word(word))
    }

    /// As `of`; an error that is not the system's is `EIO`.
    pub(crate) fn of_io<T>(result: &io::Result<T>) -> Self {
        Self::of(&result.as_ref().map_err(|error| Errno::from_io_error(error).unwrap_or(Errno::IO)))
    }
}

impl fmt::Display for Answer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Word(word) => formatter.write_str(word),
            Self::YesNo(answer) => formatter.write_str(if *answer { "yes" } else { "no" }),
            Self::Number(number) => write!(formatter, "{number}"),
            Self::Mode(mode) => write!(formatter, "{mode:04o}"),
            Self::Limits(limits) => write!(formatter, "{limits:?}"),
            Self::Error(number) => write!(formatter, "error {number}"),
        }
    }
}

/// One line, the question in its parts.
pub(crate) fn say(question: &[&'static str], answer: &Answer) {
    println!("{}: {answer}", question.join(", "));
}

/// A question, or a few of one kind, asked in a new folder of its own.
pub(crate) type Question = (&'static str, fn(&OwnFolder) -> io::Result<()>);

/// Asks everything, one group after another; `false` once the folder is not on its disk any more, when nothing more is
/// asked. A question that an error ends says so, the next is asked, and the last line counts
/// them.
pub(crate) fn ask_all(own: &OwnFolder) -> bool {
    let groups: [(&str, &[Question]); 6] = [
        ("facts", names::FACTS),
        ("names", names::NAMES),
        ("inodes", names::INODES),
        ("marks", marks::MARKS),
        ("sidecars", sidecars::SIDECARS),
        ("syncs", syncs::SYNCS),
    ];
    let mut cut_short = 0;
    for (group, questions) in groups {
        println!("[{group}]");
        for (index, (question, ask)) in questions.iter().enumerate() {
            if !own.is_still_there() {
                return false;
            }
            let answered = own.inner(&format!("{group}-{index}")).and_then(|fresh| ask(&fresh));
            if answered.is_err() {
                cut_short += 1;
                say(&[question, "cut short by"], &Answer::of_io(&answered));
            }
        }
    }
    say(&["questions cut short"], &Answer::Number(cut_short));
    own.is_still_there()
}
