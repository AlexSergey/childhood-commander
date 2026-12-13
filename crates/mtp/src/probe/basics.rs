//! The small acts of the writing probe: dates, renames, moves, edits, names. Every one goes through `FencedTurn`.

use std::io::empty;

use super::answers::Dataset;
use super::counter::{Counter, bytes};
use super::report::{Report, Value};
use super::writing::{Answer, Changed, FencedTurn, Run, Sent, date_values};
use crate::datasets::{Handle, NewObject, object_handles};
use crate::error::MtpError;
use crate::properties::{Property, elements};

/// The date of every file sent, and the same without its zone.
pub(super) const DATE: &str = "20200102T030405Z";
const BARE: &str = "20200102T030405";
/// The size of an ordinary small file.
const SIZE: u64 = 16;
/// Characters a phone may refuse in a name.
const ODD: [(&str, &str); 8] = [
    ("\"", "a\"b.bin"),
    ("*", "a*b.bin"),
    (":", "a:b.bin"),
    ("<", "a<b.bin"),
    (">", "a>b.bin"),
    ("?", "a?b.bin"),
    ("\\", "a\\b.bin"),
    ("|", "a|b.bin"),
];
/// Said in place of a dataset that names something else than the probe's own.
const NOT_SHOWN: &str = "not shown, it names something that is not the probe's";
/// The folder that is recorded, and its files.
const RECORDED: &str = "recorded";
const FILES: [&str; 3] = ["one.bin", "two.bin", "three.bin"];

pub(super) fn basics(turn: &mut FencedTurn<'_, '_>, own: Handle) -> Run<()> {
    dates(turn, own)?;
    recorded(turn, own)?;
    renames(turn, own)?;
    same_names(turn, own)?;
    moves(turn, own)?;
    edit(turn, own)?;
    names(turn, own)
}

pub(super) fn outcome(answer: Answer<()>) -> Value {
    answer.map_or_else(Value::Code, |()| Value::Word("done"))
}

pub(super) fn outcome_of(end: Result<(), MtpError>) -> Value {
    end.map_or_else(Value::error, |()| Value::Word("done"))
}

fn quiet(_: u64, _: &mut Report) {}

fn send(turn: &mut FencedTurn<'_, '_>, folder: Handle, name: &str, seed: u8, size: u64) -> Run<Sent> {
    let object = NewObject { name, size: Some(size), modified: Some(DATE) };
    turn.put(folder, &object, &mut Counter::new(seed), &mut quiet)
}

fn folder(turn: &mut FencedTurn<'_, '_>, parent: Handle, name: &str) -> Run<Handle> {
    let sent = turn.put(parent, &NewObject { name, size: None, modified: None }, &mut empty(), &mut quiet)?;
    turn.say("a folder made", &[outcome_of(sent.end)]);
    sent.whole()
}

/// The date of `object` by info and by property, as minutes after the one sent.
pub(super) fn date(turn: &mut FencedTurn<'_, '_>, object: Handle) -> Run<()> {
    match turn.info(object)? {
        Ok(info) => turn.say("its date by info: off by, its zone", &date_values(DATE, &info.modified)),
        Err(code) => turn.say("its info was refused", &[Value::Code(code)]),
    }
    match turn.date_property(object)? {
        Ok(date) => turn.say("its date by property: off by, its zone", &date_values(DATE, &date)),
        Err(code) => turn.say("its date by property was refused", &[Value::Code(code)]),
    }
    Ok(())
}

fn size(turn: &mut FencedTurn<'_, '_>, object: Handle) -> Run<()> {
    let by_info = turn.info(object)?.map_or_else(Value::Code, |info| Value::Count(info.size.into()));
    let by_property = turn.size_property(object)?.map_or_else(Value::Code, Value::Count);
    turn.say("its size by info, by property", &[by_info, by_property]);
    Ok(())
}

