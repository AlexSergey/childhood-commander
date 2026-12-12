//! The tests of a panel's order: how `arrange` moves the rows, and what stays where it was.

use std::time::{Duration, Instant};

use commander_core::{Sort, SortDirection, ZoneId};

use super::*;

const BY_SIZE: Order =
    Order { sort: Sort { key: SortKey::Size, direction: SortDirection::Descending }, folders_first: true };

fn location() -> Location {
    Location { zone: ZoneId::new(1), path: "/root/a".into() }
}

fn loading() -> Panel {
    Panel::loading(location(), "/root".into())
}

fn listing(entries: Vec<Entry>) -> SortedListing {
    SortedListing::new(entries, Order::default())
}

/// Below the root, by name: `..`, the folder `docs`, `a.txt` (1), `b.txt` (3) and `c.txt` (2).
fn sample() -> Panel {
    let mut panel = loading();
    let entries = vec![
        Entry::new("a.txt", EntryKind::File, 1),
        Entry::new("b.txt", EntryKind::File, 3),
        Entry::new("c.txt", EntryKind::File, 2),
        Entry::new("docs", EntryKind::Folder, 0),
    ];
    panel.listed(listing(entries), &mut IdCounter::new(), None).unwrap();
    panel
}

/// Below the root: `..` and `total` files, each larger than the one before it, so by size they are turned round.
fn growing(total: u64) -> Panel {
    let mut panel = loading();
    let entries = (0..total).map(|at| Entry::new(format!("f{at}"), EntryKind::File, at)).collect();
    panel.listed(listing(entries), &mut IdCounter::new(), None).unwrap();
    panel
}

fn sort(panel: &mut Panel, order: Order) {
    let places = panel.keys.order(order, &[]);
    panel.arrange(order, &places);
}

fn names(panel: &Panel) -> Vec<&str> {
    panel.entries.iter().map(|(view, _)| view.name.as_str()).collect()
}

fn id_of(panel: &Panel, name: &str) -> EntryId {
    panel.entries.iter().find(|(view, _)| view.name == name).unwrap().0.id
}

fn cursor_on(panel: &mut Panel, name: &str) {
    let entry = id_of(panel, name);
    panel.move_cursor(&CursorMove::To { entry }).unwrap();
}

fn cursor_index(panel: &Panel) -> Option<u32> {
    panel.view(None, None).cursor.map(|at| at.index)
}

mod negative {
    use super::*;

    #[test]
    fn the_parent_row_stays_first_in_every_order() {
        for key in SortKey::ALL {
            for direction in [SortDirection::Ascending, SortDirection::Descending] {
                for folders_first in [true, false] {
                    let mut panel = sample();
                    let order = Order { sort: Sort { key, direction }, folders_first };
                    sort(&mut panel, order);
                    assert_eq!(names(&panel)[0], "..", "{order:?}");
                    assert_eq!(panel.entries.len(), 5, "{order:?}");
                    assert_eq!(panel.view(None, None).sort, order.sort);
                }
            }
        }
    }

    #[test]
    fn a_window_away_from_the_cursor_stays_when_its_index_does() {
        let mut panel = growing(200);
        panel.show_rows(100, 20);
        assert_eq!(cursor_index(&panel), Some(0));
        sort(&mut panel, BY_SIZE);
        assert_eq!(names(&panel)[1], "f199");
        assert_eq!(cursor_index(&panel), Some(0));
        assert_eq!(panel.window(), Window { first: 100, count: 20 });
    }

    #[test]
    fn arranging_an_empty_panel_changes_only_its_order() {
        let mut panel = loading();
        panel.arrange(BY_SIZE, &[]);
        let before = loading().view(None, None);
        assert_eq!(panel.view(None, None), PanelView { sort: BY_SIZE.sort, ..before });
    }

