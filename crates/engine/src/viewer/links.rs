//! The links of a document and of a page: a file of its folder is shown in its place, with a way back; an address of
//! the web is asked about first; any other is said not to be opened. The one way of the app to hand an address to
//! another program.

use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    Address, CommandError, ContentError, CoreKey, DesktopError, Location, QuestionId, Text, VIEWER_FAILED_GONE,
    VIEWER_LINK_FAILED, VIEWER_LINK_MAIL_FAILED, VIEWER_LINK_OUTSIDE, VIEWER_LINK_REFUSED, ViewerBody, ViewerId,
    ViewerMode, ZoneId, core_text, is_mail_address, open_address_question, read_address,
};

use super::channel::{FILES, LINKS, below_token, number_of};
use super::queue_view;
use super::quick_look::settle;
use super::reader::{item_of, read};
use super::session::{Left, Row, Session, Start, spawn};
use super::worker::{Taken, answer, change, publish, reason_of};
use crate::engine::Inner;
use crate::questions::{Asker, Pending};
use crate::state::State;

/// How many files the way back holds; the oldest is dropped.
pub(crate) const VIEWER_BACK: usize = 32;

/// The name of the thread that has an address opened.
const THREAD_NAME: &str = "commander-viewer-open";

/// Who asks before the browser is opened: the file shown, and the address its question names.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct AddressAsk {
    pub(crate) viewer: ViewerId,
    pub(crate) address: String,
}

/// Prints how long the address is: it is the content of a file.
impl fmt::Debug for AddressAsk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddressAsk").field("viewer", &self.viewer).field("address", &self.address.len()).finish()
    }
}

/// A file that a link names, until the worker looked for it: `path` below the resolved folder `root`.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Wish {
    pub(super) root: PathBuf,
    pub(super) path: PathBuf,
}

/// Prints how long the path is: it is the content of a file.
impl fmt::Debug for Wish {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Wish").field("path", &self.path.as_os_str().len()).finish_non_exhaustive()
    }
}

/// The files that links led on from, the last one last.
#[derive(Debug, Default)]
pub(super) struct WayBack(Vec<Left>);

impl WayBack {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn push(&mut self, left: Left) {
        if self.0.len() == VIEWER_BACK {
            self.0.remove(0);
        }
        self.0.push(left);
    }

    pub(super) fn pop(&mut self) -> Option<Left> {
        self.0.pop()
    }

    /// Drops the files of every zone that `is_gone`; whether there was one.
    pub(super) fn drop_zones(&mut self, is_gone: impl Fn(ZoneId) -> bool) -> bool {
        let before = self.0.len();
        self.0.retain(|left| !is_gone(left.zone()));
        self.0.len() != before
    }
}

/// `ViewerRequest::Follow`, under the lock. `UnknownViewer` for a number that is no link of the document shown.
pub(super) fn follow(state: &mut State, viewer: ViewerId, link: u32) -> Result<(), CommandError> {
    let session = state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?;
    let address = session.link(link).ok_or(CommandError::UnknownViewer)?;
    go(state, viewer, address)
}

/// Under the lock: goes where `address` leads to from the document shown, or asks whether to. It reads nothing itself:
/// a file is looked for by the worker, and the last press is the one that counts.
pub(super) fn go(state: &mut State, viewer: ViewerId, address: Address) -> Result<(), CommandError> {
    let session = state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?;
    session.following = None;
    match address {
        // The window goes there itself.
        Address::Here { .. } => {}
        Address::Inside { path, .. } => session.look_for(path),
        Address::Web { address } => ask(state, viewer, address)?,
        Address::Refused => {
            session.view.said = Some(core_text(VIEWER_LINK_REFUSED));
            queue_view(state);
        }
    }
    Ok(())
}

/// Whether an address is asked about, or is being opened: no other one is asked about then.
fn is_asking(state: &State) -> bool {
    state.viewers.is_opening || state.questions.address_asked().is_some()
}

/// Asks whether the browser is to open `address`; nothing while another one is asked about, or is being opened.
fn ask(state: &mut State, viewer: ViewerId, address: String) -> Result<(), CommandError> {
    if is_asking(state) {
        return Ok(());
    }
    let id = QuestionId::new(state.question_ids.next()?);
    let question = open_address_question(&address);
    let asker = Asker::OpenAddress(AddressAsk { viewer, address });
    if let Some(asked) = state.questions.push(Pending::own(id, asker, question)) {
        state.queue(asked);
    }
    Ok(())
}