/// Which of the files sent `object` holds the bytes of.
fn holds(turn: &mut FencedTurn<'_, '_>, object: Handle, files: &[(&'static str, u8, u64)]) -> Run<Value> {
    Ok(match turn.small_file(object)? {
        Err(code) => Value::Code(code),
        Ok(held) if held.is_empty() => Value::Word("nothing"),
        Ok(held) => {
            let found = files.iter().find(|(_, seed, size)| bytes(*seed, *size) == held);
            Value::Word(found.map_or("other bytes", |(word, _, _)| *word))
        }
    })
}

fn entries(turn: &mut FencedTurn<'_, '_>, folder: Handle) -> Run<Value> {
    Ok(turn.children(folder)?.map_or_else(Value::Code, |children| Value::count(children.len())))
}

fn say_changed(turn: &mut FencedTurn<'_, '_>, label: &'static str, before: Handle, changed: &Changed) {
    let handle = match changed.object {
        Some(object) if object == before => "the same handle",
        Some(_) => "a new handle",
        None => "not found again",
    };
    turn.say(label, &[outcome(changed.answer), Value::Word(handle), Value::time(changed.took)]);
}

fn dates(turn: &mut FencedTurn<'_, '_>, own: Handle) -> Run<()> {
    let folder = folder(turn, own, "dates")?;
    for (label, name, size_sent, modified) in [
        ("16 bytes sent, the date as UTC", "utc.bin", SIZE, DATE),
        ("16 bytes sent, the date without a zone", "bare.bin", SIZE, BARE),
        ("an empty file sent", "empty.bin", 0, DATE),
    ] {
        let object = NewObject { name, size: Some(size_sent), modified: Some(modified) };
        let sent = turn.put(folder, &object, &mut Counter::new(1), &mut quiet)?;
        turn.say(label, &[outcome_of(sent.end), Value::time(sent.took), Value::Yes(sent.object.is_some())]);
        let Some(object) = sent.object else { continue };
        size(turn, object)?;
        date(turn, object)?;
    }
    Ok(())
}

/// Shows what the phone says of a folder of three files, for the fixtures.
fn recorded(turn: &mut FencedTurn<'_, '_>, own: Handle) -> Run<()> {
    let folder = folder(turn, own, RECORDED)?;
    let mut made = Vec::new();
    for (name, size) in FILES.into_iter().zip(SIZE..) {
        made.push(send(turn, folder, name, 1, size)?.whole()?.get());
    }
    let ours = [RECORDED, FILES[0], FILES[1], FILES[2]];
    let first = made.first().copied().and_then(Handle::new);
    for (label, object) in [("object info", first), ("object info of the folder", Some(folder))] {
        if let Some(Ok(bytes)) = object.map(|object| turn.info_bytes(object)).transpose()? {
            turn.show(label, Dataset::ObjectInfo, &bytes, &ours);
        }
    }
    if let Ok(bytes) = turn.handles_bytes(folder)? {
        if object_handles(&bytes)?.iter().all(|handle| made.contains(handle)) {
            turn.show("handles", Dataset::Handles, &bytes, &ours);
        } else {
            turn.say("handles", &[Value::Word(NOT_SHOWN)]);
        }
    }
    for (label, property) in [
        ("property list, name", Property::Name),
        ("property list, size", Property::Size),
        ("property list, format", Property::Format),
        ("property list, date", Property::Modified),
    ] {
        let bytes = match turn.property_list(folder, property)? {
            Ok(bytes) => bytes,
            Err(code) => {
                turn.say(label, &[Value::Word("refused"), Value::Code(code)]);
                continue;
            }
        };
        let elements = match elements(&bytes) {
            Ok(elements) => elements,
            Err(error) => {
                turn.say(label, &[Value::error(error)]);
                continue;
            }
        };
        let own = elements.iter().filter(|element| element.handle == folder.get()).count();
        let files = elements.iter().filter(|element| made.contains(&element.handle)).count();
        let unknown = elements.len() - own - files;
        // The sizes and the dates of anything else are not the probe's to show.
        if unknown == 0 {
            turn.show(label, Dataset::PropertyList, &bytes, &ours);
        } else {
            turn.say(label, &[Value::Word(NOT_SHOWN)]);
        }
        let values = [elements.len(), own, unknown].map(Value::count);
        turn.say("its elements, of them the folder's own, of them of neither", &values);
    }
    Ok(())
}

fn renames(turn: &mut FencedTurn<'_, '_>, own: Handle) -> Run<()> {
    let folder = folder(turn, own, "renames")?;
    let files = [("its own bytes: a", 1, SIZE), ("the bytes of taken", 2, SIZE), ("its own bytes: c", 3, SIZE)];
    let a = send(turn, folder, "a.bin", 1, SIZE)?.whole()?;
    let taken = send(turn, folder, "taken.bin", 2, SIZE)?.whole()?;
    let c = send(turn, folder, "c.bin", 3, SIZE)?.whole()?;

    let renamed = turn.rename(a, folder, "b.bin")?;
    say_changed(turn, "a.bin renamed to b.bin", a, &renamed);
    let Some(b) = renamed.object else { return Ok(()) };
    date(turn, b)?;

    for (label, object, name) in [
        ("b.bin renamed to taken.bin, a name that is taken", b, "taken.bin"),
        ("c.bin renamed to TAKEN.BIN, another case of a name that is taken", c, "TAKEN.BIN"),
    ] {
        let before = entries(turn, folder)?;
        let renamed = turn.rename(object, folder, name)?;
        say_changed(turn, label, object, &renamed);
        let after = entries(turn, folder)?;
        turn.say("entries before and after", &[before, after]);
        let file = match renamed.object {
            Some(object) => holds(turn, object, &files)?,
            None => Value::Word("not found again"),
        };
        let other = holds(turn, taken, &files)?;
        turn.say("the renamed file holds; the file that had the name holds", &[file, other]);
    }
    Ok(())
}

fn same_names(turn: &mut FencedTurn<'_, '_>, own: Handle) -> Run<()> {
    let folder = folder(turn, own, "photos")?;
    let files = [("the first bytes", 1, 5), ("the second bytes", 2, 3), ("the third bytes", 3, 4)];
    let first = send(turn, folder, "photo.jpg", 1, 5)?;
    turn.say("photo.jpg sent, 5 bytes", &[outcome_of(first.end)]);
    let first = first.whole()?;
    for (label, name, seed, size) in
        [("PHOTO.JPG sent beside it, 3 bytes", "PHOTO.JPG", 2, 3), ("photo.jpg sent again, 4 bytes", "photo.jpg", 3, 4)]
    {
        let sent = send(turn, folder, name, seed, size)?;
        let handle = if sent.object.is_some() { "a new handle" } else { "no handle" };
        turn.say(label, &[outcome_of(sent.end), Value::Word(handle)]);
        let held = holds(turn, first, &files)?;
        let new = match sent.object {
            Some(object) => holds(turn, object, &files)?,
            None => Value::Word("none"),
        };
        let entries = entries(turn, folder)?;
        turn.say("the first file holds; the new one holds; entries", &[held, new, entries]);
    }
    Ok(())
}

fn moves(turn: &mut FencedTurn<'_, '_>, own: Handle) -> Run<()> {
    let (one, two) = (folder(turn, own, "one")?, folder(turn, own, "two")?);
    let files = [("the first bytes", 1, SIZE), ("the second bytes", 2, SIZE)];
    let first = send(turn, one, "moved.bin", 1, SIZE)?.whole()?;
    let moved = turn.move_into(first, "moved.bin", two)?;
    say_changed(turn, "a file moved to another folder", first, &moved);
    let Some(first) = moved.object else { return Ok(()) };
    date(turn, first)?;

    let second = send(turn, one, "MOVED.BIN", 2, SIZE)?.whole()?;
    let moved = turn.move_into(second, "MOVED.BIN", two)?;
    say_changed(turn, "a file moved onto another case of a name there", second, &moved);
    let there = holds(turn, first, &files)?;
    let new = match moved.object {
        Some(object) => holds(turn, object, &files)?,
        None => Value::Word("not found again"),
    };
    let entries = entries(turn, two)?;
    turn.say("the file that was there holds; the moved one holds; entries there", &[there, new, entries]);
    Ok(())
}

fn edit(turn: &mut FencedTurn<'_, '_>, own: Handle) -> Run<()> {
    const CUT: u64 = 24;
    let object = send(turn, own, "edit.bin", 1, 0)?.whole()?;
    let begun = turn.begin_edit(object)?;
    turn.say("an edit begun", &[outcome(begun)]);
    if begun.is_err() {
        return Ok(());
    }
    let all = bytes(1, 2 * SIZE);
    for (offset, part) in (0..).step_by(16).zip(all.chunks(16)) {
        let written = turn.write_part(object, offset, part)?;
        turn.say("16 bytes sent at an offset", &[Value::Count(offset), outcome(written)]);
    }
    let cut = turn.cut(object, CUT)?;
    turn.say("cut to 24 bytes", &[outcome(cut)]);
    let ended = turn.end_edit(object)?;
    turn.say("the edit ended", &[outcome(ended)]);
    size(turn, object)?;
    let held = holds(turn, object, &[("as edited", 1, CUT), ("not cut", 1, 2 * SIZE), ("the first part", 1, SIZE)])?;
    turn.say("the edited file holds", &[held]);
    date(turn, object)
}

/// What the phone refuses, with its code, or changes silently: such a file is not taken as made, and stays.
fn names(turn: &mut FencedTurn<'_, '_>, own: Handle) -> Run<()> {
    let folder = folder(turn, own, "names")?;
    // 255 bytes are sent as 128 characters: the protocol has no place for 255.
    let (long, longer) = ("n".repeat(254), format!("{}n", "\u{F8}".repeat(127)));
    for (label, name) in [("a name of 254 bytes", &long), ("a name of 255 bytes, 128 characters", &longer)] {
        let sent = send(turn, folder, name, 1, SIZE)?;
        turn.say(label, &[outcome_of(sent.end), Value::Yes(sent.object.is_some())]);
    }
    for (character, name) in ODD {
        let sent = send(turn, folder, name, 1, SIZE)?;
        let values = [Value::Word(character), outcome_of(sent.end), Value::Yes(sent.object.is_some())];
        turn.say("a name with the character: the answer, the file is there by that name", &values);
    }
    Ok(())
}
