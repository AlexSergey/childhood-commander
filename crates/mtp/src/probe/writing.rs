//! The writing probe: what a phone does when it is written to. In a release build alone.
//!
//! `FencedTurn` is the only code of the probes that sends an operation that changes a phone; each passes the fence right
//! before it is sent. The parts see only its methods, never the turn inside.

use std::io::Read;
use std::time::Duration;

use commander_core::{PhoneInterface, UsbBus, UsbError, UsbEvents, UsbId, UsbLink};

use super::answers::{Dataset, minutes_off, zone};
use super::counter::{Timed, byte};
use super::fence::{Fence, Fenced, Placed, is_plain_name, own_name, own_number};
use super::ground::{Ground, ground};
use super::listing::{by_infos, by_property_lists};
use super::parts::{Sizes, limit, play, writes};
use super::reading::{Desk, Reading, end_session};
use super::report::{Report, Value};
use super::turn::Turn;
use super::{Around, AskedToWrite, CLAIMS, Part, claim, the_phone};
use crate::acts;
use crate::codec::Decoder;
use crate::codes::{FORMAT_FOLDER, Op};
use crate::datasets::{Handle, NewObject, ObjectInfo, object_handles};
use crate::error::MtpError;
use crate::properties::{Property, encode_name};
use crate::session::questions::{DATASET, LIST, halves};
use crate::session::{Flow, Session};

/// The time of its own in which what was made is deleted.
const CLEANING: Duration = Duration::from_secs(300);
/// The time in which an object sent as the run's time ended is still looked at, so that it can be deleted.
const LAST_LOOK: Duration = Duration::from_secs(30);
/// How often, and how far apart, the bus is asked whether the phone is still there: it lists it a few ms too long.
const ASKED_THERE: usize = 10;
const ASKED_APART: Duration = Duration::from_millis(100);
/// The answer about a handle that means nothing any more.
const NO_SUCH_OBJECT: u16 = 0x2009;

/// Why a part ended early.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stopped {
    Phone(MtpError),
    Fence(Fenced),
}

impl From<MtpError> for Stopped {
    fn from(error: MtpError) -> Self {
        Self::Phone(error)
    }
}

impl From<Fenced> for Stopped {
    fn from(fenced: Fenced) -> Self {
        Self::Fence(fenced)
    }
}

pub(super) type Run<T> = Result<T, Stopped>;
/// What the phone answered; its refusal, a code, is an answer to measure too.
pub(super) type Answer<T> = Result<T, u16>;

/// What sending one file or folder gave.
pub(super) struct Sent {
    /// The object, once the phone's own answer about it was what was sent.
    pub(super) object: Option<Handle>,
    pub(super) end: Result<(), MtpError>,
    /// From the first command to the last answer.
    pub(super) took: Duration,
    /// When that answer came, or the phone was back.
    pub(super) ended: Option<Duration>,
}

impl Sent {
    /// The object of a send that had to succeed for the part to go on.
    pub(super) fn whole(&self) -> Run<Handle> {
        self.end?;
        self.object.ok_or(Stopped::Fence(Fenced::NotMade))
    }
}

/// What a rename or a move gave.
pub(super) struct Changed {
    pub(super) answer: Answer<()>,
    /// The object as it is found after it; another handle than before, perhaps.
    pub(super) object: Option<Handle>,
    pub(super) took: Duration,
}

/// What was read and whether each byte was the one sent.
pub(super) struct Compared {
    pub(super) bytes: u64,
    pub(super) same: bool,
}

/// The only place of the probe that sends an operation that changes; each passes the fence right before it is sent.
pub(super) struct FencedTurn<'t, 'a> {
    reading: &'t mut Reading<'a>,
    fence: Fence,
    desk: &'t mut Desk<'a>,
    /// Whether the bus still lists the phone.
    there: &'t dyn Fn() -> bool,
    storage: u32,
    /// The last error of the link, and when it came.
    failure: Option<(UsbError, Duration)>,
    /// The phone left, or did not come back after an error: nothing more is sent.
    lost: bool,
    gone: bool,
    /// The phone put an object where the probe did not ask for it: what is left of that is not known.
    elsewhere: bool,
}

