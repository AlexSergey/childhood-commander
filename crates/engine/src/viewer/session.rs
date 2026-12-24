//! A file shown: what is known of it, the mailbox its worker takes its work from, and the one way to begin it.

use std::collections::BTreeMap;
use std::fmt;
use std::mem::discriminant;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use commander_content::{FileKind, Finder, TextEncoding, is_named_as_shown};
use commander_core::{
    Address, BrowseStep, ByteSize, CancelToken, CommandError, CopyWhat, EntryKind, EntryRef, FileStamp, HexBody,
    Location, PanelId, TableBody, Text, TextArg, TextBody, Timestamp, TreeBody, VIEWER_COPY_FAILED,
    VIEWER_FAILED_PICTURE, VIEWER_FAILED_UNREADABLE, VIEWER_NOTE_LINK, VIEWER_NOTE_SCALED, ViewerBody, ViewerId,
    ViewerMode, ViewerPlace, ViewerView, WHOLE_TEXT, ZoneId, core_text,
};

use super::browse::{Among, Opened};
use super::channel::Channel;
use super::copy::Wanted;
use super::decodes::Turns;
use super::find::{Finding, Search};
use super::hex::hex_row_end;
use super::lines::{Lines, Numbering, Told};
use super::links::{WayBack, Wish};
use super::pages::Paged;
use super::picture::{Decoded, Decoding};
use super::quick::Quick;
use super::quick_look;
use super::reader::ShownBytes;
use super::table::Tabled;
use super::text::{Marker, Numbers, Rows, TextShown, is_text};
use super::tree::Treed;
use super::wakes::Wakes;
use super::whole::WholeText;
use super::{info, worker};
use crate::engine::Inner;
use crate::panels::Panel;
use crate::state::State;

/// The name of the thread of a session.
const THREAD_NAME: &str = "commander-viewer";

/// How many threads of the viewer may be held by disks that do not answer: those of closed sessions, of files the quick
/// view's cursor left, and those a step left behind. From then on a file that is opened waits for one of them. The
/// shell's threads of the view channel follow it.
pub const HUNG_VIEWERS: usize = 4;

/// The largest file read from a phone, whole.
pub(crate) const PHONE_LIMIT: u64 = 64 * 1024 * 1024;

/// The files shown now, and those that were and whose threads still run.
#[derive(Debug, Default)]
pub(crate) struct Viewers {
    /// The one over both panels.
    full: Option<Session>,
    /// The one over the panel that is not active.
    pub(super) quick: Option<Quick>,
    /// The closed sessions whose threads are not all back, and the threads a step left to their read or their decoder.
    away: usize,
    /// How many pictures are decoded or made at once, by whatever session.
    turns: Turns,
    /// Whether an address is being opened: one at a time.
    pub(super) is_opening: bool,
    /// The Quick Look panel of macOS.
    pub(super) panel: quick_look::Panel,
}

/// The files shown one after the other: the last one's view, the file, what it gives out, the tokens of its end and of
/// its work, and the mailbox of its worker.
#[derive(Debug)]
pub(crate) struct Session {
    /// Whether it is the quick view's: no link is followed, and what is far away is not fetched.
    pub(super) quick: bool,
    place: Place,
    /// Of its worker's wait for a place.
    wakes: Wakes,
    /// Its notes are the file's; the body's are in `file.body_notes`.
    pub(super) view: ViewerView,
    pub(super) file: Shown,
    /// The row it was opened from; `None` when it was from none.
    pub(super) opened: Option<Opened>,
    /// The way gone last: the one after it is loaded ahead.
    way: BrowseStep,
    /// The number of the newest request for a place, but for a search that is not answered.
    asked: u32,
    /// The same but for those that only fill the view.
    moved: u32,
    /// The number of the last `GoTo` or `Find` whose place was shown: the rows say it.
    pub(super) gone: u32,
    /// How many looks found a file to read: the rows say it.
    read: u32,
    /// The place gone to or found, until its rows are told or another place is asked for.
    going: Option<Going>,
    /// The number its thread was started with; the file shown has a newer one after each step.
    started: ViewerId,
    /// Whether its thread has a permit to decode the picture shown: nothing stops it until it is done.
    is_decoding: bool,
    turns: Turns,
    /// Of the picture that is read to be decoded and then waits for its turn, of the thumbnail that waits for its own,
    /// or of the rows that are read: cancelled with the work, by another mode and by another place, so that their bytes
    /// go at once. The read and the sort of a table have it too, and the read of a tree: another place needs the same
    /// one, so it leaves them, and another sort ends them.
    turn: CancelToken,
    /// The count of the lines of the text shown, by a thread of its own.
    pub(super) lines: Lines,
    /// The search in the text shown.
    pub(super) search: Search,
    /// Its thread, one of its own.
    pub(super) finding: Finding,
    /// What is to be copied, until the worker takes it; it goes with the file it was asked of.
    pub(super) copying: Option<Wanted>,
    /// The file a link names, until the worker found it or another thing is asked for.
    pub(super) following: Option<Wish>,
    /// How many clicks in a page were handed over: the number of the last one.
    clicks: u64,
    /// The number of the click that counts, until the worker does it: a newer one takes its place, and whatever else the
    /// user does later leaves none.
    pub(super) clicked: Option<u64>,
    /// The files whose links led here.
    pub(super) way_back: WayBack,
    /// What the window may ask for by address; `None` for a file that gives nothing.
    channel: Option<Channel>,
    /// Whether its threads are back, though it is shown: none could start.
    back: bool,
    /// Its end.
    cancel: CancelToken,
    /// The work its worker took last, a new token each: `Reload` and the end of the session cancel it, and what it
    /// finds afterwards is no answer any more.
    work: CancelToken,
    pub(super) mailbox: Mailbox,
}

/// A file as it was left for another one: what is kept of it is where it is and how it was shown, and none of its bytes.
#[derive(Debug)]
pub(super) struct Left {
    /// `ViewerView::origin`.
    origin: ViewerId,
    name: String,
    modes: Vec<ViewerMode>,
    mode: ViewerMode,
    file: Shown,
    opened: Option<Opened>,
}

impl Left {
    pub(super) fn zone(&self) -> ZoneId {
        self.file.at.zone
    }
}

/// A place that the text moves to.
#[derive(Clone, Copy, Debug)]
struct Going {
    /// The number of its request.
    asked: u32,
    at: ViewerPlace,
}

/// What is known of the whole text of the file.
#[derive(Clone, Debug)]
enum Whole {
    /// Not read, or not yet.
    NotKept,
    Kept(Arc<WholeText>),
    /// It could not be read: it is not tried again.
    Refused,
}

/// What is shown: where it is and the stamp it was looked at with.
#[derive(Clone)]
pub(crate) struct Shown {
    pub(super) at: Location,
    /// `None` until it is looked at.
    pub(super) stamp: Option<FileStamp>,
    /// `None` until its first bytes are read.
    pub(super) kind: Option<FileKind>,
    /// The width and the height a picture's header says, or macOS once it decoded it.
    pub(super) size: Option<(u32, u32)>,
    /// How far macOS is with a picture the window does not draw as it is.
    pub(super) decoding: Decoding,
    /// Whether macOS was asked to the end about a file the viewer does not draw. Its thumbnail, when it made one, is
    /// what the channel gives: the two are kept, or let go, together.
    pub(super) is_previewed: bool,
    /// How it is read as text by what its first bytes tell; `None` until they are read.
    pub(super) text: Option<TextShown>,
    /// The language it is written in, by its name or its first line.
    pub(super) language: Option<&'static str>,
    /// Its whole text, for the colours of that language.
    whole: Whole,
    /// The encoding the user chose instead. Like the place it outlives the mode and a `Reload`, not the file.
    encoding: Option<TextEncoding>,
    /// The place of its rows and how many rows before it were wished for. It outlives the mode and a `Reload`: text and
    /// bytes are shown about the same one.
    pub(super) place: (ViewerPlace, u32),
    /// The file as a table; the place of its rows is its own.
    pub(super) tabled: Tabled,
    /// The file as a tree; the place of its rows is its own too.
    pub(super) treed: Treed,
    /// The file as a document or as a page; the channel gives what it shows for as long as it is kept.
    pub(super) paged: Paged,
    /// The mode of its kind that could not show it.
    refused: Option<Refused>,
    /// Whether the rows about the place are asked for and not told yet.
    pub(super) awaits_rows: bool,
    /// The line to go to once it is counted, and how many rows before it were wished for.
    line: Option<(u64, u32)>,
    /// What the numbers of the rows shown follow from.
    pub(super) numbers: Numbers,
    count: CountWanted,
    /// What the user must know of a body, by its mode: said while that mode is shown.
    pub(super) body_notes: Vec<(ViewerMode, Text)>,
    /// A phone's file, whole.
    pub(super) held: Option<Arc<Vec<u8>>>,
    /// What every mode shows once a look found nothing to read: the info of a folder, or why it failed.
    pub(super) unread: Option<ViewerBody>,
    /// The panel's row it was opened from: all that is said of a phone's file.
    pub(super) row: Option<Row>,
    /// The name of the link that was opened, once it was followed: `at` is what it led to.
    pub(super) link: Option<String>,
    /// Whether the user's Open was answered: only until then a link is followed.
    pub(super) looked: bool,
    /// The folder, resolved, of the document whose link led to it: the file is to be below it at each look.
    pub(super) root: Option<PathBuf>,
}

/// Prints no byte of the file.
impl fmt::Debug for Shown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shown")
            .field("at", &self.at)
            .field("stamp", &self.stamp)
            .field("kind", &self.kind)
            .field("size", &self.size)
            .field("decoding", &self.decoding)
            .field("is_previewed", &self.is_previewed)
            .field("text", &self.text)
            .field("language", &self.language)
            .field("whole", &self.whole)
            .field("place", &self.place)
            .field("tabled", &self.tabled)
            .field("treed", &self.treed)
            .field("paged", &self.paged)
            .field("refused", &self.refused)
            .field("encoding", &self.encoding)
            .field("awaits_rows", &self.awaits_rows)
            .field("line", &self.line)
            .field("is_numbered", &self.numbers.is_known())
            .field("count", &self.count)
            .field("body_notes", &self.body_notes)
            .field("held", &self.held.as_ref().map(|bytes| bytes.len()))
            .field("unread", &self.unread)
            .field("row", &self.row)
            .field("link", &self.link)
            .field("looked", &self.looked)
            .field("root", &self.root)
            .finish()
    }
}

