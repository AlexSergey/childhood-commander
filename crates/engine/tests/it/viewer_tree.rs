//! A JSON or XML file in the viewer: it opens as a tree, which is read whole once, folded, searched and copied by its
//! nodes, and what is no tree is shown as its text and says why.

use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{
    ByteSize, CancelToken, CommandError, ContentError, CopyWhat, FindHow, FindQuery, FindState, Text, TextArg,
    TextBody, TreeBody, TreeKind, VIEWER_COPIED, VIEWER_COPY_FAILED, VIEWER_COPY_TOO_LARGE, VIEWER_FAILED_PERMISSION,
    VIEWER_LIMIT_VALUES, VIEWER_NOTE_NOT_JSON, VIEWER_NOTE_NOT_XML, VIEWER_NOTE_TOO_DEEP, VIEWER_NOTE_TOO_LARGE,
    ViewerBody, ViewerId, ViewerMode, ViewerPlace, ViewerRequest, ViewerView, WINDOW_BYTES, core_text,
};
use commander_testing::{FakeContent, FakeDesktop, Gate, Node};

use crate::support::{Setup, assert_no_event_before_the_barrier, engine_with_desktop, root};
use crate::viewer::helpers::*;

const FILES: &[Node<'_>] = &[
    Node::File("home/a.json", 5),
    Node::File("home/a.xml", 5),
    Node::File("home/a.txt", 5),
    Node::Folder("home/docs"),
];
const MIB: u64 = 1024 * 1024;
const LIMIT: u64 = 50_000_000;
const COPY_LIMIT: usize = 16 * 1024 * 1024;
const WITH_TREE: [ViewerMode; 4] = [ViewerMode::Tree, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info];
/// 0 the root, 1 `name`, 2 `tags`, 3 and 4 its items, 5 `size`, 6 its `wide`, 7 `last`.
const THING: &str = r#"{"name": "r\u00e9sum\u00e9", "tags": ["red", "blue"], "size": {"wide": 1.0}, "last": null}"#;

fn a_json() -> PathBuf {
    root().join("home/a.json")
}

/// `home/a.json` holds `text` over `content`; what is copied goes to the clipboard given.
fn listed_with_clipboard(content: FakeContent, text: &[u8]) -> (Setup, Arc<FakeDesktop>) {
    let desktop = Arc::new(FakeDesktop::new());
    let given = Arc::clone(&desktop);
    let setup = listed_by(content, |content| engine_with_desktop(FILES, content, given));
    setup.content.put(&a_json(), text);
    (setup, desktop)
}

fn opened_over(content: FakeContent, text: &str) -> (Setup, Arc<FakeDesktop>, ViewerView) {
    let (setup, desktop) = listed_with_clipboard(content, text.as_bytes());
    open_file(&setup, "a.json");
    let view = first_shown(&setup);
    (setup, desktop, view)
}

fn opened(text: &str) -> (Setup, ViewerView) {
    let (setup, _, view) = opened_over(FakeContent::new(), text);
    (setup, view)
}

/// An array of `branches` arrays of two numbers: the node of the branch `n` is `3n + 1`.
fn pairs(branches: u32) -> String {
    let pairs: Vec<String> = (0..branches).map(|at| format!("[{at}, \"x{at}\"]")).collect();
    format!("[{}]", pairs.join(",\n"))
}

fn tree_of(view: &ViewerView) -> &TreeBody {
    let ViewerBody::Tree(body) = &view.body else { unreachable!("no tree: {view:?}") };
    body
}

fn text_of(view: &ViewerView) -> &TextBody {
    let ViewerBody::Text(body) = &view.body else { unreachable!("no text: {view:?}") };
    body
}

fn nodes(view: &ViewerView) -> Vec<u32> {
    tree_of(view).rows.iter().map(|row| row.node).collect()
}

/// The place of the first row, the number of the rows and how many nodes are shown.
fn span(view: &ViewerView) -> (u32, usize, u32) {
    (tree_of(view).first, tree_of(view).rows.len(), tree_of(view).total)
}

