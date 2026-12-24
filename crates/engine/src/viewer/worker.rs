//! The worker of a file shown: it looks at the file, reads what its mode needs and publishes what it found, never under
//! the lock while it reads.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard};

use commander_content::{Bytes, FileKind, HEAD_BYTES, PictureKind, TextEncoding, detect, language_of};
use commander_core::{
    BREAKDOWN_UNREADABLE, ByteSize, CancelToken, ContentError, CoreKey, EntryKind, FactView, FileFacts, FileStamp,
    InTheCloud, Location, Tally, Text, TextArg, TextBody, VIEWER_AROUND_SETTING, VIEWER_FAILED_CHANGING,
    VIEWER_FAILED_GONE, VIEWER_FAILED_PERMISSION, VIEWER_FAILED_PHONE_TOO_LARGE, VIEWER_FAILED_UNREADABLE,
    VIEWER_KIND_FOLDER, VIEWER_KIND_LINK, VIEWER_NOTE_CHANGED, VIEWER_NOTE_GROWN, VIEWER_NOTE_QUICK_CLOUD,
    VIEWER_NOTE_QUICK_LINK, VIEWER_NOTE_QUICK_PHONE, ViewerBody, ViewerId, ViewerMode, ViewerPlace, ZoneKey, core_text,
};

use super::channel::{Channel, channel_to};
use super::copy;
use super::find;
use super::hex::hex_body;
use super::info;
use super::lines;
use super::links;
use super::pages;
use super::picture::{Decoding, PICTURE_HEAD, decode, is_decoded, is_drawn, refusal_of, size_of};
use super::quick::QUICK_PHONE_LIMIT;
use super::quick_look;
use super::reader::{NotWhole, ShownBytes, read, read_whole};
use super::session::{
    Counted, Held, PHONE_LIMIT, RowsAsked, RowsKind, RowsRead, Session, Shown, Start, Work, is_of_page, is_of_rows,
};
use super::table;
use super::text::{TextShown, is_text, text_body};
use super::tree;
use super::whole::{WholeText, may_be_kept_later};
use crate::engine::Inner;
use crate::state::State;
use crate::walk::{Stopped, walk};

/// How many bytes of a file's start its first line is read from.
const FIRST_LINE_BYTES: usize = 256;

/// The session as it was when its worker took a work.
#[derive(Clone)]
pub(super) struct Taken {
    /// `Session::work` of this work: once it is cancelled the work is no answer any more.
    pub(super) work: CancelToken,
    /// The mode the work is for; `None` for a look, which every mode needs.
    mode: Option<ViewerMode>,
    /// Of the rows it reads; another place cancels it.
    turn: Option<CancelToken>,
    name: String,
    pub(super) file: Shown,
    /// `Session::quick`.
    quick: bool,
    /// The zone of the file, its reads are counted in it.
    pub(super) zone: ZoneKey,
    /// Whether that zone is of this Mac's disks: a path of another one may name a file of the disk too.
    pub(super) on_disk: bool,
}

/// What a look at a path of the disk found.
struct Looked {
    /// Where it is, after a link that was followed, and that zone.
    at: Location,
    zone: ZoneKey,
    facts: Vec<FactView>,
    found: Found,
}

enum Found {
    File(FileStamp),
    Folder,
    /// A link that is shown itself, and why it is not followed.
    Link(Text),
    /// The quick view does not read it: what it is, as far as its facts alone tell, and why.
    LeftAlone {
        kind: Option<CoreKey>,
        note: CoreKey,
    },
}

/// What the first bytes of a file say.
struct Head {
    kind: FileKind,
    /// A picture's sides, by its header.
    size: Option<(u32, u32)>,
    /// Whether the window draws it.
    is_drawn: bool,
    /// Why it does not, although it draws others of its kind and size: the text is shown in its place.
    refusal: Option<Text>,
    text: TextShown,
    language: Option<&'static str>,
    /// The file's length.
    len: u64,
    grown: bool,
}

/// Waits, with no lock held, while as many threads as may be are held, and says so once the patience is over: the file
/// is shown as soon as one of them is back all the same. The end of the session ends it at once.
fn wait_for_a_place(inner: &Inner, start: &Start) {
    let mut waits = true;
    while waits {
        start.wakes.patiently(&inner.limits.patience, |is_patience_over| {
            waits = is_without_a_place(inner, start, is_patience_over);
            waits
        });
        waits = waits && start.wakes.woken();
    }
}

fn is_without_a_place(inner: &Inner, start: &Start, is_patience_over: bool) -> bool {
    let mut state = inner.state.lock_lenient();
    let are_too_many = state.viewers.are_too_many_held();
    let Some(session) = state.viewers.worked_by(start.started) else { return false };
    let is_new = session.wait_for_a_place(are_too_many, is_patience_over);
    let is_waiting = session.is_waiting();
    if is_new {
        publish(inner, start.started, state);
    }
    is_waiting
}

