//! The panels open where they were left: the session kept between launches, through the engine's public API.

use std::io::ErrorKind;

use crate::support::{
    GUARD, Setup, assert_no_event_before_the_barrier, engine_with_navigation, next_event, root, wait_both_ready,
};
use commander_core::{
    Event, History, KEEP_HISTORY_SETTING, KeptFolder, KeptPanel, KeptSession, ListingState, PanelId, PanelView,
    SettingUpdate, SettingValue, StoreError, ZoneKey,
};
use commander_testing::{MemoryNavigation, Node};

const LEFT: PanelId = PanelId::Left;
const RIGHT: PanelId = PanelId::Right;

/// The home folder: `a` holding `file.txt`, and `c`.
const TREE: &[Node<'_>] = &[Node::File("home/a/file.txt", 1), Node::Folder("home/c")];

/// `path` (under the root) of the startup disk, as it is kept.
fn kept(path: &str) -> KeptFolder {
    KeptFolder { zone: ZoneKey::new(root().to_string_lossy()), volume: None, path: root().join(path) }
}

/// A panel kept in `path`, no history, no mask.
fn in_folder(path: &str) -> KeptPanel {
    KeptPanel { folder: Some(kept(path)), ..KeptPanel::default() }
}

/// An engine started over `navigation`, both panels listed.
fn started(navigation: MemoryNavigation) -> Setup {
    let setup = engine_with_navigation(TREE, navigation);
    wait_both_ready(&setup);
    setup
}

/// An engine started with `session` kept, both panels listed.
fn started_with(session: KeptSession) -> Setup {
    started(MemoryNavigation::with_session(session))
}

fn view_of(setup: &Setup, panel: PanelId) -> PanelView {
    let shown = setup.engine.snapshot().unwrap();
    if panel == LEFT { shown.left } else { shown.right }
}

/// The folder `view` shows, from the zone's root.
fn folder(view: &PanelView) -> String {
    view.folder.segments.join("/")
}

/// Opens `panel`'s folder `name` and waits until it is listed.
fn open(setup: &Setup, panel: PanelId, name: &str) {
    let entry = view_of(setup, panel).rows.entries.into_iter().find(|entry| entry.name == name).unwrap().id;
    setup.engine.open_entry(panel, entry).unwrap();
    ready_in(setup, panel, name);
}

/// Goes up from `panel`'s folder and waits until it is listed in `name`.
fn up(setup: &Setup, panel: PanelId, name: &str) {
    setup.engine.open_parent(panel).unwrap();
    ready_in(setup, panel, name);
}

fn ready_in(setup: &Setup, panel: PanelId, name: &str) {
    next_event(&setup.events, |event| {
        matches!(event, Event::PanelChanged { panel: changed, view }
            if *changed == panel && view.listing == ListingState::Ready
                && view.folder.segments.last().map(String::as_str) == Some(name))
    });
}

/// The engine shut down, the last session it saved.
fn last_saved(setup: &Setup) -> KeptSession {
    setup.engine.shutdown();
    setup.navigation.sessions().last().cloned().expect("a saved session")
}

/// Waits until a session that `wanted` accepts was saved, the engine still running; fails the test after `GUARD`.
fn saved_where(setup: &Setup, wanted: impl Fn(&KeptSession) -> bool) {
    let is_saved = setup.navigation.wait_for_session(GUARD, wanted);
    assert!(is_saved, "no such session saved: {:?}", setup.navigation.sessions());
}

/// Waits until both panels' first listings failed; they end in either order.
fn both_failed(setup: &Setup) {
    for _ in 0..2 {
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Failed),
        );
    }
}

fn keep_history(setup: &Setup, on: bool) {
    let update = SettingUpdate { key: KEEP_HISTORY_SETTING.to_owned(), value: SettingValue::Toggle(on) };
    setup.engine.update_setting(update).unwrap();
}

mod negative {
    use super::*;

    #[test]
    fn a_kept_folder_gone_opens_its_nearest_parent() {
        let setup = started_with(KeptSession { left: in_folder("home/a/b/c"), ..KeptSession::default() });
        let left = view_of(&setup, LEFT);
        assert_eq!(folder(&left), "home/a");
        assert_eq!(left.listing, ListingState::Ready);
        assert_eq!(last_saved(&setup).left.folder, Some(kept("home/a")));
    }

    #[test]
    fn a_missing_home_fails_as_before() {
        for session in [KeptSession::default(), KeptSession { left: in_folder("home/a"), ..KeptSession::default() }] {
            let setup = engine_with_navigation(&[Node::Folder("other")], MemoryNavigation::with_session(session));
            both_failed(&setup);
            let left = view_of(&setup, LEFT);
            assert_eq!((left.listing, folder(&left)), (ListingState::Failed, "home".to_owned()), "it says why");
            assert_eq!(view_of(&setup, RIGHT).listing, ListingState::Failed);
        }
    }

    #[test]
    fn a_kept_zone_gone_opens_home() {
        let stick =
            KeptFolder { zone: ZoneKey::new("/Volumes/STICK"), volume: None, path: "/Volumes/STICK/Photos".into() };
        let left = KeptPanel { folder: Some(stick.clone()), ..KeptPanel::default() };
        let back = KeptPanel { history: History::from_lists(vec![stick.clone()], Vec::new()), ..in_folder("home/c") };
        let setup = started_with(KeptSession { left, right: back, recent: vec![stick], ..KeptSession::default() });
        assert_eq!(folder(&view_of(&setup, LEFT)), "home");
        assert_eq!(folder(&view_of(&setup, RIGHT)), "home/c");
        let saved = last_saved(&setup);
        assert_eq!(saved.left.folder, Some(kept("home")));
        assert_eq!(saved.right.history, History::default(), "a history of a zone not listed is dropped");
        assert_eq!(saved.recent, []);
    }

