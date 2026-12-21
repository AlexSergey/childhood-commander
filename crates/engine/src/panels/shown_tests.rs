//! The tests of the rows a panel shows: those of its listing its filter keeps, hidden entries left out here.

use commander_core::{PANEL_SUMMARY_FILTERED, Sort, SortDirection, ZoneId};

use super::*;

fn hidden_off() -> PanelFilter {
    PanelFilter { show_hidden: false, ..PanelFilter::default() }
}

fn hidden(name: &str, kind: EntryKind) -> Entry {
    Entry::new(name, kind, 1).with_hidden(true)
}

/// Below the root, by name: `..`, the folders `.git` (hidden) and `docs`, `.env` (hidden), `a.txt`, `b.txt` (2) and
/// `Icon` (hidden).
fn listing() -> Vec<Entry> {
    vec![
        hidden(".git", EntryKind::Folder),
        Entry::new("docs", EntryKind::Folder, 0),
        hidden(".env", EntryKind::File),
        Entry::new("a.txt", EntryKind::File, 1),
        Entry::new("b.txt", EntryKind::File, 2),
        hidden("Icon", EntryKind::File),
    ]
}

fn loading(filter: PanelFilter) -> Panel {
    Panel::loading(Location { zone: ZoneId::new(1), path: "/root/a".into() }, "/root".into()).with_filter(filter)
}

fn listed_with(filter: PanelFilter, land_on: Option<&str>) -> Panel {
    let mut panel = loading(filter);
    let listing = SortedListing::new(listing(), Order::default());
    panel.listed(listing, &mut IdCounter::new(), land_on.map(OsStr::new)).unwrap();
    panel
}

/// The sample listed with every row shown.
fn open() -> Panel {
    listed_with(PanelFilter::default(), None)
}

fn names(panel: &Panel) -> Vec<String> {
    panel.view(None, None).rows.entries.into_iter().map(|row| row.name).collect()
}

fn id_of(panel: &Panel, name: &str) -> EntryId {
    panel.all.iter().find(|(view, _)| view.name == name).unwrap().0.id
}

fn cursor_name(panel: &Panel) -> Option<String> {
    panel.cursor_entry().map(|view| view.name.clone())
}

fn cursor_on(panel: &mut Panel, name: &str) {
    let entry = id_of(panel, name);
    panel.move_cursor(&CursorMove::To { entry }).unwrap();
}

fn other() -> Location {
    Location { zone: ZoneId::new(1), path: "/root/b".into() }
}

mod negative {
    use super::*;

    #[test]
    fn a_filtered_entry_is_never_in_a_target() {
        let mut panel = open();
        panel.select(&SelectRequest::All, &[]).unwrap();
        cursor_on(&mut panel, ".env");
        panel.set_filter(hidden_off());
        let target = panel.target(PanelId::Left, &other());
        let selected: Vec<&str> = target.selected.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(selected, ["docs", "a.txt", "b.txt"]);
        assert_eq!(target.cursor.map(|entry| entry.name), Some("a.txt".to_owned()));
        let acted: Vec<String> = panel.acted_on().into_iter().map(|(view, _)| view.name).collect();
        assert_eq!(acted, ["docs", "a.txt", "b.txt"]);
    }

    #[test]
    fn a_selected_entry_the_filter_hides_is_unselected() {
        let mut panel = open();
        panel.toggle_select(id_of(&panel, ".env")).unwrap();
        panel.toggle_select(id_of(&panel, "a.txt")).unwrap();
        panel.set_filter(hidden_off());
        assert_eq!(panel.view(None, None).selected, 1);
        assert_eq!(panel.selected_names(), [OsString::from("a.txt")]);
        panel.set_filter(PanelFilter::default());
        assert_eq!(panel.selected_names(), [OsString::from("a.txt")]);
    }

    #[test]
    fn a_cursor_on_a_row_left_out_goes_to_the_next_shown_row() {
        let mut panel = open();
        cursor_on(&mut panel, ".git");
        panel.set_filter(hidden_off());
        assert_eq!(cursor_name(&panel).as_deref(), Some("docs"));
        let mut last = open();
        cursor_on(&mut last, "Icon");
        last.set_filter(hidden_off());
        assert_eq!(cursor_name(&last).as_deref(), Some("b.txt"));
        let view = last.view(None, None);
        assert_eq!(view.cursor.map(|at| at.index), Some(3));
    }

    #[test]
    fn a_panel_made_anew_elsewhere_drops_the_quick_text() {
        let quick = PanelFilter { quick: Some("a".to_owned()), ..hidden_off() };
        let panel = listed_with(quick.clone(), None);
        assert_eq!(panel.filter_for(&other()), hidden_off());
        assert_eq!(panel.filter_for(panel.location()), quick);
    }

    #[test]
    fn a_land_on_name_left_out_lands_on_the_first_row() {
        let panel = listed_with(hidden_off(), Some(".env"));
        assert_eq!(cursor_name(&panel).as_deref(), Some(".."));
        assert_eq!(names(&panel), ["..", "docs", "a.txt", "b.txt"]);
    }

