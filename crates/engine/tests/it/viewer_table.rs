//! A CSV or TSV file in the viewer: it opens as a table, which is read whole once, sorted, searched and copied by its
//! rows, and what is no table is shown as its text and says why.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use commander_core::{
    ByteSize, CancelToken, CommandError, ContentError, CopyWhat, FindHow, FindQuery, FindState, TableBody, TableSort,
    Text, TextArg, TextBody, VIEWER_COPIED, VIEWER_COPY_FAILED, VIEWER_COPY_TOO_LARGE, VIEWER_FAILED_CHANGING,
    VIEWER_FAILED_PERMISSION, VIEWER_FAILED_UNREADABLE, VIEWER_FIND_NOT_IN_ENCODING, VIEWER_LIMIT_COLUMNS,
    VIEWER_LIMIT_ROWS, VIEWER_NOTE_CHANGED, VIEWER_NOTE_NOT_CSV, VIEWER_NOTE_TOO_LARGE, ViewerBody, ViewerId,
    ViewerMode, ViewerPlace, ViewerRequest, ViewerView, WINDOW_BYTES, core_text,
};
use commander_testing::{FakeContent, FakeDesktop, Gate, Node};

use crate::support::{Setup, assert_no_event_before_the_barrier, engine_with_desktop, root};
use crate::viewer::helpers::*;

const TABLES: &[Node<'_>] = &[Node::File("home/a.csv", 5), Node::File("home/b.tsv", 5), Node::Folder("home/docs")];
const MIB: u64 = 1024 * 1024;
const LIMIT: u64 = 50_000_000;
const COPY_LIMIT: usize = 16 * 1024 * 1024;
const WITH_TABLE: [ViewerMode; 4] = [ViewerMode::Table, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info];
const PEOPLE: &str = "name,age\nCarl,9\nAnna,10\nBoris,\nDora,9\n";

fn a_csv() -> PathBuf {
    root().join("home/a.csv")
}

/// `home/a.csv` holds `text` over `content`; what is copied goes to the clipboard given.
fn listed_with_clipboard(content: FakeContent, text: &[u8]) -> (Setup, Arc<FakeDesktop>) {
    let desktop = Arc::new(FakeDesktop::new());
    let given = Arc::clone(&desktop);
    let setup = listed_by(content, |content| engine_with_desktop(TABLES, content, given));
    setup.content.put(&a_csv(), text);
    (setup, desktop)
}

fn opened(text: &str) -> (Setup, ViewerView) {
    opened_over(FakeContent::new(), text)
}

fn opened_over(content: FakeContent, text: &str) -> (Setup, ViewerView) {
    let (setup, _) = listed_with_clipboard(content, text.as_bytes());
    open_file(&setup, "a.csv");
    let view = first_shown(&setup);
    (setup, view)
}

/// `count` rows of their number and `x`.
fn numbered(count: u32) -> String {
    let rows: Vec<String> = (0..count).map(|row| format!("{row},x")).collect();
    format!("number,letter\n{}\n", rows.join("\n"))
}

fn table_of(view: &ViewerView) -> &TableBody {
    let ViewerBody::Table(body) = &view.body else { unreachable!("no table: {view:?}") };
    body
}

fn text_of(view: &ViewerView) -> &TextBody {
    let ViewerBody::Text(body) = &view.body else { unreachable!("no text: {view:?}") };
    body
}

fn column(view: &ViewerView, column: usize) -> Vec<&str> {
    table_of(view).rows.iter().map(|row| row.cells[column].as_str()).collect()
}

/// The place of the first row and the number of the rows.
fn span(view: &ViewerView) -> (u32, usize) {
    (table_of(view).first, table_of(view).rows.len())
}

fn show(setup: &Setup, viewer: ViewerId, at: ViewerPlace, before: u32) -> u32 {
    let asked = next_asked();
    setup.engine.viewer(ViewerRequest::Show { viewer, at, before, fills: false, asked }).unwrap();
    asked
}

fn sort(setup: &Setup, viewer: ViewerId, column: u32) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::SortTable { viewer, column, asked: next_asked() })
}

