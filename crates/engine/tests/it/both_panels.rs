//! Swap, mirror, open in the other panel and linked navigation, through the engine's public API.

use crate::history::{DEEP, back, back_pending, cursor, folder, holding, listed, open, ready_in, view_of};
use crate::support::{Setup, assert_no_event_before_the_barrier, events_until, next_event};
use commander_core::{
    CommandError, CursorMove, Event, FilterRequest, KeyCommand, LINKED_OFF, ListingState, MenuBar, MenuItem, PanelId,
    PanelView, Place, TextArg, core_text,
};
use commander_testing::Node;

const LEFT: PanelId = PanelId::Left;
const RIGHT: PanelId = PanelId::Right;

/// The home folder: `a` holding `b`, `c`, and the file `f.txt`.
const TREE: &[Node<'_>] =
    &[Node::Folder("home/a/b"), Node::Folder("home/c"), Node::File("home/f.txt", 1), Node::File("top.txt", 1)];

/// Both panels once they are ready in the folders named `left` and `right`.
fn settled_in(setup: &Setup, left: &str, right: &str) -> (PanelView, PanelView) {
    let is_in = |view: &PanelView, name: &str| view.listing == ListingState::Ready && folder(view) == name;
    next_event(&setup.events, |_: &Event| {
        let shown = setup.engine.snapshot().unwrap();
        is_in(&shown.left, left) && is_in(&shown.right, right)
    });
    (view_of(setup, LEFT), view_of(setup, RIGHT))
}

/// Moves `panel`'s cursor and waits until the engine has told it: nothing of it is left to be seen later.
fn moved(setup: &Setup, panel: PanelId, to: CursorMove) {
    setup.engine.move_cursor(panel, to).unwrap();
    for barrier in [RIGHT, LEFT] {
        setup.engine.activate_panel(barrier).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::ActivePanelChanged { panel } if *panel == barrier));
    }
}

/// Starts opening `panel`'s folder `name`, without waiting for it.
fn open_named(setup: &Setup, panel: PanelId, name: &str) {
    let entry = view_of(setup, panel).rows.entries.into_iter().find(|entry| entry.name == name).unwrap().id;
    setup.engine.open_entry(panel, entry).unwrap();
}

/// The check of "Link the panels" in `menu`.
fn linked_check(menu: &MenuBar) -> Option<bool> {
    menu.menus.iter().flat_map(|menu| &menu.items).find_map(|item| match item {
        MenuItem::Command { command: KeyCommand::ToggleLinked, checked, .. } => *checked,
        _ => None,
    })
}

/// The next `LinkedChanged` as `(linked, reason)`, then the check of the `MenuChanged` right after it.
fn linked_changed(setup: &Setup) -> ((bool, Option<commander_core::Text>), Option<bool>) {
    let Event::LinkedChanged { linked, reason } =
        next_event(&setup.events, |event| matches!(event, Event::LinkedChanged { .. }))
    else {
        unreachable!("only a change of the link is awaited")
    };
    let next = next_event(&setup.events, |_| true);
    let Event::MenuChanged { menu } = &next else { unreachable!("the menu follows the link: {next:?}") };
    ((linked, reason), linked_check(menu))
}

/// Links the panels and waits until the engine has told it.
fn linked(setup: &Setup) {
    setup.engine.toggle_linked().unwrap();
    assert_eq!(linked_changed(setup), ((true, None), Some(true)));
}

/// Whether `events` show `panel` anywhere but ready in the folder named `name` (an event of its own listing that ended
/// before may still come).
fn leaves(events: &[Event], panel: PanelId, name: &str) -> bool {
    events.iter().any(|event| {
        matches!(event, Event::PanelChanged { panel: changed, view }
            if *changed == panel && (view.listing != ListingState::Ready || folder(view) != name))
    })
}

/// Both panels once each has told it is ready in its folder (`left`, `right`), by their events, so none of these
/// listings' events is left to be seen later.
fn both_listed(setup: &Setup, left: &str, right: &str) -> (PanelView, PanelView) {
    let (mut left_view, mut right_view) = (None, None);
    while left_view.is_none() || right_view.is_none() {
        let Event::PanelChanged { panel, view } = next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel, view }
                if view.listing == ListingState::Ready && folder(view) == if *panel == LEFT { left } else { right })
        }) else {
            unreachable!("only a panel is awaited")
        };
        if panel == LEFT { left_view = Some(view) } else { right_view = Some(view) }
    }
    (left_view.unwrap(), right_view.unwrap())
}

