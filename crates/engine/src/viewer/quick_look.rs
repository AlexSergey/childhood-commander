//! The Quick Look panel of macOS on the file shown. The desktop is asked by one thread at a time and with no lock held:
//! whoever changes what is shown comes here after it, and the thread that is at it already does what is left. So a
//! panel that opens after its file has gone is closed all the same.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{
    CommandError, ContentError, DesktopError, VIEWER_QUICK_LOOK_FAILED, VIEWER_QUICK_LOOK_PHONE, ViewerId, ZoneKey,
    core_text,
};

use super::session::{Session, Start, Work};
use super::worker::{Taken, answer, change, reason_of, there_now};
use super::{Viewers, links, queue_view};
use crate::engine::Inner;
use crate::readers::Reading;
use crate::state::State;

/// The panel as far as it is known here: the user may have closed it since, and nobody tells.
#[derive(Debug, Default)]
pub(super) struct Panel {
    /// What it is to show, until a thread takes it.
    asked: Option<Look>,
    /// What it was opened on.
    open: Option<Look>,
    /// Whether a thread is asking the desktop.
    is_told: bool,
}

/// A file or a folder in the panel, the viewer it was opened from and the zone it is read from.
#[derive(Clone, Debug)]
struct Look {
    viewer: ViewerId,
    path: PathBuf,
    zone: ZoneKey,
}

/// What the desktop is to be asked.
enum Act {
    Show(Look),
    Close(Look),
}

impl Act {
    fn zone(&self) -> &ZoneKey {
        let (Self::Show(look) | Self::Close(look)) = self;
        &look.zone
    }
}

impl Viewers {
    /// What the desktop is to be asked now, for the calling thread alone until `told`; `None` when nothing is left or
    /// another thread is at it. A panel belongs to the viewer it was opened from: once that is not shown it goes.
    fn next_act(&mut self) -> Option<Act> {
        if self.panel.is_told {
            return None;
        }
        let asked = self.panel.asked.take().filter(|look| self.current(look.viewer).is_some());
        let act = match (asked, self.panel.open.clone()) {
            (Some(look), _) => Act::Show(look),
            (None, Some(open)) if self.current(open.viewer).is_none() => Act::Close(open),
            (None, _) => return None,
        };
        self.panel.is_told = true;
        Some(act)
    }

    /// The desktop answered: `is_done` of `act`.
    fn told(&mut self, act: Act, is_done: bool) {
        self.panel.is_told = false;
        match act {
            Act::Show(look) if is_done => self.panel.open = Some(look),
            // What was open before may be still.
            Act::Show(_) => {}
            Act::Close(_) => self.panel.open = None,
        }
    }
}

/// Has the desktop show what is asked for, and close the panel whose file is not shown any more; with no lock held. The
/// thread counts as a reader of the zone while it does, though it reads nothing: an eject waits for it, as macOS reads
/// the file for the panel.
pub(crate) fn settle(inner: &Inner) {
    let mut _held = None;
    while let Some((act, reading)) = begin(inner) {
        // The one before is let go only now: between a panel that opened and its close the zone is never free.
        _held = Some(reading);
        let desktop = &inner.ports.desktop;
        // A panic of the desktop's is a panel that did not open.
        let done = catch_unwind(AssertUnwindSafe(|| match &act {
            Act::Show(look) => desktop.show_quick_look(&look.path),
            Act::Close(_) => {
                desktop.close_quick_look();
                Ok(())
            }
        }));
        let is_done = done.unwrap_or(Err(DesktopError::Failed)).is_ok();
        let failed = match &act {
            Act::Show(look) if !is_done => Some(look.viewer),
            Act::Show(_) | Act::Close(_) => None,
        };
        inner.state.lock_lenient().viewers.told(act, is_done);
        if let Some(viewer) = failed {
            links::say(inner, viewer, VIEWER_QUICK_LOOK_FAILED);
        }
    }
}

fn begin(inner: &Inner) -> Option<(Act, Reading)> {
    let mut state = inner.state.lock_lenient();
    let act = state.viewers.next_act()?;
    // Under the lock: whoever closes the viewer after this finds the reader.
    let reading = inner.readers.enter(act.zone());
    Some((act, reading))
}

/// `ViewerRequest::QuickLook`, under the lock: the worker looks whether the file is there first.
pub(super) fn ask(state: &mut State, viewer: ViewerId) -> Result<(), CommandError> {
    let session = state.viewers.current(viewer).ok_or(CommandError::UnknownViewer)?;
    if state.zones.info(session.zone()).is_some_and(|zone| zone.kind.is_on_disk()) {
        session.ask_quick_look();
    } else {
        session.view.said = Some(core_text(VIEWER_QUICK_LOOK_PHONE));
        queue_view(state);
    }
    Ok(())
}

