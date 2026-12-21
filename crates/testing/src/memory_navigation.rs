//! The navigation kept in memory: no file is written.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use commander_core::{Favourites, KeptSession, NavigationStore, StoreError};

use crate::lock::locked;

/// The core's `NavigationStore` for tests: starts from a session and a list, keeps each save, may fail every save or
/// answer an error at the load; the session and the favourites apart.
#[derive(Debug, Default)]
pub struct MemoryNavigation {
    start: KeptSession,
    load_error: Option<StoreError>,
    failure: Option<StoreError>,
    sessions: Mutex<Vec<KeptSession>>,
    /// A session was saved.
    saved: Condvar,
    favourites_start: Favourites,
    favourites_load_error: Option<StoreError>,
    favourites_failure: Option<StoreError>,
    favourites: Mutex<Vec<Favourites>>,
}

impl MemoryNavigation {
    /// The default session; every save taken.
    pub fn new() -> Self {
        Self::default()
    }

    /// `load_session` answers `session` until the first save.
    pub fn with_session(session: KeptSession) -> Self {
        Self { start: session, ..Self::default() }
    }

    /// `load_session` answers `error` (`Broken`, `NewerVersion`) until the first save; a newer version refuses every
    /// one.
    pub fn answering(error: StoreError) -> Self {
        Self { load_error: Some(error), ..Self::default() }
    }

    /// Every `save_session` fails with `error` and keeps nothing.
    pub fn failing(error: StoreError) -> Self {
        Self { failure: Some(error), ..Self::default() }
    }

    /// Every session saved, in order.
    pub fn sessions(&self) -> Vec<KeptSession> {
        locked(&self.sessions).clone()
    }

    /// Waits until a session that `wanted` accepts was saved; `false` when none was within `limit`.
    pub fn wait_for_session(&self, limit: Duration, wanted: impl Fn(&KeptSession) -> bool) -> bool {
        let is_missing = |sessions: &mut Vec<KeptSession>| !sessions.iter().any(&wanted);
        let ended = self.saved.wait_timeout_while(locked(&self.sessions), limit, is_missing);
        !ended.unwrap_or_else(PoisonError::into_inner).1.timed_out()
    }

    /// `load_favourites` answers `favourites` until the first save.
    #[must_use]
    pub fn with_favourites(self, favourites: Favourites) -> Self {
        Self { favourites_start: favourites, ..self }
    }

    /// `load_favourites` answers `error` until the first save; a newer version refuses every one.
    #[must_use]
    pub fn answering_favourites(self, error: StoreError) -> Self {
        Self { favourites_load_error: Some(error), ..self }
    }

    /// Every `save_favourites` fails with `error` and keeps nothing.
    #[must_use]
    pub fn failing_favourites(self, error: StoreError) -> Self {
        Self { favourites_failure: Some(error), ..self }
    }

    /// Every list saved, in order.
    pub fn favourites_saves(&self) -> Vec<Favourites> {
        locked(&self.favourites).clone()
    }
}

/// `error` when it is `NewerVersion`: such a file is never written over, as in the real store.
fn newer(error: Option<&StoreError>) -> Option<&StoreError> {
    error.filter(|error| matches!(error, StoreError::NewerVersion { .. }))
}

impl NavigationStore for MemoryNavigation {
    fn load_session(&self) -> Result<KeptSession, StoreError> {
        if let Some(last) = locked(&self.sessions).last() {
            return Ok(last.clone());
        }
        match &self.load_error {
            Some(error) => Err(error.clone()),
            None => Ok(self.start.clone()),
        }
    }

    fn save_session(&self, session: &KeptSession) -> Result<(), StoreError> {
        if let Some(error) = self.failure.as_ref().or(newer(self.load_error.as_ref())) {
            return Err(error.clone());
        }
        locked(&self.sessions).push(session.clone());
        self.saved.notify_all();
        Ok(())
    }

    fn load_favourites(&self) -> Result<Favourites, StoreError> {
        if let Some(last) = locked(&self.favourites).last() {
            return Ok(last.clone());
        }
        match &self.favourites_load_error {
            Some(error) => Err(error.clone()),
            None => Ok(self.favourites_start.clone()),
        }
    }