/// Under the lock, with each view that is published: a question about an address ends once its file is not the one
/// shown.
pub(super) fn end_old_question(state: &mut State) {
    let shown = state.viewers.open().map(|session| session.view.viewer);
    let Some(ask) = state.questions.address_asked().filter(|ask| Some(ask.viewer) != shown).cloned() else { return };
    for event in state.questions.purge(&Asker::OpenAddress(ask)) {
        state.queue(event);
    }
}

/// `ViewerRequest::Back`, under the lock: the file left last, in its mode; nothing without one. A worker to start when
/// the session has none that takes the work.
pub(super) fn back(state: &mut State, viewer: ViewerId) -> Result<Option<Start>, CommandError> {
    if !state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?.can_go_back() {
        return Ok(None);
    }
    let next = ViewerId::new(state.viewer_ids.next()?);
    let start = state.viewers.go_back(next);
    queue_view(state);
    Ok(start)
}

/// What an address asked for by a frame is to the page shown. No `Debug`: it holds words of the file.
#[derive(PartialEq, Eq)]
pub(crate) enum Click {
    /// The page itself, at any fragment.
    Here,
    /// A link to the web: its place in the session's list.
    Link(usize),
    /// `<rest>` of `f/<rest>`, as it came.
    Inside(String),
    /// Nothing of this page.
    Nothing,
}

/// Pure. `page`: `ViewerBody::Html.address` of the page shown, whose token is the only one that counts. What is written
/// otherwise than the engine and `make_safe` write it is not taken for the same.
pub(crate) fn read_click(page: &str, address: &str) -> Click {
    if address.split_once('#').map_or(address, |(before, _)| before) == page {
        return Click::Here;
    }
    match below_token(page, address) {
        Some((FILES, rest)) => Click::Inside(rest.to_owned()),
        Some((LINKS, number)) => {
            number_of(number).and_then(|number| usize::try_from(number).ok()).map_or(Click::Nothing, Click::Link)
        }
        _ => Click::Nothing,
    }
}

/// `Engine::page_navigates`, under the lock: the page of the full viewer and that of the quick view are gone to. A click
/// is handed over in the full viewer alone: no link of the quick view's page leads anywhere. A click on a link to the
/// web is not handed over while another address is asked about: a page that asks again and again leaves none that would
/// be asked once that is answered.
pub(super) fn navigate(state: &mut State, address: &str) -> bool {
    if state.viewers.pages().any(|page| read_click(page, address) == Click::Here) {
        return true;
    }
    let is_asking = is_asking(state);
    let Some(session) = state.viewers.open() else { return false };
    let ViewerBody::Html { address: page } = &session.view.body else { return false };
    let click = read_click(page, address);
    if let Some(address) = meaning_of(session, click)
        && !(is_asking && matches!(address, Address::Web { .. }))
    {
        session.click(address);
    }
    false
}

/// What a click in the page of `session` means; `None` for nothing. The path is relative to the root, and never the
/// start of an address: a file may be named `https:`.
fn meaning_of(session: &Session, click: Click) -> Option<Address> {
    let root = Path::new("");
    match click {
        Click::Link(number) => session.page_link(number).map(|link| read_address(root, link)),
        Click::Inside(rest) => Some(read_address(root, &format!("./{rest}"))),
        Click::Here | Click::Nothing => None,
    }
}

/// Goes where the click `number` in the page leads to, as a link of a document does, unless it counts no more.
pub(super) fn click(inner: &Inner, start: &Start, taken: &Taken, number: u64, address: Address) {
    let mut viewer = None;
    let changed = change(inner, start, taken, |session| {
        viewer = session.take_click(number).then_some(session.view.viewer);
    });
    let (Some(mut state), Some(viewer)) = (changed, viewer) else { return };
    // It fails only when there is no number left for a question: then nothing is asked.
    let _nothing_asked = go(&mut state, viewer, address);
    drop(state);
    inner.send_events();
}

/// What a link was found to lead to.
struct Found {
    path: PathBuf,
    /// What a phone says of it.
    row: Option<Row>,
}

/// Looks for the file a link names, and shows it in place of the document; what it is not is said there. Of a file that
/// is refused nothing is read.
pub(super) fn run(inner: &Arc<Inner>, start: &Start, taken: &Taken) {
    let mut wish = None;
    drop(change(inner, start, taken, |session| wish.clone_from(&session.following)));
    let Some(wish) = wish else { return };
    // A panic of the disk's adapter is a failed look.
    let found = catch_unwind(AssertUnwindSafe(|| look_for(inner, taken, &wish)))
        .unwrap_or_else(|_| Err(reason_of(ContentError::Failed)))
        .and_then(|found| turn(inner, start, taken, &wish, found));
    if let Err(reason) = found {
        answer(inner, start, taken, |session| {
            // Another press since is answered by itself.
            if session.following.take_if(|following| *following == wish).is_some() {
                session.view.said = Some(reason);
            }
        });
    }
}