    #[test]
    fn a_failed_panel_takes_the_order_asked() {
        let mut panel = sample();
        panel.ask_sort(SortKey::Size);
        panel.start_sort(7);
        panel.failed(SourceError::Gone);
        assert_eq!(panel.view(None, None).sort, BY_SIZE.sort);
        assert_eq!((panel.asked(), panel.first_entry), (BY_SIZE, None));
        assert_eq!(*panel.keys, RowKeys::default());
        assert!(!panel.end_sort(7));
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_cursor_and_the_selection_stay_on_their_entries() {
        let mut panel = sample();
        cursor_on(&mut panel, "c.txt");
        for name in ["a.txt", "docs"] {
            panel.toggle_select(id_of(&panel, name)).unwrap();
        }
        let (cursor, selected, status) = (panel.cursor, panel.selected.clone(), panel.status.clone());
        let ids = ["a.txt", "b.txt", "c.txt", "docs"].map(|name| id_of(&panel, name));
        sort(&mut panel, BY_SIZE);
        assert_eq!(names(&panel), ["..", "docs", "b.txt", "c.txt", "a.txt"]);
        assert_eq!((panel.cursor, &panel.selected, &panel.status), (cursor, &selected, &status));
        assert_eq!(ids, ["a.txt", "b.txt", "c.txt", "docs"].map(|name| id_of(&panel, name)));
        assert_eq!(cursor_index(&panel), Some(3));
    }

    #[test]
    fn the_window_follows_the_cursor_to_its_new_row() {
        let mut panel = growing(200);
        panel.show_rows(0, 20);
        cursor_on(&mut panel, "f0");
        sort(&mut panel, BY_SIZE);
        assert_eq!(cursor_index(&panel), Some(200));
        assert_eq!(panel.window(), Window { first: 181, count: 20 });

        sort(&mut panel, Order::default());
        assert_eq!(cursor_index(&panel), Some(1));
        assert_eq!(panel.window(), Window { first: 1, count: 20 });
    }

    #[test]
    fn the_target_lists_the_selection_in_the_order_shown() {
        let mut panel = sample();
        panel.select(&SelectRequest::All, &[]).unwrap();
        sort(&mut panel, BY_SIZE);
        let target = panel.target(PanelId::Left, &location());
        let selected: Vec<_> = target.selected.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(selected, ["docs", "b.txt", "c.txt", "a.txt"]);
    }

    #[test]
    fn a_sweep_after_a_sort_takes_the_rows_shown() {
        let mut panel = sample();
        sort(&mut panel, BY_SIZE);
        cursor_on(&mut panel, "b.txt");
        for _ in 0..2 {
            panel.select(&SelectRequest::Sweep { to: CursorMove::Next }, &[]).unwrap();
        }
        assert_eq!(panel.selected_names(), ["b.txt", "c.txt"]);
        assert_eq!(panel.cursor, Some(id_of(&panel, "a.txt")));
    }

    #[test]
    #[ignore = "a measurement, run by hand in release"]
    fn measures_the_lock_of_a_100_000_row_sort() {
        const COUNT: u64 = 100_000;
        let fresh = || -> Vec<Entry> {
            (0..COUNT)
                .map(|index| {
                    let shuffled = index * 7919 % COUNT;
                    let kind = if shuffled.is_multiple_of(10) { EntryKind::Folder } else { EntryKind::File };
                    Entry::new(format!("Report {shuffled:05} (7).txt"), kind, shuffled * 31 % 65_537)
                })
                .collect()
        };
        let measured = |panel: &mut Panel| -> (Duration, Duration) {
            let sorted = listing(fresh());
            let started = Instant::now();
            panel.listed(sorted, &mut IdCounter::new(), None).unwrap();
            let listed = started.elapsed();
            let places = panel.keys.order(BY_SIZE, &[]);
            let started = Instant::now();
            panel.arrange(BY_SIZE, &places);
            (listed, started.elapsed())
        };
        let runs: Vec<_> = (0..5).map(|_| measured(&mut loading())).collect();
        let listed = runs.iter().map(|(listed, _)| *listed).min();
        let arranged = runs.iter().map(|(_, arranged)| *arranged).min();
        println!("under the lock, {COUNT} rows, best of five: listed {listed:?}, arrange {arranged:?}");
    }
}
