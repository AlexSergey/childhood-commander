//! The parts of the writing probe that send much, and how much each writes. Every act goes through `FencedTurn`.

use std::io::empty;
use std::time::Duration;

use super::Part;
use super::basics::{DATE, basics, date, outcome, outcome_of};
use super::counter::{Counter, Stopped};
use super::ground::Ground;
use super::report::{Report, Value};
use super::writing::{Answer, Compared, FencedTurn, Run};
use crate::codes::MORE;
use crate::datasets::{Handle, NewObject};
use crate::error::MtpError;

const KIB: u32 = 1024;
const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;
/// The slowest phone a part waits for.
const SLOWEST: u64 = 10_000_000;
/// The time of a part besides its bytes.
const BESIDES: Duration = Duration::from_secs(600);
/// More than `basics` writes.
const LITTLE: u64 = MIB;
/// The blocks a big file is read back by.
const BLOCKS: [u32; 2] = [1024 * KIB, 4096 * KIB];
/// The file a part sends, by its name.
const BIG: &str = "big.bin";
/// How many entries of an earlier folder are looked at.
const LOOKED_AT: usize = 5;

/// How much the parts send; smaller in the tests.
pub(super) struct Sizes {
    /// The big file of `speed` and of `unplug`.
    pub(super) big: u64,
    pub(super) small: u64,
    pub(super) small_count: u64,
    /// The file that is cancelled, and after how many bytes.
    pub(super) cancelled: u64,
    pub(super) stop: u64,
    pub(super) locked: u64,
    pub(super) large: u64,
    /// When the cable is to be pulled.
    pub(super) pull: u64,
}

pub(super) const REAL: Sizes = Sizes {
    big: 2 * GIB,
    small: 100_000,
    small_count: 1000,
    cancelled: 64 * MIB,
    stop: 8 * MIB,
    locked: GIB,
    large: 4 * GIB + MIB,
    pull: 64 * MIB,
};

/// The most bytes a part has on the phone.
pub(super) fn writes(part: Part, sizes: &Sizes) -> u64 {
    match part {
        Part::Basics => LITTLE,
        // The whole file beside what may be left of the stopped one.
        Part::Cancel => 2 * sizes.cancelled,
        Part::Speed => sizes.big + sizes.small * sizes.small_count,
        Part::Locked => sizes.locked + LITTLE,
        Part::Large => sizes.large,
        Part::Unplug => sizes.big,
        Part::Replug => 0,
    }
}

/// How long a part may take: its bytes, both ways, at 10 MB/s, and ten minutes.
pub(super) fn limit(part: Part, sizes: &Sizes) -> Duration {
    let moved = match part {
        Part::Basics | Part::Replug => 0,
        Part::Cancel => 2 * sizes.cancelled,
        // Read back twice: in blocks and whole.
        Part::Speed => 3 * sizes.big + 2 * sizes.small * sizes.small_count,
        Part::Locked => 2 * sizes.locked,
        Part::Large | Part::Unplug => writes(part, sizes),
    };
    BESIDES + Duration::from_secs(moved.div_ceil(SLOWEST))
}

pub(super) fn play(turn: &mut FencedTurn<'_, '_>, part: Part, sizes: &Sizes, own: Handle) -> Run<()> {
    match part {
        Part::Basics => basics(turn, own),
        Part::Cancel => cancel(turn, sizes, own),
        Part::Speed => speed(turn, sizes, own),
        Part::Locked => locked(turn, sizes, own),
        Part::Large => large(turn, sizes, own),
        Part::Unplug => unplug(turn, sizes, own),
        // It has no folder of its own: `replug` is called for it.
        Part::Replug => Ok(()),
    }
}

fn file(name: &str, size: u64) -> NewObject<'_> {
    NewObject { name, size: Some(size), modified: Some(DATE) }
}

fn quiet(_: u64, _: &mut Report) {}