impl Shown {
    /// Nothing is known yet but where it is, `at`.
    pub(super) fn new(at: Location) -> Self {
        Self {
            at,
            stamp: None,
            kind: None,
            size: None,
            decoding: Decoding::None,
            is_previewed: false,
            text: None,
            language: None,
            whole: Whole::NotKept,
            place: (ViewerPlace::Start, 0),
            tabled: Tabled::default(),
            treed: Treed::default(),
            paged: Paged::default(),
            refused: None,
            encoding: None,
            awaits_rows: false,
            line: None,
            numbers: Numbers::default(),
            count: CountWanted::No,
            body_notes: Vec::new(),
            held: None,
            unread: None,
            row: None,
            link: None,
            looked: false,
            root: None,
        }
    }

    /// Forgets what a look and the reads after it found.
    fn forget(&mut self) {
        self.stamp = None;
        self.kind = None;
        self.size = None;
        self.decoding = Decoding::None;
        self.is_previewed = false;
        self.text = None;
        self.language = None;
        self.whole = Whole::NotKept;
        self.numbers.forget();
        self.body_notes.clear();
        self.held = None;
        self.unread = None;
        self.tabled.forget();
        self.treed.forget();
        self.paged = Paged::default();
        self.offer_refused();
    }

    /// `mode` cannot show it, so the text is shown in its place, which nobody chose, unless the mode `is_left` already.
    pub(super) fn refuse(&mut self, mode: ViewerMode, is_left: bool) {
        self.refused = Some(Refused { mode, holds: true, is_left });
    }

    /// The picture is not drawn, for the reason given: its text is shown in its place, and says so.
    pub(super) fn tell_not_drawn(&mut self, refusal: Option<&Text>) {
        let Some(refusal) = refusal.filter(|_| !self.is_not_drawn()) else { return };
        self.body_notes.push((ViewerMode::Text, refusal.clone()));
        self.refuse(ViewerMode::Image, false);
    }

    fn is_not_drawn(&self) -> bool {
        self.refused.is_some_and(|refused| refused.mode == ViewerMode::Image && refused.holds)
    }

    /// What is read next may be shown in the mode that could not show it: why it could not is said no more.
    fn offer_refused(&mut self) {
        if let Some(refused) = self.refused.as_mut().filter(|refused| refused.holds) {
            refused.holds = false;
            self.body_notes.retain(|(mode, _)| *mode != ViewerMode::Text);
        }
    }

    /// The mode of its kind that shows more than its text, unless it could not show it.
    fn own_mode(&self) -> Option<ViewerMode> {
        let mode = match self.kind? {
            FileKind::Csv | FileKind::Tsv => ViewerMode::Table,
            FileKind::Json | FileKind::Xml => ViewerMode::Tree,
            FileKind::Markdown => ViewerMode::Markdown,
            // A page is shown by its address, and a name that is not UTF-8 has none.
            FileKind::Html if self.below()?.1.to_str().is_some() => ViewerMode::Html,
            _ => return None,
        };
        self.refused.is_none_or(|refused| refused.mode != mode || !refused.holds).then_some(mode)
    }

    /// The folder its links and its pictures are looked for in, and the file below it: its own folder, or the one that
    /// a link of a document was followed in.
    pub(super) fn below(&self) -> Option<(&Path, &Path)> {
        let path = self.at.path.as_path();
        let root = self.root.as_deref().or_else(|| path.parent())?;
        Some((root, path.strip_prefix(root).ok()?))
    }

    /// Whether its name, or that of the link that led to it, is of what the viewer shows itself: macOS draws a file by
    /// its name, so it is not asked to draw this one, whatever its bytes say.
    pub(super) fn is_named_as_shown(&self) -> bool {
        is_named_as_shown(&worker::name_of(&self.at.path)) || self.link.as_deref().is_some_and(is_named_as_shown)
    }

    /// How it is read as text: by the encoding chosen, else by the one its first bytes tell.
    pub(super) fn reads_as(&self) -> Option<TextShown> {
        self.text.map(|text| self.encoding.map_or(text, TextShown::chosen))
    }

    /// What the user must know before the file is read: that a link led to it.
    pub(super) fn first_notes(&self) -> Vec<Text> {
        let note = |name: &String| core_text(VIEWER_NOTE_LINK).with("name", TextArg::Text(name.clone()));
        self.link.iter().map(note).collect()
    }
}

/// A mode of the file's kind that could not show it.
#[derive(Clone, Copy, Debug)]
struct Refused {
    mode: ViewerMode,
    /// Whether that holds: not once the file is read anew, or in another encoding.
    holds: bool,
    /// Whether the user went on from the text shown in its place: then the mode is offered again and not gone to.
    is_left: bool,
}

/// What the panel's row says of an entry.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Row {
    pub(super) kind: EntryKind,
    pub(super) size: Option<ByteSize>,
    pub(super) modified: Option<Timestamp>,
}

/// Whether the worker of a session may read: no more than `HUNG_VIEWERS` threads are held besides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// As many were held when the session began, and none is back since: its worker waits before its first work.
    Awaited,
    Taken,
}

/// What the worker of a session begun works with.
#[derive(Debug)]
pub(crate) struct Start {
    /// The number the session had when its thread was started.
    pub(super) started: ViewerId,
    pub(super) mailbox: Mailbox,
    /// Of its wait for a held thread; closed when the session ends.
    pub(super) wakes: Wakes,
}

impl Viewers {
    /// What the UI draws, the file's notes and then those of the body shown; `None` when nothing is shown.
    pub(crate) fn view(&self) -> Option<ViewerView> {
        self.full.as_ref().map(Session::shown_view)
    }

    pub(crate) fn is_quick_on(&self) -> bool {
        self.quick.is_some()
    }

    /// What the UI draws over the panel that is not active; `None` while the quick view is off.
    pub(crate) fn quick_view(&self) -> Option<ViewerView> {
        self.quick.as_ref().map(Quick::view)
    }

    /// The zone of the file shown.
    pub(super) fn zone(&self) -> Option<ZoneId> {
        self.full.as_ref().map(Session::zone)
    }

    /// Shows `session` in place of the one before, which ends.
    pub(super) fn show(&mut self, session: Session) {
        self.close();
        self.full = Some(session);
    }

    /// Ends the session shown and takes it out; whether there was one. It is away until its threads are back.
    pub(super) fn close(&mut self) -> bool {
        let Some(session) = self.full.take() else { return false };
        self.leave(session);
        true
    }

    /// Ends `session`, taken from its place: it is away until its threads are back.
    pub(super) fn leave(&mut self, mut session: Session) {
        session.end();
        if !session.back {
            self.away += 1;
        }
    }

    /// Whether so many threads are held that a file opened waits for one of them.
    pub(super) fn are_too_many_held(&self) -> bool {
        self.away >= HUNG_VIEWERS
    }

    /// Shows the row `entry` of the same panel in place of the picture shown, in the same session: its thread takes the
    /// new work, and the picture loaded ahead keeps its address. A thread at work may be in a read that hangs or in a
    /// decoder: it is left there, away until it is back, and another one is to start. One in a read is left only while
    /// fewer than `HUNG_VIEWERS` are away; from then on the step waits for it, and is never refused. One that decodes
    /// always is: at most `DECODES` do.
    pub(super) fn go_to(
        &mut self,
        viewer: ViewerId,
        way: BrowseStep,
        entry: EntryRef,
        row: Row,
        opened: Opened,
    ) -> Option<Start> {
        self.leave_what_hangs(viewer);
        let session = self.full.as_mut()?;
        session.turn_to(viewer, way, entry, row, opened);
        session.ask_anew()
    }

    /// Shows the file whose link led here in the same session, as `go_to` does the next picture, and read anew.
    pub(super) fn go_back(&mut self, viewer: ViewerId) -> Option<Start> {
        let left = self.full.as_mut()?.way_back.pop()?;
        self.leave_what_hangs(viewer);
        let session = self.full.as_mut()?;
        session.channel = None;
        session.show_file(viewer, left);
        session.ask_anew()
    }

    /// Stops the work of the session shown, and leaves a thread of it that may hang: see `go_to`. The one after it is
    /// started as `viewer`.
    fn leave_what_hangs(&mut self, viewer: ViewerId) {
        let Some(session) = self.full.as_mut() else { return };
        session.stop_work();
        let may_leave = session.is_decoding || (self.away < HUNG_VIEWERS && session.mailbox.is_at_work());
        if may_leave && !session.back {
            session.is_decoding = false;
            session.mailbox.close();
            session.mailbox = Mailbox::default();
            session.end_find();
            session.finding.close();
            session.finding = Finding::default();
            session.lines.close();
            session.lines = Lines::default();
            session.started = viewer;
            session.back = true;
            self.away += 1;
        }
    }

    /// The threads of the session started as `viewer` are back: one fewer is away, or the session shown has none.
    pub(super) fn threads_back(&mut self, viewer: ViewerId) {
        let quick = self.quick.as_mut().and_then(Quick::session_mut);
        if let Some(session) = self.full.iter_mut().chain(quick).find(|session| session.started == viewer) {
            session.back = true;
            return;
        }
        self.away = self.away.saturating_sub(1);
        if let Some(quick) = &self.quick {
            quick.thread_back();
        }
        if let Some(session) = self.full.as_ref().filter(|session| session.is_waiting()) {
            session.wakes.wake();
        }
    }

    /// Whether a thumbnail waits, or waited, for its turn.
    #[cfg(test)]
    pub(super) fn has_kept_a_thumbnail_waiting(&self) -> bool {
        self.turns.thumbnails.has_kept_waiting()
    }

    /// How many threads of closed sessions, or left by a step, are not back.
    #[cfg(test)]
    pub(super) fn away(&self) -> usize {
        self.away
    }

    /// Ends the session shown, its view left as it is: its reads stop and its worker goes.
    pub(crate) fn end(&mut self) {
        if let Some(session) = &mut self.full {
            session.end();
        }
    }

