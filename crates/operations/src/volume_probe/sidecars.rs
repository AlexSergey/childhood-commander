//! What becomes of a `._x` when something happens to `x` alone.

use std::io::{self, Write};

use rustix::fs::RenameFlags;
use rustix::io::Errno;

use super::answers::{Answer, Question, say};
use super::ground::OwnFolder;
use super::marks::{attributes, mark, mark_as};
use super::names::{NO_SWAP, PLAIN};
use crate::deletion::Removal;

/// A file of the user's that only has such a name.
const TEXT: &[u8] = b"a file of the user's, without marks";
/// The first bytes of a file that holds marks, and nothing the system could read after them.
const MAGIC: &[u8] = b"\x00\x05\x16\x07 and no marks after it";

pub(crate) const SIDECARS: &[Question] = &[
    ("`._x` alone", alone),
    ("`._x` with marks", with_marks),
    ("`._x` without marks", without_marks),
    ("`._x` without marks beside a folder", beside_a_folder),
    ("`._x` without marks, an attribute", an_attribute_on_its_file),
];

type Make = fn(&OwnFolder, &str) -> io::Result<()>;

fn alone(own: &OwnFolder) -> io::Result<()> {
    let as_a_file: Make = |own, x| own.file(x, b"x").map(drop);
    let as_a_folder: Make = |own, x| own.inner(x).map(drop);
    let by_a_rename: Make = |own, x| {
        own.file("from", b"x")?;
        Ok(own.rename("from", x, PLAIN)?)
    };
    for (what, bytes, names) in
        [("`._x` alone, without marks", TEXT, ["a", "b", "c"]), ("`._x` alone, as with marks", MAGIC, ["d", "e", "f"])]
    {
        for ((how, make), x) in [
            ("then `x` made as a file", as_a_file),
            ("then `x` made as a folder", as_a_folder),
            ("then `x` made by a rename", by_a_rename),
        ]
        .into_iter()
        .zip(names)
        {
            let sidecar = format!("._{x}");
            own.file(&sidecar, bytes)?;
            make(own, x)?;
            say(&[what, how, "`._x` is"], &fate(own, &sidecar, Some(bytes))?);
        }
    }
    Ok(())
}

/// How the `._x` beside a file comes to be: the bytes it has then, `None` when this disk makes none.
type Beside = fn(&OwnFolder, &str) -> io::Result<Option<Vec<u8>>>;

/// One of the system's renames, its answer as it is; `None` when it is not asked for.
type Act = fn(&OwnFolder) -> io::Result<Option<Result<(), Errno>>>;

fn with_marks(own: &OwnFolder) -> io::Result<()> {
    each_act(own, "`._x` with marks", |own, x| {
        mark(&own.open(x)?)?;
        own.bytes(&format!("._{x}"))
    })
}

fn without_marks(own: &OwnFolder) -> io::Result<()> {
    each_act(own, "`._x` without marks", |own, x| {
        own.file(&format!("._{x}"), TEXT)?;
        Ok(Some(TEXT.to_vec()))
    })
}

