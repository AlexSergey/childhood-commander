//! A Mac whose clipboard is a list, whose browser is another one, and whose Quick Look panel is a third.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use commander_core::{CancelToken, Desktop, DesktopError};

use crate::Gate;
use crate::lock::locked;

/// How long `wait_until_panel_did` waits before it gives up: a guard, never a timing assumption.
const GUARD: Duration = Duration::from_secs(10);

/// Keeps every text put on its clipboard, every address its browser was to open and all that its Quick Look panel did,
/// or does none of it.
#[derive(Default)]
pub struct FakeDesktop {
    fails: Option<DesktopError>,
    gate: Option<Arc<Gate>>,
    copied: Mutex<Vec<String>>,
    opened: Mutex<Vec<String>>,
    panel: Mutex<Vec<Option<PathBuf>>>,
    panel_changed: Condvar,
    app: Option<String>,
}

/// Prints how many texts and addresses there are, never one of them.
impl fmt::Debug for FakeDesktop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeDesktop")
            .field("fails", &self.fails)
            .field("copied", &locked(&self.copied).len())
            .field("opened", &locked(&self.opened).len())
            .finish_non_exhaustive()
    }
}

impl FakeDesktop {
    /// Does all it is asked, with an empty clipboard.
    pub fn new() -> Self {
        Self::default()
    }

    /// Does nothing it is asked.
    pub fn failing() -> Self {
        Self { fails: Some(DesktopError::Failed), ..Self::default() }
    }

    /// Refuses all it is asked, as the app does in a sandbox.
    pub fn refusing() -> Self {
        Self { fails: Some(DesktopError::Refused), ..Self::default() }
    }

    /// `failing`, each act once the gate returned opens.
    pub fn failing_when_open() -> (Self, Arc<Gate>) {
        let (held, gate) = Self::held();
        (Self { fails: Some(DesktopError::Failed), ..held }, gate)
    }

    /// Each act waits at the gate returned, and is done once it opens.
    pub fn held() -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        (Self { gate: Some(Arc::clone(&gate)), ..Self::default() }, gate)
    }

    /// Every file and folder opens with the app `name`; without it none has one.
    #[must_use]
    pub fn with_app(mut self, name: &str) -> Self {
        self.app = Some(name.to_owned());
        self
    }

    /// The texts put on the clipboard, in order.
    pub fn copied(&self) -> Vec<String> {
        locked(&self.copied).clone()
    }

    /// The addresses the browser opened, in order: any text, as this one checks none.
    pub fn opened(&self) -> Vec<String> {
        locked(&self.opened).clone()
    }

    /// What its Quick Look panel did, in order: a file it showed, `None` for a close asked for, also one of a panel
    /// that is not open.
    pub fn panel(&self) -> Vec<Option<PathBuf>> {
        locked(&self.panel).clone()
    }

    /// Waits until its panel did `count` things; `false` when it did not within the guard.
    pub fn wait_until_panel_did(&self, count: usize) -> bool {
        let panel = locked(&self.panel);
        let waited = self.panel_changed.wait_timeout_while(panel, GUARD, |panel| panel.len() < count);
        waited.unwrap_or_else(PoisonError::into_inner).0.len() >= count
    }

    fn panel_does(&self, what: Option<PathBuf>) {
        locked(&self.panel).push(what);
        self.panel_changed.notify_all();
    }

    /// Waits at the gate, then fails or does it.
    fn act(&self) -> Result<(), DesktopError> {
        if let Some(gate) = &self.gate {
            gate.wait_or_cancel(&CancelToken::new());
        }
        self.fails.map_or(Ok(()), Err)
    }
}

impl Desktop for FakeDesktop {
    fn copy_text(&self, text: &str) -> Result<(), DesktopError> {
        self.act()?;
        locked(&self.copied).push(text.to_owned());
        Ok(())
    }

    fn open_address(&self, address: &str) -> Result<(), DesktopError> {
        self.act()?;
        locked(&self.opened).push(address.to_owned());
        Ok(())
    }

    fn default_app(&self, _: &Path) -> Option<String> {
        self.app.clone()
    }

    fn show_quick_look(&self, path: &Path) -> Result<(), DesktopError> {
        self.act()?;
        self.panel_does(Some(path.to_owned()));
        Ok(())
    }

    /// Neither waits at the gate nor fails: nobody hears of it.
    fn close_quick_look(&self) {
        self.panel_does(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn a_failing_one_keeps_nothing() {
            let desktop = FakeDesktop::failing();

            assert_eq!(desktop.copy_text("a"), Err(DesktopError::Failed));

            assert_eq!(desktop.copied(), [""; 0]);
        }

        #[test]
        fn a_refusing_one_opens_nothing() {
            let desktop = FakeDesktop::refusing();

            assert_eq!(desktop.open_address("https://ok.example"), Err(DesktopError::Refused));

            assert_eq!(desktop.opened(), [""; 0]);
        }

        #[test]
        fn a_panel_that_does_not_open_shows_nothing() {
            for (desktop, error) in
                [(FakeDesktop::failing(), DesktopError::Failed), (FakeDesktop::refusing(), DesktopError::Refused)]
            {
                assert_eq!(desktop.show_quick_look(Path::new("/a")), Err(error));

                assert_eq!(desktop.panel(), []);
            }
        }

        #[test]
        fn a_held_one_does_nothing_before_the_gate_opens() {
            let (desktop, gate) = FakeDesktop::held();
            std::thread::scope(|scope| {
                let act = scope.spawn(|| desktop.copy_text("a"));
                let was_reached = gate.wait_until_reached();
                let before = desktop.copied();
                gate.open();

                assert!(was_reached);
                assert_eq!(before, [""; 0]);
                assert_eq!(act.join().unwrap(), Ok(()));
            });
            assert_eq!(desktop.copied(), ["a"]);
        }

        #[test]
        fn no_text_is_printed() {
            let desktop = FakeDesktop::new();
            desktop.copy_text("secret").unwrap();
            desktop.open_address("https://secret.example").unwrap();

            assert_eq!(format!("{desktop:?}"), "FakeDesktop { fails: None, copied: 1, opened: 1, .. }");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn keeps_the_texts_in_order() {
            let desktop = FakeDesktop::new();

            desktop.copy_text("a").unwrap();
            desktop.copy_text("b").unwrap();

            assert_eq!(desktop.copied(), ["a", "b"]);
        }

        #[test]
        fn keeps_what_the_panel_did_in_order() {
            let desktop = FakeDesktop::new();

            desktop.show_quick_look(Path::new("/a")).unwrap();
            desktop.close_quick_look();
            desktop.show_quick_look(Path::new("/b")).unwrap();

            assert!(desktop.wait_until_panel_did(3));
            assert_eq!(desktop.panel(), [Some(PathBuf::from("/a")), None, Some(PathBuf::from("/b"))]);
        }

        #[test]
        fn keeps_the_addresses_apart_from_the_texts() {
            let desktop = FakeDesktop::new();

            desktop.open_address("https://ok.example").unwrap();

            assert_eq!((desktop.opened(), desktop.copied()), (vec!["https://ok.example".to_owned()], Vec::new()));
        }
    }
}