    /// The sessions shown, while they have not ended: the full viewer's and the quick view's.
    fn shown(&self) -> impl Iterator<Item = &Session> {
        let quick = self.quick.as_ref().and_then(Quick::session);
        self.full.iter().chain(quick).filter(|session| !session.cancel.is_cancelled())
    }

    fn shown_mut(&mut self) -> impl Iterator<Item = &mut Session> {
        let quick = self.quick.as_mut().and_then(Quick::session_mut);
        self.full.iter_mut().chain(quick).filter(|session| !session.cancel.is_cancelled())
    }

    /// The address of each page shown.
    pub(super) fn pages(&self) -> impl Iterator<Item = &str> {
        self.shown().filter_map(|session| match &session.view.body {
            ViewerBody::Html { address } => Some(address.as_str()),
            _ => None,
        })
    }

    /// Whether `viewer` is what the quick view shows, a file or none.
    pub(super) fn is_quick(&self, viewer: ViewerId) -> bool {
        self.quick.as_ref().is_some_and(|quick| quick.viewer() == viewer)
    }

    /// The channel whose token is `token` and the zone of its files, while its session is shown and has not ended.
    pub(super) fn channel(&self, token: &str) -> Option<(&Channel, ZoneId)> {
        self.shown().find_map(|session| {
            let channel = session.channel.as_ref().filter(|channel| channel.is_of(token))?;
            Some((channel, session.zone()))
        })
    }

    /// Whether a file is shown under `token`, and its session has not ended.
    pub(crate) fn is_token_alive(&self, token: &str) -> bool {
        self.channel(token).is_some()
    }

    /// The channel of the session shown, ended or not.
    #[cfg(test)]
    pub(super) fn shown_channel(&self) -> Option<&Channel> {
        self.full.as_ref()?.channel.as_ref()
    }

    /// The full viewer's session, while it has not ended.
    pub(super) fn open(&mut self) -> Option<&mut Session> {
        self.full.as_mut().filter(|session| !session.cancel.is_cancelled())
    }

    /// The whole text of the file `viewer` shows, when it is kept.
    pub(crate) fn text_of(&mut self, viewer: ViewerId) -> Option<Arc<str>> {
        self.current(viewer)?.whole_text()
    }

    /// The session that shows the file `viewer`: a request with the number of the one before is for none.
    pub(super) fn current(&mut self, viewer: ViewerId) -> Option<&mut Session> {
        self.shown_mut().find(|session| session.view.viewer == viewer)
    }

    /// The session whose thread was started as `started`, whatever file it shows by now: only then is an answer its
    /// own.
    pub(super) fn worked_by(&mut self, started: ViewerId) -> Option<&mut Session> {
        self.shown_mut().find(|session| session.started == started)
    }
}

impl Session {
    /// What the UI draws: its view, the file's notes and then those of the body shown.
    pub(super) fn shown_view(&self) -> ViewerView {
        let mut view = self.view.clone();
        let of_body = self.file.body_notes.iter().filter(|(mode, _)| *mode == view.mode);
        view.notes.extend(of_body.map(|(_, note)| note.clone()));
        view.can_go_back = self.can_go_back();
        view
    }

    /// The zone of the file.
    pub(super) fn zone(&self) -> ZoneId {
        self.file.at.zone
    }

    /// Its reads stop and its worker goes; its view is left as it is.
    fn end(&mut self) {
        self.cancel.cancel();
        self.wakes.close();
        self.stop_work();
        self.mailbox.close();
        self.stop_find();
        self.finding.close();
        self.lines.close();
        if let Some(channel) = &self.channel {
            channel.stop();
        }
    }

    /// Shows the row `entry` from now on: nothing of the file before stays, but the picture loaded ahead when it is
    /// this one.
    fn turn_to(&mut self, viewer: ViewerId, way: BrowseStep, entry: EntryRef, row: Row, opened: Opened) {
        if !self.channel.as_mut().is_some_and(|channel| channel.goes_to(opened.path())) {
            self.channel = None;
        }
        let file = Shown { row: Some(row), ..Shown::new(entry.location) };
        // As it will most likely be: the tabs do not come and go with each step.
        let modes = vec![ViewerMode::Image, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info];
        let opened = Some(opened);
        self.way_back = WayBack::default();
        self.show_file(viewer, Left { origin: viewer, name: entry.name, modes, mode: ViewerMode::Image, file, opened });
        self.way = way;
    }

    /// Shows the file `at`, which a link of the document leads to, from now on: it is below `root`, and `row` is what a
    /// phone says of it. The document is left on the way back, and nothing is given out any more. What to `spawn` when
    /// no worker takes the work.
    pub(super) fn follow_to(
        &mut self,
        viewer: ViewerId,
        at: Location,
        root: PathBuf,
        row: Option<Row>,
    ) -> Option<Start> {
        self.stop_work();
        self.channel = None;
        let mut file = self.file.clone();
        file.forget();
        file.awaits_rows = false;
        file.count = file.count.min(CountWanted::Yes);
        self.way_back.push(Left {
            origin: self.view.origin,
            name: self.view.name.clone(),
            modes: self.view.modes.clone(),
            mode: self.view.mode,
            file,
            opened: self.opened.take(),
        });
        let name = worker::name_of(&at.path);
        // Every link on its path was followed: one that is there later is another item.
        let file = Shown { looked: true, root: Some(root), row, ..Shown::new(at) };
        let modes = vec![ViewerMode::Info];
        self.show_file(viewer, Left { origin: viewer, name, modes, mode: ViewerMode::Info, file, opened: None });
        self.ask_anew()
    }

    /// Whether a link led here.
    pub(super) fn can_go_back(&self) -> bool {
        !self.way_back.is_empty()
    }

    /// Has the worker look for the file `path` that a link of the document names, in place of the one looked for.
    pub(super) fn look_for(&mut self, path: PathBuf) {
        self.following = self.file.paged.root().map(|root| Wish { root: root.to_path_buf(), path });
        if self.following.is_some() {
            self.mailbox.put(Work::Follow);
        }
    }

    /// Where the link `number` of the page shown leads.
    pub(super) fn page_link(&self, number: usize) -> Option<&str> {
        self.channel.as_ref()?.link(number)
    }

    /// Hands a click in the page, which means `address`, to the worker, in place of the one that waits and of the file
    /// looked for.
    pub(super) fn click(&mut self, address: Address) {
        self.following = None;
        self.clicks += 1;
        self.clicked = Some(self.clicks);
        self.mailbox.put(Work::Click { number: self.clicks, address });
    }

    /// Whether the click `number`, which its worker took, is the one that counts; it is done with then.
    pub(super) fn take_click(&mut self, number: u64) -> bool {
        self.clicked.take_if(|clicked| *clicked == number).is_some()
    }

    /// Shows another file from now on, as `file` says: nothing of the one before stays.
    fn show_file(&mut self, viewer: ViewerId, file: Left) {
        self.view.viewer = viewer;
        self.view.origin = file.origin;
        self.view.name = file.name;
        self.view.modes = file.modes;
        self.view.mode = file.mode;
        self.end_find();
        // Who asks about another file counts anew.
        (self.asked, self.moved, self.gone) = (0, 0, 0);
        self.end_wish();
        self.copying = None;
        self.following = None;
        self.clicked = None;
        self.view.said = None;
        self.lines.stop();
        self.file = file.file;
        self.opened = file.opened;
    }