/// Does the work of the session of `start` as it is asked for, until its mailbox is closed. `held` tells that the
/// thread is back, with the one that counts the lines.
pub(super) fn run(inner: &Arc<Inner>, start: &Start, held: &Arc<Held>) {
    wait_for_a_place(inner, start);
    while let Some(work) = start.mailbox.take() {
        let Some(taken) = taken(inner, start, &work) else { continue };
        let done = catch_unwind(AssertUnwindSafe(|| match &work {
            Work::Look => look(inner, start, &taken),
            Work::Show => show(inner, start, &taken),
            Work::Preview => info::ask_system(inner, start, &taken),
            Work::Count => tell_count(inner, start, &taken),
            Work::Find => find::begin(inner, start, held, &taken),
            Work::Found => find::tell(inner, start, &taken),
            Work::Copy => copy::run(inner, start, &taken),
            Work::Follow => links::run(inner, start, &taken),
            Work::QuickLook => quick_look::run(inner, start, &taken),
            Work::Click { number, address } => links::click(inner, start, &taken, *number, address.clone()),
        }));
        // A disk's adapter that panics must not leave the viewer opening for ever; the next work is done.
        if done.is_err() {
            fail(inner, start, &taken, core_text(VIEWER_FAILED_UNREADABLE));
        }
        count_lines(inner, start, held);
        keep_whole(inner, start);
        // Whatever goes wrong with the picture ahead is said when it is the one shown.
        if work == Work::Show {
            let _nothing_said = catch_unwind(AssertUnwindSafe(|| look_ahead(inner, start)));
        }
    }
}

/// Keeps the whole text of the file shown for the colours of its language: only once its rows were told, which go
/// first. A request that comes ends the read, which is begun anew after it. A read that fails leaves the text plain.
fn keep_whole(inner: &Arc<Inner>, start: &Start) {
    let spare = start.mailbox.spare();
    if spare.is_cancelled() {
        return;
    }
    let wanted = {
        let mut state = inner.state.lock_lenient();
        let state = &mut *state;
        state.viewers.worked_by(start.started).and_then(|session| {
            let encoding = session.is_to_be_kept()?;
            let zone = &state.zones.info(session.file.at.zone)?.key;
            Some((bytes_of(inner, &session.file, zone, &spare)?, encoding))
        })
    };
    let Some((bytes, encoding)) = wanted else { return };
    // A panic of the disk's adapter or of a decoder is a failed read.
    let read = catch_unwind(AssertUnwindSafe(|| WholeText::read(&bytes, encoding, &spare)))
        .unwrap_or(Err(NotWhole::Content(ContentError::Failed)));
    let whole = match read {
        Ok(whole) => Some(Arc::new(whole)),
        // A read that a request ended is said to have failed.
        Err(error) if spare.is_cancelled() || may_be_kept_later(&error) => return,
        Err(_) => None,
    };
    let spans = {
        let mut state = inner.state.lock_lenient();
        state.viewers.worked_by(start.started).map(|session| session.row_spans()).unwrap_or_default()
    };
    // Counted with no lock held.
    let starts = whole.as_ref().map(|whole| whole.starts(&spans)).unwrap_or_default();
    let mut state = inner.state.lock_lenient();
    let session = state.viewers.worked_by(start.started).filter(|_| !spare.is_cancelled());
    if session.is_some_and(|session| session.keep_whole(encoding, whole, &spans, &starts)) {
        publish(inner, start.started, state);
    }
}

/// Says where in the whole text the rows of `body`, read in `encoding`, are, when it is kept.
fn place_in_whole(whole: Option<&Arc<WholeText>>, body: &mut TextBody) {
    let Some(whole) = whole.filter(|whole| whole.encoding().name() == body.encoding) else { return };
    let spans: Vec<_> = body.rows.iter().map(|row| (row.offset, row.end)).collect();
    for (row, start) in body.rows.iter_mut().zip(whole.starts(&spans)) {
        row.start = Some(start);
    }
    body.whole = true;
}

/// Has the lines of the text shown counted, when they are not: only once its rows were told, which go first.
fn count_lines(inner: &Arc<Inner>, start: &Start, held: &Arc<Held>) {
    let begun = {
        let mut state = inner.state.lock_lenient();
        let state = &mut *state;
        let session = state.viewers.worked_by(start.started);
        session.and_then(|session| {
            let encoding = session.is_to_be_counted()?;
            let zone = &state.zones.info(session.file.at.zone)?.key;
            // The count has a token of its own: the works of the session come and go meanwhile.
            let bytes = bytes_of(inner, &session.file, zone, &CancelToken::new())?;
            session.begin_count(&bytes, encoding)
        })
    };
    if let Some(begun) = begun {
        lines::spawn(inner, &begun, &start.mailbox, held);
    }
}

/// The count of the lines went on: the rows shown get their numbers and stay where they are, a line that was waited for
/// is shown, and the facts are said. A file that changed under it is looked at again, once.
fn tell_count(inner: &Arc<Inner>, start: &Start, taken: &Taken) {
    let Some(bytes) = bytes_of(inner, &taken.file, &taken.zone, &taken.work) else { return };
    let next = {
        let mut state = inner.state.lock_lenient();
        let session = state.viewers.worked_by(start.started).filter(|session| taken.is_asked_by(session));
        session.map_or(Counted::Nothing, Session::after_count)
    };
    match next {
        Counted::Nothing => {}
        Counted::LookAgain => show_again(inner, start, taken),
        Counted::Rows => show_body(inner, start, taken, &bytes),
        Counted::Facts => drop(answer(inner, start, taken, |_| {})),
        Counted::Numbers { turn, from, lines, has_said } => {
            // A read that fails here leaves the rows without numbers: the next one says why.
            let line = lines.number_of(&bytes.until(&turn), from).unwrap_or_default();
            // What took the turn away says the facts.
            let taken = Taken { turn: Some(turn), ..taken.clone() };
            let mut is_new = has_said;
            let changed = change(inner, start, &taken, |session| {
                is_new |= line.is_some_and(|line| session.tell_numbers(line));
            });
            if let Some(state) = changed.filter(|_| is_new) {
                publish(inner, start.started, state);
            }
        }
    }
}