/// Opens the panel on what is at the path of the session now, or says why not: what is shown stays.
pub(super) fn run(inner: &Arc<Inner>, start: &Start, taken: &Taken) {
    let taken = &taken.for_mode(None);
    // A panic of the disk's adapter is a failed look.
    let there = catch_unwind(AssertUnwindSafe(|| there_now(inner, start, taken)))
        .unwrap_or_else(|_| Err(reason_of(ContentError::Failed)));
    match there {
        Ok((path, zone)) => {
            let mut viewer = None;
            let changed = change(inner, start, taken, |session: &mut Session| viewer = Some(session.view.viewer));
            let (Some(mut state), Some(viewer)) = (changed, viewer) else { return };
            state.viewers.panel.asked = Some(Look { viewer, path, zone });
            drop(state);
            settle(inner);
        }
        Err(reason) => {
            answer(inner, start, taken, |session| session.view.said = Some(reason));
        }
    }
}

impl Session {
    /// Has the worker open the panel, before what macOS is asked for the info and before the walk of a folder: each may
    /// take long, and is begun anew after it. Of what is shown nothing changes by that.
    fn ask_quick_look(&mut self) {
        let is_walked = self.is_walked();
        if is_walked {
            self.stop_work();
        } else if self.awaits_preview() {
            self.stop_turn();
        }
        self.mailbox.put(Work::QuickLook);
        if is_walked {
            self.mailbox.put(Work::Look);
            self.mailbox.put(Work::Show);
        } else {
            self.ask_preview();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use commander_core::{CancelToken, PanelId, ViewerRequest};
    use commander_testing::{FakeContent, FakeDesktop, FakePreviews, Node};

    use super::*;
    use crate::engine::LIMITS;
    use crate::testing::{Setup, cursor_on, engine_with_mac, home, open_left};

    /// `a.txt` of `home` open in the viewer over `desktop`, with its zone.
    fn opened(desktop: &Arc<FakeDesktop>) -> (Setup, ViewerId, ZoneKey) {
        let content = Arc::new(FakeContent::new());
        content.put(&home().join("a.txt"), b"hello");
        let previews = Arc::new(FakePreviews::of(8, 6));
        let setup = engine_with_mac(&[Node::File("home/a.txt", 5)], content, previews, Arc::clone(desktop), LIMITS);
        assert!(setup.engine.wait_idle(Duration::from_secs(10)));
        cursor_on(&setup, "a.txt");
        open_left(&setup);
        let viewer = setup.engine.snapshot().unwrap().viewer.unwrap().viewer;
        let state = setup.engine.inner().state.lock_lenient();
        let zone = state.zones.info(state.panels.get(PanelId::Left).location().zone).unwrap().key.clone();
        drop(state);
        (setup, viewer, zone)
    }

    mod negative {
        use super::*;

        #[test]
        fn what_was_asked_for_a_viewer_that_closed_since_is_not_shown() {
            let (setup, viewer, zone) = opened(&Arc::new(FakeDesktop::new()));
            setup.engine.viewer(ViewerRequest::Close).unwrap();
            let mut state = setup.engine.inner().state.lock_lenient();
            state.viewers.panel.asked = Some(Look { viewer, path: home().join("a.txt"), zone });

            assert!(state.viewers.next_act().is_none());
        }

        #[test]
        fn one_thread_at_a_time_asks_the_desktop() {
            let (setup, viewer, zone) = opened(&Arc::new(FakeDesktop::new()));
            let mut state = setup.engine.inner().state.lock_lenient();
            let look = Look { viewer, path: home().join("a.txt"), zone };
            state.viewers.panel.asked = Some(look.clone());
            let act = state.viewers.next_act().unwrap();
            state.viewers.panel.asked = Some(look);

            assert!(state.viewers.next_act().is_none());

            state.viewers.told(act, true);
            assert!(state.viewers.next_act().is_some(), "what is left is done after");
        }

        #[test]
        fn an_eject_waits_for_a_panel_that_is_being_opened() {
            let (desktop, gate) = FakeDesktop::held();
            let desktop = Arc::new(desktop);
            let (setup, viewer, zone) = opened(&desktop);
            setup.engine.viewer(ViewerRequest::QuickLook { viewer }).unwrap();
            assert!(gate.wait_until_reached());
            let inner = setup.engine.inner();
            let is_left = |limit| inner.readers.wait(std::slice::from_ref(&zone), limit, &CancelToken::new());

            setup.engine.viewer(ViewerRequest::Close).unwrap();

            assert!(!is_left(Duration::ZERO), "macOS may be reading the file");
            gate.open();
            assert!(is_left(Duration::from_secs(10)));
            assert_eq!(desktop.panel(), [Some(home().join("a.txt")), None], "it is closed before the zone is free");
        }
    }
}