/// What is there now, on the disk with every link followed: it is what is opened, so it is what must be below the root.
fn look_for(inner: &Inner, taken: &Taken, wish: &Wish) -> Result<Found, Text> {
    let path = wish.root.join(&wish.path);
    if !taken.on_disk {
        let item = item_of(inner, &taken.zone, &taken.work, &path).map_err(reason_of)?;
        let row = Row { kind: item.kind, size: Some(item.size), modified: item.modified };
        return Ok(Found { path, row: Some(row) });
    }
    let path = read(inner, &taken.zone, &taken.work, |content| content.resolve(&path)).map_err(reason_of)?;
    if path.starts_with(&wish.root) { Ok(Found { path, row: None }) } else { Err(core_text(VIEWER_LINK_OUTSIDE)) }
}

/// Shows what was found, while the session still waits for it. The document's token is dead before that is published.
fn turn(inner: &Arc<Inner>, start: &Start, taken: &Taken, wish: &Wish, found: Found) -> Result<(), Text> {
    let gone = || core_text(VIEWER_FAILED_GONE);
    let Some(mut state) = change(inner, start, taken, |_| {}) else { return Ok(()) };
    let started = {
        let state = &mut *state;
        let Some(session) =
            state.viewers.worked_by(start.started).filter(|session| session.following.as_ref() == Some(wish))
        else {
            return Ok(());
        };
        // Another volume may be mounted below the root.
        let zone = if taken.on_disk {
            let zone = state.zones.zone_at(&found.path).filter(|zone| state.zones.closed(*zone).is_none());
            zone.ok_or_else(gone)?
        } else {
            session.file.at.zone
        };
        let viewer = ViewerId::new(state.viewer_ids.next().map_err(|_| reason_of(ContentError::Failed))?);
        session.follow_to(viewer, Location { zone, path: found.path }, wish.root.clone(), found.row)
    };
    publish(inner, start.started, state);
    if let Some(started) = started {
        spawn(inner, started);
    }
    settle(inner);
    Ok(())
}

/// Under the lock, once the user said Open: no other address is asked about until this one is opened, so no threads
/// pile up.
pub(crate) fn begin_opening(state: &mut State) {
    state.viewers.is_opening = true;
}

/// Its `Drop` tells that the address is opened, or is not, whether the thread returned, panicked or never began. It
/// takes the state's lock: it is never dropped under it.
struct Opening(Arc<Inner>);

impl Drop for Opening {
    fn drop(&mut self) {
        self.0.state.lock_lenient().viewers.is_opening = false;
    }
}

/// After Open, with the lock released: the browser gets the very address that was asked about, from a thread of its
/// own. That it did not open is said while the file is still shown.
pub(crate) fn open_answered(inner: &Arc<Inner>, ask: AddressAsk) {
    let viewer = ask.viewer;
    let failed = if is_mail_address(&ask.address) { VIEWER_LINK_MAIL_FAILED } else { VIEWER_LINK_FAILED };
    let opening = Opening(Arc::clone(inner));
    let working = Arc::clone(inner);
    let work = move || {
        let open = AssertUnwindSafe(|| working.ports.desktop.open_address(&ask.address));
        let opened = catch_unwind(open).unwrap_or(Err(DesktopError::Failed));
        drop(opening);
        if opened.is_err() {
            say(&working, viewer, failed);
        }
    };
    if inner.workers.spawn(THREAD_NAME, work).is_err() {
        say(inner, viewer, failed);
    }
}

/// Says `what` of the file `viewer`, while it is shown in the full viewer.
pub(super) fn say(inner: &Inner, viewer: ViewerId, what: CoreKey) {
    let mut state = inner.state.lock_lenient();
    let Some(session) = state.viewers.current(viewer) else { return };
    session.view.said = Some(core_text(what));
    queue_view(&mut state);
    drop(state);
    inner.send_events();
}

impl Session {
    /// Where the link `number` of the document leads to, while that is shown.
    fn link(&self, number: u32) -> Option<Address> {
        self.file.paged.link(number).filter(|_| self.view.mode == ViewerMode::Markdown)
    }
}

#[cfg(test)]
mod tests;