/// The bytes of `file`, whose reads end with `cancel`; `None` for what was not looked at or has none.
fn bytes_of(inner: &Arc<Inner>, file: &Shown, zone: &ZoneKey, cancel: &CancelToken) -> Option<ShownBytes> {
    match (&file.held, file.stamp) {
        (Some(held), _) => Some(ShownBytes::held(held)),
        (None, Some(stamp)) => Some(ShownBytes::of_disk(inner, zone, cancel, file.at.path.clone(), stamp)),
        (None, None) => None,
    }
}

/// Says that no worker could start for the session, unless a reload has started one since: that one's work goes on.
pub(super) fn not_started(inner: &Inner, start: &Start, reason: CoreKey) {
    let taken = {
        let mut state = inner.state.lock_lenient();
        let has_threads = state.viewers.worked_by(start.started).is_none_or(|session| session.has_threads());
        // Taken under the lock that said so: a reload from now on cancels it.
        if has_threads { None } else { taken_in(&mut state, start, &Work::Look) }
    };
    if let Some(taken) = taken {
        fail(inner, start, &taken, core_text(reason));
    }
}

/// The session as it is now, for a work that begins; `None` once it is not the one shown.
pub(super) fn taken(inner: &Inner, start: &Start, work: &Work) -> Option<Taken> {
    taken_in(&mut inner.state.lock_lenient(), start, work)
}

/// `taken`, under the lock.
fn taken_in(state: &mut State, start: &Start, work: &Work) -> Option<Taken> {
    let session = state.viewers.worked_by(start.started)?;
    let zone = state.zones.info(session.file.at.zone)?;
    if *work == Work::Look {
        // Another look may have ended since this one was asked for: nothing it said is left.
        session.file.unread = None;
        session.view.notes = session.file.first_notes();
    }
    Some(Taken {
        work: session.begin_work(),
        mode: (*work == Work::Show).then_some(session.view.mode),
        turn: None,
        name: session.view.name.clone(),
        file: session.file.clone(),
        quick: session.quick,
        zone: zone.key.clone(),
        on_disk: zone.kind.is_on_disk(),
    })
}

/// The facts of what was opened, and what every later read needs: the stamp of a disk's file, the bytes of a phone's.
fn look(inner: &Arc<Inner>, start: &Start, taken: &Taken) {
    if !taken.on_disk {
        look_at_phone(inner, start, taken);
        return;
    }
    match look_at(inner, start, taken) {
        Ok(looked) => {
            tell_look(inner, start, taken, looked, |_| {});
        }
        Err(error) => fail(inner, start, taken, reason_of(error)),
    }
}

/// Publishes what a look found, then the app that opens a folder and what it holds; `also` changes the session with it.
fn tell_look(inner: &Arc<Inner>, start: &Start, taken: &Taken, looked: Looked, also: impl FnOnce(&mut Session)) {
    let folder = matches!(looked.found, Found::Folder).then(|| (looked.at.clone(), looked.zone.clone()));
    let told = answer(inner, start, taken, |session| {
        apply(session, looked);
        also(session);
    });
    if let Some((at, zone)) = folder.filter(|_| told) {
        info::tell_app(inner, start, taken, &at.path);
        count(inner, start, taken, &at, &zone);
    }
}

/// Puts what a look found into the session: the facts are replaced, never added to.
fn apply(session: &mut Session, looked: Looked) {
    session.file.looked = true;
    session.view.facts = looked.facts;
    match looked.found {
        Found::File(stamp) => session.found(stamp),
        Found::Folder => {
            info::set_kind(&mut session.view.facts, VIEWER_KIND_FOLDER);
            session.show_unread(session.info_unread(true));
        }
        Found::Link(reason) => {
            info::set_kind(&mut session.view.facts, VIEWER_KIND_LINK);
            session.show_unread(ViewerBody::Failed { reason });
        }
        Found::LeftAlone { kind, note } => leave_alone(session, kind, note),
    }
}

/// Shows the facts of what the quick view does not read, and why.
fn leave_alone(session: &mut Session, kind: Option<CoreKey>, why: CoreKey) {
    if let Some(kind) = kind {
        info::set_kind(&mut session.view.facts, kind);
    }
    session.show_unread(session.info_unread(false));
    note(session, core_text(why));
}

/// Why the quick view goes no further than the `facts` of an entry: it follows no link, and fetches nothing that is in
/// the cloud, of a folder neither.
fn left_alone(facts: &FileFacts) -> Option<Found> {
    match facts.kind {
        EntryKind::Link => Some(Found::LeftAlone { kind: Some(VIEWER_KIND_LINK), note: VIEWER_NOTE_QUICK_LINK }),
        kind if facts.in_the_cloud => {
            let kind = (kind == EntryKind::Folder).then_some(VIEWER_KIND_FOLDER);
            Some(Found::LeftAlone { kind, note: VIEWER_NOTE_QUICK_CLOUD })
        }
        _ => None,
    }
}