fn show(setup: &Setup, viewer: ViewerId, at: ViewerPlace, before: u32) -> ViewerView {
    let asked = next_asked();
    setup.engine.viewer(ViewerRequest::Show { viewer, at, before, fills: false, asked }).unwrap();
    next_viewer(setup).unwrap()
}

fn fold(setup: &Setup, viewer: ViewerId, node: u32, open: bool) -> Result<u32, CommandError> {
    let asked = next_asked();
    setup.engine.viewer(ViewerRequest::Fold { viewer, node, open, asked }).map(|()| asked)
}

/// The tree once `node` was opened or folded.
fn folded(setup: &Setup, viewer: ViewerId, node: u32, open: bool) -> ViewerView {
    let asked = fold(setup, viewer, node, open).unwrap();
    std::iter::repeat_with(|| next_viewer(setup).unwrap()).find(|view| tree_of(view).answers == asked).unwrap()
}

fn query(text: &str) -> FindQuery {
    FindQuery { text: text.to_owned(), how: FindHow::Text, match_case: false, whole_words: false }
}

fn find(setup: &Setup, viewer: ViewerId, text: &str, back: bool) -> ViewerView {
    setup.engine.viewer(ViewerRequest::Find { viewer, query: query(text), back, asked: next_asked() }).unwrap();
    next_viewer(setup).unwrap()
}

/// The node at the place found, and the nodes that are marked.
fn found(view: &ViewerView) -> (Option<u32>, Vec<u32>) {
    let body = tree_of(view);
    let node = match view.find.as_ref().map(|find| &find.state) {
        Some(FindState::Found { offset, column: 0, to }) if to.offset == *offset => {
            let at = usize::try_from(offset - u64::from(body.first)).unwrap();
            body.rows.get(at).map(|row| row.node)
        }
        _ => None,
    };
    (node, body.rows.iter().filter(|row| row.marked).map(|row| row.node).collect())
}