    /// The pictures of `panel` with the place of this one; `None` when it is none, or was opened elsewhere.
    pub(super) fn among<'a>(&self, panel: &'a Panel) -> Option<Among<'a>> {
        self.opened.as_ref()?.among(panel)
    }

    /// Keeps the place it has in `panel` now; whether that is another one, or marked otherwise.
    pub(super) fn find_place(&mut self, panel: &Panel) -> bool {
        let place = self.opened.as_mut().and_then(|opened| {
            if let Some(kind) = self.file.kind {
                opened.found(kind);
            }
            opened.keep_place(panel)
        });
        std::mem::replace(&mut self.view.browse, place) != place
    }

    /// The path of the picture after it on the way gone last, while it is shown drawn: only a file of its own zone.
    pub(super) fn ahead(&self, panel: &Panel, around: bool) -> Option<PathBuf> {
        if !matches!(self.view.body, ViewerBody::Image { .. }) || panel.location().zone != self.file.at.zone {
            return None;
        }
        let (row, path) = self.among(panel)?.neighbour(self.way, around)?;
        (row.kind == EntryKind::File).then(|| path.clone())
    }

    /// Gives out the picture `ahead`, the file `path`, beside the one shown; whether its address is told by now.
    pub(super) fn give_next(&mut self, path: PathBuf, ahead: Channel) -> bool {
        let is_given = self.channel.as_mut().is_some_and(|channel| channel.give_next(path, ahead));
        let is_told = is_given && self.view.mode == ViewerMode::Image;
        if is_told && let Some(body) = self.at_hand() {
            self.view.body = body;
        }
        is_told
    }

    /// The token of the read and the wait before macOS is asked for a picture, and who gives the permits.
    pub(super) fn begin_turn(&mut self) -> (CancelToken, Turns) {
        (self.new_turn(), self.turns.clone())
    }

    /// A look found the file, to be read as `stamp` says: what was found in the one that was there before is not of it.
    /// Nor is what waits to be copied.
    pub(super) fn found(&mut self, stamp: FileStamp) {
        if self.copying.is_some() {
            self.view.said = Some(core_text(VIEWER_COPY_FAILED));
        }
        self.forget();
        self.file.stamp = Some(stamp);
        self.read = self.read.wrapping_add(1);
    }

    /// Forgets what is known of the file, the count of its lines too.
    pub(super) fn forget(&mut self) {
        self.forget_found();
        self.copying = None;
        self.lines.stop();
        self.forget_page();
        self.file.forget();
    }

    /// The read of the rows that are waited for: those about a line that is counted by now, else those about the place;
    /// `None` when none are.
    pub(super) fn begin_rows(&mut self) -> Option<RowsAsked> {
        // Only once its first bytes were read, those of a file that changed anew.
        let text = self.file.reads_as()?;
        let kind = match self.view.mode {
            ViewerMode::Text => RowsKind::Text(text),
            ViewerMode::Hex => RowsKind::Hex,
            _ => return None,
        };
        let line = self.file.line.filter(|(line, _)| self.lines.has(*line));
        let line = line.map(|(line, before)| (ViewerPlace::Line { line }, before));
        let (at, before) = line.or_else(|| self.file.awaits_rows.then_some(self.file.place))?;
        let turn = self.new_turn();
        let marker = self.marker(&turn);
        Some(RowsAsked { turn, kind, at, before, lines: self.lines.clone(), marker, whole: self.kept() })
    }

    /// The whole text, once it is kept.
    fn kept(&self) -> Option<Arc<WholeText>> {
        match &self.file.whole {
            Whole::Kept(whole) => Some(Arc::clone(whole)),
            Whole::NotKept | Whole::Refused => None,
        }
    }

    pub(super) fn whole_text(&self) -> Option<Arc<str>> {
        self.kept().map(|whole| whole.text())
    }

    /// The encoding the whole text is to be kept in: once the rows of a text of a language are told, none are waited
    /// for, and it is small enough.
    pub(super) fn is_to_be_kept(&self) -> Option<TextEncoding> {
        let ViewerBody::Text(body) = &self.view.body else { return None };
        let is_wanted = self.view.mode == ViewerMode::Text
            && matches!(self.file.whole, Whole::NotKept)
            && self.file.language.is_some()
            && !self.file.awaits_rows
            && body.size <= WHOLE_TEXT;
        let text = self.file.reads_as().filter(|_| is_wanted)?;
        Some(text.encoding())
    }

    /// Where the rows shown start and end; none while no text is shown.
    pub(super) fn row_spans(&self) -> Vec<(u64, u64)> {
        let ViewerBody::Text(body) = &self.view.body else { return Vec::new() };
        body.rows.iter().map(|row| (row.offset, row.end)).collect()
    }

    /// Keeps the text read in `encoding`, `None` when it could not be read, and tells it on the rows shown, whose spans
    /// are `spans` and whose places in the text are `starts`. Whether there is something new to say.
    pub(super) fn keep_whole(
        &mut self,
        encoding: TextEncoding,
        whole: Option<Arc<WholeText>>,
        spans: &[(u64, u64)],
        starts: &[u32],
    ) -> bool {
        if self.file.reads_as().is_none_or(|text| text.encoding() != encoding) {
            return false;
        }
        let Some(whole) = whole else {
            self.file.whole = Whole::Refused;
            return false;
        };
        self.file.whole = Whole::Kept(whole);
        let is_same = self.row_spans() == spans;
        let ViewerBody::Text(body) = &mut self.view.body else { return false };
        if is_same {
            body.whole = true;
            for (row, start) in body.rows.iter_mut().zip(starts) {
                row.start = Some(*start);
            }
        }
        is_same
    }

    /// What the worker does once the count of the lines went on. What it found is said here already, and told with
    /// that.
    pub(super) fn after_count(&mut self) -> Counted {
        if self.lines.has_changed() {
            if self.file.count != CountWanted::Again {
                self.file.count = CountWanted::Again;
                return Counted::LookAgain;
            }
            self.lines.give_up();
        }
        if !self.lines.has_run() {
            return Counted::Nothing;
        }
        let is_text = self.view.mode == ViewerMode::Text;
        let has_line = self.file.line.is_some_and(|(line, _)| self.lines.has(line));
        let is_to_read = is_text && (self.file.awaits_rows || has_line);
        let rows = if is_text && !is_to_read { self.rows_to_number() } else { None };
        // Rows that were read since have told it.
        let (has_said, numbering) = self.say_lines(rows);
        if is_to_read {
            return Counted::Rows;
        }
        match (numbering, rows) {
            (Numbering::First, _) => {
                self.tell_numbers(1);
                Counted::Facts
            }
            (Numbering::ToRead, Some((from, _))) => {
                Counted::Numbers { turn: self.new_turn(), from, lines: self.lines.clone(), has_said }
            }
            _ if has_said => Counted::Facts,
            _ => Counted::Nothing,
        }
    }

    /// Where the rows shown start and end, while they have no numbers.
    fn rows_to_number(&self) -> Option<(u64, u64)> {
        let ViewerBody::Text(body) = &self.view.body else { return None };
        let ends = body.rows.first().zip(body.rows.last()).map(|(first, last)| (first.offset, last.end));
        ends.filter(|_| !self.file.numbers.is_known())
    }

    /// The rows shown have their numbers, `first` being that of the line of the first one; whether that is something
    /// new to see.
    pub(super) fn tell_numbers(&mut self, first: u64) -> bool {
        let ViewerBody::Text(body) = &mut self.view.body else { return false };
        self.file.numbers.tell(body, first)
    }

    /// Says what is counted by now; whether that is something new, and what is known of the number of `rows`.
    fn say_lines(&mut self, rows: Option<(u64, u64)>) -> (bool, Numbering) {
        let Told { endings, count, numbering } = self.lines.told(rows);
        let before = self.view.facts.clone();
        info::set_lines(&mut self.view.facts, endings, count);
        if let (ViewerBody::Text(body), Some(endings)) = (&mut self.view.body, endings) {
            body.endings = endings;
        }
        (self.view.facts != before, numbering)
    }

    /// The encoding its lines are to be counted in, once its text was shown and they are not.
    pub(super) fn is_to_be_counted(&self) -> Option<TextEncoding> {
        let text = self.file.reads_as().filter(|_| self.file.count != CountWanted::No && !self.lines.has_run())?;
        Some(text.encoding())
    }

    /// Counts the lines of `bytes`; what to start the thread with when none is there to take it.
    pub(super) fn begin_count(&self, bytes: &ShownBytes, encoding: TextEncoding) -> Option<Lines> {
        self.lines.begin(bytes, encoding).then(|| self.lines.clone())
    }

    /// Reads the text in `encoding`, or in the one its first bytes tell, about the same place; whether that is another
    /// one. The rows shown stay until the new ones are read.
    pub(super) fn set_encoding(&mut self, encoding: Option<TextEncoding>) -> bool {
        let before = self.file.reads_as();
        self.file.encoding = encoding;
        self.following = None;
        let Some(text) = self.file.reads_as().filter(|text| Some(*text) != before) else { return false };
        self.file.whole = Whole::NotKept;
        self.end_find();
        self.end_wish();
        self.lines.stop();
        self.file.numbers.forget();
        self.file.count = self.file.count.min(CountWanted::Yes);
        info::forget_text(&mut self.view.facts);
        info::set_encoding(&mut self.view.facts, &text);
        self.file.tabled.forget();
        self.file.treed.forget();
        self.forget_page();
        // A drawing is refused by the encoding it names itself.
        if self.file.refused.is_some_and(|refused| refused.holds && refused.mode != ViewerMode::Image) {
            // It was chosen in the text: that stays.
            self.leave_refused();
            self.file.offer_refused();
            self.offer_modes();
        }
        if self.view.mode == ViewerMode::Text {
            self.stop_turn();
            self.ask_rows();
        } else if has_own_places(self.view.mode) || is_of_page(self.view.mode) {
            self.stop_turn();
            // What was to be copied is of the table, the tree or the document before.
            if self.copying.take().is_some() {
                self.view.said = Some(core_text(VIEWER_COPY_FAILED));
            }
            self.view.body = ViewerBody::Opening;
            if is_of_rows(self.view.mode) {
                self.ask_rows();
            } else {
                self.mailbox.put(Work::Show);
            }
        } else {
            self.mailbox.put(Work::Count);
        }
        true
    }

    /// What its worker is started with.
    pub(super) fn start(&self) -> Start {
        Start { started: self.started, mailbox: self.mailbox.clone(), wakes: self.wakes.clone() }
    }

    pub(super) fn new_turn(&mut self) -> CancelToken {
        self.turn = CancelToken::new();
        self.turn.clone()
    }

    /// Its thread has the permit to decode what is shown.
    pub(super) fn begin_decoding(&mut self) {
        self.is_decoding = true;
    }

    /// Cancels the work under way without a wait.
    pub(super) fn stop_work(&self) {
        self.work.cancel();
        self.stop_turn();
    }

    fn leave_refused(&mut self) {
        if let Some(refused) = &mut self.file.refused {
            refused.is_left = true;
        }
    }

    /// Whether what is shown now is rows: a text, bytes, a table or a tree that could be read.
    pub(super) fn has_rows(&self) -> bool {
        is_of_rows(self.view.mode) && self.file.unread.is_none()
    }

    /// Whether what is shown has the places that are typed: lines or offsets, which a table and a tree have not.
    pub(super) fn has_typed_places(&self) -> bool {
        self.has_rows() && !has_own_places(self.view.mode)
    }

    /// Whether `at` is a place of the mode shown.
    fn has_place(&self, at: ViewerPlace) -> bool {
        match at {
            ViewerPlace::Start | ViewerPlace::End | ViewerPlace::Fraction { .. } => true,
            ViewerPlace::Offset { .. } | ViewerPlace::Line { .. } => !has_own_places(self.view.mode),
            ViewerPlace::Row { .. } => has_own_places(self.view.mode),
        }
    }

    /// The one end of the wait for a line, and of a place gone to: whatever the user does later calls it.
    pub(super) fn end_wish(&mut self) {
        self.going = None;
        self.file.line = None;
    }

    /// Knows of the request `asked` of the user, whatever becomes of it: what is told next answers it.
    pub(super) fn heard(&mut self, asked: u32) {
        self.asked = self.asked.max(asked);
        self.moved = self.moved.max(asked);
    }

    /// Whether the rows shown answer what was asked and do not say it, though none are waited for that would.
    pub(super) fn owes_an_answer(&self) -> bool {
        match &self.view.body {
            ViewerBody::Text(TextBody { answers, .. })
            | ViewerBody::Hex(HexBody { answers, .. })
            | ViewerBody::Table(TableBody { answers, .. })
            | ViewerBody::Tree(TreeBody { answers, .. }) => !self.file.awaits_rows && *answers < self.asked,
            _ => false,
        }
    }

    /// The rows shown answer all that was asked, unless rows are waited for. Said with each view that is told.
    pub(super) fn say_answers(&mut self) {
        if let ViewerBody::Text(TextBody { answers, .. })
        | ViewerBody::Hex(HexBody { answers, .. })
        | ViewerBody::Table(TableBody { answers, .. })
        | ViewerBody::Tree(TreeBody { answers, .. }) = &mut self.view.body
            && !self.file.awaits_rows
        {
            *answers = self.asked;
        }
    }

    /// `show_at` for `GoTo`: the rows about `at` say that a place was gone to. A request that only fills the view does
    /// not make it late.
    pub(super) fn go_to_place(&mut self, asked: u32, at: ViewerPlace, before: u32) -> bool {
        let is_late = asked < self.moved;
        let is_taken = self.move_to(asked, is_late, at, before);
        if is_taken {
            self.going = Some(Going { asked, at });
        }
        is_taken
    }

    /// The place of the search `asked` is not gone to: the search begins anew.
    pub(super) fn leave_found(&mut self, asked: u32) {
        self.going.take_if(|going| going.asked == asked);
    }

    /// Has the worker copy `what` of the rows shown, in place of what waits to be copied: of a text in the encoding of
    /// its rows, by which the places are counted, of bytes in that of the text mode. Nothing where no rows are shown,
    /// for a part of what another mode shows, and for what is empty. The rows of a file that changed may still be shown
    /// once it was read again: then `read`, of the text the places are in, is of the one before, and nothing is copied.
    /// Whether that is said now.
    pub(super) fn copy(&mut self, what: CopyWhat, read: u32) -> bool {
        let (encoding, what, is_empty) = match (&self.view.body, what) {
            (ViewerBody::Text(body), CopyWhat::All) => (TextEncoding::named(&body.encoding), what, false),
            (ViewerBody::Text(body), CopyWhat::Text { from, to }) => {
                (TextEncoding::named(&body.encoding), what, from == to)
            }
            (ViewerBody::Hex(_), CopyWhat::All) => {
                (self.encoding(), CopyWhat::Bytes { from: 0, to: u64::MAX, as_text: false }, false)
            }
            (ViewerBody::Hex(_), CopyWhat::Bytes { from, to, .. }) => (self.encoding(), what, from == to),
            (ViewerBody::Table(_), CopyWhat::All | CopyWhat::Cell { .. } | CopyWhat::Row { .. }) => {
                (self.encoding(), what, false)
            }
            // The text of the file, as its text mode copies it: a part of a document is the window's own to copy.
            (ViewerBody::Markdown { .. }, CopyWhat::All)
            | (ViewerBody::Tree(_), CopyWhat::All | CopyWhat::Node { .. }) => (self.encoding(), what, false),
            _ => return false,
        };
        let Some(encoding) = encoding.filter(|_| !is_empty) else { return false };
        self.end_wish();
        if read != self.read {
            self.copying = None;
            self.view.said = Some(core_text(VIEWER_COPY_FAILED));
            return true;
        }
        self.copying = Some(Wanted { mode: self.view.mode, what, encoding });
        self.mailbox.put(Work::Copy);
        false
    }

    fn encoding(&self) -> Option<TextEncoding> {
        self.file.reads_as().map(|text| text.encoding())
    }

    /// Asks for the rows about `at`, in place of those asked for before; nothing in a mode without rows. A line that is
    /// not counted yet takes nothing away: the rows asked for before it come, and its own once it is counted. Whether
    /// it is done: not when a newer request overtook it.
    pub(super) fn show_at(&mut self, asked: u32, at: ViewerPlace, before: u32) -> bool {
        self.move_to(asked, asked < self.asked, self.held_place(at), before)
    }

    fn move_to(&mut self, asked: u32, is_late: bool, at: ViewerPlace, before: u32) -> bool {
        self.heard(asked);
        if is_late || !self.has_rows() || !self.has_place(at) {
            return false;
        }
        self.end_wish();
        self.ask_at(at, before);
        true
    }

    /// `show_at` for rows that only fill the view: the user moved nothing, so a line stays waited for. A place gone to
    /// whose rows are being read is not taken over: they fill the view as well. Whether they are read.
    pub(super) fn fill_at(&mut self, asked: u32, at: ViewerPlace, before: u32) -> bool {
        let is_late = asked < self.asked;
        self.asked = self.asked.max(asked);
        if is_late || !self.has_rows() || !self.has_place(at) {
            return false;
        }
        let is_going = self.going.is_some() && self.file.line.is_none();
        if !is_going {
            self.ask_at(self.held_place(at), before);
        }
        true
    }

    /// The place held, when `at` is the row shown that holds it: the window says the row at its top, and a row of
    /// another mode begins elsewhere. So the way from text to bytes and back ends where it began.
    fn held_place(&self, at: ViewerPlace) -> ViewerPlace {
        let (ViewerPlace::Offset { offset }, ViewerPlace::Offset { offset: held }) = (at, self.file.place.0) else {
            return at;
        };
        if self.row_end(offset).is_some_and(|end| (offset..end).contains(&held)) { self.file.place.0 } else { at }
    }

    /// Where the row shown that begins at `offset` ends.
    fn row_end(&self, offset: u64) -> Option<u64> {
        match &self.view.body {
            ViewerBody::Text(body) => body.rows.iter().find(|row| row.offset == offset).map(|row| row.end),
            ViewerBody::Hex(body) => body.rows.iter().find(|row| row.offset == offset).map(hex_row_end),
            _ => None,
        }
    }

    fn ask_at(&mut self, at: ViewerPlace, before: u32) {
        if let Some(place) = self.own_place() {
            // The table or the tree under way, or the sort, is of any place.
            *place = (at, before);
            self.ask_rows();
            return;
        }
        // Bytes have no lines: nothing is counted for them.
        let is_line = matches!(at, ViewerPlace::Line { .. });
        let at = if is_line && self.view.mode == ViewerMode::Hex { ViewerPlace::Start } else { at };
        self.file.count = self.file.count.min(CountWanted::Yes);
        if let ViewerPlace::Line { line } = at {
            let line = line.max(1);
            self.file.line = Some((line, before));
            if self.lines.has(line) {
                self.stop_turn();
                self.mailbox.put(Work::Show);
            }
            return;
        }
        self.file.place = (at, before);
        self.stop_turn();
        self.ask_rows();
    }

    /// The place of the rows of a table or a tree, while one is shown: a text and bytes have theirs in the file.
    fn own_place(&mut self) -> Option<&mut (ViewerPlace, u32)> {
        match self.view.mode {
            ViewerMode::Table => Some(&mut self.file.tabled.place),
            ViewerMode::Tree => Some(&mut self.file.treed.place),
            _ => None,
        }
    }

    /// The rows about `offset`, the place of the search `asked`, at most `before` of them before it, are to be read in
    /// place of those asked for. In a table or a tree it is the place of a row in the order shown.
    pub(super) fn await_found(&mut self, asked: u32, offset: u64, before: u32) {
        self.end_wish();
        let at = if let Some(place) = self.own_place() {
            let at = ViewerPlace::Row { row: u32::try_from(offset).unwrap_or(u32::MAX) };
            *place = (at, before);
            at
        } else {
            let at = ViewerPlace::Offset { offset };
            self.file.place = (at, before);
            at
        };
        self.going = Some(Going { asked, at });
        self.file.awaits_rows = true;
    }

    /// The first row of the table in another order, asked for by `asked`: the read or the sort under way is of no use.
    /// A user who went elsewhere since stays there.
    pub(super) fn go_to_first_row(&mut self, asked: u32) {
        let is_late = asked < self.moved;
        self.heard(asked);
        if !is_late {
            self.end_wish();
            let at = ViewerPlace::Start;
            self.going = Some(Going { asked, at });
            self.file.tabled.place = (at, 0);
        }
        self.stop_turn();
        self.ask_rows();
    }

    /// The rows about `at` are shown: when that was gone to, they say it.
    pub(super) fn reached(&mut self, at: ViewerPlace) {
        if let Some(going) = self.going.take_if(|going| going.at == at) {
            self.gone = going.asked;
        }
    }

    /// What rows say of the request that moved them last, and of the look they are read by.
    pub(super) fn numbers_told(&self) -> (u32, u32) {
        (self.gone, self.read)
    }

    /// Has the worker read the rows about the place.
    pub(super) fn ask_rows(&mut self) {
        self.file.awaits_rows = true;
        self.mailbox.put(Work::Show);
    }

    /// Shows the rows read about `at`, whose first one asked for is the place from now on. Their numbers come with them
    /// when nothing has to be read for them, else after them. `finder` marked them.
    pub(super) fn tell_rows(&mut self, rows: RowsRead, at: ViewerPlace, before: u32, finder: Option<&Arc<Finder>>) {
        self.reached(at);
        if matches!(at, ViewerPlace::Line { .. }) {
            self.file.line = None;
        }
        self.file.awaits_rows = false;
        match rows {
            RowsRead::Text(rows) => self.tell_text(rows, finder),
            RowsRead::Hex(mut body) => {
                self.search.keep_byte_marks(&mut body.rows, finder);
                (body.gone, body.read) = self.numbers_told();
                self.view.body = ViewerBody::Hex(body);
            }
        }
        let anchor = match &self.view.body {
            ViewerBody::Text(TextBody { anchor, .. }) | ViewerBody::Hex(HexBody { anchor, .. }) => *anchor,
            _ => 0,
        };
        // A byte asked for is the place, though its row begins before it.
        self.file.place = (at, before);
        self.file.place.0 = self.held_place(ViewerPlace::Offset { offset: anchor });
    }

    fn tell_text(&mut self, mut rows: Rows, finder: Option<&Arc<Finder>>) {
        self.search.keep_marks(&mut rows.body.rows, finder);
        if let ViewerBody::Text(shown) = &self.view.body {
            rows.follow_window(shown, &self.file.numbers);
        }
        let (mut body, numbers) = rows.told();
        body.gone = self.gone;
        body.read = self.read;
        body.language = self.file.language.map(str::to_owned);
        self.file.numbers = numbers;
        self.file.count = self.file.count.max(CountWanted::Yes);
        self.view.body = ViewerBody::Text(body);
        if let Some(text) = self.file.reads_as() {
            info::set_encoding(&mut self.view.facts, &text);
        }
        match self.say_lines(self.rows_to_number()).1 {
            Numbering::Unknown => {}
            Numbering::First => drop(self.tell_numbers(1)),
            Numbering::ToRead => self.mailbox.put(Work::Count),
        }
    }

    /// The rows, the document or the page could not be read: none are waited for any more, and a document or a page that
    /// is kept goes with its channel, as the file may be read no longer.
    pub(super) fn drop_rows(&mut self) {
        self.forget_page();
        self.end_wish();
        self.file.awaits_rows = false;
    }

    /// Ends the read of the rows, the read before a decode and the wait for its turn, and a thumbnail with the wait for
    /// its own; a decoder that was begun goes on.
    pub(super) fn stop_turn(&self) {
        self.turn.cancel();
        self.turns.wake();
    }

    /// Shows `mode`, one of its modes: `Opening`, and its worker is asked, unless its body is at hand.
    pub(super) fn show_mode(&mut self, mode: ViewerMode) {
        self.view.mode = mode;
        self.leave_refused();
        self.end_wish();
        self.leave_find();
        self.stop_turn();
        self.copying = None;
        self.following = None;
        self.clicked = None;
        if let Some(unread) = &self.file.unread {
            self.view.body = unread.clone();
        } else if let Some(body) = self.at_hand() {
            self.view.body = body;
            self.ask_preview();
        } else {
            self.view.body = ViewerBody::Opening;
            if is_of_rows(mode) {
                self.ask_rows();
            } else {
                self.mailbox.put(Work::Show);
            }
        }
    }

    /// The body of the mode shown when nothing has to be read for it.
    pub(super) fn at_hand(&self) -> Option<ViewerBody> {
        self.file.kind?;
        match self.view.mode {
            ViewerMode::Info => Some(self.info()),
            ViewerMode::Image => match self.file.decoding {
                Decoding::None | Decoding::Done => self.picture(),
                Decoding::Waiting => None,
                Decoding::Refused => Some(ViewerBody::Failed { reason: core_text(VIEWER_FAILED_PICTURE) }),
            },
            ViewerMode::Markdown => self.file.paged.body(self.read),
            ViewerMode::Html if self.file.paged.is_page() => {
                Some(ViewerBody::Html { address: self.channel.as_ref()?.address()? })
            }
            ViewerMode::Html | ViewerMode::Table | ViewerMode::Tree | ViewerMode::Text | ViewerMode::Hex => None,
        }
    }

    /// The info of a file that was looked at. The Quick Look panel reads what is on a disk alone, which only a stamp
    /// tells, and the quick view opens none.
    pub(super) fn info(&self) -> ViewerBody {
        ViewerBody::Info { preview: self.preview(), quick_look: self.file.stamp.is_some() && !self.quick }
    }

    /// The info of what has no bytes to read, as a folder: `on_disk` as for `info`.
    pub(super) fn info_unread(&self, on_disk: bool) -> ViewerBody {
        ViewerBody::Info { preview: None, quick_look: on_disk && !self.quick }
    }

    /// Whether its worker may be walking the folder shown: that is counted once its info is told.
    pub(super) fn is_walked(&self) -> bool {
        self.file.unread.is_some() && self.mailbox.is_at_work()
    }

    /// The address of the thumbnail macOS made.
    fn preview(&self) -> Option<String> {
        self.channel.as_ref().filter(|_| self.file.is_previewed)?.address()
    }

    /// Has the worker ask macOS about the file, when its info is shown and says nothing of that yet.
    pub(super) fn ask_preview(&self) {
        if self.awaits_preview() {
            self.mailbox.put(Work::Preview);
        }
    }

    /// Whether what is shown is the info of a file the viewer draws nothing of, and macOS was not asked about it to the
    /// end.
    pub(super) fn awaits_preview(&self) -> bool {
        self.view.mode == ViewerMode::Info
            && !self.file.is_previewed
            && matches!(self.file.kind, Some(FileKind::Drawn | FileKind::Binary))
    }

    /// Keeps the PNG of the thumbnail macOS made of the file, `None` when there is none: it is asked for no more. The
    /// info shows it.
    pub(super) fn tell_thumbnail(&mut self, thumbnail: Option<Vec<u8>>) {
        self.file.is_previewed = true;
        self.channel = thumbnail.and_then(Channel::decoded);
        if let Some(body) = self.at_hand() {
            self.view.body = body;
        }
    }

    /// The picture the window draws: only a picture with a channel to it has one.
    fn picture(&self) -> Option<ViewerBody> {
        let FileKind::Picture(_) = self.file.kind? else { return None };
        let address = self.channel.as_ref()?.address()?;
        let (width, height) = self.file.size.unzip();
        let next = self.channel.as_ref()?.next_address();
        Some(ViewerBody::Image { address, width, height, next })
    }

    /// Whether the document or the page is waited for: not once it is shown, or why it cannot be.
    pub(super) fn awaits_page(&self) -> bool {
        is_of_page(self.view.mode) && self.view.body == ViewerBody::Opening
    }

    /// Lets the document or the page go, and with it the channel it has its addresses by. The one read next is another.
    fn forget_page(&mut self) {
        if self.file.paged.forget() {
            self.channel = None;
            self.clicked = None;
            self.file.body_notes.retain(|(mode, _)| !is_of_page(*mode));
            self.read = self.read.wrapping_add(1);
        }
    }

    /// Gives out what the document or the page read has its addresses by, `None` for a document without: the two are
    /// kept, or let go, together.
    pub(super) fn give_for_page(&mut self, channel: Option<Channel>) {
        self.channel = channel;
    }

    #[cfg(test)]
    pub(super) fn has_channel(&self) -> bool {
        self.channel.is_some()
    }

    /// Whether what is shown waits for macOS to decode it.
    pub(super) fn awaits_decoder(&self) -> bool {
        self.view.mode == ViewerMode::Image && self.file.decoding == Decoding::Waiting
    }

    /// Keeps what macOS decoded, `None` when it could not, and shows it in its mode; in another it is at hand from now
    /// on.
    pub(super) fn tell_decoded(&mut self, decoded: Option<Decoded>) {
        self.is_decoding = false;
        self.file.decoding = if decoded.is_some() { Decoding::Done } else { Decoding::Refused };
        if let Some(Decoded { png, size, is_scaled }) = decoded {
            self.channel = Channel::decoded(png);
            self.file.size = Some(size);
            info::set_dimensions(&mut self.view.facts, Some(size));
            if is_scaled {
                self.file.body_notes.push((ViewerMode::Image, info::with_sides(VIEWER_NOTE_SCALED, size)));
            }
        }
        if self.view.mode == ViewerMode::Image
            && let Some(body) = self.at_hand()
        {
            self.view.body = body;
        }
    }

    /// The modes of what the file's bytes said. A picture that is drawn or decoded opens as one, a CSV as a table,
    /// a JSON as a tree, a Markdown file as a document, an HTML file as its page, a text as a text, unknown bytes as
    /// hex, a picture that is refused as a text and the rest on its info, unless that mode was offered before and
    /// another one of these was chosen.
    pub(super) fn offer_modes(&mut self) {
        let is_picture = self.picture().is_some() || self.file.decoding != Decoding::None;
        let own = self.file.own_mode();
        let opens_on = match (is_picture, own, self.file.kind) {
            (true, ..) => ViewerMode::Image,
            (false, Some(own), _) => own,
            (false, None, Some(kind)) if is_text(kind) || self.file.is_not_drawn() => ViewerMode::Text,
            (false, None, Some(FileKind::Binary)) => ViewerMode::Hex,
            _ => ViewerMode::Info,
        };
        let was_left = self.file.refused.is_some_and(|refused| refused.mode == opens_on && refused.is_left);
        let was_offered = was_left || self.view.modes.contains(&opens_on);
        let first = is_picture.then_some(ViewerMode::Image).or(own);
        self.view.modes = first.into_iter().chain([ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info]).collect();
        if !was_offered || !self.view.modes.contains(&self.view.mode) {
            self.view.mode = opens_on;
        }
    }

    /// Whether a thread of it runs, or is about to.
    pub(super) fn has_threads(&self) -> bool {
        !self.back
    }

    /// The token of a work that begins; the one before it is cancelled.
    pub(super) fn begin_work(&mut self) -> CancelToken {
        self.stop_work();
        self.is_decoding = false;
        self.work = CancelToken::new();
        self.work.clone()
    }

    /// Gives out what `found` gives, or nothing. A channel to the same file stays, its token with it, and so does the
    /// one the file was loaded ahead by, and that of a document or a page that is kept: a look finds none for it.
    pub(super) fn give_out(&mut self, found: Option<Channel>) {
        let is_there = match (&mut self.channel, &found) {
            (Some(there), Some(found)) => there.gives_what(found) || there.shows_next(found),
            (_, None) => self.file.paged.is_kept(),
            (None, _) => false,
        };
        if !is_there {
            self.forget_page();
            self.channel = found;
            self.file.is_previewed = false;
        }
    }

    /// Nothing is given out: a picture that macOS decoded went with it, so it is decoded again when it is asked for.
    pub(super) fn give_nothing(&mut self) {
        self.forget_page();
        self.give_out(None);
        if self.file.decoding == Decoding::Done {
            self.file.decoding = Decoding::Waiting;
            self.file.body_notes.retain(|(mode, _)| *mode != ViewerMode::Image);
        }
    }

    /// A look found nothing to read: `body` is shown, in every mode, and nothing is given out.
    pub(super) fn show_unread(&mut self, body: ViewerBody) {
        self.channel = None;
        self.end_find();
        self.forget();
        self.file.unread = Some(body.clone());
        self.view.body = body;
        self.view.modes.retain(|mode| *mode == ViewerMode::Info);
        if !self.view.modes.contains(&self.view.mode) {
            self.view.mode = ViewerMode::Info;
        }
    }

    /// Forgets what is known of the file, its token too, stops the work under way without a wait and asks for all of it
    /// anew. What to `spawn` when no worker takes the work.
    pub(super) fn read_again(&mut self) -> Option<Start> {
        self.stop_work();
        self.file.count = self.file.count.min(CountWanted::Yes);
        self.channel = None;
        self.end_find();
        self.end_wish();
        self.following = None;
        self.forget();
        self.ask_anew()
    }

    /// Says `Opening`, and asks for all of the file. What to `spawn` when no worker takes the work.
    fn ask_anew(&mut self) -> Option<Start> {
        self.view.facts.clear();
        self.view.notes = self.file.first_notes();
        self.view.body = ViewerBody::Opening;
        self.mailbox.put(Work::Look);
        self.mailbox.put(Work::Show);
        if self.is_waiting() {
            self.wakes.wake();
        }
        std::mem::take(&mut self.back).then(|| self.start())
    }

    /// The end of the wait for a held thread, or a step of it: `are_too_many`, whether as many as may be are held
    /// still, is said once the patience is over. Whether something new is shown.
    pub(super) fn wait_for_a_place(&mut self, are_too_many: bool, is_patience_over: bool) -> bool {
        if !self.is_waiting() {
            return false;
        }
        if !are_too_many {
            self.place = Place::Taken;
        }
        let is_said = self.view.body != ViewerBody::Opening;
        if !are_too_many && is_said {
            // Its own worker, which asks, takes the work.
            let _none = self.read_again();
            return true;
        }
        let is_to_be_said = are_too_many && is_patience_over && !is_said;
        if is_to_be_said {
            self.show_unread(ViewerBody::Failed { reason: CommandError::ViewerBusy.text() });
        }
        is_to_be_said
    }

    pub(super) fn is_waiting(&self) -> bool {
        self.place == Place::Awaited
    }
}