    #[test]
    fn quick_search_never_lands_on_the_parent_row() {
        let mut panel = open();
        cursor_on(&mut panel, "a.txt");
        assert!(!panel.quick_search(".."));
        assert_eq!(cursor_name(&panel).as_deref(), Some("a.txt"));
    }

    #[test]
    fn a_text_no_name_holds_leaves_the_cursor() {
        let mut panel = open();
        cursor_on(&mut panel, "b.txt");
        let before = panel.view(None, None);
        assert!(!panel.quick_search("zzz"));
        assert_eq!(panel.view(None, None), before);
    }

    #[test]
    fn quick_search_sees_only_the_shown_rows() {
        let mut panel = listed_with(hidden_off(), None);
        cursor_on(&mut panel, "a.txt");
        assert!(!panel.quick_search("icon"));
        assert!(!panel.quick_search(".env"));
        assert_eq!(cursor_name(&panel).as_deref(), Some("a.txt"));
    }

    #[test]
    fn an_empty_text_moves_nothing() {
        let mut panel = open();
        cursor_on(&mut panel, "b.txt");
        assert!(!panel.quick_search(""));
        assert_eq!(cursor_name(&panel).as_deref(), Some("b.txt"));
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_counts_are_of_the_shown_rows() {
        let panel = listed_with(hidden_off(), None);
        let view = panel.view(None, None);
        assert_eq!((view.total, view.filter.left_out), (4, 3));
        let status = core_text(PANEL_SUMMARY_FILTERED)
            .with("count", TextArg::Count(3))
            .with("selected", TextArg::Count(0))
            .with("left_out", TextArg::Count(3));
        assert_eq!(view.status, status);
    }

    #[test]
    fn a_sort_keeps_the_filter() {
        let mut panel = listed_with(hidden_off(), None);
        let order =
            Order { sort: Sort { key: SortKey::Name, direction: SortDirection::Descending }, folders_first: true };
        let places = panel.keys.order(order, &[]);
        panel.arrange(order, &places);
        assert_eq!(names(&panel), ["..", "docs", "b.txt", "a.txt"]);
        assert_eq!(panel.left_out(), 3);
    }

    #[test]
    fn a_size_of_a_folder_left_out_is_kept() {
        let mut panel = listed_with(hidden_off(), None);
        let git = id_of(&panel, ".git");
        let size = SizeView::Counted { bytes: ByteSize::new(42), partial: false };
        assert!(panel.set_size(git, size));
        panel.set_filter(PanelFilter::default());
        let row = panel.view(None, None).rows.entries.into_iter().find(|row| row.name == ".git").unwrap();
        assert_eq!(row.size, size);
    }

    #[test]
    fn turning_hidden_on_shows_the_rows_in_their_order() {
        let mut panel = listed_with(hidden_off(), None);
        let before = names(&panel);
        panel.set_filter(PanelFilter::default());
        assert_eq!(before, ["..", "docs", "a.txt", "b.txt"]);
        assert_eq!(names(&panel), ["..", ".git", "docs", ".env", "a.txt", "b.txt", "Icon"]);
        assert_eq!(names(&panel), names(&open()));
        assert_eq!(panel.view(None, None).filter, commander_core::FilterView::default());
    }

    #[test]
    fn quick_search_prefers_a_start_then_a_part() {
        let mut panel = open();
        assert!(panel.quick_search("i"));
        assert_eq!(cursor_name(&panel).as_deref(), Some("Icon"));
        assert!(panel.quick_search("xt"));
        assert_eq!(cursor_name(&panel).as_deref(), Some("a.txt"));
    }

    #[test]
    fn quick_search_folds_the_case() {
        let mut panel = open();
        assert!(panel.quick_search("DOC"));
        assert_eq!(cursor_name(&panel).as_deref(), Some("docs"));
        assert!(panel.quick_search("icON"));
        assert_eq!(cursor_name(&panel).as_deref(), Some("Icon"));
    }

    #[test]
    fn quick_search_finds_a_letter_with_a_mark_in_both_its_forms() {
        for (composed, apart) in [("\u{439}", "\u{438}\u{306}"), ("\u{451}", "\u{435}\u{308}"), ("\u{e9}", "e\u{301}")]
        {
            for (typed, there) in [(composed, apart), (apart, composed)] {
                let name = format!("Ma{there}.pdf");
                let mut panel = loading(PanelFilter::default());
                let entries = vec![Entry::new("a.txt", EntryKind::File, 1), Entry::new(&name, EntryKind::File, 1)];
                let listing = SortedListing::new(entries, Order::default());
                panel.listed(listing, &mut IdCounter::new(), None).unwrap();

                assert!(panel.quick_search(&format!("ma{typed}")), "{typed:?} in {there:?}");
                assert_eq!(cursor_name(&panel), Some(name));
            }
        }
    }

    #[test]
    fn quick_search_keeps_the_cursor_in_the_window() {
        let mut panel = open();
        panel.show_rows(0, 2);
        assert!(panel.quick_search("icon"));
        let view = panel.view(None, None);
        assert_eq!(view.cursor.map(|at| at.index), Some(6));
        assert_eq!(names(&panel), ["b.txt", "Icon"]);
    }
}