    fn save_favourites(&self, favourites: &Favourites) -> Result<(), StoreError> {
        if let Some(error) = self.favourites_failure.as_ref().or(newer(self.favourites_load_error.as_ref())) {
            return Err(error.clone());
        }
        locked(&self.favourites).push(favourites.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use commander_core::{FavouritePlace, KeptFolder, PanelId, ZoneKey};

    use super::*;

    fn active(panel: PanelId) -> KeptSession {
        KeptSession { active: panel, ..KeptSession::default() }
    }

    /// A list of one favourite named `name`.
    fn list(name: &str) -> Favourites {
        let folder = KeptFolder { zone: ZoneKey::new("/"), volume: None, path: "/p".into() };
        let mut list = Favourites::default();
        list.add(name, FavouritePlace::One(folder), None).unwrap();
        list
    }

    mod negative {
        use super::*;

        #[test]
        fn a_failing_store_keeps_nothing() {
            let navigation = MemoryNavigation::failing(StoreError::Broken);
            assert_eq!(navigation.save_session(&active(PanelId::Right)), Err(StoreError::Broken));
            assert_eq!(navigation.sessions(), Vec::<KeptSession>::new());
            assert_eq!(navigation.load_session(), Ok(KeptSession::default()));
        }

        #[test]
        fn an_answering_store_answers_its_error() {
            let navigation = MemoryNavigation::answering(StoreError::Broken);
            assert_eq!(navigation.load_session(), Err(StoreError::Broken));
            navigation.save_session(&active(PanelId::Right)).unwrap();
            assert_eq!(navigation.load_session(), Ok(active(PanelId::Right)));
        }

        #[test]
        fn a_newer_version_is_never_written_over() {
            let newer = StoreError::NewerVersion { found: 2 };
            let navigation = MemoryNavigation::answering(newer.clone()).answering_favourites(newer.clone());
            assert_eq!(navigation.save_session(&active(PanelId::Right)), Err(newer.clone()));
            assert_eq!(navigation.save_favourites(&list("Saved")), Err(newer.clone()));
            assert_eq!(navigation.load_session(), Err(newer.clone()));
            assert_eq!(navigation.load_favourites(), Err(newer));
        }

        #[test]
        fn a_failing_favourites_store_keeps_nothing() {
            let navigation =
                MemoryNavigation::new().with_favourites(list("Start")).failing_favourites(StoreError::Broken);
            assert_eq!(navigation.save_favourites(&list("Saved")), Err(StoreError::Broken));
            assert_eq!(navigation.favourites_saves(), Vec::<Favourites>::new());
            assert_eq!(navigation.load_favourites(), Ok(list("Start")));
            navigation.save_session(&active(PanelId::Right)).unwrap();
            assert_eq!(navigation.sessions(), [active(PanelId::Right)]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn load_answers_the_start_then_the_last_save() {
            let navigation = MemoryNavigation::with_session(active(PanelId::Right));
            assert_eq!(navigation.load_session(), Ok(active(PanelId::Right)));
            navigation.save_session(&active(PanelId::Left)).unwrap();
            assert_eq!(navigation.load_session(), Ok(active(PanelId::Left)));
            assert_eq!(navigation.sessions(), [active(PanelId::Left)]);
        }

        #[test]
        fn favourites_load_the_start_then_the_last_save() {
            let navigation = MemoryNavigation::new().answering_favourites(StoreError::NewerVersion { found: 2 });
            assert_eq!(navigation.load_favourites(), Err(StoreError::NewerVersion { found: 2 }));
            let navigation = MemoryNavigation::new().with_favourites(list("Start"));
            assert_eq!(navigation.load_favourites(), Ok(list("Start")));
            navigation.save_favourites(&list("Saved")).unwrap();
            assert_eq!(navigation.load_favourites(), Ok(list("Saved")));
            assert_eq!(navigation.favourites_saves(), [list("Saved")]);
            assert_eq!(navigation.load_session(), Ok(KeptSession::default()));
        }
    }
}