/// The view of the entry `name` before anything is read of it.
pub(super) fn opening_view(viewer: ViewerId, panel: PanelId, name: String) -> ViewerView {
    ViewerView {
        viewer,
        panel,
        name,
        modes: vec![ViewerMode::Info],
        mode: ViewerMode::Info,
        facts: Vec::new(),
        body: ViewerBody::Opening,
        notes: Vec::new(),
        browse: None,
        find: None,
        said: None,
        can_go_back: false,
        origin: viewer,
    }
}

/// Under the lock: a new `ViewerId` and a session of `panel` on `at`, in `Opening`, its first work in its mailbox. Who
/// calls it ends the one before, puts the session in its place, queues its event, and gives `Start` to `spawn` once the
/// lock is released. `UnknownZone` for a zone that is gone. While `HUNG_VIEWERS` are away its worker waits.
pub(crate) fn begin(
    state: &mut State,
    panel: PanelId,
    at: Location,
    name: String,
) -> Result<(Session, Start), CommandError> {
    if state.zones.info(at.zone).is_none() {
        return Err(CommandError::UnknownZone { zone: at.zone });
    }
    let viewer = ViewerId::new(state.viewer_ids.next()?);
    let mailbox = Mailbox::default();
    mailbox.put(Work::Look);
    mailbox.put(Work::Show);
    let session = Session {
        quick: false,
        place: if state.viewers.are_too_many_held() { Place::Awaited } else { Place::Taken },
        wakes: Wakes::new(),
        view: opening_view(viewer, panel, name),
        file: Shown::new(at),
        opened: None,
        way: BrowseStep::default(),
        started: viewer,
        is_decoding: false,
        turns: state.viewers.turns.clone(),
        turn: CancelToken::new(),
        lines: Lines::default(),
        search: Search::default(),
        asked: 0,
        moved: 0,
        gone: 0,
        read: 0,
        going: None,
        finding: Finding::default(),
        copying: None,
        following: None,
        clicks: 0,
        clicked: None,
        way_back: WayBack::default(),
        channel: None,
        back: false,
        cancel: CancelToken::new(),
        work: CancelToken::new(),
        mailbox,
    };
    let start = session.start();
    Ok((session, start))
}