/// What is at the path of the session now. A link is followed only for the user's Open, never by a later look. What a
/// link of a document led to is `Outside` once its path, with every link on it followed, is another one: so it is below
/// the root it was found in, and the stamp taken here holds every later read to it.
fn look_at(inner: &Inner, start: &Start, taken: &Taken) -> Result<Looked, ContentError> {
    let at = &taken.file.at;
    let facts = read(inner, &taken.zone, &taken.work, |content| content.facts(&at.path))?;
    if taken.file.root.is_some() && facts.kind != EntryKind::Link {
        let there = read(inner, &taken.zone, &taken.work, |content| content.resolve(&at.path))?;
        if there != at.path {
            return Err(ContentError::Outside);
        }
    }
    let looked = |found: Found| {
        let followed = taken.file.link.as_ref().map(|_| at.path.as_path());
        let facts = info::facts_of(&taken.name, &facts, facts.link_to.as_deref().or(followed));
        Ok(Looked { at: at.clone(), zone: taken.zone.clone(), facts, found })
    };
    if let Some(found) = left_alone(&facts).filter(|_| taken.quick) {
        return looked(found);
    }
    match facts.kind {
        EntryKind::File => looked(Found::File(facts.stamp)),
        EntryKind::Folder => looked(Found::Folder),
        EntryKind::Link if taken.file.looked => looked(Found::Link(core_text(VIEWER_FAILED_GONE))),
        EntryKind::Link => match read(inner, &taken.zone, &taken.work, |content| content.resolve(&at.path)) {
            Ok(target) => match follow(inner, start, taken, target) {
                Some(target) => look_at(inner, start, &target),
                None => looked(Found::Link(core_text(VIEWER_FAILED_GONE))),
            },
            Err(error) => looked(Found::Link(reason_of(error))),
        },
        EntryKind::Parent => Err(ContentError::NotAFile),
    }
}

/// Where the file or the folder of the session is, looked at again, and its zone; why it is not, as a look says it.
pub(super) fn there_now(inner: &Inner, start: &Start, taken: &Taken) -> Result<(PathBuf, ZoneKey), Text> {
    let looked = look_at(inner, start, taken).map_err(reason_of)?;
    match looked.found {
        Found::File(_) | Found::Folder => Ok((looked.at.path, looked.zone)),
        Found::Link(reason) => Err(reason),
        // Of the quick view alone, which opens no panel.
        Found::LeftAlone { .. } => Err(core_text(VIEWER_FAILED_UNREADABLE)),
    }
}

/// The session goes from the link it was opened on to `target`, the resolved path, under its own name and in its own
/// zone, before anything is read there: that zone's end or eject ends it from now on. `None`, and nothing changed, when
/// no zone holds the path or that zone is leaving, or the work is no answer any more.
fn follow(inner: &Inner, start: &Start, taken: &Taken, target: PathBuf) -> Option<Taken> {
    let mut state = inner.state.lock_lenient();
    let state = &mut *state;
    let zone = state.zones.zone_at(&target).filter(|zone| state.zones.closed(*zone).is_none())?;
    let key = state.zones.info(zone)?.key.clone();
    let session = state.viewers.worked_by(start.started).filter(|session| taken.is_asked_by(session))?;
    session.view.name = name_of(&target);
    session.file.at = Location { zone, path: target };
    session.file.link = Some(taken.name.clone());
    session.file.looked = true;
    session.view.notes = session.file.first_notes();
    Some(Taken {
        work: taken.work.clone(),
        mode: taken.mode,
        turn: None,
        name: session.view.name.clone(),
        file: session.file.clone(),
        quick: taken.quick,
        zone: key,
        on_disk: true,
    })
}

/// The name of what is at `path`; the path itself for a root.
pub(super) fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

/// Counts what the folder `at` holds, unless a network would be walked for it. What could not be read is said in a
/// note, and a folder that could not be listed at all has no figures: it is not empty.
fn count(inner: &Inner, start: &Start, taken: &Taken, at: &Location, zone: &ZoneKey) {
    let is_network = {
        let zones = &inner.state.lock_lenient().zones;
        // A volume mounted at the folder itself is walked too.
        zones.is_network(at.zone) || zones.zone_at(&at.path).is_some_and(|there| zones.is_network(there))
    };
    if is_network {
        return;
    }
    let Some(source) = inner.ports.zones.source(zone) else { return };
    let mut found = Tally::default();
    let walked = walk(&*source, (&inner.readers, zone), &at.path, &taken.work, &mut found, &mut |_| {});
    if walked == Err(Stopped::Cancelled) {
        return;
    }
    let nothing_listed = Tally { unreadable: 1, ..Tally::default() };
    answer(inner, start, taken, |session| {
        if found == nothing_listed {
            note(session, core_text(BREAKDOWN_UNREADABLE));
            return;
        }
        info::set_contents(&mut session.view.facts, &found);
        if found.unreadable > 0 {
            note(session, found.text());
        }
    });
}

