//! The quick view through the engine's public API: it is drawn over the panel that is not active and changes nothing
//! there, and every way to end it ends it.

use std::sync::Arc;

use crate::support::{
    Requesting, Setup, engine_with_content, engine_with_operations, engine_with_source, next_event, root,
    wait_both_ready,
};
use commander_core::{
    BreakdownRequest, CopyOptions, CursorMove, Destination, Event, KeyCommand, ListingState, MenuBar, MenuItem, Module,
    Operation, PanelId, PanelView, PickerKind, PickerRequest, SizeScope, SizeView, Target, ViewerBody, ViewerRequest,
    ViewerView,
};
use commander_testing::{FakeContent, FakeFolderSource, MemorySettingsStore, Node, RecordingOperations};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/a.txt", 5),
        Node::File("home/b.txt", 5),
        Node::File("home/docs/inner.txt", 5),
        Node::File("home/slow/deep.txt", 5),
    ];

    /// Both panels listed at `home`, the left one active with its cursor on `a.txt`.
    pub(crate) fn listed() -> Setup {
        let content = FakeContent::new();
        content.put(&root().join("home/a.txt"), b"first");
        content.put(&root().join("home/b.txt"), b"other");
        ready(engine_with_content(TREE, content))
    }

    pub(crate) fn ready(setup: Setup) -> Setup {
        wait_both_ready(&setup);
        cursor_on(&setup, PanelId::Left, "a.txt");
        setup
    }

    pub(crate) fn panel(setup: &Setup, panel: PanelId) -> PanelView {
        let snapshot = setup.engine.snapshot().unwrap();
        if panel == PanelId::Left { snapshot.left } else { snapshot.right }
    }

    pub(crate) fn cursor_on(setup: &Setup, at: PanelId, name: &str) {
        let entry = panel(setup, at).rows.entries.iter().find(|entry| entry.name == name).unwrap().id;
        setup.engine.move_cursor(at, CursorMove::To { entry }).unwrap();
    }

    pub(crate) fn toggle(setup: &Setup) {
        setup.engine.viewer(ViewerRequest::ToggleQuickView).unwrap();
    }

    pub(crate) fn quick_view(setup: &Setup) -> Option<ViewerView> {
        setup.engine.snapshot().unwrap().quick_view
    }

    /// Waits until the quick view is off by its event.
    pub(crate) fn wait_off(setup: &Setup) {
        next_event(&setup.events, |event| matches!(event, Event::QuickViewChanged { quick_view: None }));
        assert_eq!(quick_view(setup), None);
    }

    /// Waits until the quick view shows `name`, read.
    pub(crate) fn wait_shown(setup: &Setup, name: &str) {
        next_event(&setup.events, |event| {
            matches!(event, Event::QuickViewChanged { quick_view: Some(view) }
                if view.name == name && view.body != ViewerBody::Opening)
        });
    }

    /// Whether the menu item of the quick view is checked in `menu`.
    pub(crate) fn checked(menu: &MenuBar) -> Option<bool> {
        fn within(items: &[MenuItem]) -> Option<bool> {
            items.iter().find_map(|item| match item {
                MenuItem::Command { command: KeyCommand::QuickView, checked, .. } => *checked,
                MenuItem::Submenu { items, .. } => within(items),
                _ => None,
            })
        }
        menu.menus.iter().find_map(|menu| within(&menu.items))
    }

    /// Waits for a `MenuChanged` whose check of the quick view is `on`: another thread that is sending events delivers
    /// an act's own after the act returned.
    pub(crate) fn wait_check(setup: &Setup, on: bool) {
        next_event(&setup.events, |event| matches!(event, Event::MenuChanged { menu } if checked(menu) == Some(on)));
    }

    /// Opens the folder `name` of `at` and waits until it is listed.
    pub(crate) fn open(setup: &Setup, at: PanelId, name: &str) {
        let entry = panel(setup, at).rows.entries.iter().find(|entry| entry.name == name).unwrap().id;
        setup.engine.open_entry(at, entry).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel, view } if *panel == at
                && view.listing == ListingState::Ready
                && view.folder.segments.last().is_some_and(|last| last == name))
        });
    }
}

mod negative {
    use super::*;

    #[test]
    fn the_covered_panel_is_exactly_as_it_was() {
        type End = fn(&Setup);
        let ends: [(&str, End); 3] = [
            ("the toggle", toggle),
            ("Escape", |setup| setup.engine.cancel_sizing(PanelId::Left).unwrap()),
            ("the other panel", |setup| setup.engine.activate_panel(PanelId::Right).unwrap()),
        ];
        for (what, end) in ends {
            let setup = listed();
            cursor_on(&setup, PanelId::Right, "b.txt");
            let covered = panel(&setup, PanelId::Right);

            toggle(&setup);
            wait_shown(&setup, "a.txt");
            assert_eq!(panel(&setup, PanelId::Right), covered, "turned on");
            for step in 0..20 {
                cursor_on(&setup, PanelId::Left, if step % 2 == 0 { "b.txt" } else { "a.txt" });
            }
            cursor_on(&setup, PanelId::Left, "docs");
            wait_shown(&setup, "docs");
            assert_eq!(panel(&setup, PanelId::Right), covered, "after the moves");
            end(&setup);

            wait_off(&setup);
            assert_eq!(panel(&setup, PanelId::Right), covered, "{what}");
        }
    }