/// The next table published once `column` was clicked.
fn sorted(setup: &Setup, viewer: ViewerId, column: u32) -> ViewerView {
    sort(setup, viewer, column).unwrap();
    next_viewer(setup).unwrap()
}

fn query(text: &str) -> FindQuery {
    FindQuery { text: text.to_owned(), how: FindHow::Text, match_case: false, whole_words: false }
}

fn find(setup: &Setup, viewer: ViewerId, query: &FindQuery, back: bool) -> ViewerView {
    let request = ViewerRequest::Find { viewer, query: query.clone(), back, asked: next_asked() };
    setup.engine.viewer(request).unwrap();
    next_viewer(setup).unwrap()
}

/// The place of the row found and the numbers of the rows that are marked.
fn found(view: &ViewerView) -> (Option<u64>, Vec<u32>) {
    let place = match view.find.as_ref().map(|find| &find.state) {
        Some(FindState::Found { offset, column: 0, to }) if to.offset == *offset => Some(*offset),
        _ => None,
    };
    (place, table_of(view).rows.iter().filter(|row| row.marked).map(|row| row.row).collect())
}

/// What is said once `what` of the table shown was asked for.
fn said_of(setup: &Setup, view: &ViewerView, what: CopyWhat) -> Text {
    setup.engine.viewer(ViewerRequest::Copy { viewer: view.viewer, what, read: table_of(view).read }).unwrap();
    std::iter::repeat_with(|| next_viewer(setup).unwrap()).find_map(|view| view.said).unwrap()
}

/// The next view in `mode` that shows something. What is said of the mode before may still come.
fn turned_to(setup: &Setup, viewer: ViewerId, mode: ViewerMode) -> ViewerView {
    set_mode(setup, viewer, mode).unwrap();
    std::iter::repeat_with(|| first_shown(setup)).find(|view| view.mode == mode).unwrap()
}

fn read_in(setup: &Setup, viewer: ViewerId, encoding: &str) {
    setup.engine.viewer(ViewerRequest::SetEncoding { viewer, encoding: Some(encoding.to_owned()) }).unwrap();
}

/// A disk whose read of all of a file of `size` bytes waits for the gate.
fn holding_the_whole(size: usize) -> (FakeContent, Arc<Gate>) {
    let gate = Arc::new(Gate::new());
    let held = Arc::clone(&gate);
    let content = FakeContent::new().judging(move |_, read| {
        if usize::try_from(read.len) == Ok(size) {
            held.wait_or_cancel(&CancelToken::new());
        }
        Ok(())
    });
    (content, gate)
}

fn limit_of(limit: TextArg) -> Text {
    core_text(VIEWER_NOTE_TOO_LARGE).with("limit", limit)
}

mod negative {
    use super::*;

    #[test]
    fn a_file_above_50_mb_is_shown_as_text_and_none_of_it_is_read_whole() {
        // A read of more than the rows need fails, and with it the table: only the count of the lines goes without.
        let content =
            FakeContent::new().judging(|_, read| if read.len > MIB / 2 { Err(ContentError::Failed) } else { Ok(()) });
        let (setup, _) = listed_with_clipboard(content, &vec![b','; usize::try_from(LIMIT).unwrap() + 1]);
        open_file(&setup, "a.csv");

        let view = first_shown(&setup);

        assert_eq!((view.mode, &view.modes[..]), (ViewerMode::Text, &WITH_TABLE[1..]));
        assert_eq!(view.notes, [limit_of(TextArg::Size(ByteSize::new(LIMIT)))]);
    }

    #[test]
    fn a_text_that_is_no_table_is_shown_as_text_and_says_so() {
        let (setup, view) = opened("one line\nanother, longer one\n");

        assert_eq!((view.mode, &view.modes[..]), (ViewerMode::Text, &WITH_TABLE[1..]));
        assert_eq!((text_of(&view).rows.len(), &view.notes[..]), (2, &[core_text(VIEWER_NOTE_NOT_CSV)][..]));
        assert_eq!(set_mode(&setup, view.viewer, ViewerMode::Table), Err(CommandError::UnknownViewer));
        // It is said of the text shown in place of the table.
        let hex = turned_to(&setup, view.viewer, ViewerMode::Hex);
        assert_eq!((hex.notes, hex.modes), (vec![], WITH_TABLE[1..].to_vec()));
    }

