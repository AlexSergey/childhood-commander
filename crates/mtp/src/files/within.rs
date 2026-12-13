//! A file copied within the phone, block by block through the Mac, each block in a turn of its own.
//!
//! The copy is an empty object that we announced and then open for editing. An edit writes into whatever its handle
//! means, so it is begun only on the entry that the phone, asked right before, calls the empty one we made. The file
//! that is read is never opened so. A phone keeps an object open until it is told the end, or the session is over.

use std::io;
use std::path::Path;
use std::sync::Arc;

use commander_core::{CancelToken, EntryKind, FIRST_BYTES, Leftover, WriteFailure, ZoneError, ZoneItem};

use super::writing::{Entry, New, not_seen, size_of, stopped};
use super::{Halt, Held, PhoneFiles};
use crate::acts;
use crate::datasets::Handle;
use crate::folders::objects::Said;
use crate::session::questions::{ObjectSize, READ_BLOCK};
use crate::session::{ActError, Flow, Turn};
use crate::tree::Mark;

impl PhoneFiles {
    pub(super) fn copy_file(
        &self,
        item: &ZoneItem,
        path: &Path,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        let mut left = Leftover::Nothing;
        let done = self.copied(item, path, cancel, written, &mut left);
        done.map_err(|error| WriteFailure { error, left })
    }

    fn copied(
        &self,
        item: &ZoneItem,
        path: &Path,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
        left: &mut Leftover,
    ) -> Result<ZoneItem, ZoneError> {
        let new = New::to_be_filled(path, item.size.get()).ok_or(ZoneError::Unsupported)?;
        let held = self.held_to_write(cancel)?;
        if !held.session().abilities().copies_within() {
            return Err(ZoneError::Unsupported);
        }
        let from = held.file_of(item)?;
        let made = Self::act(&held, cancel, |turn| {
            let (_, source) = self.same_object_in(turn, &held, from, item)?;
            if source.size == ObjectSize::TooLargeToSay {
                // No copy of it could be checked.
                return Err(ZoneError::Unsupported.into());
            }
            let entry = self.announced(turn, &held, &new, left)?;
            self.filled(turn, &held, &entry, 0, &mut io::empty(), &mut |_| {}, left)?;
            Ok((entry, held.tree(|tree| tree.mark())))
        });
        let done = made.and_then(|(entry, seen)| {
            let (first, handed) = (Vec::new(), 0);
            let mut relay = Relay { files: self, held: &held, item, from, entry, first, handed, seen, is_open: false };
            let done = match relay.fill(cancel, written) {
                Ok(()) => relay.seen_whole(left),
                Err(error) => {
                    *left = relay.stop();
                    Err(error)
                }
            };
            // Acts went out: the phone is not only silent.
            done.map_err(|error| if error == ZoneError::Silent { ZoneError::Unconfirmed } else { error })
        });
        if done.is_ok() || *left != Leftover::Nothing {
            // For the space the tabs show.
            held.storage.source.refresh_storages(held.session().epoch());
        }
        done
    }
}

/// A copy on its way: the new object is there, empty.
struct Relay<'a> {
    files: &'a PhoneFiles,
    /// The session it began in: in another one no handle of it means anything.
    held: &'a Arc<Held>,
    item: &'a ZoneItem,
    /// The storage and the handle of `item`. Only ever read.
    from: (u32, Handle),
    entry: Entry<'a>,
    /// The first bytes that were read of `item`, as many as prove a file ours.
    first: Vec<u8>,
    /// How many bytes were handed over: the new object has no more.
    handed: u64,
    /// The events up to here are in what is known of the new object.
    seen: Mark,
    /// The phone may have the new object open for editing, and was not told the end.
    is_open: bool,
}