    #[test]
    fn a_kept_file_opens_its_folder() {
        let setup = started_with(KeptSession { right: in_folder("home/a/file.txt"), ..KeptSession::default() });
        let right = view_of(&setup, RIGHT);
        assert_eq!(folder(&right), "home/a");
        assert_eq!(right.listing, ListingState::Ready);
    }

    #[test]
    fn a_broken_or_newer_session_opens_home() {
        let home = KeptSession { left: in_folder("home"), right: in_folder("home"), ..KeptSession::default() };
        // A newer file is never written over.
        for (error, saved) in [(StoreError::Broken, Some(home)), (StoreError::NewerVersion { found: 2 }, None)] {
            let setup = started(MemoryNavigation::answering(error.clone()));
            let shown = setup.engine.snapshot().unwrap();
            assert_eq!(
                (folder(&shown.left), folder(&shown.right)),
                ("home".to_owned(), "home".to_owned()),
                "{error:?}"
            );
            assert_eq!(shown.active, LEFT, "{error:?}");
            setup.engine.shutdown();
            assert_eq!(setup.navigation.sessions().last(), saved.as_ref(), "{error:?}");
        }
    }

    #[test]
    fn a_mask_that_does_not_parse_is_dropped() {
        let left = KeptPanel { mask: Some("a|b|c".to_owned()), ..in_folder("home/a") };
        let right = KeptPanel { mask: Some("*.txt".to_owned()), ..in_folder("home/a") };
        let setup = started_with(KeptSession { left, right, ..KeptSession::default() });
        assert_eq!(view_of(&setup, LEFT).filter.mask, None);
        assert_eq!(view_of(&setup, RIGHT).filter.mask.as_deref(), Some("*.txt"));
        let saved = last_saved(&setup);
        assert_eq!(saved.left.mask, None);
        assert_eq!(saved.right.mask.as_deref(), Some("*.txt"));
    }

    #[test]
    fn nothing_of_history_is_kept_with_keep_history_off() {
        let right = KeptPanel { mask: Some("*.txt".to_owned()), ..in_folder("home/a") };
        let setup = started_with(KeptSession { right, ..KeptSession::default() });
        open(&setup, LEFT, "a");
        up(&setup, LEFT, "home");
        open(&setup, LEFT, "c");
        keep_history(&setup, false);
        saved_where(&setup, |session| session.left == in_folder("home/c") && session.recent.is_empty());
        let saved = last_saved(&setup);
        let expected = KeptSession {
            left: in_folder("home/c"),
            right: KeptPanel { mask: Some("*.txt".to_owned()), ..in_folder("home/a") },
            ..KeptSession::default()
        };
        assert_eq!(saved, expected);
    }

    #[test]
    fn clear_history_empties_memory_and_file() {
        let setup = started(MemoryNavigation::new());
        open(&setup, LEFT, "a");
        setup.engine.clear_history().unwrap();
        setup.engine.go_back(LEFT).unwrap();
        assert_no_event_before_the_barrier(&setup);
        saved_where(&setup, |session| session.left == in_folder("home/a") && session.recent.is_empty());
        let saved = last_saved(&setup);
        assert_eq!(saved.left, in_folder("home/a"));
        assert_eq!(saved.recent, []);
    }

    #[test]
    fn a_failed_save_is_silent() {
        let setup = started(MemoryNavigation::failing(StoreError::Io { kind: ErrorKind::PermissionDenied }));
        open(&setup, LEFT, "a");
        setup.engine.shutdown();
        assert_eq!(setup.navigation.sessions(), []);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_panels_open_where_they_were_left() {
        let session = KeptSession {
            left: in_folder("home/a"),
            right: in_folder("home/c"),
            active: RIGHT,
            ..KeptSession::default()
        };
        let setup = started_with(session.clone());
        let shown = setup.engine.snapshot().unwrap();
        assert_eq!((folder(&shown.left), folder(&shown.right)), ("home/a".to_owned(), "home/c".to_owned()));
        assert_eq!(shown.active, RIGHT);
        assert_eq!(last_saved(&setup), session);
    }

    #[test]
    fn history_and_recent_come_back() {
        let left = KeptPanel { history: History::from_lists(vec![kept("home/a")], Vec::new()), ..in_folder("home/c") };
        let recent = vec![kept("home/c"), kept("home/a")];
        let session = KeptSession { left, right: in_folder("home"), recent, ..KeptSession::default() };
        let setup = started_with(session.clone());
        setup.engine.go_back(LEFT).unwrap();
        ready_in(&setup, LEFT, "a");
        let saved = last_saved(&setup);
        assert_eq!(setup.navigation.sessions().first(), Some(&session), "what was kept comes back whole");
        assert_eq!(saved.left.folder, Some(kept("home/a")));
        assert_eq!(saved.left.history.forward_list(), [kept("home/c")]);
        assert_eq!(saved.recent, [kept("home/a"), kept("home/c")]);
    }

    #[test]
    fn a_landing_is_kept() {
        let setup = started(MemoryNavigation::new());
        open(&setup, LEFT, "a");
        let saved = last_saved(&setup);
        assert_eq!(saved.left.folder, Some(kept("home/a")));
        assert_eq!(saved.left.history.back_list(), [kept("home")]);
        assert_eq!(saved.recent, [kept("home/a"), kept("home")]);
        assert_eq!(saved.right.folder, Some(kept("home")));
    }
}