impl<'a> FencedTurn<'_, 'a> {
    pub(super) fn clock(&self) -> &'a dyn Fn() -> Duration {
        self.desk.clock
    }

    pub(super) fn now(&self) -> Duration {
        (self.desk.clock)()
    }

    pub(super) fn since(&self, start: Duration) -> Duration {
        self.now().saturating_sub(start)
    }

    pub(super) fn say(&mut self, label: &'static str, values: &[Value]) {
        self.desk.report.say(label, values);
    }

    /// A dataset as hex, shown only when every text in it is one of `ours`.
    pub(super) fn show(&mut self, label: &'static str, dataset: Dataset, bytes: &[u8], ours: &[&str]) {
        self.desk.report.own_dataset(label, dataset, bytes, ours);
    }

    pub(super) fn failure(&self) -> Option<(UsbError, Duration)> {
        self.failure
    }

    /// A refusal is an answer. After any other error the phone is brought back here, once, or is lost.
    fn settled<T>(&mut self, asked: Result<T, MtpError>) -> Run<Answer<T>> {
        let error = match asked {
            Ok(answer) => return Ok(Ok(answer)),
            Err(MtpError::Refused { code }) => return Ok(Err(code)),
            Err(error) => error,
        };
        if let MtpError::Link(link) = error {
            self.failure = Some((link, self.now()));
            // An unplug is said as `Failed` first.
            if link == UsbError::Gone || (link == UsbError::Failed && !(self.there)()) {
                (self.lost, self.gone) = (true, true);
                return Err(MtpError::Link(UsbError::Gone).into());
            }
        }
        self.lost = !self.reading.recover_from(error, self.desk.report);
        Err(error.into())
    }

    fn not_lost(&self) -> Run<()> {
        if self.lost { Err(MtpError::Link(UsbError::Failed).into()) } else { Ok(()) }
    }

    /// An operation that only reads: any other is refused by `Reading`.
    fn question(&mut self, op: Op, params: &[u32], most: usize) -> Run<Answer<Vec<u8>>> {
        self.not_lost()?;
        let asked = self.reading.read_all(op, params, most);
        self.settled(asked)
    }

    pub(super) fn info_bytes(&mut self, object: Handle) -> Run<Answer<Vec<u8>>> {
        self.question(Op::GetObjectInfo, &[object.get()], DATASET)
    }

    pub(super) fn info(&mut self, object: Handle) -> Run<Answer<ObjectInfo>> {
        Ok(match self.info_bytes(object)? {
            Ok(bytes) => Ok(ObjectInfo::read(&bytes)?),
            Err(code) => Err(code),
        })
    }

    pub(super) fn handles_bytes(&mut self, folder: Handle) -> Run<Answer<Vec<u8>>> {
        self.question(Op::GetObjectHandles, &[self.storage, 0, folder.get()], LIST)
    }

    /// Every number the phone lists in `folder`, also one that can be no handle.
    pub(super) fn children(&mut self, folder: Handle) -> Run<Answer<Vec<u32>>> {
        Ok(match self.handles_bytes(folder)? {
            Ok(bytes) => Ok(object_handles(&bytes)?),
            Err(code) => Err(code),
        })
    }

    pub(super) fn property_list(&mut self, folder: Handle, property: Property) -> Run<Answer<Vec<u8>>> {
        self.question(Op::GetObjectPropList, &[folder.get(), 0, u32::from(property.code()), 0, 1], LIST)
    }

    pub(super) fn size_property(&mut self, object: Handle) -> Run<Answer<u64>> {
        Ok(match self.question(Op::GetObjectPropValue, &[object.get(), Property::Size.code().into()], DATASET)? {
            Ok(bytes) => Ok(Decoder::new(&bytes).u64()?),
            Err(code) => Err(code),
        })
    }

    pub(super) fn date_property(&mut self, object: Handle) -> Run<Answer<String>> {
        Ok(match self.question(Op::GetObjectPropValue, &[object.get(), Property::Modified.code().into()], DATASET)? {
            Ok(bytes) => Ok(Decoder::new(&bytes).string()?),
            Err(code) => Err(code),
        })
    }

    /// The whole of a small file.
    pub(super) fn small_file(&mut self, object: Handle) -> Run<Answer<Vec<u8>>> {
        self.question(Op::GetObject, &[object.get()], DATASET)
    }

    /// The whole of the file `seed`, of `size` bytes, compared and thrown away.
    pub(super) fn whole_compared(&mut self, object: Handle, seed: u8, size: u64) -> Run<Answer<Compared>> {
        self.compared(Op::GetObject, &[object.get()], seed, 0, size)
    }

    pub(super) fn part_compared(
        &mut self,
        object: Handle,
        seed: u8,
        offset: u64,
        length: u32,
    ) -> Run<Answer<Compared>> {
        let [low, high] = halves(offset);
        self.compared(Op::GetPartialObject64, &[object.get(), low, high, length], seed, offset, length.into())
    }

    fn compared(&mut self, op: Op, params: &[u32], seed: u8, offset: u64, most: u64) -> Run<Answer<Compared>> {
        self.not_lost()?;
        let mut done = Compared { bytes: 0, same: true };
        let asked = self.reading.read(op, params, &mut |block| {
            let from = offset + done.bytes;
            done.bytes += block.len() as u64;
            done.same &= block.iter().zip(from..).all(|(came, at)| *came == byte(seed, at));
            // Never read on and on.
            if done.bytes > most { Flow::Break(()) } else { Flow::Continue(()) }
        });
        if asked == Err(MtpError::Cancelled) && done.bytes > most {
            return Ok(Ok(Compared { same: false, ..done }));
        }
        Ok(self.settled(asked)?.map(|_| done))
    }

    /// Stops a read of the whole file after `stop` bytes: what came, and how long until the phone was back.
    pub(super) fn stopped_read(&mut self, object: Handle, stop: u64) -> Run<Answer<(u64, Option<Duration>)>> {
        self.not_lost()?;
        let (clock, mut came, mut at) = (self.desk.clock, 0, None);
        let asked = self.reading.read(Op::GetObject, &[object.get()], &mut |block| {
            came += block.len() as u64;
            if came < stop {
                return Flow::Continue(());
            }
            at = Some(clock());
            Flow::Break(())
        });
        match (asked, at) {
            (Err(MtpError::Cancelled), Some(at)) => Ok(Ok((came, Some(self.since(at))))),
            (asked, _) => Ok(self.settled(asked)?.map(|_| (came, None))),
        }
    }

    /// The two ways to list a folder, in the order A B B A.
    pub(super) fn listed_both_ways(&mut self, folder: Handle) -> Run<()> {
        self.not_lost()?;
        let handles: Vec<Handle> = match self.children(folder)? {
            Ok(children) => children.into_iter().filter_map(Handle::new).collect(),
            Err(code) => {
                self.say("the folder's entries, by its handles", &[Value::Word("refused"), Value::Code(code)]);
                return Ok(());
            }
        };
        for infos_first in [true, false] {
            for infos in [infos_first, !infos_first] {
                let asked = if infos {
                    by_infos(self.reading, &handles, self.desk).map(drop)
                } else {
                    by_property_lists(self.reading, folder, handles.len(), self.desk)
                };
                self.settled(asked)?.map_err(|code| MtpError::Refused { code })?;
            }
        }
        Ok(())
    }

    /// Makes the probe's own folder in the user's: a new one, with nothing in it.
    fn start(&mut self, ground: &Ground, name: &str) -> Run<Answer<Handle>> {
        let before = match self.children(ground.folder)? {
            Ok(before) => before,
            Err(code) => return Ok(Err(code)),
        };
        if let Err(code) = self.asked_place(ground.folder)? {
            return Ok(Err(code));
        }
        let own = match self.announce(None, &NewObject { name, size: None, modified: None }, &before)? {
            Ok(own) => own,
            Err(code) => return Ok(Err(code)),
        };
        let info = match self.info(own)? {
            Ok(info) => info,
            Err(code) => return Ok(Err(code)),
        };
        let inside = match self.children(own)? {
            Ok(inside) => inside,
            Err(code) => return Ok(Err(code)),
        };
        self.fence.started(own, name, &info, &before, &inside)?;
        Ok(Ok(own))
    }

    /// Asks the phone about `folder` right before something is put into it: it must still be what it was made as.
    fn asked_place(&mut self, folder: Handle) -> Run<Answer<()>> {
        Ok(match self.info(folder)? {
            Ok(info) => Ok(self.fence.is_still(folder, &info)?),
            Err(code) => Err(code),
        })
    }

    /// Sends a file or a folder into `folder`, and looks at what the phone made of it.
    pub(super) fn put(
        &mut self,
        folder: Handle,
        object: &NewObject<'_>,
        data: &mut dyn Read,
        written: &mut dyn FnMut(u64, &mut Report),
    ) -> Run<Sent> {
        match self.children(folder)? {
            Ok(before) => self.put_after(&before, folder, object, data, written),
            Err(code) => {
                let end = Err(MtpError::Refused { code });
                Ok(Sent { object: None, end, took: Duration::ZERO, ended: None })
            }
        }
    }

    /// The same when `before`, what was in the folder, is known.
    pub(super) fn put_after(
        &mut self,
        before: &[u32],
        folder: Handle,
        object: &NewObject<'_>,
        data: &mut dyn Read,
        written: &mut dyn FnMut(u64, &mut Report),
    ) -> Run<Sent> {
        let refused = |code, took| {
            let end = Err(MtpError::Refused { code });
            Ok(Sent { object: None, end, took, ended: None })
        };
        // Before the time is taken: the question is the probe's own.
        if let Err(code) = self.asked_place(folder)? {
            return refused(code, Duration::ZERO);
        }
        let start = self.now();
        let given = match self.announce(Some(folder), object, before)? {
            Ok(given) => given,
            Err(code) => return refused(code, self.since(start)),
        };
        let mut end = Ok(());
        if let Some(size) = object.size {
            end = match self.send_data(folder, size, data, written) {
                Ok(answer) => answer.map_err(|code| MtpError::Refused { code }),
                Err(Stopped::Phone(error)) if !self.lost => Err(error),
                Err(stopped) => return Err(stopped),
            };
        }
        let (took, ended) = (self.since(start), Some(self.now()));
        // Whatever it ended with: what is there now must be known, or it could not be deleted.
        let whole_run = self.reading.end();
        self.reading.set_end(whole_run.max(self.now().saturating_add(LAST_LOOK)));
        let adopted =
            self.adopt(given, Placed { name: object.name, parent: folder, folder: object.size.is_none() }, before);
        self.reading.set_end(whole_run);
        let object = adopted?;
        if self.reading.is_over() {
            return Err(MtpError::Cancelled.into());
        }
        Ok(Sent { object, end, took, ended })
    }

    /// `SendObjectInfo` into `folder`, or, for `None`, the one time into the user's. The handle, once the phone's answer
    /// names the place asked for and a new handle; else the part ends, and no bytes are sent.
    fn announce(&mut self, folder: Option<Handle>, object: &NewObject<'_>, before: &[u32]) -> Run<Answer<Handle>> {
        let dataset = object.encode()?;
        self.not_lost()?;
        if !is_plain_name(object.name) {
            return Err(Fenced::Outside.into());
        }
        let parent = match folder {
            None => self.fence.may_start()?,
            Some(folder) => {
                self.fence.may_put_into(folder)?;
                folder
            }
        };
        let params = [self.storage, parent.get()];
        let sent = self.reading.changing().and_then(|turn| {
            turn.write(Op::SendObjectInfo, &params, dataset.len() as u64, &mut dataset.as_slice(), &mut |_| {})
        });
        let answer = match self.settled(sent)? {
            Ok([storage, folder, object, ..]) => [storage, folder, object],
            Err(code) => return Ok(Err(code)),
        };
        match self.fence.reserved(parent, answer, before) {
            Ok(object) => Ok(Ok(object)),
            Err(elsewhere) => {
                self.elsewhere = true;
                self.leave_announced(params, answer)?;
                Err(elsewhere.into())
            }
        }
    }

    /// Says why no bytes follow, and asks a question in their place: a phone that is asked anything else after
    /// `SendObjectInfo` keeps nothing of it and waits for no `SendObject` (the specification, D.2.12).
    fn leave_announced(&mut self, asked: [u32; 2], answer: [u32; 3]) -> Run<()> {
        self.say(
            "the phone puts it elsewhere or gives a handle it gave before, no bytes are sent: \
             the storage as asked, the folder as asked",
            &[Value::Yes(answer[0] == asked[0]), Value::Yes(answer[1] == asked[1])],
        );
        let next = self.question(Op::GetStorageIds, &[], DATASET);
        self.say("the next question is answered", &[Value::Yes(matches!(next, Ok(Ok(_))))]);
        // What else went wrong is said by the part's end; a phone that is lost ends it as such.
        if self.lost { next.map(drop) } else { Ok(()) }
    }

    /// `SendObject`: the bytes of what was just announced into `folder`.
    fn send_data(
        &mut self,
        folder: Handle,
        size: u64,
        data: &mut dyn Read,
        written: &mut dyn FnMut(u64, &mut Report),
    ) -> Run<Answer<()>> {
        let report = &mut *self.desk.report;
        let mut data = Timed { source: data, clock: self.desk.clock, end: self.reading.end() };
        self.fence.may_put_into(folder)?;
        let sent = self.reading.changing().and_then(|turn| {
            turn.write(Op::SendObject, &[], size, &mut data, &mut |bytes| written(bytes, &mut *report))
        });
        Ok(self.settled(sent)?.map(drop))
    }

    /// Takes `object` as made when the phone says of it what was sent; `None` when it is not there, or is another.
    fn adopt(&mut self, object: Handle, sent: Placed<'_>, before: &[u32]) -> Run<Option<Handle>> {
        let Ok(info) = self.info(object)? else { return Ok(None) };
        if self.fence.made(object, sent, &info, before).is_ok() {
            return Ok(Some(object));
        }
        let seen = [
            info.name == sent.name,
            info.parent == sent.parent.get(),
            (info.format == FORMAT_FOLDER) == sent.folder,
            !before.contains(&object.get()),
        ];
        self.say(
            "not taken as the probe's own: its name as sent, its folder as sent, its kind as sent, its handle a new one",
            &seen.map(Value::Yes),
        );
        Ok(None)
    }

    /// Asks the phone about `object` right before an act on it; it must still lie where the probe works.
    fn still_inside(&mut self, object: Handle) -> Run<Answer<ObjectInfo>> {
        let info = self.info(object)?;
        if let Ok(info) = &info {
            self.fence.lies_inside(object, info)?;
        }
        Ok(info)
    }

    /// An act on `object` alone, after the phone was asked about it.
    fn change(&mut self, object: Handle, act: impl FnOnce(&mut Turn<'_>) -> Result<(), MtpError>) -> Run<Answer<()>> {
        if let Err(code) = self.still_inside(object)? {
            return Ok(Err(code));
        }
        self.fence.may_change(object)?;
        let changed = self.reading.changing().and_then(act);
        self.settled(changed)
    }

    pub(super) fn rename(&mut self, object: Handle, folder: Handle, name: &str) -> Run<Changed> {
        if !is_plain_name(name) {
            return Err(Fenced::Outside.into());
        }
        // One too long to say ends the part before anything is asked.
        encode_name(name)?;
        let before = self.children(folder)?.map_err(|code| MtpError::Refused { code })?;
        let start = self.now();
        let answer = self.change(object, |turn| {
            #[expect(clippy::disallowed_methods, reason = "the probe's own object, right after its fence")]
            turn.acted(|turn| acts::set_file_name(turn, object, name))
        })?;
        let took = self.since(start);
        let object = self.found_after(object, answer, (name, folder), &before)?;
        Ok(Changed { answer, object, took })
    }

    pub(super) fn move_into(&mut self, object: Handle, name: &str, folder: Handle) -> Run<Changed> {
        let before = self.children(folder)?.map_err(|code| MtpError::Refused { code })?;
        let storage = self.storage;
        self.fence.may_put_into(folder)?;
        if let Err(code) = self.asked_place(folder)? {
            return Ok(Changed { answer: Err(code), object: Some(object), took: Duration::ZERO });
        }
        let start = self.now();
        let answer = self.change(object, |turn| {
            #[expect(clippy::disallowed_methods, reason = "the probe's own object, right after its fence")]
            turn.acted(|turn| acts::move_object(turn, object, storage, Some(folder)))
        })?;
        let took = self.since(start);
        let object = self.found_after(object, answer, (name, folder), &before)?;
        Ok(Changed { answer, object, took })
    }

    /// The object after a rename or a move: by its handle, else as a new one with the name in the folder.
    fn found_after(
        &mut self,
        object: Handle,
        answer: Answer<()>,
        (name, folder): (&str, Handle),
        before: &[u32],
    ) -> Run<Option<Handle>> {
        if answer.is_err() {
            return Ok(Some(object));
        }
        if self.info(object)?.is_ok_and(|info| info.name == name && info.parent == folder.get()) {
            return Ok(Some(object));
        }
        for child in self.children(folder)?.unwrap_or_default() {
            let Some(child) = Handle::new(child).filter(|child| !before.contains(&child.get())) else { continue };
            let Ok(info) = self.info(child)? else { continue };
            // Only a file is ever renamed or moved.
            let sent = Placed { name, parent: folder, folder: false };
            if self.fence.made(child, sent, &info, before).is_ok() {
                return Ok(Some(child));
            }
        }
        Ok(None)
    }

    pub(super) fn begin_edit(&mut self, object: Handle) -> Run<Answer<()>> {
        self.change(object, |turn| turn.ask(Op::BeginEditObject, &[object.get()]).map(drop))
    }

    pub(super) fn write_part(&mut self, object: Handle, offset: u64, bytes: &[u8]) -> Run<Answer<()>> {
        let length = u32::try_from(bytes.len()).map_err(|_| MtpError::Malformed)?;
        let [low, high] = halves(offset);
        let mut data = bytes;
        self.change(object, |turn| {
            let params = [object.get(), low, high, length];
            turn.write(Op::SendPartialObject, &params, length.into(), &mut data, &mut |_| {}).map(drop)
        })
    }

    pub(super) fn cut(&mut self, object: Handle, size: u64) -> Run<Answer<()>> {
        let [low, high] = halves(size);
        self.change(object, |turn| turn.ask(Op::TruncateObject, &[object.get(), low, high]).map(drop))
    }

    pub(super) fn end_edit(&mut self, object: Handle) -> Run<Answer<()>> {
        self.change(object, |turn| turn.ask(Op::EndEditObject, &[object.get()]).map(drop))
    }

    /// Deletes one object the probe made, a folder only when the phone lists nothing in it; whether it is gone.
    fn delete(&mut self, object: Handle) -> Run<bool> {
        let info = match self.still_inside(object) {
            Ok(Ok(info)) => info,
            Ok(Err(NO_SUCH_OBJECT)) => {
                self.say("a handle of the probe's is not known to the phone any more: taken as deleted", &[]);
                self.fence.deleted(object);
                return Ok(true);
            }
            Ok(Err(code)) => {
                self.say("an object was not looked at before its delete: not deleted", &[Value::Code(code)]);
                return Ok(false);
            }
            Err(Stopped::Fence(_)) => {
                self.say("a handle of the probe's means something elsewhere by now: not deleted", &[]);
                return Ok(false);
            }
            Err(stopped) => return Err(stopped),
        };
        // What it is, is what was sent; the phone's latest answer alone could hide a folder that holds something.
        let says_folder = info.format == FORMAT_FOLDER;
        if says_folder != self.fence.is_folder(object) {
            self.say("what was made as one kind is another by now: not deleted", &[]);
            return Ok(false);
        }
        let mut children = None;
        if says_folder {
            children = match self.children(object) {
                Ok(Ok(children)) => Some(children),
                Err(stopped) if self.lost || stopped != Stopped::Phone(MtpError::Malformed) => return Err(stopped),
                Ok(Err(_)) | Err(_) => {
                    self.say("a folder whose list was refused or broken: not deleted", &[]);
                    return Ok(false);
                }
            };
        }
        match self.fence.may_delete(object, &info, children.as_deref()) {
            Ok(()) => {}
            Err(Fenced::NotEmpty) => {
                let listed = children.unwrap_or_default();
                let deleted = listed.iter().filter(|child| self.fence.has_deleted(**child)).count();
                self.say(
                    "a folder still lists something: entries, of them deleted by the probe",
                    &[Value::count(listed.len()), Value::count(deleted)],
                );
                return Ok(false);
            }
            Err(_) => {
                self.say("a folder of the probe's is another by now: not deleted", &[]);
                return Ok(false);
            }
        }
        let deleted = self.reading.changing().and_then(|turn| {
            #[expect(clippy::disallowed_methods, reason = "the probe's own object, right after its fence")]
            turn.acted(|turn| acts::delete_object(turn, object))
        });
        match self.settled(deleted)? {
            Ok(()) => {
                self.fence.deleted(object);
                Ok(true)
            }
            Err(code) => {
                self.say("a delete was refused", &[Value::Code(code)]);
                Ok(false)
            }
        }
    }

    /// Deletes what the probe made, the latest first; again while that empties a folder that held something.
    fn clean(&mut self) -> Run<()> {
        self.reading.set_end(self.now().saturating_add(CLEANING));
        let (start, mut count) = (self.now(), 0);
        let cleaned = loop {
            let before = count;
            let mut pass = || {
                for object in self.fence.left() {
                    count += usize::from(self.delete(object)?);
                }
                Ok(())
            };
            let passed = pass();
            if passed.is_err() || count == before {
                break passed;
            }
        };
        self.say("deleted what the probe made: how many, time", &[Value::count(count), Value::time(self.since(start))]);
        cleaned
    }
}

