//! The bytes of a file of a phone, from its first to exactly its last.

use std::io::{self, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use commander_core::{CancelToken, EntryKind, FIRST_BYTES, ZoneError, ZoneItem};

use super::{Halt, Held, PhoneFiles, ask, failed};
use crate::codes::Op;
use crate::datasets::Handle;
use crate::error::MtpError;
use crate::session::questions::{ObjectSize, READ_BLOCK};
use crate::session::{Epoch, Flow, Turn};

/// How long the next block of the reading thread is waited for at once; between two the token is looked at. The
/// thread's own waits have the limits of every question.
const SLICE: Duration = Duration::from_millis(250);

impl PhoneFiles {
    /// `item`, still itself, from its start. An empty one is asked for a byte before this answers: an entry whose file
    /// is gone may say 0 bytes, and a reader at its end from the start would never ask.
    pub(super) fn open_file<'a>(
        &'a self,
        item: &ZoneItem,
        cancel: &'a CancelToken,
    ) -> Result<Box<dyn Read + Send + 'a>, ZoneError> {
        let held = self.held(cancel)?;
        let handle = held.handle_of(item)?.filter(|_| item.kind == EntryKind::File).ok_or(ZoneError::Changed)?;
        let in_blocks = held.session().abilities().partial_reads;
        let size = PhoneFiles::turn(&held, cancel, |turn| {
            let (_, object) = self.same_object(turn, &held, handle, item)?;
            let ObjectSize::Known(size) = object.size else {
                // No copy of it could be checked.
                return Err(ZoneError::Unsupported.into());
            };
            if size == 0 && gives_a_byte(turn, handle, in_blocks)? {
                return Err(ZoneError::Changed.into());
            }
            Ok(size)
        })?;
        let bytes: Box<dyn Blocks + Send + 'a> = if size == 0 {
            return Ok(Box::new(io::empty()));
        } else if in_blocks {
            Box::new(Partial { files: self, epoch: held.session().epoch(), handle, size, at: 0, cancel })
        } else {
            Box::new(Whole { files: self, held, handle, size, at: 0, cancel, reading: None })
        };
        Ok(Box::new(Reader { bytes, block: Vec::new(), place: 0, failed: None }))
    }
}

/// Refuses a reader that feeds a write to its own phone: the phone was not asked, so it is not called silent.
fn not_in_a_turn(held: &Held) -> Result<(), ZoneError> {
    if held.session().is_mine() { Err(failed("read-in-a-turn")) } else { Ok(()) }
}

/// Whether a file said to be empty has a byte; a refusal says that there is no file.
pub(super) fn gives_a_byte(turn: &mut Turn<'_>, handle: Handle, in_blocks: bool) -> Result<bool, MtpError> {
    if in_blocks {
        return Ok(turn.block(handle, 0, 1, &mut |_| Flow::Continue(()))? > 0);
    }
    let mut came = false;
    let read = turn.read(Op::GetObject, &[handle.get()], &mut |_| {
        came = true;
        Flow::Break(())
    });
    if came { Ok(true) } else { read.map(|_| false) }
}

/// Where a reader gets its bytes.
trait Blocks {
    /// The next bytes into the empty `block`; none once exactly the size the item said has come, and never sooner.
    fn next(&mut self, block: &mut Vec<u8>) -> Result<(), ZoneError>;
}

/// The bytes of a file. Once it failed it answers the same for good.
struct Reader<'a> {
    bytes: Box<dyn Blocks + Send + 'a>,
    block: Vec<u8>,
    /// How much of `block` was handed on.
    place: usize,
    failed: Option<ZoneError>,
}

impl Read for Reader<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if into.is_empty() {
            return Ok(0);
        }
        if let Some(error) = &self.failed {
            return Err(error.clone().into_io());
        }
        if self.place == self.block.len() {
            self.block.clear();
            self.place = 0;
            if let Err(error) = self.bytes.next(&mut self.block) {
                // What came of a block that failed is not handed on.
                self.block.clear();
                self.failed = Some(error.clone());
                return Err(error.into_io());
            }
        }
        let read = self.block.get(self.place..).unwrap_or_default().read(into)?;
        self.place += read;
        Ok(read)
    }
}

fn look(cancel: &CancelToken) -> Result<(), ZoneError> {
    if cancel.is_cancelled() { Err(ZoneError::Cancelled) } else { Ok(()) }
}

/// A file read block by block, each in a turn of its own: the other panel's work comes between two.
struct Partial<'a> {
    files: &'a PhoneFiles,
    epoch: Epoch,
    handle: Handle,
    size: u64,
    at: u64,
    cancel: &'a CancelToken,
}

impl Blocks for Partial<'_> {
    fn next(&mut self, block: &mut Vec<u8>) -> Result<(), ZoneError> {
        let left = self.size - self.at;
        if left == 0 {
            return Ok(());
        }
        look(self.cancel)?;
        let held = self.files.held(self.cancel)?;
        if held.session().epoch() != self.epoch {
            // The same handle may be another file by now.
            return Err(ZoneError::Changed);
        }
        not_in_a_turn(&held)?;
        // Who wants to know whether a file is still itself reads so much and no more.
        let most = if self.at == 0 { FIRST_BYTES } else { READ_BLOCK.into() };
        let wanted = u32::try_from(left.min(most)).unwrap_or(READ_BLOCK);
        let gather = &mut |bytes: &[u8]| {
            block.extend_from_slice(bytes);
            Flow::Continue(())
        };
        let came =
            PhoneFiles::turn(&held, self.cancel, |turn| Ok(turn.whole_block(self.handle, self.at, wanted, gather)?))?;
        if came != u64::from(wanted) {
            // It shrank: what is left of it must not pass for the whole.
            return Err(ZoneError::Changed);
        }
        self.at += came;
        Ok(())
    }
}