    #[test]
    fn too_many_columns_name_the_limit() {
        let line = vec!["1"; 1_001].join(",");
        let (_setup, view) = opened(&format!("{line}\n{line}\n"));

        let limit = core_text(VIEWER_LIMIT_COLUMNS).with("count", TextArg::Count(1_000));
        assert_eq!((view.mode, view.notes), (ViewerMode::Text, vec![limit_of(TextArg::List(vec![limit]))]));
    }

    #[test]
    fn too_many_rows_name_the_limit() {
        let (_setup, view) = opened(&"1,2\n".repeat(1_000_001));

        let limit = core_text(VIEWER_LIMIT_ROWS).with("count", TextArg::Count(1_000_000));
        assert_eq!((view.mode, view.notes), (ViewerMode::Text, vec![limit_of(TextArg::List(vec![limit]))]));
    }

    #[test]
    fn a_mode_chosen_after_the_fall_back_is_kept_by_a_reload() {
        let (setup, view) = opened("no table\n");
        turned_to(&setup, view.viewer, ViewerMode::Hex);
        setup.content.replace(&a_csv(), PEOPLE.as_bytes());

        reload(&setup, view.viewer).unwrap();

        let is_read = |view: &ViewerView| view.modes == WITH_TABLE;
        let hex = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(is_read).unwrap();
        assert_eq!(hex.mode, ViewerMode::Hex);
        assert_eq!(table_of(&turned_to(&setup, view.viewer, ViewerMode::Table)).total, 4);
    }

    #[test]
    fn a_reload_says_again_that_it_is_no_table() {
        let (setup, view) = opened("no table\n");

        reload(&setup, view.viewer).unwrap();

        let again = first_shown(&setup);
        assert_eq!((again.mode, again.modes), (view.mode, view.modes));
        assert_eq!(again.notes, [core_text(VIEWER_NOTE_NOT_CSV)]);
    }

    #[test]
    fn another_encoding_of_the_text_offers_the_table_again_and_does_not_go_to_it() {
        let (setup, view) = opened("no table\n");

        read_in(&setup, view.viewer, "windows-1251");

        let is_read =
            |view: &ViewerView| matches!(&view.body, ViewerBody::Text(body) if body.encoding == "windows-1251");
        let text = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(is_read).unwrap();
        assert_eq!((text.mode, &text.modes[..], text.notes), (ViewerMode::Text, &WITH_TABLE[..], vec![]));
        // It is tried again, and says again what it comes to.
        set_mode(&setup, view.viewer, ViewerMode::Table).unwrap();
        let has_fallen_back = |view: &ViewerView| view.modes == WITH_TABLE[1..];
        let again = std::iter::repeat_with(|| first_shown(&setup)).find(has_fallen_back).unwrap();
        assert_eq!((again.mode, &again.notes[..]), (ViewerMode::Text, &[core_text(VIEWER_NOTE_NOT_CSV)][..]));
    }