/// The date's minutes after `sent`, and how it says its zone.
pub(super) fn date_values(sent: &str, came: &str) -> [Value; 2] {
    [minutes_off(sent, came).map_or(Value::Word("no date"), Value::Minutes), Value::Word(zone(came))]
}

/// The whole run: the phone, its claim, the part and the end.
pub(super) fn write(bus: &dyn UsbBus, asked: &AskedToWrite, sizes: &Sizes, around: &Around<'_>, report: &mut Report) {
    report.say("the writing probe, its part", &[Value::Word(asked.part.name())]);
    let Some(phone) = the_phone(bus, report) else { return };
    if phone.shows == PhoneInterface::Debugging {
        report.say("it shows the debugging interface alone: nothing to claim", &[]);
        return;
    }
    let Some((link, mut events)) = claim(bus, phone.id, &CLAIMS, "the claim: tries, time", around, report) else {
        return;
    };
    let there = || is_there(bus, phone.id, around);
    run(link, events.as_mut(), asked, sizes, around.clock, &there, report);
    report.say("the probe ended", &[]);
}

/// Whether the bus lists the phone, also a second later.
fn is_there(bus: &dyn UsbBus, phone: UsbId, around: &Around<'_>) -> bool {
    (0..ASKED_THERE).all(|_| {
        let listed = bus.phones().iter().any(|listed| listed.id == phone);
        if listed {
            (around.wait)(ASKED_APART);
        }
        listed
    })
}

