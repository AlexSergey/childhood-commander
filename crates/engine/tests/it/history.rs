//! Back and forward through each panel's folders, through the engine's public API.

use std::path::Path;
use std::sync::Arc;

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_on, next_event, root, wait_both_ready, zones_where,
};
use commander_core::{
    Event, HISTORY_GONE, ListingState, PanelId, PanelView, SourceError, Text, ZoneId, ZoneInfo, ZoneKey, ZoneKind,
    core_text,
};
use commander_testing::{FakeFolderSource, Gate, Node, startup_disk};

const LEFT: PanelId = PanelId::Left;

/// The home folder: `a` holding `b`, and `c`.
const TREE: &[Node<'_>] = &[Node::Folder("home/a/b"), Node::Folder("home/c")];

/// An engine on `tree`, both panels listed at `home`.
pub(crate) fn listed(tree: &[Node<'_>]) -> Setup {
    let setup = engine_on(tree, Vec::new());
    wait_both_ready(&setup);
    setup
}

pub(crate) fn view_of(setup: &Setup, panel: PanelId) -> PanelView {
    let shown = setup.engine.snapshot().unwrap();
    if panel == PanelId::Left { shown.left } else { shown.right }
}

/// The name of the folder `view` shows.
pub(crate) fn folder(view: &PanelView) -> &str {
    view.folder.segments.last().map_or("", String::as_str)
}

/// The name of the row under `view`'s cursor.
pub(crate) fn cursor(view: &PanelView) -> &str {
    let at = view.cursor.unwrap().entry;
    view.rows.entries.iter().find(|entry| entry.id == at).unwrap().name.as_str()
}

/// `panel` once it is ready in the folder named `name`.
pub(crate) fn ready_in(setup: &Setup, panel: PanelId, name: &str) -> PanelView {
    let Event::PanelChanged { view, .. } = next_event(&setup.events, |event| {
        matches!(event, Event::PanelChanged { panel: changed, view }
            if *changed == panel && view.listing == ListingState::Ready && folder(view) == name)
    }) else {
        unreachable!("only a panel is awaited")
    };
    view
}

/// Opens `panel`'s folder `name` and returns it once listed.
pub(crate) fn open(setup: &Setup, panel: PanelId, name: &str) -> PanelView {
    let entry = view_of(setup, panel).rows.entries.into_iter().find(|entry| entry.name == name).unwrap().id;
    setup.engine.open_entry(panel, entry).unwrap();
    ready_in(setup, panel, name)
}

/// Goes up from `panel`'s folder and returns it once listed in `name`.
fn up(setup: &Setup, panel: PanelId, name: &str) -> PanelView {
    setup.engine.open_parent(panel).unwrap();
    ready_in(setup, panel, name)
}

pub(crate) fn back(setup: &Setup, name: &str) -> PanelView {
    setup.engine.go_back(LEFT).unwrap();
    ready_in(setup, LEFT, name)
}

fn forward(setup: &Setup, name: &str) -> PanelView {
    setup.engine.go_forward(LEFT).unwrap();
    ready_in(setup, LEFT, name)
}

/// The reason of the left panel's next `OpenFailed`.
fn open_failed(setup: &Setup) -> Text {
    let Event::OpenFailed { reason, .. } =
        next_event(&setup.events, |event| matches!(event, Event::OpenFailed { panel: LEFT, .. }))
    else {
        unreachable!("only a failed open is awaited")
    };
    reason
}

/// From now on the startup disk is read through a new source over `tree` whose listing of `folder` waits on the gate.
pub(crate) fn holding(setup: &Setup, tree: &[Node<'_>], folder: &str) -> Arc<Gate> {
    let (source, gate) = FakeFolderSource::new(&root(), tree).unwrap().with_held(folder);
    setup.zones.add(startup_disk(&root(), "Disk"), Arc::new(source));
    gate
}

/// Home's `a` holding `b` holding `d`, and `c`.
pub(crate) const DEEP: &[Node<'_>] = &[Node::Folder("home/a/b/d"), Node::Folder("home/c")];

/// The left panel in `b` (home → a → b), its Back to `a` pending on the gate returned.
pub(crate) fn back_pending() -> (Setup, Arc<Gate>) {
    let setup = listed(DEEP);
    open(&setup, LEFT, "a");
    open(&setup, LEFT, "b");
    let gate = holding(&setup, DEEP, "home/a");
    setup.engine.go_back(LEFT).unwrap();
    assert!(gate.wait_until_reached());
    (setup, gate)
}

/// From now on every listing of the startup disk waits on the gate returned.
fn holding_all(setup: &Setup, tree: &[Node<'_>]) -> Arc<Gate> {
    let (source, gate) = FakeFolderSource::new(&root(), tree).unwrap().held();
    setup.zones.add(startup_disk(&root(), "Disk"), Arc::new(source));
    gate
}

/// The gate opened, two Backs land in `b`, then in `a`: the Back that was replaced kept its place.
fn back_twice_lands_in_b_then_a(setup: &Setup, gate: &Gate) {
    gate.open();
    back(setup, "b");
    back(setup, "a");
}

/// The left panel once it is ready in the root of `zone`.
fn ready_at_the_root_of(setup: &Setup, zone: ZoneId) {
    next_event(&setup.events, |event| {
        matches!(event, Event::PanelChanged { panel: LEFT, view }
            if view.listing == ListingState::Ready && view.zone == zone && view.folder.segments.is_empty())
    });
}

mod negative {
    use super::*;

    #[test]
    fn a_back_replaced_by_going_up_keeps_its_place() {
        let (setup, gate) = back_pending();

        up(&setup, LEFT, "home");

        back_twice_lands_in_b_then_a(&setup, &gate);
    }

    #[test]
    fn a_back_replaced_by_an_open_keeps_its_place() {
        let (setup, gate) = back_pending();

        open(&setup, LEFT, "d");

        back_twice_lands_in_b_then_a(&setup, &gate);
    }

    #[test]
    fn a_back_replaced_by_a_zone_tab_keeps_its_place() {
        let (setup, gate) = back_pending();
        let disk = view_of(&setup, LEFT).zone;

        setup.engine.open_zone(LEFT, disk).unwrap();
        ready_in(&setup, LEFT, "home");

        back_twice_lands_in_b_then_a(&setup, &gate);
    }

    #[test]
    fn a_back_replaced_by_its_zone_gone_keeps_its_place() {
        let setup = listed(DEEP);
        let key = ZoneKey::new("STICK");
        let stick =
            ZoneInfo { key: key.clone(), kind: ZoneKind::Volume, ..startup_disk(Path::new("/Volumes/STICK"), "STICK") };
        let source = FakeFolderSource::new(Path::new("/Volumes/STICK"), &[Node::Folder("x")]).unwrap();
        setup.zones.add(stick, Arc::new(source));
        let zones = zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.name == "STICK"));
        let stick = zones.iter().find(|zone| zone.name == "STICK").unwrap().id;
        open(&setup, LEFT, "a");
        setup.engine.open_zone(LEFT, stick).unwrap();
        ready_at_the_root_of(&setup, stick);
        let gate = holding(&setup, DEEP, "home/a");
        setup.engine.go_back(LEFT).unwrap();
        assert!(gate.wait_until_reached());

        setup.zones.remove(&key);
        ready_in(&setup, LEFT, "home");

        gate.open();
        back(&setup, "a");
    }

    #[test]
    fn two_backs_replaced_by_going_up_keep_every_place() {
        let setup = listed(DEEP);
        open(&setup, LEFT, "a");
        open(&setup, LEFT, "b");
        open(&setup, LEFT, "d");
        let gate = holding_all(&setup, DEEP);
        setup.engine.go_back(LEFT).unwrap();
        setup.engine.go_back(LEFT).unwrap();

        // Up from `a`, the folder the second Back goes to.
        setup.engine.open_parent(LEFT).unwrap();
        gate.open();
        ready_in(&setup, LEFT, "home");

        back(&setup, "d");
        back(&setup, "b");
        back(&setup, "a");
    }

    #[test]
    fn two_backs_to_an_older_visit_of_the_folder_shown_replaced_keep_every_place() {
        let setup = listed(DEEP);
        open(&setup, LEFT, "a");
        open(&setup, LEFT, "b");
        up(&setup, LEFT, "a");
        let gate = holding_all(&setup, DEEP);
        // Back `[home, a, b]` in `a`: the second Back goes to `a` again, the folder shown.
        setup.engine.go_back(LEFT).unwrap();
        setup.engine.go_back(LEFT).unwrap();

        setup.engine.open_parent(LEFT).unwrap();
        gate.open();
        ready_in(&setup, LEFT, "home");

        back(&setup, "a");
        back(&setup, "b");
        back(&setup, "a");
        back(&setup, "home");
    }

    #[test]
    fn a_round_trip_replaced_by_going_up_keeps_every_place() {
        let setup = listed(DEEP);
        open(&setup, LEFT, "a");
        open(&setup, LEFT, "b");
        let gate = holding_all(&setup, DEEP);
        setup.engine.go_back(LEFT).unwrap();
        setup.engine.go_forward(LEFT).unwrap();

        // Up from `b`, where the round trip came back to.
        setup.engine.open_parent(LEFT).unwrap();
        gate.open();
        ready_in(&setup, LEFT, "a");

        back(&setup, "b");
        back(&setup, "a");
        back(&setup, "home");
    }

    #[test]
    fn a_folder_met_again_drops_only_its_newest_visit() {
        let setup = listed(TREE);
        open(&setup, LEFT, "c");
        up(&setup, LEFT, "home");
        open(&setup, LEFT, "a");
        up(&setup, LEFT, "home");
        setup.source.remove("home/a");

        // `a` is gone, and the `home` before it is the folder shown: that visit goes, the older one stays.
        back(&setup, "c");
        back(&setup, "home");
    }

    #[test]
    fn back_at_the_start_does_nothing() {
        let setup = listed(TREE);

        setup.engine.go_back(LEFT).unwrap();
        setup.engine.go_forward(LEFT).unwrap();

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(folder(&view_of(&setup, LEFT)), "home");
    }

    #[test]
    fn a_re_read_is_not_history() {
        let setup = listed(TREE);
        let disk = view_of(&setup, LEFT).zone;

        setup.engine.open_zone(LEFT, disk).unwrap();
        ready_in(&setup, LEFT, "home");
        setup.engine.go_back(LEFT).unwrap();

        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn back_skips_a_folder_gone_and_forgets_it() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        up(&setup, LEFT, "home");
        open(&setup, LEFT, "c");
        setup.source.remove("home/a");

        back(&setup, "home");
        // `a` is gone, and `home` before it is the folder shown: nothing moves.
        setup.engine.go_back(LEFT).unwrap();
        assert_eq!(open_failed(&setup), core_text(HISTORY_GONE));
        assert_eq!(folder(&view_of(&setup, LEFT)), "home");

        forward(&setup, "c");
        back(&setup, "home");
        setup.engine.go_back(LEFT).unwrap();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn back_over_a_folder_gone_lists_the_one_before_it() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        open(&setup, LEFT, "b");
        setup.source.remove("home/a");

        setup.engine.go_back(LEFT).unwrap();
        let view = ready_in(&setup, LEFT, "home");

        assert_eq!(cursor(&view), "..", "the folder left is gone with `a`");
        setup.engine.go_back(LEFT).unwrap();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn back_with_every_folder_gone_says_so_and_stays() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        open(&setup, LEFT, "b");
        setup.source.remove("home");

        setup.engine.go_back(LEFT).unwrap();

        assert_eq!(open_failed(&setup), core_text(HISTORY_GONE));
        let view = view_of(&setup, LEFT);
        assert_eq!((folder(&view), view.listing), ("b", ListingState::Ready));
        setup.engine.go_back(LEFT).unwrap();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn back_from_a_folder_that_cannot_be_read_keeps_it() {
        let setup = listed(TREE);
        open(&setup, LEFT, "c");
        let denying = FakeFolderSource::new(&root(), TREE).unwrap().with_denied(&["home"]);
        setup.zones.add(startup_disk(&root(), "Disk"), Arc::new(denying));

        for _ in 0..2 {
            setup.engine.go_back(LEFT).unwrap();
            assert_eq!(open_failed(&setup), Text::new(SourceError::PermissionDenied.text()));
            assert_eq!(folder(&view_of(&setup, LEFT)), "c");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_second_back_while_one_is_pending_steps_twice() {
        let (setup, gate) = back_pending();

        back(&setup, "home");

        gate.open();
        forward(&setup, "a");
        forward(&setup, "b");
    }

    #[test]
    fn back_returns_with_the_cursor_on_the_folder_left() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        open(&setup, LEFT, "b");

        assert_eq!(cursor(&back(&setup, "a")), "b");
        assert_eq!(cursor(&back(&setup, "home")), "a");
    }

    #[test]
    fn forward_after_back_returns() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        open(&setup, LEFT, "b");
        back(&setup, "a");
        back(&setup, "home");

        forward(&setup, "a");
        forward(&setup, "b");

        setup.engine.go_forward(LEFT).unwrap();
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_new_open_after_back_empties_forward() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        back(&setup, "home");

        open(&setup, LEFT, "c");
        setup.engine.go_forward(LEFT).unwrap();

        assert_no_event_before_the_barrier(&setup);
        back(&setup, "home");
    }

    #[test]
    fn each_panel_has_its_own_history() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");

        setup.engine.go_back(PanelId::Right).unwrap();
        assert_no_event_before_the_barrier(&setup);

        open(&setup, PanelId::Right, "c");
        back(&setup, "home");
        setup.engine.go_back(PanelId::Right).unwrap();
        assert_eq!(folder(&ready_in(&setup, PanelId::Right, "home")), "home");
    }

    #[test]
    fn back_after_clear_history_does_nothing() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");

        setup.engine.clear_history().unwrap();
        setup.engine.go_back(LEFT).unwrap();

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(folder(&view_of(&setup, LEFT)), "a");
    }
}