/// Held by each thread of a session, a clone of its `Arc` each; its `Drop`, with the last of them, tells the engine
/// that the session's threads are back, whether they returned or panicked. It takes the state's lock: it is never
/// dropped under it.
pub(crate) struct Held {
    inner: Arc<Inner>,
    /// The number the session had when the thread was started.
    started: ViewerId,
}

impl Drop for Held {
    fn drop(&mut self) {
        super::threads_back(&self.inner, self.started);
    }
}

/// The worker of a session begun; `Failed { failed.unreadable }` when no thread can start.
pub(crate) fn spawn(inner: &Arc<Inner>, start: Start) {
    let start = Arc::new(start);
    let (working, begun) = (Arc::clone(inner), Arc::clone(&start));
    let held = Arc::new(Held { inner: Arc::clone(inner), started: start.started });
    let work = move || worker::run(&working, &begun, &held);
    if inner.workers.spawn(THREAD_NAME, work).is_err() {
        worker::not_started(inner, &start, VIEWER_FAILED_UNREADABLE);
    }
}

/// What a worker is asked for; its variants are the kinds of the mailbox.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Work {
    /// To look at the file: its facts and its stamp.
    Look,
    /// To read what the mode shown needs.
    Show,
    /// To ask macOS for its thumbnail of the file and for the app that opens it.
    Preview,
    /// To say what the count of the lines found.
    Count,
    /// To have the text searched.
    Find,
    /// To say what the search found.
    Found,
    /// To copy what is selected.
    Copy,
    /// To look for the file a link names, and to show it.
    Follow,
    /// To open the Quick Look panel on the file.
    QuickLook,
    /// A click in the page: its number in the session, and what it means.
    Click { number: u64, address: Address },
}