    #[test]
    fn escape_ends_a_sizing_first() {
        let (source, gate) = FakeFolderSource::new(&root(), TREE).unwrap().with_held("home/slow");
        let setup = ready(engine_with_source(source));
        toggle(&setup);
        cursor_on(&setup, PanelId::Left, "a.txt");
        setup.engine.size_folders(PanelId::Left, SizeScope::All).unwrap();
        assert!(gate.wait_until_reached());
        let is_counting = |setup: &Setup| {
            panel(setup, PanelId::Left).rows.entries.iter().any(|entry| entry.size == SizeView::Counting)
        };
        assert!(is_counting(&setup));

        // The other panel's Escape is not this one's.
        setup.engine.cancel_sizing(PanelId::Right).unwrap();
        assert!(quick_view(&setup).is_some() && is_counting(&setup));

        setup.engine.cancel_sizing(PanelId::Left).unwrap();
        assert!(quick_view(&setup).is_some() && !is_counting(&setup));

        setup.engine.cancel_sizing(PanelId::Left).unwrap();
        wait_off(&setup);
    }

    #[test]
    fn a_list_opened_on_the_covered_panel_ends_it() {
        let setup = listed();
        toggle(&setup);

        setup.engine.picker(PickerRequest::Open { panel: PanelId::Left, list: PickerKind::Places }).unwrap();
        assert!(quick_view(&setup).is_some(), "a list of its own panel is under no cover");

        setup.engine.picker(PickerRequest::Open { panel: PanelId::Right, list: PickerKind::Places }).unwrap();
        wait_off(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().picker.map(|picker| picker.panel), Some(PanelId::Right));
    }

    #[test]
    fn a_breakdown_on_the_covered_panel_ends_it() {
        let setup = listed();
        cursor_on(&setup, PanelId::Left, "docs");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Left }).unwrap();
        toggle(&setup);
        assert!(quick_view(&setup).is_some(), "a breakdown of its own panel is under no cover");

        cursor_on(&setup, PanelId::Right, "docs");
        setup.engine.breakdown(BreakdownRequest::Show { panel: PanelId::Right }).unwrap();
        wait_off(&setup);

        // As an agent asks for it: the breakdown is open already, and nothing closes it first.
        toggle(&setup);
        assert_eq!(quick_view(&setup), None);
        assert_eq!(setup.engine.snapshot().unwrap().breakdown.map(|view| view.panel), Some(PanelId::Right));
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_menu_is_checked_while_it_is_on() {
        type End = fn(&Setup);
        let ends: [(&str, End); 4] = [
            ("the toggle", toggle),
            ("Escape", |setup| setup.engine.cancel_sizing(PanelId::Left).unwrap()),
            ("the other panel", |setup| setup.engine.activate_panel(PanelId::Right).unwrap()),
            ("a list on the covered panel", |setup| {
                let request = PickerRequest::Open { panel: PanelId::Right, list: PickerKind::History };
                setup.engine.picker(request).unwrap();
            }),
        ];
        for (what, end) in ends {
            let setup = listed();
            assert_eq!(checked(&setup.engine.snapshot().unwrap().menu), Some(false), "{what}");

            toggle(&setup);
            wait_check(&setup, true);
            end(&setup);

            assert_eq!(quick_view(&setup), None, "{what}");
            wait_check(&setup, false);
        }
    }

    #[test]
    fn a_switch_of_the_panels_ends_it() {
        let setup = listed();
        toggle(&setup);
        wait_shown(&setup, "a.txt");

        setup.engine.activate_panel(PanelId::Right).unwrap();

        wait_off(&setup);
        // Turned on from there it follows that panel.
        cursor_on(&setup, PanelId::Right, "b.txt");
        toggle(&setup);
        let view = quick_view(&setup).unwrap();
        assert_eq!((view.panel, view.name.as_str()), (PanelId::Right, "b.txt"));
    }

    #[test]
    fn it_ends_by_a_second_toggle() {
        let setup = listed();
        toggle(&setup);
        wait_shown(&setup, "a.txt");

        toggle(&setup);

        wait_off(&setup);
    }

    #[test]
    fn it_follows_the_cursor_after_its_rest() {
        let setup = listed();
        toggle(&setup);
        wait_shown(&setup, "a.txt");

        cursor_on(&setup, PanelId::Left, "b.txt");

        wait_shown(&setup, "b.txt");
    }

    #[test]
    fn a_copy_goes_to_the_folder_below_it() {
        let copy = |target: &Target| Operation::Copy {
            items: target.cursor.iter().map(|entry| entry.location.clone()).collect(),
            to: Destination::Into(target.other_folder.clone()),
            options: CopyOptions::default(),
        };
        let operations = Arc::new(RecordingOperations::new());
        let modules: Vec<Box<dyn Module>> = vec![Box::new(Requesting::building(copy))];
        let setup = ready(engine_with_operations(TREE, modules, MemorySettingsStore::new(), Arc::clone(&operations)));
        open(&setup, PanelId::Right, "docs");
        toggle(&setup);

        setup.engine.run_action(&Requesting::action(), PanelId::Left).unwrap();

        next_event(&setup.events, |event| matches!(event, Event::OperationFinished { .. }));
        let copied = operations.recorded();
        let [Operation::Copy { items, to: Destination::Into(folder), .. }] = copied.as_slice() else {
            unreachable!("one copy is asked for: {copied:?}")
        };
        assert_eq!(items.iter().map(|item| &item.path).collect::<Vec<_>>(), [&root().join("home/a.txt")]);
        assert_eq!(folder.path, root().join("home/docs"));
    }
}