/// What the row says of a phone's entry; then the file whole, which every mode needs. The quick view reads no large one.
fn look_at_phone(inner: &Arc<Inner>, start: &Start, taken: &Taken) {
    let facts = info::facts_of_row(&taken.name, taken.file.row);
    let is_folder = taken.file.row.is_some_and(|row| row.kind == EntryKind::Folder);
    let limit = if taken.quick { QUICK_PHONE_LIMIT } else { PHONE_LIMIT };
    let is_large = taken.file.row.and_then(|row| row.size).is_some_and(|size| size.get() > limit);
    let is_left_alone = taken.quick && !is_folder && is_large;
    let told = answer(inner, start, taken, |session| {
        session.file.looked = true;
        session.view.facts = facts;
        if is_folder {
            info::set_kind(&mut session.view.facts, VIEWER_KIND_FOLDER);
            session.show_unread(session.info_unread(false));
        } else if is_left_alone {
            leave_alone(session, None, VIEWER_NOTE_QUICK_PHONE);
        }
    });
    if is_folder || is_left_alone || !told {
        return;
    }
    match read_whole(inner, &taken.zone, &taken.work, &taken.file.at.path, limit) {
        // Nothing of it is seen yet, so nothing is published.
        Ok(bytes) => {
            let held = Some(Arc::new(bytes));
            drop(change(inner, start, taken, |session| session.file.held = held));
        }
        // It is larger than its row says.
        Err(ContentError::TooLarge) if taken.quick => {
            answer(inner, start, taken, |session| leave_alone(session, None, VIEWER_NOTE_QUICK_PHONE));
        }
        Err(error) => fail(inner, start, taken, reason_of(error)),
    }
}

/// What the file is, by its first bytes, and its info; then its picture, when macOS decodes it, or its rows. The first
/// bytes are not read again for another place of its rows. Nothing for what has no bytes to read: it is shown already,
/// or why it is not.
fn show(inner: &Arc<Inner>, start: &Start, taken: &Taken) {
    // Asked for while macOS decoded it: the answer has been told since.
    if taken.mode == Some(ViewerMode::Image) && taken.file.decoding.is_answered() {
        return;
    }
    let Some(bytes) = bytes_of(inner, &taken.file, &taken.zone, &taken.work) else { return };
    let is_read_by_itself = taken.mode.is_some_and(|mode| is_of_rows(mode) || is_of_page(mode));
    if is_read_by_itself && taken.file.text.is_some() {
        show_body(inner, start, taken, &bytes);
        return;
    }
    let looked = head_of(&bytes, &taken.name).and_then(|head| {
        let at = &taken.file.at.path;
        let channel = channel_of(inner, taken, &taken.zone, at, taken.file.stamp, &head)?;
        Ok((head, channel))
    });
    match looked {
        Err(ContentError::Changed) => show_again(inner, start, taken),
        Ok((head, channel)) => {
            if answer(inner, start, taken, |session| tell_head(session, &head, channel)) {
                show_body(inner, start, taken, &bytes);
            }
        }
        Err(error) => fail(inner, start, taken, reason_of(error)),
    }
}

/// A body that could not be read, and the work it was read for.
pub(super) struct Unread {
    pub(super) taken: Taken,
    pub(super) error: ContentError,
}

impl Unread {
    pub(super) fn boxed(taken: Taken, error: ContentError) -> Box<Self> {
        Box::new(Self { taken, error })
    }
}

/// What the mode shown needs beyond the first bytes. A file that changed meanwhile is looked at again.
fn show_body(inner: &Arc<Inner>, start: &Start, taken: &Taken, bytes: &ShownBytes) {
    let read = read_body(inner, start, taken, bytes);
    if matches!(&read, Err(unread) if unread.error == ContentError::Changed) {
        show_again(inner, start, &taken.for_mode(None));
    } else {
        told_body(inner, start, read);
    }
}

/// Draws the picture, reads the document or the rows, whichever is waited for; what could not be read, by the work it
/// was read for.
fn read_body(inner: &Arc<Inner>, start: &Start, taken: &Taken, bytes: &ShownBytes) -> Result<(), Box<Unread>> {
    draw(inner, start, taken, bytes).map_err(|error| Unread::boxed(taken.for_mode(Some(ViewerMode::Image)), error))?;
    pages::show(inner, start, taken, bytes)?;
    read_rows(inner, start, taken, bytes)
}