/// A file read in one transaction, as the phone gives no parts: the session pushes the bytes, so a thread has the turn
/// and hands them on. Nothing else can be asked of the phone meanwhile.
struct Whole<'a> {
    files: &'a PhoneFiles,
    held: Arc<Held>,
    handle: Handle,
    size: u64,
    at: u64,
    cancel: &'a CancelToken,
    /// Begun with the first read, so that a reader nobody reads costs nothing.
    reading: Option<Reading<'a>>,
}

/// What the thread hands on.
enum Piece {
    Bytes(Vec<u8>),
    /// The transaction is over; no more than the file's size came.
    End(Result<Result<(), ZoneError>, MtpError>),
}

impl Whole<'_> {
    fn begin(&mut self) -> Result<(), ZoneError> {
        // Looks whether the session goes on, and that no other file is read so.
        let now = self.files.held(self.cancel)?;
        if now.session().epoch() != self.held.session().epoch() {
            return Err(ZoneError::Changed);
        }
        // The thread would wait for the turn of whoever reads here, and that one for the thread.
        not_in_a_turn(&now)?;
        self.reading = Some(Reading::start(self.files, &self.held, self.handle, self.size)?);
        Ok(())
    }

    fn piece(&self) -> Result<Piece, ZoneError> {
        let ended_early = || failed("reading-ended-early");
        let pieces = self.reading.as_ref().and_then(|reading| reading.pieces.as_ref()).ok_or_else(ended_early)?;
        loop {
            look(self.cancel)?;
            match pieces.recv_timeout(SLICE) {
                Ok(piece) => return Ok(piece),
                Err(RecvTimeoutError::Timeout) => {}
                // The thread is over and never said how it ended.
                Err(RecvTimeoutError::Disconnected) => return Err(ended_early()),
            }
        }
    }

    /// The end of the transaction: the file is whole only now.
    fn finish(&mut self, ended: Result<Result<(), ZoneError>, MtpError>) -> Result<(), ZoneError> {
        self.reading = None;
        PhoneFiles::in_words(&self.held, ended)?;
        if self.at == self.size { Ok(()) } else { Err(ZoneError::Changed) }
    }

    fn read_on(&mut self, block: &mut Vec<u8>) -> Result<(), ZoneError> {
        look(self.cancel)?;
        if self.reading.is_none() {
            self.begin()?;
        }
        match self.piece()? {
            Piece::Bytes(bytes) => {
                self.at += bytes.len() as u64;
                *block = bytes;
            }
            Piece::End(ended) => return self.finish(ended),
        }
        if self.at < self.size {
            return Ok(());
        }
        // The last bytes go on only once the phone said that this was all.
        match self.piece()? {
            Piece::Bytes(_) => Err(ZoneError::Changed),
            Piece::End(ended) => self.finish(ended),
        }
    }
}

impl Blocks for Whole<'_> {
    fn next(&mut self, block: &mut Vec<u8>) -> Result<(), ZoneError> {
        if self.at == self.size {
            return Ok(());
        }
        let done = self.read_on(block);
        if done.is_err() {
            // The phone is free again at once, not with the reader's drop.
            self.reading = None;
        }
        done
    }
}

/// The thread `commander-phone-read`. Its drop cuts the transaction and waits until the phone is free again, which the
/// session's own limits bound.
struct Reading<'a> {
    files: &'a PhoneFiles,
    /// Stops the wait for the turn and a phone that is silent; the thread's alone.
    stop: CancelToken,
    /// `None` once nobody takes them any more.
    pieces: Option<Receiver<Piece>>,
    thread: Option<JoinHandle<()>>,
}

impl<'a> Reading<'a> {
    fn start(files: &'a PhoneFiles, held: &Arc<Held>, handle: Handle, size: u64) -> Result<Self, ZoneError> {
        let (send, pieces) = mpsc::sync_channel(1);
        let (stop, held) = (CancelToken::new(), Arc::clone(held));
        let told = stop.clone();
        let work = move || {
            // After a panic the channel ends without an `End`.
            let _ = catch_unwind(AssertUnwindSafe(|| {
                let ended = read_whole(&held, handle, size, &told, &send);
                // Nobody may want it any more.
                let _ = send.send(Piece::End(ended));
            }));
        };
        let thread = thread::Builder::new().name("commander-phone-read".to_owned()).spawn(work);
        let thread = thread.map_err(|_| failed("no-thread"))?;
        files.is_read_whole.store(true, Ordering::Release);
        Ok(Self { files, stop, pieces: Some(pieces), thread: Some(thread) })
    }
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        self.stop.cancel();
        // First, or the thread would wait for ever to hand on its block.
        drop(self.pieces.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.files.is_read_whole.store(false, Ordering::Release);
    }
}

/// One `GetObject`, its blocks sent on as they come; `Changed` when more than `size` bytes came. Whether fewer did is
/// for the one who takes them.
fn read_whole(
    held: &Held,
    handle: Handle,
    size: u64,
    stop: &CancelToken,
    send: &SyncSender<Piece>,
) -> Result<Result<(), ZoneError>, MtpError> {
    ask(held, stop, |turn| {
        let (mut came, mut is_too_much) = (0, false);
        let read = turn.read(Op::GetObject, &[handle.get()], &mut |block| {
            came += block.len() as u64;
            is_too_much = came > size;
            if is_too_much || send.send(Piece::Bytes(block.to_vec())).is_err() {
                return Flow::Break(());
            }
            Flow::Continue(())
        });
        if is_too_much {
            return Err(ZoneError::Changed.into());
        }
        read.map(drop).map_err(Halt::from)
    })
}

#[cfg(test)]
mod tests;
