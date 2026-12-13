//! How fast a phone is read, and how it comes back from a stopped read.

use super::listing::File;
use super::reading::{Desk, Reading, unless_refused};
use super::report::Value;
use super::watched::Notes;
use crate::codes::Op;
use crate::datasets::DeviceInfo;
use crate::error::MtpError;
use crate::session::Flow;
use crate::session::questions::{DATASET, halves};

const MIB: u64 = 1024 * 1024;
/// The most bytes read for one speed.
const READ: u64 = 256 * MIB;
/// The blocks tried.
const BLOCKS: [u32; 2] = [1024 * 1024, 4 * 1024 * 1024];
/// The most small files read.
const SMALL_FILES: usize = 100;
/// Where a read is stopped, and the smallest file it is tried on.
const STOP: u64 = 8 * MIB;
const STOPPABLE: u64 = MIB;

/// The largest file in blocks, then the smallest files whole; every byte is thrown away.
pub(crate) fn speeds(
    reading: &mut Reading<'_>,
    files: &[File],
    device: &DeviceInfo,
    desk: &mut Desk<'_>,
) -> Result<(), MtpError> {
    let Some(largest) = files.last() else {
        desk.report.say("no file to read", &[]);
        return Ok(());
    };
    desk.report.say("the largest file, bytes", &[Value::Count(largest.size)]);
    if device.operations.contains(&Op::GetPartialObject64.code()) {
        for (block, pass) in BLOCKS.into_iter().zip(0..) {
            in_blocks(reading, *largest, block, pass, desk)?;
        }
    } else {
        desk.report.say("partial reads not offered", &[]);
    }
    whole_files(reading, files, desk)
}

fn in_blocks(
    reading: &mut Reading<'_>,
    file: File,
    block: u32,
    pass: u64,
    desk: &mut Desk<'_>,
) -> Result<(), MtpError> {
    let label = "read in blocks: the block, bytes, time, speed, bytes not read before";
    let most = file.size.min(READ);
    // Each pass its own part when the file is long enough: the phone keeps what it has just read in its memory.
    let fresh = pass == 0 || file.size >= (pass + 1) * READ;
    let start = if fresh { pass * READ } else { 0 };
    let (read, took) = desk.timed(|| {
        let mut done = 0;
        while done < most {
            let wanted = u32::try_from(most - done).map_or(block, |left| left.min(block));
            let Some(came) = partial(reading, file, start + done, wanted)? else { return Ok(None) };
            done += came;
            // The end of the file, or a phone that gives less than it is asked for: never asked on and on.
            if came < u64::from(wanted) {
                break;
            }
        }
        Ok(Some(done))
    });
    match unless_refused(read, label, desk.report)? {
        None => {}
        Some(None) => desk.report.say("read in blocks: more came than asked, stopped", &[]),
        Some(Some(bytes)) => {
            let speed = Value::speed(bytes, took);
            let values =
                [Value::Count(u64::from(block)), Value::Count(bytes), Value::time(took), speed, Value::Yes(fresh)];
            desk.report.say(label, &values);
        }
    }
    Ok(())
}

/// Reads and throws away; the bytes that came, or `None` when more than `most` came and the read was stopped.
fn thrown_away(reading: &mut Reading<'_>, op: Op, params: &[u32], most: u64) -> Result<Option<u64>, MtpError> {
    let mut came = 0;
    let read = reading.read(op, params, &mut |block| {
        came += block.len() as u64;
        if came > most { Flow::Break(()) } else { Flow::Continue(()) }
    });
    match read {
        Err(MtpError::Cancelled) if came > most => Ok(None),
        read => read.map(|_| Some(came)),
    }
}

fn partial(reading: &mut Reading<'_>, file: File, offset: u64, most: u32) -> Result<Option<u64>, MtpError> {
    let [low, high] = halves(offset);
    let params = [file.handle.get(), low, high, most];
    thrown_away(reading, Op::GetPartialObject64, &params, u64::from(most))
}

fn whole_files(reading: &mut Reading<'_>, files: &[File], desk: &mut Desk<'_>) -> Result<(), MtpError> {
    let label = "the smallest files whole: how many, bytes, time, speed";
    let mut left = READ;
    let small = files.iter().take(SMALL_FILES).take_while(|file| {
        let fits = file.size <= left;
        left = left.saturating_sub(file.size);
        fits
    });
    let (read, took) = desk.timed(|| {
        let (mut count, mut bytes) = (0, 0);
        for file in small {
            let came = thrown_away(reading, Op::GetObject, &[file.handle.get()], file.size)?;
            let Some(came) = came else { return Ok(None) };
            bytes += came;
            count += 1;
        }
        Ok(Some((count, bytes)))
    });
    match unless_refused(read, label, desk.report)? {
        None => {}
        Some(None) => desk.report.say("the smallest files whole: more came than said, stopped", &[]),
        Some(Some((count, bytes))) => {
            let speed = Value::speed(bytes, took);
            desk.report.say(label, &[Value::Count(count), Value::Count(bytes), Value::time(took), speed]);
        }
    }
    Ok(())
}

/// Stops a read of the largest file, then asks a question in the same session.
pub(crate) fn stopped_read(
    reading: &mut Reading<'_>,
    files: &[File],
    notes: &Notes,
    desk: &mut Desk<'_>,
) -> Result<(), MtpError> {
    let Some(largest) = files.last().filter(|file| file.size >= STOPPABLE) else {
        desk.report.say("no file large enough to stop", &[]);
        return Ok(());
    };
    let stop = STOP.min(largest.size / 2);
    let (mut came, mut stopped_at) = (0, None);
    let clock = desk.clock;
    let read = reading.read(Op::GetObject, &[largest.handle.get()], &mut |block| {
        came += block.len() as u64;
        if came < stop {
            return Flow::Continue(());
        }
        stopped_at = Some(clock());
        Flow::Break(())
    });
    let Some(stopped_at) = stopped_at else {
        return unless_refused(read, "a read to stop", desk.report).map(drop);
    };
    let took = clock().saturating_sub(stopped_at);
    let back = read == Err(MtpError::Cancelled);
    desk.report.say(
        "a read stopped: after bytes, the phone is back, time",
        &[Value::Count(came), Value::Yes(back), Value::time(took)],
    );
    let seen = notes.seen();
    if let Some(cancel) = seen.cancel {
        let word = cancel.map_or_else(|error| Value::error(error.into()), |()| Value::Word("taken"));
        desk.report.say("the cancel request", &[word]);
    }
    if let Some(status) = seen.status {
        let last = status.map_or_else(|error| Value::error(error.into()), Value::Code);
        desk.report.say("status requests after it, and the last answer", &[Value::count(seen.statuses), last]);
    }
    if !back {
        return read.map(drop);
    }
    let (next, took) = desk.timed(|| reading.read_all(Op::GetObjectInfo, &[largest.handle.get()], DATASET));
    let answered = next.is_ok();
    desk.report.say("the next question is answered in the same session", &[Value::Yes(answered), Value::time(took)]);
    next.map(drop)
}