/// What was read back: the answer, the bytes, the same as sent, the time, the speed.
fn say_compared(turn: &mut FencedTurn<'_, '_>, label: &'static str, read: &Answer<Compared>, took: Duration) {
    match read {
        Ok(read) => {
            let speed = Value::speed(read.bytes, took);
            turn.say(label, &[Value::Count(read.bytes), Value::Yes(read.same), Value::time(took), speed]);
        }
        Err(code) => turn.say(label, &[Value::Word("refused"), Value::Code(*code)]),
    }
}

/// Sends the big file of a part and says its speed.
fn send_big(turn: &mut FencedTurn<'_, '_>, own: Handle, seed: u8, size: u64) -> Run<Handle> {
    let sent = turn.put(own, &file(BIG, size), &mut Counter::new(seed), &mut quiet)?;
    if sent.end.is_ok() {
        let values = [Value::Count(size), Value::time(sent.took), Value::speed(size, sent.took)];
        turn.say("one big file sent: bytes, time, speed", &values);
    } else {
        turn.say("one big file was not sent: why, time", &[outcome_of(sent.end), Value::time(sent.took)]);
    }
    sent.whole()
}

fn cancel(turn: &mut FencedTurn<'_, '_>, sizes: &Sizes, own: Handle) -> Run<()> {
    let clock = turn.clock();
    let mut source = Stopped { source: Counter::new(1), after: sizes.stop, clock, at: None };
    let sent = turn.put(own, &file("stopped.bin", sizes.cancelled), &mut source, &mut quiet)?;
    let back = sent.end == Err(MtpError::SourceEnded);
    turn.say("a send stopped: the phone is back, time of the whole send", &[Value::Yes(back), Value::time(sent.took)]);
    if let (Some(at), Some(back_at)) = (source.at, sent.ended) {
        turn.say("from the stop until the phone was back", &[Value::time(back_at.saturating_sub(at))]);
    }
    let left = match sent.object {
        None => Value::Word("nothing"),
        Some(object) => turn.info(object)?.map_or_else(Value::Code, |info| Value::Count(info.size.into())),
    };
    let listed = turn.children(own)?.map_or_else(Value::Code, |children| Value::count(children.len()));
    turn.say("what is left of it, its bytes by info; the entries listed", &[left, listed]);
    if !back {
        return sent.whole().map(drop);
    }

    let whole = turn.put(own, &file("whole.bin", sizes.cancelled), &mut Counter::new(2), &mut quiet)?;
    let speed = Value::speed(sizes.cancelled, whole.took);
    turn.say("the next send in the same session: the answer, speed", &[outcome_of(whole.end), speed]);
    let whole = whole.whole()?;
    match turn.stopped_read(whole, sizes.stop)? {
        Err(code) => turn.say("a read to stop was refused", &[Value::Code(code)]),
        Ok((came, None)) => turn.say("a read ended before it was stopped, bytes", &[Value::Count(came)]),
        Ok((came, Some(back))) => {
            turn.say(
                "a read stopped: after bytes, time until the phone was back",
                &[Value::Count(came), Value::time(back)],
            );
        }
    }
    let start = turn.now();
    let next = turn.info(whole)?;
    let values = [Value::Yes(next.is_ok()), Value::time(turn.since(start))];
    turn.say("the next question is answered in the same session", &values);
    Ok(())
}

fn speed(turn: &mut FencedTurn<'_, '_>, sizes: &Sizes, own: Handle) -> Run<()> {
    let big = send_big(turn, own, 1, sizes.big)?;
    // Each block its own half of the file, so that the phone's memory does not answer for the cable.
    let half = sizes.big / 2;
    for (block, from) in BLOCKS.into_iter().zip([0, half]) {
        let label = match from {
            0 => "its first half read by 1 MiB: bytes, as sent, time, speed",
            _ => "its second half read by 4 MiB: bytes, as sent, time, speed",
        };
        let start = turn.now();
        let read = in_blocks(turn, big, 1, from..from + half, block)?;
        let took = turn.since(start);
        say_compared(turn, label, &read, took);
    }
    let start = turn.now();
    let read = turn.whole_compared(big, 1, sizes.big)?;
    let took = turn.since(start);
    say_compared(turn, "read whole, in one transaction: bytes, as sent, time, speed", &read, took);
    many_small(turn, sizes, own)
}