/// Home holds `L/w/x` for the left panel and `R` for the right one: `R/w`, and `R/x`, a folder of the name the left
/// opens in `w`, in the folder the right shows while it goes to `R/w`.
const SPLIT: &[Node<'_>] = &[Node::Folder("home/L/w/x"), Node::Folder("home/R/w/x"), Node::Folder("home/R/x")];

/// `SPLIT` without `R/w/x`.
const SPLIT_WITHOUT: &[Node<'_>] = &[Node::Folder("home/L/w/x"), Node::Folder("home/R/w"), Node::Folder("home/R/x")];

/// The left panel in `L`, the right one in `R`, linked; then the left opens `w` and the right's listing of `R/w` it
/// follows into waits on the gate returned, while the left is listed in `L/w`.
fn following_held(tree: &[Node<'_>]) -> (Setup, std::sync::Arc<commander_testing::Gate>) {
    let setup = listed(tree);
    open(&setup, LEFT, "L");
    open(&setup, RIGHT, "R");
    linked(&setup);
    let gate = holding(&setup, tree, "home/R/w");
    open_named(&setup, LEFT, "w");
    assert!(gate.wait_until_reached());
    ready_in(&setup, LEFT, "w");
    (setup, gate)
}

/// The folder `view` shows, by its segments.
fn path(view: &PanelView) -> Vec<&str> {
    view.folder.segments.iter().map(String::as_str).collect()
}

/// Every event until `panel` is ready in the folder named `name`.
fn until_ready_in(setup: &Setup, panel: PanelId, name: &str) -> Vec<Event> {
    events_until(&setup.events, |event| {
        matches!(event, Event::PanelChanged { panel: changed, view }
            if *changed == panel && view.listing == ListingState::Ready && folder(view) == name)
    })
}

mod negative {
    use super::*;

    #[test]
    fn linked_turns_off_when_the_other_has_no_such_folder() {
        let setup = listed(TREE);
        open(&setup, RIGHT, "a");
        linked(&setup);

        open_named(&setup, LEFT, "c");

        let off = core_text(LINKED_OFF).with("name", TextArg::Text("c".to_owned()));
        assert_eq!(linked_changed(&setup), ((false, Some(off)), Some(false)));
        ready_in(&setup, LEFT, "c");
        assert_eq!(folder(&view_of(&setup, RIGHT)), "a");
        assert!(!setup.engine.snapshot().unwrap().linked);
    }

    #[test]
    fn a_follow_from_a_folder_not_listed_yet_that_has_no_such_folder_turns_the_link_off() {
        let (setup, gate) = following_held(SPLIT_WITHOUT);

        open_named(&setup, LEFT, "x");
        // The held listing was cancelled by the second follow; whatever it reads now is dropped.
        gate.open();

        // Until the menu after the link's change and the left panel listed in `x`, in either order.
        let mut seen = Vec::new();
        let is_left_in_x = |event: &Event| {
            matches!(event, Event::PanelChanged { panel: LEFT, view }
                if view.listing == ListingState::Ready && folder(view) == "x")
        };
        let menu_after_the_link = |seen: &[Event]| {
            let changed = seen.iter().position(|event| matches!(event, Event::LinkedChanged { .. }))?;
            seen[changed..].iter().find_map(|event| match event {
                Event::MenuChanged { menu } => Some(menu.clone()),
                _ => None,
            })
        };
        while menu_after_the_link(&seen).is_none() || !seen.iter().any(is_left_in_x) {
            seen.push(next_event(&setup.events, |_| true));
        }
        let off = core_text(LINKED_OFF).with("name", TextArg::Text("x".to_owned()));
        assert!(
            seen.iter().any(
                |event| matches!(event, Event::LinkedChanged { linked: false, reason } if *reason == Some(off.clone()))
            ),
            "{seen:?}"
        );
        assert!(!seen.iter().any(|event| matches!(event, Event::OpenFailed { panel: RIGHT, .. })), "{seen:?}");
        assert_eq!(menu_after_the_link(&seen).as_ref().and_then(linked_check), Some(false));
        assert!(!setup.engine.snapshot().unwrap().linked);
        // Nothing else opened: the right panel stays where it was, not in its `x`.
        assert_eq!(path(&view_of(&setup, RIGHT)), ["home", "R"]);
    }

    #[test]
    fn linked_is_off_at_the_start() {
        let setup = listed(TREE);
        let shown = setup.engine.snapshot().unwrap();
        assert!(!shown.linked);
        assert_eq!(linked_check(&shown.menu), Some(false));

        open_named(&setup, LEFT, "a");

        assert!(!leaves(&until_ready_in(&setup, LEFT, "a"), RIGHT, "home"));
        assert_eq!(folder(&view_of(&setup, RIGHT)), "home");
    }

    #[test]
    fn a_folder_the_others_filter_hides_is_still_followed() {
        let setup = listed(TREE);
        setup.engine.filter(RIGHT, FilterRequest::Quick { text: "c".to_owned() }).unwrap();
        assert!(view_of(&setup, RIGHT).rows.entries.iter().all(|entry| entry.name != "a"));
        linked(&setup);

        open_named(&setup, LEFT, "a");

        let (_, right) = both_listed(&setup, "a", "a");
        assert_eq!(right.rows.entries.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), ["..", "b"]);
        assert_eq!(right.filter.quick, None);
    }

    #[test]
    fn back_does_not_follow() {
        let setup = listed(TREE);
        linked(&setup);
        open_named(&setup, LEFT, "a");
        both_listed(&setup, "a", "a");

        setup.engine.go_back(LEFT).unwrap();

        assert!(!leaves(&until_ready_in(&setup, LEFT, "home"), RIGHT, "a"));
        assert_eq!(folder(&view_of(&setup, RIGHT)), "a");
    }

    #[test]
    fn going_up_leaves_the_other_at_its_root_and_linked() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        setup.engine.open_parent(RIGHT).unwrap();
        ready_in(&setup, RIGHT, "");
        linked(&setup);

        setup.engine.open_parent(LEFT).unwrap();

        assert!(!leaves(&until_ready_in(&setup, LEFT, "home"), RIGHT, ""));
        assert!(setup.engine.snapshot().unwrap().linked);
    }

    #[test]
    fn open_in_other_refuses_a_file() {
        let setup = listed(TREE);
        moved(&setup, LEFT, CursorMove::Last);
        assert_eq!(cursor(&view_of(&setup, LEFT)), "f.txt");

        assert_eq!(setup.engine.open_in_other(LEFT), Err(CommandError::NotAFolder));

        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn open_in_other_without_a_cursor_does_nothing() {
        let setup = listed(TREE);
        setup.engine.open_parent(LEFT).unwrap();
        ready_in(&setup, LEFT, "");
        setup.engine.filter(LEFT, FilterRequest::Quick { text: "zzz".to_owned() }).unwrap();
        moved(&setup, LEFT, CursorMove::First);
        assert!(view_of(&setup, LEFT).cursor.is_none());

        assert_eq!(setup.engine.open_in_other(LEFT), Ok(()));

        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn open_in_other_at_the_root_on_the_parent_row_does_nothing() {
        let setup = listed(TREE);
        setup.engine.open_parent(LEFT).unwrap();
        ready_in(&setup, LEFT, "");
        moved(&setup, LEFT, CursorMove::Last);
        let root = view_of(&setup, LEFT);
        assert!(root.rows.entries.iter().all(|entry| entry.name != ".."), "the root has no parent row");

        // No parent row to stand on: the cursor is on a file, which is refused as ever.
        assert_eq!(cursor(&root), "top.txt");
        assert_eq!(setup.engine.open_in_other(LEFT), Err(CommandError::NotAFolder));

        assert_no_event_before_the_barrier(&setup);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_second_open_follows_from_the_folder_the_other_is_going_to() {
        let (setup, gate) = following_held(SPLIT);

        open_named(&setup, LEFT, "x");
        gate.open();

        let (left, right) = both_listed(&setup, "x", "x");
        assert_eq!((path(&left), path(&right)), (vec!["home", "L", "w", "x"], vec!["home", "R", "w", "x"]));
        assert!(setup.engine.snapshot().unwrap().linked);
    }

    #[test]
    fn toggle_linked_checks_the_menu() {
        let setup = listed(TREE);

        linked(&setup);
        assert!(setup.engine.snapshot().unwrap().linked);
        assert_eq!(linked_check(&setup.engine.snapshot().unwrap().menu), Some(true));

        setup.engine.toggle_linked().unwrap();
        assert_eq!(linked_changed(&setup), ((false, None), Some(false)));
        assert!(!setup.engine.snapshot().unwrap().linked);
    }

    #[test]
    fn linked_walks_in_up_and_to_the_root() {
        let setup = listed(TREE);
        linked(&setup);

        open_named(&setup, LEFT, "a");
        both_listed(&setup, "a", "a");
        open_named(&setup, LEFT, "b");
        both_listed(&setup, "b", "b");
        setup.engine.open_parent(LEFT).unwrap();
        both_listed(&setup, "a", "a");
        setup.engine.open_place(LEFT, Place::Root).unwrap();
        let (left, right) = both_listed(&setup, "", "");

        assert!(left.folder.segments.is_empty() && right.folder.segments.is_empty());
        assert!(setup.engine.snapshot().unwrap().linked);
        // The followed opens are history of the other panel too.
        setup.engine.go_back(RIGHT).unwrap();
        ready_in(&setup, RIGHT, "a");
    }

    #[test]
    fn the_other_lands_on_the_folder_it_left_when_going_up() {
        let setup = listed(TREE);
        linked(&setup);
        open_named(&setup, LEFT, "a");
        both_listed(&setup, "a", "a");
        open_named(&setup, LEFT, "b");
        both_listed(&setup, "b", "b");

        setup.engine.open_parent(LEFT).unwrap();

        let (left, right) = both_listed(&setup, "a", "a");
        assert_eq!((cursor(&left), cursor(&right)), ("b", "b"));
    }

    #[test]
    fn a_linked_open_with_a_back_pending_in_the_other_keeps_its_history_whole() {
        let setup = listed(DEEP);
        open(&setup, RIGHT, "a");
        open(&setup, RIGHT, "b");
        open(&setup, LEFT, "a");
        open(&setup, LEFT, "b");
        let gate = holding(&setup, DEEP, "home/a");
        setup.engine.go_back(LEFT).unwrap();
        assert!(gate.wait_until_reached());
        linked(&setup);

        open_named(&setup, RIGHT, "d");
        gate.open();
        both_listed(&setup, "d", "d");

        // The Back that the linked open replaced never happened: the left panel goes back to `b`, `a`, `home`.
        back(&setup, "b");
        back(&setup, "a");
        back(&setup, "home");
    }

    #[test]
    fn a_swap_with_a_back_pending_keeps_that_panels_history_whole() {
        let (setup, gate) = back_pending();

        setup.engine.swap_panels().unwrap();
        gate.open();
        settled_in(&setup, "home", "a");

        // The Back that the swap replaced never happened: the left panel goes back to `b`, `a`, `home` as before.
        back(&setup, "b");
        back(&setup, "a");
        back(&setup, "home");
    }

    #[test]
    fn swap_exchanges_the_folders() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");

        setup.engine.swap_panels().unwrap();

        let (left, right) = settled_in(&setup, "home", "a");
        assert_eq!((folder(&left), folder(&right)), ("home", "a"));
        assert_eq!(setup.engine.snapshot().unwrap().active, LEFT);
    }

    #[test]
    fn swap_is_history_of_both() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        open(&setup, RIGHT, "c");
        setup.engine.swap_panels().unwrap();
        settled_in(&setup, "c", "a");

        setup.engine.go_back(LEFT).unwrap();
        ready_in(&setup, LEFT, "a");
        setup.engine.go_back(RIGHT).unwrap();
        ready_in(&setup, RIGHT, "c");
    }

    #[test]
    fn mirror_lists_this_folder_in_the_other() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");

        setup.engine.mirror_panel(LEFT).unwrap();

        let (left, right) = settled_in(&setup, "a", "a");
        assert_eq!((folder(&left), folder(&right)), ("a", "a"));
    }

    #[test]
    fn open_in_other_lists_the_folder_under_the_cursor() {
        let setup = listed(TREE);
        moved(&setup, LEFT, CursorMove::Next);
        assert_eq!(cursor(&view_of(&setup, LEFT)), "a");

        setup.engine.open_in_other(LEFT).unwrap();

        settled_in(&setup, "home", "a");
    }

    #[test]
    fn open_in_other_on_the_parent_row_lists_the_parent_with_the_cursor_on_this_folder() {
        let setup = listed(TREE);
        open(&setup, LEFT, "a");
        assert_eq!(cursor(&view_of(&setup, LEFT)), "..");

        setup.engine.open_in_other(LEFT).unwrap();

        let (_, right) = settled_in(&setup, "a", "home");
        assert_eq!(cursor(&right), "a");
    }
}