/// Each act on `x` alone, in a folder of its own.
fn each_act(own: &OwnFolder, what: &'static str, beside: Beside) -> io::Result<()> {
    let with_x = |name| -> io::Result<(OwnFolder, Option<Vec<u8>>)> {
        let own = own.inner(name)?;
        own.file("x", b"x")?;
        let bytes = beside(&own, "x")?;
        Ok((own, bytes))
    };

    let (own, bytes) = with_x("untouched")?;
    say(&[what, "nothing happens", "`._x` is"], &fate(&own, "._x", bytes.as_deref())?);

    let (own, bytes) = with_x("renamed")?;
    say(&[what, "`x` renamed to `y`"], &Answer::of(&own.rename("x", "y", PLAIN)));
    say(&[what, "`x` renamed to `y`", "`._x` is"], &fate(&own, "._x", bytes.as_deref())?);
    say(&[what, "`x` renamed to `y`", "`._y` is"], &fate(&own, "._y", bytes.as_deref())?);

    let (own, bytes) = with_x("moved")?;
    let other = own.inner("other")?;
    say(&[what, "`x` moved to another folder"], &Answer::of(&own.rename_into("x", &other, "x", PLAIN)));
    say(&[what, "`x` moved to another folder", "`._x` is"], &fate(&own, "._x", bytes.as_deref())?);
    say(&[what, "`x` moved to another folder", "`._x` there is"], &fate(&other, "._x", bytes.as_deref())?);

    let (own, bytes) = with_x("removed")?;
    say(&[what, "`x` removed"], &Answer::of_io(&own.remove("x", Removal::File)));
    say(&[what, "`x` removed", "`._x` is"], &fate(&own, "._x", bytes.as_deref())?);

    let (own, bytes) = with_x("written")?;
    own.open("x")?.write_all(b"more")?;
    say(&[what, "`x` written to", "`._x` is"], &fate(&own, "._x", bytes.as_deref())?);

    let (own, bytes) = with_x("replaced")?;
    own.file("new", b"new")?;
    say(&[what, "a file without marks renamed onto `x`"], &Answer::of(&own.rename("new", "x", PLAIN)));
    say(&[what, "a file without marks renamed onto `x`", "`._x` is"], &fate(&own, "._x", bytes.as_deref())?);

    let (own, bytes) = with_x("replaced-marked")?;
    mark_as(&own.file("new", b"new")?, b"another value")?;
    let of_new = own.bytes("._new")?;
    say(&[what, "a file with marks renamed onto `x`"], &Answer::of(&own.rename("new", "x", PLAIN)));
    say(&[what, "a file with marks renamed onto `x`", "`._x` is"], &fate(&own, "._x", bytes.as_deref())?);

    say(
        &[what, "a file with marks renamed onto `x`", "the new file's `._` file, now `._x`, is"],
        &fate(&own, "._x", of_new.as_deref())?,
    );

    let (own, bytes) = with_x("three-renames")?;
    let question = "`x` replaced by three renames";
    own.file("new", b"new")?;
    own.rename("x", "aside", PLAIN)?;
    own.rename("new", "x", PLAIN)?;
    own.rename("aside", "new", PLAIN)?;
    say(&[what, question, "`._x` is"], &fate(&own, "._x", bytes.as_deref())?);
    say(&[what, question, "the `._` file of the old one is"], &fate(&own, "._new", bytes.as_deref())?);
    own.remove("new", Removal::File)?;
    let left = own.list()?.iter().filter(|name| name.starts_with("._")).count();
    say(&[what, question, "`._` files once the old one is removed"], &Answer::Number(left as i128));

    let acts: [(&str, &'static str, Act); 3] = [
        ("exclusive-free", "exclusive rename of `x` onto a free name", |own| {
            Ok(Some(own.rename("x", "free", RenameFlags::NOREPLACE)))
        }),
        ("exclusive-taken", "exclusive rename of `x` onto a taken name", |own| {
            Ok(Some(own.rename("x", "y", RenameFlags::NOREPLACE)))
        }),
        ("swapped", "swap of `x` and `y`", |own| Ok(own.swap("x", "y")?)),
    ];
    for (folder, question, act) in acts {
        let (own, bytes) = with_x(folder)?;
        own.file("y", b"y")?;
        let of_y = beside(&own, "y")?;
        let Some(answer) = act(&own)? else {
            say(&[what, question], &NO_SWAP);
            continue;
        };
        say(&[what, question], &Answer::of(&answer));
        say(&[what, question, "`._x` is"], &fate(&own, "._x", bytes.as_deref())?);
        say(&[what, question, "`._y` is"], &fate(&own, "._y", of_y.as_deref())?);
    }
    Ok(())
}

fn beside_a_folder(own: &OwnFolder) -> io::Result<()> {
    let what = "`._x` without marks, `x` a folder";
    own.inner("x")?;
    own.file("._x", TEXT)?;
    own.rename("x", "y", PLAIN)?;
    say(&[what, "`x` renamed to `y`", "`._x` is"], &fate(own, "._x", Some(TEXT))?);
    say(&[what, "`x` renamed to `y`", "`._y` is"], &fate(own, "._y", Some(TEXT))?);
    own.inner("z")?;
    own.file("._z", TEXT)?;
    own.remove("z", Removal::EmptyFolder)?;
    say(&[what, "`x` removed", "`._x` is"], &fate(own, "._z", Some(TEXT))?);
    Ok(())
}

fn an_attribute_on_its_file(own: &OwnFolder) -> io::Result<()> {
    let what = "`._x` without marks";
    let file = own.file("x", b"x")?;
    own.file("._x", TEXT)?;
    let read = attributes(&file);
    say(&[what, "the attributes of `x` read"], &Answer::of_io(&read));
    say(&[what, "the attributes of `x` read", "`._x` is"], &fate(own, "._x", Some(TEXT))?);
    say(&[what, "an attribute set on `x`"], &Answer::of(&mark(&file)));
    say(&[what, "an attribute set on `x`", "`._x` is"], &fate(own, "._x", Some(TEXT))?);
    Ok(())
}

/// What became of a file that had `before` in it.
fn fate(own: &OwnFolder, name: &str, before: Option<&[u8]>) -> io::Result<Answer> {
    Ok(Answer::Word(match (before, own.bytes(name)?) {
        (None, None) => "never there",
        (None, Some(_)) => "new",
        (Some(_), None) => "not there",
        (Some(before), Some(now)) if now == before => "there, whole",
        (Some(_), Some(_)) => "there, with other bytes",
    }))
}