impl Relay<'_> {
    /// One turn of the session the copy began in, after which others get theirs; `Changed` once there is another
    /// session.
    fn turn<T>(
        &self,
        cancel: &CancelToken,
        work: impl FnOnce(&mut Turn<'_>) -> Result<T, Halt>,
    ) -> Result<T, ZoneError> {
        if self.files.held(cancel)?.session().epoch() != self.held.session().epoch() {
            return Err(ZoneError::Changed);
        }
        PhoneFiles::act(self.held, cancel, work)
    }

    /// All bytes of `item` into the new object. An empty one needs no edit.
    fn fill(&mut self, cancel: &CancelToken, written: &mut dyn FnMut(u64)) -> Result<(), ZoneError> {
        let size = self.item.size.get();
        if size == 0 {
            return Ok(());
        }
        self.begin(cancel)?;
        let mut block = Vec::new();
        while self.handed < size {
            let before = self.handed;
            self.hand_on(&mut block, size - before, cancel)?;
            written(self.handed - before);
        }
        // Every byte is there: no cancel is looked at from here.
        self.is_open = false;
        self.turn(&CancelToken::new(), |turn| self.end(turn).map_err(stopped))
    }

    /// Opens the new object, right after the phone said that it is the empty one we made. The source is asked before:
    /// an entry that stands for its file would have emptied it, and is none to write into.
    fn begin(&mut self, cancel: &CancelToken) -> Result<(), ZoneError> {
        let (mut seen, mut is_open) = (self.seen, false);
        let done = self.turn(cancel, |turn| {
            self.files.same_object_in(turn, self.held, self.from, self.item)?;
            seen = self.is_still_ours(turn)?;
            #[expect(clippy::disallowed_methods, reason = "of the entry found ours and empty in this turn")]
            let begun = acts::begin_edit(turn, self.entry.handle);
            is_open = may_be_done(begun);
            begun.map_err(stopped)
        });
        (self.seen, self.is_open) = (seen, is_open);
        done
    }

    /// The next of the `left` bytes, read and written in one turn.
    fn hand_on(&mut self, block: &mut Vec<u8>, left: u64, cancel: &CancelToken) -> Result<(), ZoneError> {
        let (at, (_, source)) = (self.handed, self.from);
        let wanted = u32::try_from(left).unwrap_or(READ_BLOCK).min(READ_BLOCK);
        let (mut seen, mut handed) = (self.seen, at);
        block.clear();
        let done = self.turn(cancel, |turn| {
            let gather = &mut |bytes: &[u8]| {
                block.extend_from_slice(bytes);
                Flow::Continue(())
            };
            if turn.whole_block(source, at, wanted, gather)? != u64::from(wanted) {
                // It shrank.
                return Err(ZoneError::Changed.into());
            }
            if self.may_be_another() {
                seen = self.is_still_ours(turn)?;
            }
            #[expect(clippy::disallowed_methods, reason = "into the object of ours that is open for editing")]
            let sent = acts::send_part(turn, self.entry.handle, at, block);
            if may_be_done(sent) {
                handed += u64::from(wanted);
            }
            sent.map_err(stopped)
        });
        if at == 0 {
            self.first = block.iter().copied().take(size_of(FIRST_BYTES)).collect();
        }
        (self.seen, self.handed) = (seen, handed);
        done
    }

    /// Whether the new object may be an app's file by now: an event named it, or the phone tells of no change.
    fn may_be_another(&self) -> bool {
        let mut trees = self.held.trees();
        trees.is_unheard() || trees.of(self.held.storage.id).is_named_since(self.entry.handle, self.seen)
    }

    /// Asks for the new object: under the name and in the folder that were sent, a file, and as long as what was handed
    /// over, or empty, as a phone may say until the edit ends. The events up to the mark are in it.
    fn is_still_ours(&self, turn: &mut Turn<'_>) -> Result<Mark, Halt> {
        let at = self.held.tree(|tree| tree.mark());
        // The act that follows looks at the token.
        let said = Said::of(&mut turn.with_token(&CancelToken::new()), self.entry.handle);
        let object = self.files.object_of(self.held, &self.entry, said.as_ref().ok());
        let is_ours = object.is_some_and(|object| {
            let sizes = [0, self.handed].map(ObjectSize::Known);
            object.kind == EntryKind::File && sizes.contains(&object.size)
        });
        if is_ours { Ok(at) } else { Err(not_seen(said.err())) }
    }

    /// Tells the phone the end, once, whatever it answers.
    fn end(&self, turn: &mut Turn<'_>) -> Result<(), ActError> {
        #[expect(clippy::disallowed_methods, reason = "of the object of ours that was opened for editing")]
        let ended = acts::end_edit(turn, self.entry.handle);
        ended
    }

    /// After the edit: the copy is as long as the source, and the source still the one that was looked at.
    fn seen_whole(&self, left: &mut Leftover) -> Result<ZoneItem, ZoneError> {
        let size = self.item.size.get();
        // Until the phone says more.
        *left = Leftover::Unknown;
        self.turn(&CancelToken::new(), |turn| {
            let copy = self.files.seen_as_sent(turn, self.held, &self.entry, size, &self.first, left)?;
            if let Err(halt) = self.files.same_object_in(turn, self.held, self.from, self.item) {
                *left = self.files.left_of(turn, self.held, &self.entry, size, &self.first);
                return Err(halt);
            }
            Ok(copy)
        })
    }

    /// What a copy that stopped left. The edit is ended first: until then a phone may say an old size.
    fn stop(&self) -> Leftover {
        // A session that is over has ended the edit too, and the handle is worth nothing in the next.
        let left = self.turn(&CancelToken::new(), |turn| {
            if self.is_open {
                // What the phone answers is said by what it shows.
                let _ = self.end(turn);
            }
            Ok(self.files.left_of(turn, self.held, &self.entry, self.handed, &self.first))
        });
        left.unwrap_or(Leftover::Unknown)
    }
}

/// Whether anything of an act may have been done.
fn may_be_done(sent: Result<(), ActError>) -> bool {
    !matches!(sent, Err(ActError::NotDone(_)))
}