    #[test]
    fn a_close_while_the_table_is_read_ends_it() {
        let (content, gate) = holding_the_whole(PEOPLE.len());
        let (setup, _) = listed_with_clipboard(content, PEOPLE.as_bytes());
        open_file(&setup, "a.csv");
        assert!(gate.wait_until_reached());

        close(&setup).unwrap();

        while next_viewer(&setup).is_some() {}
        gate.open();
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn another_mode_drops_the_table_under_way() {
        let (content, gate) = holding_the_whole(PEOPLE.len());
        let (setup, _) = listed_with_clipboard(content, PEOPLE.as_bytes());
        open_file(&setup, "a.csv");
        assert!(gate.wait_until_reached());
        let viewer = shown(&setup).unwrap().viewer;

        set_mode(&setup, viewer, ViewerMode::Info).unwrap();
        gate.open();

        let info = first_shown(&setup);
        assert_eq!((info.mode, &info.modes[..]), (ViewerMode::Info, &WITH_TABLE[..]));
        assert_no_event_before_the_barrier(&setup);
        // It is read when it is asked for, and never left at its opening.
        assert_eq!(table_of(&turned_to(&setup, viewer, ViewerMode::Table)).total, 4);
    }

    #[test]
    fn a_place_asked_for_while_the_table_is_read_leaves_the_read() {
        let text = numbered(1_000);
        let (content, gate) = holding_the_whole(text.len());
        let (setup, _) = listed_with_clipboard(content, text.as_bytes());
        open_file(&setup, "a.csv");
        assert!(gate.wait_until_reached());
        let viewer = shown(&setup).unwrap().viewer;

        let asked = show(&setup, viewer, ViewerPlace::Row { row: 500 }, 0);
        gate.open();

        let view = first_shown(&setup);
        assert_eq!((span(&view), table_of(&view).answers), ((500, 256), asked));
        let whole = setup.content.reads().iter().filter(|read| usize::try_from(read.len) == Ok(text.len())).count();
        assert_eq!(whole, 1);
    }

    #[test]
    fn a_failed_read_is_failed_and_no_text() {
        for (error, reason) in [
            (ContentError::PermissionDenied, VIEWER_FAILED_PERMISSION),
            (ContentError::Failed, VIEWER_FAILED_UNREADABLE),
        ] {
            let content = FakeContent::new().judging(move |_, read| {
                if usize::try_from(read.len) == Ok(PEOPLE.len()) { Err(error) } else { Ok(()) }
            });
            let (setup, view) = opened_over(content, PEOPLE);

            assert_eq!((view.mode, view.body), (ViewerMode::Table, failed(reason)));
            assert_eq!(view.modes, WITH_TABLE, "{error:?}");
            assert_eq!(turned_to(&setup, view.viewer, ViewerMode::Hex).mode, ViewerMode::Hex);
        }
    }

    #[test]
    fn a_file_that_changes_each_time_is_failed() {
        let writes = AtomicU32::new(0);
        let content = FakeContent::new().before_reads(move |content| {
            let write = writes.fetch_add(1, Ordering::SeqCst);
            content.replace(&a_csv(), format!("a,b\n{write},2\n").as_bytes());
        });
        let (_setup, view) = opened_over(content, PEOPLE);

        assert_eq!(view.body, failed(VIEWER_FAILED_CHANGING));
    }

    #[test]
    fn a_column_that_is_not_there_is_refused() {
        let (setup, view) = opened(PEOPLE);

        assert_eq!(sort(&setup, view.viewer, 2), Err(CommandError::UnknownViewer));
        assert_eq!(sort(&setup, ViewerId::new(99), 0), Err(CommandError::UnknownViewer));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(table_of(&shown(&setup).unwrap()).sort, None);
    }

    #[test]
    fn a_table_request_on_a_text_changes_nothing() {
        let (setup, view) = opened(PEOPLE);
        set_mode(&setup, view.viewer, ViewerMode::Text).unwrap();
        settled(&setup);

        sort(&setup, view.viewer, 0).unwrap();
        for what in [CopyWhat::Row { row: 0 }, CopyWhat::Cell { row: 0, column: 0 }] {
            setup.engine.viewer(ViewerRequest::Copy { viewer: view.viewer, what, read: 1 }).unwrap();
        }

        assert_no_event_before_the_barrier(&setup);
        let table = turned_to(&setup, view.viewer, ViewerMode::Table);
        assert_eq!((table_of(&table).sort, table.said), (None, None));
    }

    #[test]
    fn a_place_of_the_other_kind_is_answered_and_moves_nothing() {
        let (setup, view) = opened(&numbered(1_000));
        for at in [ViewerPlace::Offset { offset: 700 }, ViewerPlace::Line { line: 700 }] {
            let asked = show(&setup, view.viewer, at, 0);
            let view = next_viewer(&setup).unwrap();
            assert_eq!((span(&view), table_of(&view).answers), ((0, 256), asked), "{at:?}");
        }
        set_mode(&setup, view.viewer, ViewerMode::Text).unwrap();
        settled(&setup);
        let asked = show(&setup, view.viewer, ViewerPlace::Row { row: 700 }, 0);
        let text = next_viewer(&setup).unwrap();
        assert_eq!((text_of(&text).rows[0].offset, text_of(&text).answers), (0, asked));
    }

    #[test]
    fn a_table_has_no_place_to_type() {
        let (setup, view) = opened(PEOPLE);
        let request = ViewerRequest::GoTo { viewer: view.viewer, text: "2".to_owned(), asked: next_asked() };

        assert_eq!(setup.engine.viewer(request), Err(CommandError::GoToRefused { mode: ViewerMode::Table }));
    }

    #[test]
    fn a_cell_and_a_row_are_cut_to_the_window() {
        let line = vec!["я".repeat(2_000); 1_000].join(",");
        let (_setup, view) = opened(&format!("{line}\n{line}\n{line}\n"));

        let body = table_of(&view);
        let sent: usize = body.rows.iter().flat_map(|row| &row.cells).map(String::len).sum();
        assert!(sent <= WINDOW_BYTES, "{sent}");
        assert_eq!((body.first, body.rows.len(), body.total), (0, 1, 3));
        assert_eq!(body.rows[0].cells[0], format!("{}…", "я".repeat(261)));
        assert_eq!(body.columns.len(), 1_000);
    }

    #[test]
    fn a_name_is_cut_as_a_cell_is() {
        let long = "n".repeat(2_000);
        let (_setup, view) = opened(&format!("{long},b\n1,{long}\n"));

        let cut = format!("{}…", "n".repeat(1_023));
        assert_eq!(table_of(&view).columns[0].name, cut);
        assert_eq!(table_of(&view).rows[0].cells[1], cut);
    }

    #[test]
    fn a_row_above_the_copy_limit_is_said() {
        let half = "x".repeat(COPY_LIMIT / 2);
        let (setup, desktop) = listed_with_clipboard(FakeContent::new(), format!("{half},{half}\na,b\n").as_bytes());
        open_file(&setup, "a.csv");
        let view = first_shown(&setup);

        let limit = TextArg::Size(ByteSize::new(u64::try_from(COPY_LIMIT).unwrap()));
        let too_large = core_text(VIEWER_COPY_TOO_LARGE).with("limit", limit);
        assert_eq!(said_of(&setup, &view, CopyWhat::Row { row: 0 }), too_large);
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn a_cell_of_the_table_before_is_not_copied() {
        let (setup, desktop) = listed_with_clipboard(FakeContent::new(), PEOPLE.as_bytes());
        open_file(&setup, "a.csv");
        let before = first_shown(&setup);
        reload(&setup, before.viewer).unwrap();
        first_shown(&setup);

        assert_eq!(said_of(&setup, &before, CopyWhat::Cell { row: 0, column: 0 }), core_text(VIEWER_COPY_FAILED));
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn a_cell_or_a_row_that_is_not_there_copies_nothing() {
        let (setup, desktop) = listed_with_clipboard(FakeContent::new(), PEOPLE.as_bytes());
        open_file(&setup, "a.csv");
        let view = first_shown(&setup);
        for what in
            [CopyWhat::Cell { row: 9, column: 0 }, CopyWhat::Cell { row: 0, column: 9 }, CopyWhat::Row { row: 9 }]
        {
            let request = ViewerRequest::Copy { viewer: view.viewer, what, read: table_of(&view).read };
            setup.engine.viewer(request).unwrap();
        }

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn a_search_that_finds_nothing_leaves_the_rows() {
        let (setup, view) = opened(PEOPLE);

        let none = find(&setup, view.viewer, &query("zebra"), false);
        assert_eq!(none.find.as_ref().map(|find| &find.state), Some(&FindState::NotFound));
        assert_eq!((span(&none), found(&none)), ((0, 4), (None, vec![])));
    }

    #[test]
    fn a_text_the_encoding_has_not_is_said() {
        let (setup, _) = listed_with_clipboard(FakeContent::new(), PEOPLE.as_bytes());
        open_file(&setup, "a.csv");
        let viewer = first_shown(&setup).viewer;
        read_in(&setup, viewer, "windows-1251");
        first_shown(&setup);

        let refused = find(&setup, viewer, &query("\u{65e5}"), false);
        let reason = core_text(VIEWER_FIND_NOT_IN_ENCODING).with("encoding", TextArg::Text("windows-1251".to_owned()));
        assert_eq!(refused.find.map(|find| find.state), Some(FindState::Invalid { reason }));
    }

    #[test]
    fn a_sort_ends_the_search_of_the_order_before() {
        let (setup, view) = opened(PEOPLE);
        assert_eq!(found(&find(&setup, view.viewer, &query("anna"), false)), (Some(1), vec![1]));

        sort(&setup, view.viewer, 0).unwrap();

        let is_sorted = |view: &ViewerView| table_of(view).sort.is_some();
        let sorted = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(is_sorted).unwrap();
        assert_eq!((sorted.find.as_ref(), found(&sorted)), (None, (None, vec![])));
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_csv_opens_as_a_table() {
        let (setup, view) = opened(PEOPLE);

        assert_eq!((view.mode, &view.modes[..], &view.notes[..]), (ViewerMode::Table, &WITH_TABLE[..], &[][..]));
        let body = table_of(&view);
        let columns: Vec<_> = body.columns.iter().map(|column| (column.name.as_str(), column.numeric)).collect();
        assert_eq!(columns, [("name", false), ("age", true)]);
        assert_eq!((body.first, body.total, body.sort), (0, 4, None));
        assert_eq!(body.rows.iter().map(|row| row.row).collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert_eq!(
            (column(&view, 0), column(&view, 1)),
            (vec!["Carl", "Anna", "Boris", "Dora"], vec!["9", "10", "", "9"])
        );

        close(&setup).unwrap();
        setup.content.put(&root().join("home/b.tsv"), b"a,b\tc\n1\t2\n");
        open_file(&setup, "b.tsv");
        while next_viewer(&setup).is_some() {}
        assert_eq!(table_of(&first_shown(&setup)).columns[0].name, "a,b");
    }

    #[test]
    fn a_window_holds_at_most_256_rows() {
        let (setup, view) = opened(&numbered(1_000));
        assert_eq!((span(&view), table_of(&view).total), ((0, 256), 1_000));

        let windows = [
            (ViewerPlace::Row { row: 500 }, 96, 404),
            (ViewerPlace::End, 0, 744),
            (ViewerPlace::Fraction { of: 5_000 }, 0, 500),
            (ViewerPlace::Start, 10, 0),
        ];
        for (at, before, first) in windows {
            let asked = show(&setup, view.viewer, at, before);
            let view = next_viewer(&setup).unwrap();
            assert_eq!((span(&view), table_of(&view).answers), ((first, 256), asked), "{at:?}");
            assert_eq!(column(&view, 0)[0], first.to_string());
        }
    }

    #[test]
    fn sorts_three_ways_in_turn() {
        let (setup, view) = opened(PEOPLE);
        let viewer = view.viewer;
        let by = |column, descending| Some(TableSort { column, descending });

        let ascending = sorted(&setup, viewer, 1);
        assert_eq!(
            (table_of(&ascending).sort, column(&ascending, 0)),
            (by(1, false), vec!["Carl", "Dora", "Anna", "Boris"])
        );
        assert_eq!(table_of(&ascending).rows.iter().map(|row| row.row).collect::<Vec<_>>(), [0, 3, 1, 2]);
        let descending = sorted(&setup, viewer, 1);
        assert_eq!(
            (table_of(&descending).sort, column(&descending, 0)),
            (by(1, true), vec!["Anna", "Carl", "Dora", "Boris"])
        );
        let unsorted = sorted(&setup, viewer, 1);
        assert_eq!((table_of(&unsorted).sort, column(&unsorted, 0)), (None, column(&view, 0)));

        sorted(&setup, viewer, 1);
        let other = sorted(&setup, viewer, 0);
        assert_eq!((table_of(&other).sort, column(&other, 0)), (by(0, false), vec!["Anna", "Boris", "Carl", "Dora"]));
    }

    #[test]
    fn a_sort_goes_to_the_first_row_and_says_so() {
        let (setup, view) = opened(&numbered(1_000));
        show(&setup, view.viewer, ViewerPlace::End, 0);
        let end = next_viewer(&setup).unwrap();

        let sorted = sorted(&setup, view.viewer, 0);

        assert_eq!(span(&sorted), (0, 256));
        assert_eq!(table_of(&sorted).gone, table_of(&sorted).answers);
        assert_ne!(table_of(&sorted).gone, table_of(&end).gone);
    }

    #[test]
    fn a_sort_is_kept_while_scrolling() {
        let (setup, view) = opened(&numbered(1_000));
        sorted(&setup, view.viewer, 0);
        let descending = sorted(&setup, view.viewer, 0);
        assert_eq!(column(&descending, 0)[0], "999");

        show(&setup, view.viewer, ViewerPlace::Row { row: 300 }, 0);

        let scrolled = next_viewer(&setup).unwrap();
        assert_eq!((column(&scrolled, 0)[0], table_of(&scrolled).rows[0].row), ("699", 699));
        assert_eq!(table_of(&scrolled).sort, Some(TableSort { column: 0, descending: true }));
    }

    #[test]
    fn the_text_and_the_table_each_keep_their_place() {
        let (setup, view) = opened(&numbered(5_000));
        let viewer = view.viewer;
        sorted(&setup, viewer, 0);
        show(&setup, viewer, ViewerPlace::Row { row: 3_000 }, 0);
        next_viewer(&setup).unwrap();
        turned_to(&setup, viewer, ViewerMode::Text);
        show(&setup, viewer, ViewerPlace::Offset { offset: 14 + 6 * 1_000 }, 0);
        let is_there = |view: &ViewerView| text_of(view).rows[0].offset > 5_000;
        let there = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(is_there).unwrap();
        let place = text_of(&there).anchor;

        let table = turned_to(&setup, viewer, ViewerMode::Table);
        assert_eq!((span(&table), table_of(&table).sort.is_some()), ((3_000, 256), true));
        let text = turned_to(&setup, viewer, ViewerMode::Text);
        assert_eq!(text_of(&text).anchor, place);
    }

    #[test]
    fn the_table_is_not_read_again_after_another_mode() {
        let (setup, view) = opened(&numbered(5_000));
        sorted(&setup, view.viewer, 0);
        turned_to(&setup, view.viewer, ViewerMode::Text);

        // The lines of the text are counted by a read as long as the table's: a disk that gives nothing more tells them apart.
        setup.content.fail_reads(&a_csv(), ContentError::PermissionDenied);

        let table = turned_to(&setup, view.viewer, ViewerMode::Table);
        assert_eq!((span(&table), table_of(&table).sort.is_some()), ((0, 256), true));
    }

    #[test]
    fn finds_the_next_row_in_the_order_shown() {
        let (setup, view) = opened("name,age\nmax,3\nmaxim,1\nleo,4\nMAX,2\n");
        let viewer = view.viewer;
        sorted(&setup, viewer, 1);
        let max = query("max");

        let places: Vec<_> = (0..4).map(|_| found(&find(&setup, viewer, &max, false))).collect();
        let marked = vec![1, 3, 0];
        assert_eq!(places, [0, 1, 2, 0].map(|place| (Some(place), marked.clone())));
        let back = find(&setup, viewer, &max, true);
        assert_eq!((found(&back).0, table_of(&back).gone), (Some(2), table_of(&back).answers));
    }

    #[test]
    fn a_row_found_far_away_is_among_the_rows() {
        let (setup, view) = opened(&numbered(5_000));

        let far = find(&setup, view.viewer, &query("4321"), false);

        assert_eq!((found(&far), span(&far)), ((Some(4_321), vec![4_321]), (4_225, 256)));
        setup.engine.viewer(ViewerRequest::EndFind { viewer: view.viewer }).unwrap();
        assert_eq!(found(&next_viewer(&setup).unwrap()), (None, vec![]));
    }

    #[test]
    fn a_match_in_what_is_cut_of_a_cell_is_found() {
        let (setup, view) = opened(&format!("a,b\n{}needle,1\n", "x".repeat(5_000)));

        assert_eq!(found(&find(&setup, view.viewer, &query("needle"), false)), (Some(0), vec![0]));
    }

    #[test]
    fn copies_a_whole_cell() {
        let long = "x\t".repeat(3_000);
        let (setup, desktop) = listed_with_clipboard(FakeContent::new(), format!("a,b\n1,{long}\n2,y\n").as_bytes());
        open_file(&setup, "a.csv");
        let view = first_shown(&setup);

        assert_eq!(said_of(&setup, &view, CopyWhat::Cell { row: 0, column: 1 }), core_text(VIEWER_COPIED));
        assert_eq!(desktop.copied(), [long]);
    }

    #[test]
    fn copies_a_row_with_tabs() {
        let text = "a,b,c\n\"x\ty\r\nz\n\",,7\n2,,\n";
        let (setup, desktop) = listed_with_clipboard(FakeContent::new(), text.as_bytes());
        open_file(&setup, "a.csv");
        let view = first_shown(&setup);

        // The number is that of the file, whatever the order.
        let sorted = sorted(&setup, view.viewer, 2);
        assert_eq!(said_of(&setup, &sorted, CopyWhat::Row { row: 0 }), core_text(VIEWER_COPIED));
        assert_eq!(said_of(&setup, &sorted, CopyWhat::Row { row: 1 }), core_text(VIEWER_COPIED));
        assert_eq!(said_of(&setup, &sorted, CopyWhat::All), core_text(VIEWER_COPIED));
        assert_eq!(desktop.copied(), ["x y z \t\t7", "2\t\t", text]);
    }

    #[test]
    fn an_empty_cell_is_copied_as_empty() {
        // The records that tell the separator agree; the last one is short.
        let text = format!("a,b,c\n1,,3\n{}4,5\n", "7,8,9\n".repeat(20));
        let (setup, desktop) = listed_with_clipboard(FakeContent::new(), text.as_bytes());
        open_file(&setup, "a.csv");
        let view = first_shown(&setup);

        // An empty field, and one that its record has not: both are cells of the table shown.
        for what in [CopyWhat::Cell { row: 0, column: 1 }, CopyWhat::Cell { row: 21, column: 2 }] {
            assert_eq!(said_of(&setup, &view, what), core_text(VIEWER_COPIED), "{what:?}");
        }
        assert_eq!(desktop.copied(), ["", ""]);
    }

    #[test]
    fn another_encoding_reads_it_again() {
        let (setup, _) = listed_with_clipboard(FakeContent::new(), b"a,b\n\xcf\xf0,1\n");
        open_file(&setup, "a.csv");
        let viewer = first_shown(&setup).viewer;
        for (encoding, cell) in [("KOI8-U", "\u{43e}\u{41f}"), ("windows-1251", "\u{41f}\u{440}")] {
            sorted(&setup, viewer, 1);
            read_in(&setup, viewer, encoding);
            let view = first_shown(&setup);
            if table_of(&view).rows[0].cells[0] == cell {
                assert_eq!(table_of(&view).sort, None, "{encoding}");
            } else {
                assert_eq!(encoding, "windows-1251", "it was read in it already");
            }
        }
        assert_eq!(column(&shown(&setup).unwrap(), 0), ["\u{41f}\u{440}"]);
    }

    #[test]
    fn a_file_that_changed_is_read_again() {
        let (setup, view) = opened(PEOPLE);
        sorted(&setup, view.viewer, 0);
        setup.content.replace(&a_csv(), b"a,b\n1,2\n");
        reload(&setup, view.viewer).unwrap();

        let again = first_shown(&setup);
        assert_eq!((table_of(&again).total, table_of(&again).sort), (1, None));
        assert_ne!(table_of(&again).read, table_of(&view).read);
        assert_eq!(again.notes, []);
        assert!(!again.notes.contains(&core_text(VIEWER_NOTE_CHANGED)));
    }
}