/// One part in one session and one turn of it; the session is closed however it ends, unless the phone left.
fn run(
    link: Box<dyn UsbLink>,
    events: &mut dyn UsbEvents,
    asked: &AskedToWrite,
    sizes: &Sizes,
    clock: &dyn Fn() -> Duration,
    there: &dyn Fn() -> bool,
    report: &mut Report,
) {
    let limit = limit(asked.part, sizes);
    report.say("the part is stopped after, in seconds", &[Value::Count(limit.as_secs())]);
    // What went wrong in it is said by it.
    let _ = Session::alone(link, |turn| {
        let mut reading = Reading::new(Turn::new(turn), clock, clock().saturating_add(limit));
        in_a_session(&mut reading, events, asked, sizes, there, &mut Desk { clock, report });
        Ok(())
    });
}

fn in_a_session<'a>(
    reading: &mut Reading<'a>,
    events: &mut dyn UsbEvents,
    asked: &AskedToWrite,
    sizes: &Sizes,
    there: &dyn Fn() -> bool,
    desk: &mut Desk<'a>,
) {
    let found = reading.open().and_then(|()| ground(reading, events, asked, writes(asked.part, sizes), desk));
    let ground = match found {
        Ok(Some(ground)) => ground,
        not_found => {
            if let Err(error) = not_found {
                desk.report.say("the run ended early", &[Value::error(error)]);
            }
            desk.report.say("THE PART WAS NOT RUN: nothing was written", &[]);
            // What it gives is said by it.
            let _ = end_session(reading, not_found.err(), desk);
            return;
        }
    };
    let mut turn = FencedTurn {
        reading: &mut *reading,
        fence: Fence::new(ground.storage, ground.folder, &ground.name),
        desk: &mut *desk,
        there,
        storage: ground.storage,
        failure: None,
        lost: false,
        gone: false,
        elsewhere: false,
    };
    if asked.part == Part::Replug {
        let looked = super::parts::replug(&mut turn, &ground);
        say_how_it_ended(&mut turn, looked);
    } else {
        in_its_own_folder(&mut turn, asked.part, sizes, &ground);
    }
    let left = turn.gone.then_some(MtpError::Link(UsbError::Gone));
    let _ = end_session(reading, left, desk);
}