/// Reads the rows the session waits for, if it waits for some. Another place, another mode and the end of the work end the
/// read between two blocks, and nothing of it is told, a failure neither.
fn read_rows(inner: &Arc<Inner>, start: &Start, taken: &Taken, bytes: &ShownBytes) -> Result<(), Box<Unread>> {
    table::show(inner, start, taken, bytes)?;
    tree::show(inner, start, taken, bytes)?;
    // A file that is no table or no tree is waited for as a text by now.
    let begun = {
        let mut state = inner.state.lock_lenient();
        let session =
            state.viewers.worked_by(start.started).filter(|session| taken.for_mode(None).is_asked_by(session));
        session.and_then(Session::begin_rows)
    };
    let Some(RowsAsked { turn, kind, at, before, lines, marker, whole }) = begun else { return Ok(()) };
    let bytes = bytes.until(&turn);
    let taken = taken.for_turn(kind.mode(), turn);
    // A panic of the disk's adapter is a failed read: the mode may be another one than the work was taken for.
    let read = catch_unwind(AssertUnwindSafe(|| {
        let _first = lines.rows_first();
        let RowsKind::Text(text) = kind else {
            return hex_body(&bytes, &at, before, marker.as_ref()).map(RowsRead::Hex);
        };
        let ViewerPlace::Line { line } = at else {
            return text_body(&bytes, &text, &at, before, marker.as_ref()).map(RowsRead::Text);
        };
        let place = lines.place_of(&bytes, line)?;
        let mut rows = text_body(&bytes, &text, &place, before, marker.as_ref())?;
        // The end is shown for a line that is not there.
        if place != ViewerPlace::End {
            rows.follow_anchor(line);
        }
        Ok(RowsRead::Text(rows))
    }));
    let mut rows = match read.unwrap_or(Err(ContentError::Failed)) {
        Ok(rows) => rows,
        Err(error) => return Err(Unread::boxed(taken, error)),
    };
    if let RowsRead::Text(rows) = &mut rows {
        place_in_whole(whole.as_ref(), &mut rows.body);
    }
    answer(inner, start, &taken, |session| {
        session.tell_rows(rows, at, before, marker.as_ref().map(|marker| &marker.finder));
        if bytes.has_grown() {
            note(session, core_text(VIEWER_NOTE_GROWN));
        }
    });
    Ok(())
}

/// Reads the rows about the place a search found. A file that changed is left to who asks, any other failure is told.
pub(super) fn read_found(inner: &Arc<Inner>, start: &Start, taken: &Taken) -> Result<(), ContentError> {
    let Some(bytes) = taken.bytes(inner, &taken.file, &taken.work) else { return Ok(()) };
    let read = read_rows(inner, start, taken, &bytes);
    if matches!(&read, Err(unread) if unread.error == ContentError::Changed) {
        return Err(ContentError::Changed);
    }
    told_body(inner, start, read);
    Ok(())
}

/// Looks at the picture after the one shown, and gives it out when the window draws it as it is. One that macOS decodes
/// is not prepared: its decoder would take the turn of the next one shown.
fn look_ahead(inner: &Arc<Inner>, start: &Start) -> Option<()> {
    let (path, zone, work) = {
        let mut state = inner.state.lock_lenient();
        let state = &mut *state;
        let around = state.settings.is_on(VIEWER_AROUND_SETTING);
        let session = state.viewers.worked_by(start.started)?;
        let path = session.ahead(state.panels.get(session.view.panel), around)?;
        let zone = state.zones.info(session.file.at.zone).filter(|zone| zone.kind.is_on_disk())?;
        (path, zone.key.clone(), session.begin_work())
    };
    let facts = read(inner, &zone, &work, |content| content.facts(&path)).ok()?;
    // To read a file that is in the cloud alone would fetch it.
    if facts.kind != EntryKind::File || facts.in_the_cloud {
        return None;
    }
    let bytes = ShownBytes::of_disk(inner, &zone, &work, path.clone(), facts.stamp);
    let head = head_of(&bytes, &path.file_name()?.to_string_lossy()).ok()?;
    if !head.is_drawn {
        return None;
    }
    let ahead = channel_to(inner, &zone, &work, &path, &facts.stamp, InTheCloud::Refused).ok()??;
    let mut state = inner.state.lock_lenient();
    let session = state.viewers.worked_by(start.started).filter(|_| !work.is_cancelled())?;
    if session.give_next(path, ahead) {
        super::queue_view(&mut state);
        drop(state);
        inner.send_events();
    }
    Some(())
}

/// Has macOS decode the picture the session waits for, if it waits for one: the file is read whole, its turn comes, and
/// the decoder, which nothing stops, is asked with no reader and no lock held. So a read that hangs keeps no other
/// picture from its turn. Another mode ends the read and the wait, and their bytes go; once the decoder was asked its
/// answer is kept whatever mode is shown by then, unless the session ended or reads the file again.
fn draw(inner: &Arc<Inner>, start: &Start, taken: &Taken, bytes: &ShownBytes) -> Result<(), ContentError> {
    let taken = &taken.for_mode(None);
    let begun = awaits_decoder(&mut inner.state.lock_lenient(), start, taken).map(Session::begin_turn);
    let Some((turn, turns)) = begun else { return Ok(()) };
    let bytes = bytes.until(&turn);
    let whole = match bytes.whole() {
        Ok(whole) => whole,
        // Nobody waits for it any more, also when its mode was left and is back: that asked for it anew.
        Err(_) if turn.is_cancelled() => return Ok(()),
        Err(error) => return Err(error),
    };
    let Some(_permit) = turns.decodes.permit(&turn) else { return Ok(()) };
    // It may have been left, or another mode shown, since the permit was given.
    if awaits_decoder(&mut inner.state.lock_lenient(), start, taken).map(Session::begin_decoding).is_none() {
        return Ok(());
    }
    let decoded = decode(&*inner.ports.previews, &whole);
    drop(whole);
    answer(inner, start, taken, |session| {
        session.tell_decoded(decoded);
        if bytes.has_grown() {
            note(session, core_text(VIEWER_NOTE_GROWN));
        }
    });
    Ok(())
}