fn in_blocks(
    turn: &mut FencedTurn<'_, '_>,
    object: Handle,
    seed: u8,
    range: std::ops::Range<u64>,
    block: u32,
) -> Run<Answer<Compared>> {
    let mut done = Compared { bytes: 0, same: true };
    while range.start + done.bytes < range.end {
        let offset = range.start + done.bytes;
        let wanted = u32::try_from(range.end - offset).map_or(block, |left| left.min(block));
        let read = match turn.part_compared(object, seed, offset, wanted)? {
            Ok(read) => read,
            Err(code) => return Ok(Err(code)),
        };
        done = Compared { bytes: done.bytes + read.bytes, same: done.same && read.same };
        // A phone that gives another number of bytes than it is asked for is never asked on and on.
        if read.bytes != u64::from(wanted) {
            done.same = false;
            break;
        }
    }
    Ok(Ok(done))
}

fn many_small(turn: &mut FencedTurn<'_, '_>, sizes: &Sizes, own: Handle) -> Run<()> {
    let folder = turn.put(own, &NewObject { name: "small", size: None, modified: None }, &mut empty(), &mut quiet)?;
    let folder = folder.whole()?;
    // Listed once and kept by hand: a listing before each of the files would be measured with them.
    let mut inside = turn.children(folder)?.map_err(|code| MtpError::Refused { code })?;
    let (start, mut sending, mut files) = (turn.now(), Duration::ZERO, Vec::new());
    for (index, seed) in (0..sizes.small_count).zip((0..=u8::MAX).cycle()) {
        let name = format!("{index}.bin");
        let sent = turn.put_after(&inside, folder, &file(&name, sizes.small), &mut Counter::new(seed), &mut quiet)?;
        sending += sent.took;
        let object = sent.whole()?;
        inside.push(object.get());
        files.push((object, seed));
    }
    let bytes = sizes.small * sizes.small_count;
    let values = [Value::count(files.len()), Value::time(sending), Value::speed(bytes, sending)];
    turn.say("many small files sent: how many, time, speed", &values);
    let whole = turn.since(start);
    turn.say("the same with the questions before and after each", &[Value::time(whole), Value::speed(bytes, whole)]);

    let (start, mut done) = (turn.now(), Compared { bytes: 0, same: true });
    for (object, seed) in &files {
        let read = turn.whole_compared(*object, *seed, sizes.small)?.map_err(|code| MtpError::Refused { code })?;
        done = Compared { bytes: done.bytes + read.bytes, same: done.same && read.same && read.bytes == sizes.small };
    }
    let took = turn.since(start);
    say_compared(turn, "read back: bytes, as sent, time, speed", &Ok(done), took);
    turn.listed_both_ways(folder)
}

fn locked(turn: &mut FencedTurn<'_, '_>, sizes: &Sizes, own: Handle) -> Run<()> {
    let mut told = false;
    let sent = turn.put(own, &file(BIG, sizes.locked), &mut Counter::new(1), &mut |_, report| {
        if !std::mem::replace(&mut told, true) {
            report.say("NOW: lock the phone's screen", &[]);
            report.say("and keep it locked until the probe says that it ended", &[]);
        }
    })?;
    let values = [outcome_of(sent.end), Value::time(sent.took), Value::speed(sizes.locked, sent.took)];
    turn.say("sent while the screen was locked (the user's word): the answer, time, speed", &values);
    let big = sent.whole()?;
    let start = turn.now();
    let read = turn.whole_compared(big, 1, sizes.locked)?;
    let took = turn.since(start);
    say_compared(turn, "read back, locked: bytes, as sent, time, speed", &read, took);

    let folder = turn.put(own, &NewObject { name: "locked", size: None, modified: None }, &mut empty(), &mut quiet)?;
    turn.say("a folder made, locked: the answer, time", &[outcome_of(folder.end), Value::time(folder.took)]);
    let folder = folder.whole()?;
    let small = turn.put(own, &file("a.bin", 16), &mut Counter::new(2), &mut quiet)?;
    turn.say("16 bytes sent, locked: the answer, time", &[outcome_of(small.end), Value::time(small.took)]);
    let small = small.whole()?;
    date(turn, small)?;
    let renamed = turn.rename(small, own, "b.bin")?;
    turn.say("renamed, locked: the answer, time", &[outcome(renamed.answer), Value::time(renamed.took)]);
    if let Some(object) = renamed.object {
        let name = if renamed.answer.is_ok() { "b.bin" } else { "a.bin" };
        let moved = turn.move_into(object, name, folder)?;
        turn.say("moved, locked: the answer, time", &[outcome(moved.answer), Value::time(moved.took)]);
    }
    let start = turn.now();
    let listed = turn.children(own)?.map_or_else(Value::Code, |children| Value::count(children.len()));
    let took = Value::time(turn.since(start));
    turn.say("the folder listed, locked: entries, time", &[listed, took]);
    Ok(())
}