/// Prints the kind alone: a click is the content of a file.
impl fmt::Debug for Work {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Look => "Look",
            Self::Show => "Show",
            Self::Preview => "Preview",
            Self::Count => "Count",
            Self::Find => "Find",
            Self::Found => "Found",
            Self::Copy => "Copy",
            Self::Follow => "Follow",
            Self::QuickLook => "QuickLook",
            Self::Click { .. } => "Click",
        })
    }
}

impl Work {
    /// Whether it is, or answers, something the user asked for. The count of the lines tells of each step it goes.
    fn is_a_request(&self) -> bool {
        *self != Self::Count
    }
}

/// Whether the lines of the file are counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum CountWanted {
    /// Its text was not shown.
    No,
    /// Its text was shown: they are from then on, whatever the mode, also once it is read again.
    Yes,
    /// The count found another file, which was looked at again, and the user asked for nothing since.
    Again,
}

/// A read of rows.
pub(super) struct RowsAsked {
    /// The whole text, when it is kept: the rows say where in it they are.
    pub(super) whole: Option<Arc<WholeText>>,
    /// Cancelled by another place, another mode and the end of the work.
    pub(super) turn: CancelToken,
    pub(super) kind: RowsKind,
    pub(super) at: ViewerPlace,
    pub(super) before: u32,
    pub(super) lines: Lines,
    /// What marks them.
    pub(super) marker: Option<Marker>,
}

/// The rows of a mode, and how they are read.
#[derive(Clone, Copy)]
pub(super) enum RowsKind {
    Text(TextShown),
    Hex,
}

impl RowsKind {
    pub(super) fn mode(self) -> ViewerMode {
        match self {
            Self::Text(_) => ViewerMode::Text,
            Self::Hex => ViewerMode::Hex,
        }
    }
}

/// The rows that were read.
pub(super) enum RowsRead {
    Text(Rows),
    Hex(HexBody),
}

/// Whether `mode` shows the file by rows about a place.
pub(super) fn is_of_rows(mode: ViewerMode) -> bool {
    matches!(mode, ViewerMode::Text | ViewerMode::Hex) || has_own_places(mode)
}

/// Whether `mode` shows the file whole, by a channel that what it holds has its addresses by.
pub(super) fn is_of_page(mode: ViewerMode) -> bool {
    matches!(mode, ViewerMode::Markdown | ViewerMode::Html)
}

/// Whether the rows of `mode` are known by their number and not by their bytes.
fn has_own_places(mode: ViewerMode) -> bool {
    matches!(mode, ViewerMode::Table | ViewerMode::Tree)
}

/// What is to be done once the count of the lines went on.
pub(super) enum Counted {
    /// Nothing is counted any more.
    Nothing,
    /// The file is another one.
    LookAgain,
    /// Rows are waited for, and will say it.
    Rows,
    /// The number of the line of the first row shown, at `from`, is to be read; `has_said`: something else is new.
    Numbers { turn: CancelToken, from: u64, lines: Lines, has_said: bool },
    /// What is new needs no read.
    Facts,
}

/// The work a session's worker is asked for: one waiting request per kind, numbered, given in the order they came. A
/// clone is the same mailbox. Its lock is held for a moment and never with another taken under it.
#[derive(Clone, Debug, Default)]
pub(super) struct Mailbox(Arc<Slot>);

#[derive(Debug, Default)]
struct Slot {
    waiting: Mutex<Waiting>,
    changed: Condvar,
}

#[derive(Debug, Default)]
struct Waiting {
    /// By number.
    work: BTreeMap<u64, Work>,
    next: u64,
    /// Whether the worker took a work and has not come for the next one.
    is_at_work: bool,
    closed: bool,
    /// Of what the worker does while nothing is asked of it.
    spare: CancelToken,
}

impl Mailbox {
    /// Asks for `work`, in place of the one of its kind that waits; nothing once closed.
    pub(super) fn put(&self, work: Work) {
        let mut waiting = self.0.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        if waiting.closed {
            return;
        }
        waiting.work.retain(|_, other| discriminant(other) != discriminant(&work));
        let number = waiting.next;
        waiting.next += 1;
        if work.is_a_request() {
            waiting.spare.cancel();
        }
        waiting.work.insert(number, work);
        drop(waiting);
        self.0.changed.notify_all();
    }

    /// The token of what the worker does of itself: a request that waits, or comes, goes first, and the close ends it.
    pub(super) fn spare(&self) -> CancelToken {
        let mut waiting = self.0.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.spare = CancelToken::new();
        if waiting.closed || waiting.work.values().any(Work::is_a_request) {
            waiting.spare.cancel();
        }
        waiting.spare.clone()
    }