/// The session, while it still waits for the work `taken` and shows a picture that is not decoded yet.
fn awaits_decoder<'a>(state: &'a mut State, start: &Start, taken: &Taken) -> Option<&'a mut Session> {
    let session = state.viewers.worked_by(start.started)?;
    (taken.is_asked_by(session) && session.awaits_decoder()).then_some(session)
}

/// Says why the picture could not be read to be decoded, or the rows, in their own mode: another one is not touched, and
/// coming back reads them again.
fn told_body(inner: &Inner, start: &Start, read: Result<(), Box<Unread>>) {
    if let Err(unread) = read {
        fail(inner, start, &unread.taken, reason_of(unread.error));
    }
}

/// What the file gives out: a picture the window draws, from the disk or from what is held of a phone's.
fn channel_of(
    inner: &Inner,
    taken: &Taken,
    zone: &ZoneKey,
    at: &Path,
    stamp: Option<FileStamp>,
    head: &Head,
) -> Result<Option<Channel>, ContentError> {
    if !head.is_drawn {
        return Ok(None);
    }
    match (&taken.file.held, stamp) {
        (Some(whole), _) => Ok(Channel::held(whole, at)),
        (None, Some(stamp)) => {
            // The quick view shows what the cursor is on, which nobody opened.
            let in_the_cloud = if taken.quick { InTheCloud::Refused } else { InTheCloud::Fetched };
            channel_to(inner, zone, &taken.work, at, &stamp, in_the_cloud)
        }
        (None, None) => Ok(None),
    }
}

/// Looks at a file that changed while it was read and answers the same request once more; one that changes again is
/// `failed.changing`, so nothing is read in a loop.
pub(super) fn show_again(inner: &Arc<Inner>, start: &Start, taken: &Taken) {
    let looked = match look_at(inner, start, taken) {
        Ok(looked) => looked,
        Err(error) => return fail(inner, start, taken, reason_of(error)),
    };
    let Found::File(stamp) = looked.found else {
        return tell_look(inner, start, taken, looked, |session| note(session, core_text(VIEWER_NOTE_CHANGED)));
    };
    let bytes = ShownBytes::of_disk(inner, &looked.zone, &taken.work, looked.at.path.clone(), stamp);
    let head = head_of(&bytes, &taken.name).and_then(|head| {
        let channel = channel_of(inner, taken, &looked.zone, &looked.at.path, Some(stamp), &head)?;
        Ok((head, channel))
    });
    let is_told = answer(inner, start, taken, |session| {
        apply(session, looked);
        // The new stamp holds what had grown.
        let grown = core_text(VIEWER_NOTE_GROWN);
        session.view.notes.retain(|note| *note != grown);
        match head {
            Ok((head, channel)) => {
                note(session, core_text(VIEWER_NOTE_CHANGED));
                tell_head(session, &head, channel);
            }
            Err(error) => {
                session.give_out(None);
                session.view.body = ViewerBody::Failed { reason: reason_of(error) };
            }
        }
    });
    if is_told {
        told_body(inner, start, read_body(inner, start, taken, &bytes));
    }
}

fn head_of(bytes: &ShownBytes, name: &str) -> Result<Head, ContentError> {
    let head = bytes.read_at(0, u32::try_from(HEAD_BYTES).unwrap_or(u32::MAX))?;
    // Fewer bytes than asked for are the file to its end.
    let read = u64::try_from(head.len()).unwrap_or(u64::MAX);
    let whole = read < HEAD_BYTES || read == bytes.size();
    let kind = detect(&head, whole, name);
    let text = TextShown::of(kind, &head, whole);
    let mut size = size_of(kind, &head);
    // A JPEG's frame may lie behind what was read.
    let has_header = !matches!(kind, FileKind::Picture(PictureKind::Svg | PictureKind::System));
    if size.is_none() && has_header && matches!(kind, FileKind::Picture(_)) && read < bytes.size() {
        size = size_of(kind, &bytes.read_at(0, PICTURE_HEAD)?);
    }
    let language = language_of(name, &first_line(&head, text.encoding()));
    let mut is_drawn = is_drawn(kind, size, bytes.size());
    // Of an SVG alone all of it is looked at: its first bytes do not say what it copies.
    let refusal = match kind {
        FileKind::Picture(PictureKind::Svg) if is_drawn => refusal_of(kind, &bytes.whole()?),
        _ => None,
    };
    is_drawn &= refusal.is_none();
    Ok(Head { kind, size, is_drawn, refusal, text, language, len: bytes.size(), grown: bytes.has_grown() })
}

/// The first line of a file whose first bytes are `head`, as far as a `#!` line is long.
fn first_line(head: &[u8], encoding: TextEncoding) -> String {
    let text = encoding.decode(head.get(..FIRST_LINE_BYTES).unwrap_or(head));
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    text.lines().next().unwrap_or_default().to_owned()
}