fn large(turn: &mut FencedTurn<'_, '_>, sizes: &Sizes, own: Handle) -> Run<()> {
    let big = send_big(turn, own, 1, sizes.large)?;
    let by_info = turn.info(big)?.map_or_else(Value::Code, |info| match info.size {
        MORE => Value::Word("more than fits"),
        size => Value::Count(size.into()),
    });
    let by_property = turn.size_property(big)?;
    let right = by_property == Ok(sizes.large);
    let by_property = by_property.map_or_else(Value::Code, Value::Count);
    turn.say("its size by info, by property, the one sent", &[by_info, by_property, Value::Yes(right)]);
    let last = sizes.large.min(MIB);
    let start = turn.now();
    let read = in_blocks(turn, big, 1, sizes.large - last..sizes.large, BLOCKS[0])?;
    let took = turn.since(start);
    say_compared(turn, "its last block read back: bytes, as sent, time, speed", &read, took);
    Ok(())
}

fn unplug(turn: &mut FencedTurn<'_, '_>, sizes: &Sizes, own: Handle) -> Run<()> {
    let (clock, mut taken, mut last) = (turn.clock(), 0, Duration::ZERO);
    let pull = sizes.pull;
    let sent = turn.put(own, &file(BIG, sizes.big), &mut Counter::new(1), &mut |bytes, report| {
        let told = taken >= pull;
        taken += bytes;
        last = clock();
        if !told && taken >= pull {
            report.say("NOW: pull the cable out", &[]);
        }
    });
    match turn.failure() {
        None => turn.say("the cable was not pulled while the file was sent", &[]),
        Some((error, at)) => turn.say(
            "the link failed: how, after bytes, the time since the last block was taken",
            &[Value::error(error.into()), Value::Count(taken), Value::time(at.saturating_sub(last))],
        ),
    }
    sent?.whole().map(drop)
}

/// Reads only: what the probe's folders of earlier runs hold.
pub(super) fn replug(turn: &mut FencedTurn<'_, '_>, ground: &Ground) -> Run<()> {
    if ground.earlier.is_empty() {
        turn.say("no folder of an earlier run is there", &[]);
    }
    for (folder, name) in &ground.earlier {
        let number = Value::Count(super::fence::own_number(name).unwrap_or(0));
        let children = match turn.children(*folder)? {
            Ok(children) => children,
            Err(code) => {
                turn.say("an earlier folder is not listed: its number, why", &[number, Value::Code(code)]);
                continue;
            }
        };
        turn.say("an earlier folder: its number, its entries", &[number, Value::count(children.len())]);
        for child in children.into_iter().take(LOOKED_AT).filter_map(Handle::new) {
            let Ok(info) = turn.info(child)? else { continue };
            let name = if info.name == BIG { "the name sent" } else { "another name" };
            let size = match info.size {
                MORE => turn.size_property(child)?.map_or_else(Value::Code, Value::Count),
                size => Value::Count(size.into()),
            };
            turn.say("an entry of it: its name, its bytes", &[Value::Word(name), size]);
        }
    }
    Ok(())
}