fn say_how_it_ended(turn: &mut FencedTurn<'_, '_>, ended: Run<()>) {
    match ended {
        Ok(()) => {}
        Err(Stopped::Phone(MtpError::Cancelled)) => turn.say("the part's time is over: it was stopped", &[]),
        Err(Stopped::Phone(error)) => turn.say("the part ended early", &[Value::error(error)]),
        Err(Stopped::Fence(fenced)) => {
            let why = match fenced {
                Fenced::NotMade => "not the probe's own",
                Fenced::Outside => "outside its folder",
                Fenced::NotEmpty => "a new folder that is not empty",
                Fenced::Elsewhere => "put elsewhere by the phone",
                Fenced::Changed => "a folder that is another by now",
            };
            turn.say("the fence stopped the part", &[Value::Word(why)]);
        }
    }
}

/// Makes the own folder, plays the part in it and deletes what was made, whatever the part ended with.
fn in_its_own_folder(turn: &mut FencedTurn<'_, '_>, part: Part, sizes: &Sizes, ground: &Ground) {
    let names: Vec<String> = ground.earlier.iter().map(|(_, name)| name.clone()).collect();
    let name = own_name(&names);
    let number = Value::Count(own_number(&name).unwrap_or(0));
    turn.say("the probe's own folder in the folder asked for, its number", &[number]);
    let started = turn.start(ground, &name);
    let own = match started {
        Ok(Ok(own)) => own,
        Ok(Err(code)) => {
            turn.say("the own folder was refused", &[Value::Code(code)]);
            return say_what_is_left(turn, ground, number);
        }
        Err(stopped) => {
            say_how_it_ended(turn, Err(stopped));
            return say_what_is_left(turn, ground, number);
        }
    };
    let played = play(turn, part, sizes, own);
    say_how_it_ended(turn, played);
    if !turn.lost {
        let cleaned = turn.clean();
        say_how_it_ended(turn, cleaned);
    }
    say_what_is_left(turn, ground, number);
}

/// The last word: whether the folder asked for is as it was, by the phone's own list; else what the user deletes.
fn say_what_is_left(turn: &mut FencedTurn<'_, '_>, ground: &Ground, number: Value) {
    let as_before = !turn.lost
        && turn.children(ground.folder).is_ok_and(|children| {
            children.is_ok_and(|children| children.len() == ground.earlier.len()) && turn.fence.left().is_empty()
        });
    if turn.elsewhere {
        turn.say("LOOK ON THE WHOLE PHONE: it put something of this run outside the folder asked for", &[]);
    }
    if as_before && turn.elsewhere {
        turn.say("in the folder asked for nothing of this run is left", &[]);
    } else if as_before {
        turn.say("nothing of this run is left on the phone", &[]);
    } else {
        if turn.lost {
            turn.say("the phone left or did not come back: nothing was deleted after that", &[]);
        }
        turn.say(
            "LOOK ON THE PHONE, in the folder asked for: look into the probe's folder, then delete it by hand; its number",
            &[number],
        );
    }
}

#[cfg(test)]
mod tests;