fn tell_head(session: &mut Session, head: &Head, channel: Option<Channel>) {
    session.file.kind = Some(head.kind);
    session.file.text = Some(head.text);
    session.file.language = head.language;
    // What macOS answered of this file holds: it is asked once, whatever mode reads the file again.
    if !session.file.decoding.is_answered() {
        session.give_out(channel);
        session.file.size = head.size;
        let is_decoded = is_decoded(head.kind, head.size, head.len);
        session.file.decoding = if is_decoded { Decoding::Waiting } else { Decoding::None };
    }
    info::set_kind(&mut session.view.facts, info::kind_key(head.kind));
    info::set_dimensions(&mut session.view.facts, session.file.size);
    if let Some(text) = session.file.reads_as().filter(|_| is_text(head.kind)) {
        info::set_encoding(&mut session.view.facts, &text);
    }
    session.file.tell_not_drawn(head.refusal.as_ref());
    session.offer_modes();
    session.file.awaits_rows = is_of_rows(session.view.mode);
    if let Some(body) = session.at_hand() {
        session.view.body = body;
    } else if session.awaits_decoder() || is_of_page(session.view.mode) {
        session.view.body = ViewerBody::Opening;
    } else if session.file.awaits_rows {
        // The rows of a file that changed stay until the new ones are read, so they do not go and come back.
        let is_shown = matches!(
            (session.view.mode, &session.view.body),
            (ViewerMode::Text, ViewerBody::Text(_)) | (ViewerMode::Hex, ViewerBody::Hex(_))
        );
        if !is_shown {
            session.view.body = ViewerBody::Opening;
        }
    } else {
        session.view.body = session.info();
    }
    session.ask_preview();
    if head.grown {
        note(session, core_text(VIEWER_NOTE_GROWN));
    }
}

/// Adds the note once.
pub(super) fn note(session: &mut Session, note: Text) {
    if !session.view.notes.contains(&note) {
        session.view.notes.push(note);
    }
}

pub(super) fn reason_of(error: ContentError) -> Text {
    let key = match error {
        ContentError::NotFound => VIEWER_FAILED_GONE,
        ContentError::PermissionDenied => VIEWER_FAILED_PERMISSION,
        ContentError::Changed => VIEWER_FAILED_CHANGING,
        ContentError::TooLarge => {
            let limit = TextArg::Size(ByteSize::new(PHONE_LIMIT));
            return core_text(VIEWER_FAILED_PHONE_TOO_LARGE).with("limit", limit);
        }
        ContentError::NotAFile | ContentError::Failed | ContentError::Outside => VIEWER_FAILED_UNREADABLE,
    };
    core_text(key)
}

/// Says why the file cannot be shown; its facts stay. After a look that failed no mode has anything to read.
pub(super) fn fail(inner: &Inner, start: &Start, taken: &Taken, reason: Text) {
    answer(inner, start, taken, |session| {
        session.file.looked = true;
        let body = ViewerBody::Failed { reason };
        if taken.mode.is_none() {
            session.show_unread(body);
        } else if taken.turn.is_some() {
            // The rows alone could not be read: a picture that is given out is still one.
            session.drop_rows();
            session.view.body = body;
        } else {
            session.give_nothing();
            session.view.body = body;
        }
    });
}

impl Taken {
    /// The same work for `mode` alone, or for whatever mode is shown.
    pub(super) fn for_mode(&self, mode: Option<ViewerMode>) -> Self {
        Self { mode, turn: None, ..self.clone() }
    }

    /// The same work for what `mode` alone needs, until `turn` is taken away.
    pub(super) fn for_turn(&self, mode: ViewerMode, turn: CancelToken) -> Self {
        Self { mode: Some(mode), turn: Some(turn), ..self.clone() }
    }

    /// The bytes of `file`, the one of this work, whose reads end with `cancel`.
    pub(super) fn bytes(&self, inner: &Arc<Inner>, file: &Shown, cancel: &CancelToken) -> Option<ShownBytes> {
        bytes_of(inner, file, &self.zone, cancel)
    }

    /// Under the lock: whether the session still waits for this work: it was not cancelled since, nor, for a work of
    /// one mode, asked to show another, nor, for one of rows, those of another place.
    pub(super) fn is_asked_by(&self, session: &Session) -> bool {
        !self.work.is_cancelled()
            && self.turn.as_ref().is_none_or(|turn| !turn.is_cancelled())
            && self.mode.is_none_or(|mode| mode == session.view.mode)
    }
}

/// Changes the session, only while it is the one shown and still waits for the work `taken`; the state's lock, still
/// held, when it did.
pub(super) fn change<'a>(
    inner: &'a Inner,
    start: &Start,
    taken: &Taken,
    change: impl FnOnce(&mut Session),
) -> Option<MutexGuard<'a, State>> {
    let mut state = inner.state.lock_lenient();
    change(state.viewers.worked_by(start.started).filter(|session| taken.is_asked_by(session))?);
    Some(state)
}

/// Changes the session and publishes its view, by `change`: looked at under the lock that queues the event, so no late
/// answer follows a close, a newer file, a reload or another mode. Whether it did.
pub(super) fn answer(inner: &Inner, start: &Start, taken: &Taken, how: impl FnOnce(&mut Session)) -> bool {
    let Some(state) = change(inner, start, taken, how) else { return false };
    publish(inner, start.started, state);
    true
}

/// Publishes the view of the session started as `started`, which was changed under this lock.
pub(super) fn publish(inner: &Inner, started: ViewerId, mut state: MutexGuard<'_, State>) {
    if let Some(viewer) = state.viewers.worked_by(started).map(|session| session.view.viewer) {
        super::queue_view_of(&mut state, viewer);
    }
    drop(state);
    inner.send_events();
}