/// What is said once `what` of the tree shown was asked for.
fn said_of(setup: &Setup, view: &ViewerView, what: CopyWhat) -> Text {
    setup.engine.viewer(ViewerRequest::Copy { viewer: view.viewer, what, read: tree_of(view).read }).unwrap();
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

/// 0 `feed`, 1 its `id`, 2 `entry`, 3 the text of it, 4 a comment.
const FEED: &str = "<feed id=\"7\">\n  <entry>r&#233;sum&#xE9;</entry>\n  <!-- end -->\n</feed>";

/// `home/a.xml` holds `text` and is shown.
fn opened_xml(text: &str) -> (Setup, ViewerView) {
    opened_as("a.xml", text)
}

fn opened_as(name: &str, text: &str) -> (Setup, ViewerView) {
    let (setup, _) = listed_with_clipboard(FakeContent::new(), b"");
    setup.content.put(&root().join("home").join(name), text.as_bytes());
    open_file(&setup, name);
    let view = first_shown(&setup);
    (setup, view)
}

fn not_json(line: u64) -> Text {
    core_text(VIEWER_NOTE_NOT_JSON).with("line", TextArg::Count(line))
}

fn too_large(limit: TextArg) -> Text {
    core_text(VIEWER_NOTE_TOO_LARGE).with("limit", limit)
}

mod negative {
    use super::*;

    #[test]
    fn an_xml_that_is_not_valid_is_shown_as_text_with_its_line() {
        let (_setup, view) = opened_xml("<feed>\n  <entry>\n</feed>");

        assert_eq!(
            (view.mode, &view.modes[..]),
            (ViewerMode::Text, &[ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info][..])
        );
        let note = core_text(VIEWER_NOTE_NOT_XML).with("line", TextArg::Count(3));
        assert_eq!(view.notes, [note]);
        assert_eq!(text_of(&view).rows.len(), 3);
    }

    #[test]
    fn a_json_that_is_not_valid_is_shown_as_text_with_its_line() {
        let (setup, view) = opened("{\n  \"a\": 1,\n}\n");

        assert_eq!((view.mode, &view.modes[..]), (ViewerMode::Text, &WITH_TREE[1..]));
        assert_eq!((text_of(&view).rows.len(), &view.notes[..]), (3, &[not_json(3)][..]));
        assert_eq!(set_mode(&setup, view.viewer, ViewerMode::Tree), Err(CommandError::UnknownViewer));
        // It is said of the text shown in place of the tree.
        assert_eq!(turned_to(&setup, view.viewer, ViewerMode::Hex).notes, []);
    }

    #[test]
    fn too_deep_and_too_many_say_which() {
        let (_deep, view) = opened(&"[".repeat(513));
        assert_eq!((view.mode, view.notes), (ViewerMode::Text, vec![core_text(VIEWER_NOTE_TOO_DEEP)]));

        let (_many, view) = opened(&format!("[{}0]", "0,".repeat(1_999_999)));
        let limit = core_text(VIEWER_LIMIT_VALUES).with("count", TextArg::Count(2_000_000));
        assert_eq!((view.mode, view.notes), (ViewerMode::Text, vec![too_large(TextArg::List(vec![limit]))]));
    }

    #[test]
    fn a_file_above_50_mb_is_shown_as_text_and_none_of_it_is_read_whole() {
        let content =
            FakeContent::new().judging(|_, read| if read.len > MIB / 2 { Err(ContentError::Failed) } else { Ok(()) });
        let (setup, _) = listed_with_clipboard(content, &vec![b'['; usize::try_from(LIMIT).unwrap() + 1]);
        open_file(&setup, "a.json");

        let view = first_shown(&setup);

        assert_eq!((view.mode, &view.modes[..]), (ViewerMode::Text, &WITH_TREE[1..]));
        assert_eq!(view.notes, [too_large(TextArg::Size(ByteSize::new(LIMIT)))]);
    }

    #[test]
    fn a_failed_read_is_failed_and_no_text() {
        let content = FakeContent::new().judging(move |_, read| {
            if usize::try_from(read.len) == Ok(THING.len()) { Err(ContentError::PermissionDenied) } else { Ok(()) }
        });
        let (_setup, _, view) = opened_over(content, THING);

        assert_eq!((view.mode, view.body), (ViewerMode::Tree, failed(VIEWER_FAILED_PERMISSION)));
        assert_eq!(view.modes, WITH_TREE);
    }

    #[test]
    fn a_fold_of_a_node_that_is_not_there_is_refused() {
        let (setup, view) = opened(THING);

        for node in [1, 7, 8, u32::MAX] {
            assert_eq!(fold(&setup, view.viewer, node, true), Err(CommandError::UnknownViewer), "{node}");
        }
        assert_eq!(fold(&setup, ViewerId::new(99), 0, false), Err(CommandError::UnknownViewer));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(nodes(&shown(&setup).unwrap()), [0, 1, 2, 5, 7]);
    }

    #[test]
    fn a_fold_in_a_text_changes_nothing() {
        let (setup, view) = opened(THING);
        set_mode(&setup, view.viewer, ViewerMode::Text).unwrap();
        settled(&setup);

        fold(&setup, view.viewer, 2, true).unwrap();
        let what = CopyWhat::Node { node: 2 };
        setup.engine.viewer(ViewerRequest::Copy { viewer: view.viewer, what, read: tree_of(&view).read }).unwrap();

        assert_no_event_before_the_barrier(&setup);
        let tree = turned_to(&setup, view.viewer, ViewerMode::Tree);
        assert_eq!((nodes(&tree), tree.said.clone()), (vec![0, 1, 2, 5, 7], None));
    }

    #[test]
    fn a_close_while_it_is_read_ends_it() {
        let (content, gate) = holding_the_whole(THING.len());
        let (setup, _) = listed_with_clipboard(content, THING.as_bytes());
        open_file(&setup, "a.json");
        assert!(gate.wait_until_reached());

        close(&setup).unwrap();

        while next_viewer(&setup).is_some() {}
        gate.open();
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn another_mode_drops_the_tree_under_way() {
        let (content, gate) = holding_the_whole(THING.len());
        let (setup, _) = listed_with_clipboard(content, THING.as_bytes());
        open_file(&setup, "a.json");
        assert!(gate.wait_until_reached());
        let viewer = shown(&setup).unwrap().viewer;

        set_mode(&setup, viewer, ViewerMode::Info).unwrap();
        gate.open();

        assert_eq!(first_shown(&setup).mode, ViewerMode::Info);
        assert_no_event_before_the_barrier(&setup);
        // It is read when it is asked for, and never left at its opening.
        assert_eq!(tree_of(&turned_to(&setup, viewer, ViewerMode::Tree)).total, 5);
    }

    #[test]
    fn a_place_of_the_other_kind_is_answered_and_moves_nothing() {
        let (setup, view) = opened(&pairs(1_000));

        for at in [ViewerPlace::Offset { offset: 700 }, ViewerPlace::Line { line: 700 }] {
            let view = show(&setup, view.viewer, at, 0);
            assert_eq!((span(&view), tree_of(&view).answers > 0), ((0, 256, 1_001), true), "{at:?}");
        }
        let request = ViewerRequest::GoTo { viewer: view.viewer, text: "2".to_owned(), asked: next_asked() };
        assert_eq!(setup.engine.viewer(request), Err(CommandError::GoToRefused { mode: ViewerMode::Tree }));
    }

    #[test]
    fn a_long_value_is_cut() {
        let long = "я".repeat(3_000);
        let (_setup, view) = opened(&format!(r#"{{"{long}": "{long}"}}"#));

        let cut = format!("{}…", "я".repeat(1_023));
        let row = &tree_of(&view).rows[1];
        assert_eq!((row.name.as_ref(), &row.value), (Some(&cut), &cut));
    }

    #[test]
    fn a_window_of_long_values_is_within_its_bytes() {
        let long = "漢".repeat(3_000);
        let (setup, view) = opened(&format!("[{}0]", format!("\"{long}\",").repeat(400)));

        for view in [view.clone(), show(&setup, view.viewer, ViewerPlace::Row { row: 200 }, 100)] {
            let sent: usize = tree_of(&view).rows.iter().map(|row| row.value.len()).sum();
            assert!(sent <= WINDOW_BYTES && tree_of(&view).rows.len() > 50, "{sent}");
        }
    }

    #[test]
    fn a_node_of_the_tree_before_is_not_copied() {
        let (setup, desktop, before) = opened_over(FakeContent::new(), THING);
        reload(&setup, before.viewer).unwrap();
        first_shown(&setup);

        assert_eq!(said_of(&setup, &before, CopyWhat::Node { node: 1 }), core_text(VIEWER_COPY_FAILED));
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn a_node_that_is_not_there_copies_nothing() {
        let (setup, desktop, view) = opened_over(FakeContent::new(), THING);
        for what in [CopyWhat::Node { node: 8 }, CopyWhat::Row { row: 1 }, CopyWhat::Cell { row: 1, column: 0 }] {
            let request = ViewerRequest::Copy { viewer: view.viewer, what, read: tree_of(&view).read };
            setup.engine.viewer(request).unwrap();
        }

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn a_node_above_the_copy_limit_is_said() {
        let (setup, desktop, view) = opened_over(FakeContent::new(), &format!("[\"{}\"]", "x".repeat(COPY_LIMIT)));

        let limit = TextArg::Size(ByteSize::new(u64::try_from(COPY_LIMIT).unwrap()));
        let too_large = core_text(VIEWER_COPY_TOO_LARGE).with("limit", limit);
        assert_eq!(said_of(&setup, &view, CopyWhat::Node { node: 1 }), too_large);
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn a_search_that_finds_nothing_opens_nothing() {
        let (setup, view) = opened(THING);

        let none = find(&setup, view.viewer, "zebra", false);

        assert_eq!(none.find.as_ref().map(|find| &find.state), Some(&FindState::NotFound));
        assert_eq!((nodes(&none), found(&none)), (vec![0, 1, 2, 5, 7], (None, vec![])));
    }

    #[test]
    fn a_file_read_again_is_folded_as_at_first_and_its_places_are_new() {
        let (setup, view) = opened(THING);
        let open = folded(&setup, view.viewer, 2, true);
        assert_ne!(tree_of(&open).folds, tree_of(&view).folds);
        show(&setup, view.viewer, ViewerPlace::Row { row: 4 }, 0);

        reload(&setup, view.viewer).unwrap();

        let again = first_shown(&setup);
        assert_eq!((nodes(&again), again.notes.clone()), (vec![0, 1, 2, 5, 7], vec![]));
        assert_ne!(tree_of(&again).read, tree_of(&open).read);
    }

    #[test]
    fn another_encoding_reads_it_again_and_its_places_are_new() {
        let (setup, _) = listed_with_clipboard(FakeContent::new(), b"{\"a\": \"\xcf\xf0\"}");
        open_file(&setup, "a.json");
        let viewer = first_shown(&setup).viewer;
        read_in(&setup, viewer, "KOI8-U");
        let before = std::iter::repeat_with(|| first_shown(&setup))
            .find(|view| tree_of(view).rows[1].value == "\u{43e}\u{41f}")
            .unwrap();

        read_in(&setup, viewer, "windows-1251");

        let after = first_shown(&setup);
        assert_eq!(tree_of(&after).rows[1].value, "\u{41f}\u{440}");
        assert_eq!(tree_of(&after).read, tree_of(&before).read);
        assert_ne!(tree_of(&after).folds, tree_of(&before).folds);
    }
}

mod positive {
    use super::*;

    #[test]
    fn an_xml_opens_as_a_tree() {
        let (setup, view) = opened_xml(FEED);

        assert_eq!((view.mode, &view.modes[..], &view.notes[..]), (ViewerMode::Tree, &WITH_TREE[..], &[][..]));
        let rows: Vec<_> = tree_of(&view)
            .rows
            .iter()
            .map(|row| (row.name.as_deref(), row.value.as_str(), row.kind, row.children))
            .collect();
        assert_eq!(
            rows,
            [
                (Some("feed"), "", TreeKind::Element, 3),
                (Some("id"), "7", TreeKind::Attribute, 0),
                (Some("entry"), "", TreeKind::Element, 1),
                (None, "end", TreeKind::Comment, 0),
            ]
        );

        let open = folded(&setup, view.viewer, 2, true);
        assert_eq!(nodes(&open), [0, 1, 2, 3, 4]);
        assert_eq!((tree_of(&open).rows[3].value.as_str(), tree_of(&open).rows[3].name.as_deref()), ("résumé", None));
    }

    #[test]
    fn a_file_that_declares_itself_xml_opens_as_a_tree_whatever_its_name() {
        let (_setup, view) = opened_as("a.txt", "<?xml version=\"1.0\"?><a/>");

        assert_eq!((view.mode, span(&view)), (ViewerMode::Tree, (0, 1, 1)));
    }

    #[test]
    fn what_is_found_in_the_white_space_left_out_of_a_row_marks_it() {
        let (setup, view) = opened_xml("<a>\n    words\n</a>");

        let view = find(&setup, view.viewer, "  words", false);

        assert_eq!(tree_of(&view).rows[1].value, "words");
        assert_eq!(found(&view), (Some(1), vec![1]));
        let copy = CopyWhat::Node { node: 1 };
        assert_eq!(said_of(&setup, &view, copy), core_text(VIEWER_COPIED));
    }

    #[test]
    fn a_text_of_xml_is_found_by_what_it_stands_for() {
        let (setup, view) = opened_xml(FEED);

        let view = find(&setup, view.viewer, "sumé", false);

        assert_eq!(found(&view), (Some(3), vec![3]));
    }

    #[test]
    fn a_json_opens_as_a_tree() {
        let (_setup, view) = opened(THING);

        assert_eq!((view.mode, &view.modes[..], &view.notes[..]), (ViewerMode::Tree, &WITH_TREE[..], &[][..]));
        let body = tree_of(&view);
        assert_eq!((span(&view), body.answers, body.gone), ((0, 5, 5), 0, 0));
        let rows: Vec<_> =
            body.rows.iter().map(|row| (row.name.as_deref(), row.value.as_str(), row.kind, row.children)).collect();
        assert_eq!(
            rows,
            [
                (None, "", TreeKind::Object, 4),
                (Some("name"), "résumé", TreeKind::Text, 0),
                (Some("tags"), "", TreeKind::Array, 2),
                (Some("size"), "", TreeKind::Object, 1),
                (Some("last"), "null", TreeKind::Null, 0),
            ]
        );
        let places: Vec<_> = body.rows.iter().map(|row| (row.depth, row.parent, row.at, row.of, row.open)).collect();
        assert_eq!(
            places,
            [
                (0, None, 1, 1, true),
                (1, Some(0), 1, 4, false),
                (1, Some(0), 2, 4, false),
                (1, Some(0), 3, 4, false),
                (1, Some(0), 4, 4, false)
            ]
        );
    }

    #[test]
    fn a_fold_opens_and_hides() {
        let (setup, view) = opened(THING);

        let open = folded(&setup, view.viewer, 2, true);
        assert_eq!((nodes(&open), tree_of(&open).rows[3].parent), (vec![0, 1, 2, 3, 4, 5, 7], Some(2)));
        assert_eq!((tree_of(&open).gone, tree_of(&open).rows[2].open), (0, true));
        let root = folded(&setup, view.viewer, 0, false);
        assert_eq!(nodes(&root), [0]);
        let again = folded(&setup, view.viewer, 0, true);

        assert_eq!(nodes(&again), nodes(&open));
        let numbers = [&view, &open, &root, &again].map(|view| tree_of(view).folds);
        assert!(numbers.is_sorted_by(|one, next| one < next), "{numbers:?}");
    }

    #[test]
    fn a_fold_keeps_the_window() {
        let (setup, view) = opened(&pairs(5_000));
        let viewer = view.viewer;
        assert_eq!(span(&show(&setup, viewer, ViewerPlace::Row { row: 2_000 }, 96)), (1_904, 256, 5_001));

        // The branch at the place 2 000, and one above the window.
        let open = folded(&setup, viewer, 3 * 1_999 + 1, true);
        assert_eq!((span(&open), nodes(&open)[96]), ((1_904, 256, 5_003), 5_998));
        assert_eq!(span(&folded(&setup, viewer, 1, true)), (1_904, 256, 5_005));

        // At the end it stays where the end was.
        let end = show(&setup, viewer, ViewerPlace::End, 10);
        assert_eq!(span(&end), (4_749, 256, 5_005));
        let last = folded(&setup, viewer, 3 * 4_999 + 1, true);
        assert_eq!((span(&last), nodes(&last)[0]), ((4_749, 256, 5_007), nodes(&end)[0]));
        assert_eq!(span(&folded(&setup, viewer, 0, false)), (0, 1, 1));
    }

    #[test]
    fn the_text_and_the_tree_each_keep_their_place_and_the_folds() {
        let (setup, view) = opened(&pairs(5_000));
        let viewer = view.viewer;
        folded(&setup, viewer, 1, true);
        show(&setup, viewer, ViewerPlace::Row { row: 3_000 }, 0);
        turned_to(&setup, viewer, ViewerMode::Text);
        show(&setup, viewer, ViewerPlace::Fraction { of: 5_000 }, 0);
        let is_there = |view: &ViewerView| text_of(view).anchor > 0;
        let there = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(is_there).unwrap();
        let place = text_of(&there).anchor;

        assert_eq!(span(&turned_to(&setup, viewer, ViewerMode::Tree)), (3_000, 256, 5_003));
        assert_eq!(text_of(&turned_to(&setup, viewer, ViewerMode::Text)).anchor, place);
    }

    #[test]
    fn the_tree_is_not_read_again_after_another_mode() {
        let (setup, view) = opened(&pairs(5_000));
        folded(&setup, view.viewer, 1, true);
        turned_to(&setup, view.viewer, ViewerMode::Text);

        // The text goes on reading for its lines and its colours: only a disk that gives nothing more tells them apart.
        setup.content.fail_reads(&root().join("home/a.json"), ContentError::PermissionDenied);

        assert_eq!(span(&turned_to(&setup, view.viewer, ViewerMode::Tree)), (0, 256, 5_003));
    }

    #[test]
    fn a_match_in_a_folded_branch_is_revealed() {
        let (setup, view) = opened(THING);
        let viewer = view.viewer;

        let wide = find(&setup, viewer, "wide", false);
        assert_eq!((nodes(&wide), found(&wide)), (vec![0, 1, 2, 5, 6, 7], (Some(6), vec![6])));
        assert_eq!(tree_of(&wide).gone, tree_of(&wide).answers);
        assert_ne!(tree_of(&wide).folds, tree_of(&view).folds);

        // Names and values, in the order of the file, from the row shown and round the end.
        let e: Vec<_> = (0..5).map(|_| found(&find(&setup, viewer, "e", false)).0.unwrap()).collect();
        assert_eq!(e, [6, 1, 3, 4, 5]);
        assert_eq!(found(&find(&setup, viewer, "e", false)).0, Some(6));
        assert_eq!(found(&find(&setup, viewer, "e", true)), (Some(5), vec![1, 3, 4, 5, 6]));
    }

    #[test]
    fn a_match_far_away_is_among_the_rows() {
        let (setup, view) = opened(&pairs(5_000));

        let far = find(&setup, view.viewer, "x4321", false);

        assert_eq!((found(&far).0, span(&far)), (Some(3 * 4_321 + 3), (4_324 - 96, 256, 5_003)));
        setup.engine.viewer(ViewerRequest::EndFind { viewer: view.viewer }).unwrap();
        assert_eq!(found(&next_viewer(&setup).unwrap()), (None, vec![]));
    }

    #[test]
    fn what_was_found_keeps_its_mark_and_its_place_once_another_branch_is_folded() {
        let (setup, view) = opened(THING);
        find(&setup, view.viewer, "wide", false);

        let open = folded(&setup, view.viewer, 2, true);
        assert_eq!(found(&open), (Some(6), vec![6]));

        // Folded away, its place is that of the branch; the search goes on from it all the same.
        let hidden = folded(&setup, view.viewer, 5, false);
        assert_eq!(found(&hidden), (Some(5), vec![]));
        assert_eq!(found(&find(&setup, view.viewer, "wide", false)), (Some(6), vec![6]));
    }

    #[test]
    fn a_match_in_what_is_cut_of_a_value_is_found() {
        let (setup, view) = opened(&format!("[\"{}needle\"]", "x".repeat(5_000)));

        assert_eq!(found(&find(&setup, view.viewer, "needle", false)), (Some(1), vec![1]));
    }

    #[test]
    fn copies_a_node_as_the_file_has_it() {
        let (setup, desktop, view) = opened_over(FakeContent::new(), THING);

        // One that is folded away is copied as any other.
        for node in [1, 2, 6] {
            assert_eq!(said_of(&setup, &view, CopyWhat::Node { node }), core_text(VIEWER_COPIED));
        }
        assert_eq!(said_of(&setup, &view, CopyWhat::All), core_text(VIEWER_COPIED));

        assert_eq!(desktop.copied(), [r#""r\u00e9sum\u00e9""#, r#"["red", "blue"]"#, "1.0", THING]);
    }

    #[test]
    fn a_byte_order_mark_is_no_fault() {
        let (_setup, view) = opened(&format!("\u{feff}{THING}"));

        assert_eq!((view.mode, tree_of(&view).total), (ViewerMode::Tree, 5));
    }
}