    /// The oldest work that waits, once there is one; `None` once closed, whatever waits.
    pub(super) fn take(&self) -> Option<Work> {
        let mut waiting = self.0.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.is_at_work = false;
        let idle = |waiting: &mut Waiting| !waiting.closed && waiting.work.is_empty();
        let mut waiting = self.0.changed.wait_while(waiting, idle).unwrap_or_else(PoisonError::into_inner);
        if waiting.closed {
            return None;
        }
        let (_, work) = waiting.work.pop_first()?;
        waiting.is_at_work = true;
        Some(work)
    }

    /// Whether its worker is at a work: it may be in a read that never ends.
    fn is_at_work(&self) -> bool {
        self.0.waiting.lock().unwrap_or_else(PoisonError::into_inner).is_at_work
    }

    /// Whether its worker did all it was asked for.
    #[cfg(test)]
    pub(super) fn is_idle(&self) -> bool {
        let waiting = self.0.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        !waiting.is_at_work && waiting.work.is_empty()
    }

    /// Nothing is given any more; a worker that waits is woken.
    pub(super) fn close(&self) {
        let mut waiting = self.0.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.closed = true;
        waiting.spare.cancel();
        drop(waiting);
        self.0.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use commander_core::{EntryId, FindQuery};
    use commander_testing::Node;

    use super::*;
    use crate::testing::engine_over_content;

    fn waiting(mailbox: &Mailbox) -> Vec<Work> {
        mailbox.0.waiting.lock().unwrap().work.values().cloned().collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_thread_that_panics_gives_its_place_back() {
            let setup = engine_over_content(&[Node::Folder("home")], Arc::default());
            let inner = setup.engine.inner();
            inner.state.lock_lenient().viewers.away = 1;
            let held = Held { inner: Arc::clone(inner), started: ViewerId::new(1) };

            let ended = catch_unwind(AssertUnwindSafe(move || {
                let _held = held;
                std::panic::resume_unwind(Box::new("a thread of the session breaks"));
            }));

            assert!(ended.is_err());
            assert_eq!(inner.state.lock_lenient().viewers.away, 0);
        }

        #[test]
        fn a_phones_file_is_never_printed() {
            let at = Location { zone: ZoneId::new(1), path: "/a.txt".into() };
            let held = Some(Arc::new(b"secret".to_vec()));
            let file = Shown { held, ..Shown::new(at) };

            let printed = format!("{file:?}");

            assert!(printed.contains("held: Some(6)"), "{printed}");
            assert!(!printed.contains("115"), "{printed}");
        }

        #[test]
        fn what_is_searched_for_is_never_printed() {
            let setup = engine_over_content(&[Node::Folder("home")], Arc::default());
            let mut state = setup.engine.inner().state.lock_lenient();
            let at = state.panels.get(PanelId::Left).location().clone();
            let (mut session, _) = begin(&mut state, PanelId::Left, at, "a.txt".to_owned()).unwrap();
            session.view.mode = ViewerMode::Text;
            let how = commander_core::FindHow::Text;
            let query = FindQuery { text: "secret".to_owned(), how, match_case: false, whole_words: false };
            session.find(0, &query, false);

            let printed = format!("{session:?}");

            assert!(printed.contains("asked: Some"), "{printed}");
            assert!(!printed.contains("secret"), "{printed}");
        }

        #[test]
        fn marks_are_not_wanted_once_the_search_is_another_one_or_ends() {
            let setup = engine_over_content(&[Node::Folder("home")], Arc::default());
            let mut state = setup.engine.inner().state.lock_lenient();
            let at = state.panels.get(PanelId::Left).location().clone();
            let (mut session, _) = begin(&mut state, PanelId::Left, at, "a.txt".to_owned()).unwrap();
            session.view.mode = ViewerMode::Text;
            let how = commander_core::FindHow::Text;
            let query = FindQuery { text: "a".to_owned(), how, match_case: false, whole_words: false };
            let changes: [fn(&mut Session, &FindQuery); 2] = [
                |session, query| session.find(0, query, false),
                |session, _| {
                    session.end_find();
                },
            ];
            for change in changes {
                session.mark_all_by(&query);
                let turn = session.new_turn();
                let marker = session.marker(&turn).unwrap();
                assert!(!marker.unwanted.is_cancelled());

                change(&mut session, &query);

                assert_eq!((marker.unwanted.is_cancelled(), marker.turn.is_cancelled()), (true, false));
            }
        }

        #[test]
        fn rows_read_before_a_new_search_begins_do_not_wait_for_the_marks_of_the_old_one() {
            let setup = engine_over_content(&[Node::Folder("home")], Arc::default());
            let mut state = setup.engine.inner().state.lock_lenient();
            let at = state.panels.get(PanelId::Left).location().clone();
            let (mut session, _) = begin(&mut state, PanelId::Left, at, "a.txt".to_owned()).unwrap();
            session.view.mode = ViewerMode::Text;
            let how = commander_core::FindHow::Text;
            let query = |text: &str| FindQuery { text: text.to_owned(), how, match_case: false, whole_words: false };
            let row = commander_content::RawRow { offset: 0, end: 2, goes_on: false, text: "ab".to_owned() };
            session.mark_all_by(&query("a"));

            // The rows of a `Show` are taken by the worker before the search asked for with it.
            for (asked, marks) in [("b", vec![]), ("a", vec![[0, 1]])] {
                session.find(0, &query(asked), false);
                let turn = session.new_turn();
                let marker = session.marker(&turn).unwrap();

                assert_eq!(marker.marks(None, std::slice::from_ref(&row), None), [marks], "{asked}");
            }
        }

        #[test]
        fn a_work_that_begins_cancels_the_one_it_takes_the_place_of() {
            let setup = engine_over_content(&[Node::Folder("home")], Arc::default());
            let mut state = setup.engine.inner().state.lock_lenient();
            let at = state.panels.get(PanelId::Left).location().clone();
            let (mut session, _) = begin(&mut state, PanelId::Left, at, "a.txt".to_owned()).unwrap();
            let first = session.begin_work();
            assert!(!first.is_cancelled());

            let second = session.begin_work();

            assert_eq!((first.is_cancelled(), second.is_cancelled()), (true, false));
        }

        #[test]
        fn a_step_leaves_a_thread_at_work_only_while_few_are_away() {
            for (away, is_decoding, is_left) in
                [(HUNG_VIEWERS, false, false), (HUNG_VIEWERS, true, true), (3, false, true)]
            {
                let setup = engine_over_content(&[Node::Folder("home")], Arc::default());
                let mut state = setup.engine.inner().state.lock_lenient();
                let folder = state.panels.get(PanelId::Left).location().clone();
                let (mut session, start) =
                    begin(&mut state, PanelId::Left, folder.clone(), "a.png".to_owned()).unwrap();
                start.mailbox.take();
                session.is_decoding = is_decoding;
                state.viewers.show(session);
                state.viewers.away = away;
                let (id, name) = (EntryId::new(1), "b.png".to_owned());
                let entry = EntryRef { id, location: folder.clone(), name, kind: EntryKind::File, size: None };
                let row = Row { kind: EntryKind::File, size: None, modified: None };
                let opened = Opened::new(folder, &entry);

                let started = state.viewers.go_to(ViewerId::new(9), BrowseStep::Next, entry, row, opened);

                assert_eq!((started.is_some(), state.viewers.away), (is_left, away + usize::from(is_left)));
            }
        }

        #[test]
        fn a_request_goes_before_what_the_worker_does_of_itself() {
            let mailbox = Mailbox::default();
            let spare = mailbox.spare();
            mailbox.put(Work::Count);
            assert!(!spare.is_cancelled(), "nobody asked for it");
            assert!(!mailbox.spare().is_cancelled());

            let spare = mailbox.spare();
            mailbox.put(Work::Show);

            assert!(spare.is_cancelled());
            assert!(mailbox.spare().is_cancelled(), "it waits still");
        }

        #[test]
        fn a_close_ends_what_the_worker_does_of_itself() {
            let mailbox = Mailbox::default();
            let spare = mailbox.spare();

            mailbox.close();

            assert!(spare.is_cancelled());
            assert!(mailbox.spare().is_cancelled());
        }

        #[test]
        fn a_closed_mailbox_gives_nothing() {
            let mailbox = Mailbox::default();
            mailbox.put(Work::Look);

            mailbox.close();
            mailbox.put(Work::Show);

            assert_eq!(mailbox.take(), None);
            assert_eq!(waiting(&mailbox), [Work::Look]);
        }

        #[test]
        fn a_worker_is_at_work_only_until_it_comes_for_the_next_one() {
            let mailbox = Mailbox::default();
            mailbox.put(Work::Look);
            assert!(!mailbox.is_at_work(), "nobody took it yet");
            mailbox.take();
            assert!(mailbox.is_at_work());

            mailbox.close();
            mailbox.take();

            assert!(!mailbox.is_at_work());
        }

        #[test]
        fn a_worker_that_waits_is_woken_by_the_close() {
            let mailbox = Mailbox::default();
            std::thread::scope(|scope| {
                let worker = scope.spawn(|| mailbox.take());
                mailbox.close();
                assert_eq!(worker.join().unwrap(), None);
            });
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_newer_click_takes_the_place_of_the_one_that_waits() {
            let mailbox = Mailbox::default();
            let click =
                |number, address: &str| Work::Click { number, address: Address::Web { address: address.to_owned() } };
            for work in [click(1, "https://a.example"), Work::Show, click(2, "https://b.example")] {
                mailbox.put(work);
            }

            assert_eq!(waiting(&mailbox), [Work::Show, click(2, "https://b.example")]);
        }

        #[test]
        fn a_newer_request_replaces_its_own_kind_alone() {
            let mailbox = Mailbox::default();
            for work in [Work::Look, Work::Show, Work::Look] {
                mailbox.put(work);
            }

            assert_eq!(waiting(&mailbox), [Work::Show, Work::Look]);
        }

        #[test]
        fn the_waiting_requests_come_in_order() {
            let mailbox = Mailbox::default();
            mailbox.put(Work::Show);
            mailbox.put(Work::Look);

            assert_eq!((mailbox.take(), mailbox.take()), (Some(Work::Show), Some(Work::Look)));
        }
    }
}
