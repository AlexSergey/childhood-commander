//! The search in a text of the viewer: the place found and its marks, how the file is read for it, and what ends it.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use commander_content::WINDOW_MARKS;
use commander_core::{
    CancelToken, CommandError, ContentError, FindHow, FindQuery, FindState, TextArg, TextBody, TextPoint,
    VIEWER_FAILED_CHANGING, VIEWER_FAILED_PERMISSION, VIEWER_FAILED_UNREADABLE, VIEWER_FIND_BAD_PATTERN,
    VIEWER_FIND_EMPTY, VIEWER_FIND_NOT_IN_ENCODING, VIEWER_FIND_TOO_LARGE, VIEWER_NOTE_CHANGED, ViewerBody, ViewerId,
    ViewerMode, ViewerPlace, ViewerRequest, ViewerView, core_text,
};
use commander_testing::{ContentRead, FakeClock, FakeContent, Gate, MemoryZoneFiles, Node};

use crate::support::{Setup, assert_no_event_before_the_barrier, engine_with_clock, root, wait_both_ready};
use crate::viewer::helpers::*;

/// The bytes of a line of `lines_with`.
const LINE: u64 = 8;
/// What a search reads at once.
const BLOCK: u64 = 64 * 1024;
const MIB: u64 = 1024 * 1024;

fn a_txt() -> PathBuf {
    root().join("home/a.txt")
}

/// `count` lines of eight bytes, a needle at the start of each of `at` and a number in the others.
fn lines_with(count: u64, at: &[u64]) -> Vec<u8> {
    let line = |line| if at.contains(&line) { "needle.\n".to_owned() } else { format!("{line:07}\n") };
    (0..count).flat_map(|number| line(number).into_bytes()).collect()
}

fn query(text: &str) -> FindQuery {
    FindQuery { text: text.to_owned(), how: FindHow::Text, match_case: false, whole_words: false }
}

fn pattern(text: &str) -> FindQuery {
    FindQuery { how: FindHow::Regex, ..query(text) }
}

fn ask(setup: &Setup, viewer: ViewerId, query: &FindQuery, back: bool) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::Find { viewer, query: query.clone(), back, asked: next_asked() })
}

fn end(setup: &Setup, viewer: ViewerId) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::EndFind { viewer })
}

fn go_to(setup: &Setup, viewer: ViewerId, text: &str) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::GoTo { viewer, text: text.to_owned(), asked: next_asked() })
}

/// The rows told once `text` was gone to. Lines here are short, so rows without numbers come again with them.
fn gone_to(setup: &Setup, viewer: ViewerId, text: &str) -> TextBody {
    let before = text_of(&setup.engine.snapshot().unwrap().viewer.unwrap()).gone;
    go_to(setup, viewer, text).unwrap();
    let mut body = text_of(
        &std::iter::repeat_with(|| next_viewer(setup).unwrap()).find(|view| text_of(view).gone != before).unwrap(),
    )
    .clone();
    if body.rows.iter().all(|row| row.line.is_none()) {
        body = text_of(&next_viewer(setup).unwrap()).clone();
    }
    body
}

/// The rows about `offset` that only fill the view.
fn fill(setup: &Setup, viewer: ViewerId, at: u64) {
    let at = offset(at);
    setup.engine.viewer(ViewerRequest::Show { viewer, at, before: 0, fills: true, asked: next_asked() }).unwrap();
}

/// A text of 3 MiB whose lines are counted up to the first one only until the gate is opened, shown at its start: line
/// 300 000 is waited for by then. `at` are its needles' lines.
fn waiting_for_a_line(at: &[u64]) -> (Setup, Arc<Gate>, ViewerId) {
    let gate = Arc::new(Gate::new());
    let held = Arc::clone(&gate);
    // The count of the lines waits after its first block: nothing else reads as much at once.
    let setup = listed_over(FakeContent::new().judging(move |_, read| {
        if read.len > BLOCK && read.offset >= MIB {
            held.wait_or_cancel(&CancelToken::new());
        }
        Ok(())
    }));
    setup.content.put(&a_txt(), &lines_with(384 * 1024, at));
    open_file(&setup, "a.txt");
    assert!(gate.wait_until_reached());
    let viewer = first_shown(&setup).viewer;
    next_viewer(&setup);
    go_to(&setup, viewer, "300000").unwrap();
    assert_no_event_before_the_barrier(&setup);
    (setup, gate, viewer)
}

/// Once the lines are counted no line was gone to since `gone` was, and the rows are those at `anchor`.
fn assert_the_line_is_not_shown(setup: &Setup, gate: &Gate, gone: u32, anchor: u64) {
    gate.open();

    // Settled once the lines are counted: the rows of a line still waited for would be told with that.
    for view in std::iter::once(settled(setup)).chain(published_to_the_end(setup).into_iter().flatten()) {
        let body = text_of(&view);
        assert_eq!((body.anchor, body.gone), (anchor, gone));
    }
}

fn show(setup: &Setup, viewer: ViewerId, at: ViewerPlace, before: u32) {
    setup.engine.viewer(ViewerRequest::Show { viewer, at, before, fills: false, asked: next_asked() }).unwrap();
}

fn offset(offset: u64) -> ViewerPlace {
    ViewerPlace::Offset { offset }
}

fn text_of(view: &ViewerView) -> &TextBody {
    let ViewerBody::Text(body) = &view.body else { unreachable!("no text: {view:?}") };
    body
}

fn point(offset: u64, column: u32) -> TextPoint {
    TextPoint { offset, column }
}

fn found_at(from: TextPoint, to: TextPoint) -> FindState {
    FindState::Found { offset: from.offset, column: from.column, to }
}

fn state_of(view: &ViewerView) -> Option<&FindState> {
    view.find.as_ref().map(|find| &find.state)
}

/// The next viewer published whose rows are those about `anchor`.
fn shown_at(setup: &Setup, anchor: u64) -> ViewerView {
    std::iter::repeat_with(|| next_viewer(setup).unwrap()).find(|view| text_of(view).anchor == anchor).unwrap()
}

/// The next viewer published: the answer to the search for `query`, said once. Rows of short lines read for it come
/// again with their numbers.
fn answered(setup: &Setup, viewer: ViewerId, query: &FindQuery, back: bool) -> ViewerView {
    ask(setup, viewer, query, back).unwrap();
    let mut view = next_viewer(setup).unwrap();
    if text_of(&view).rows.iter().all(|row| row.line.is_none() && row.text.len() < 100) {
        let numbered = next_viewer(setup).unwrap();
        assert_eq!((&numbered.find, marks(&numbered)), (&view.find, marks(&view)));
        view = numbered;
    }
    assert_eq!(view.find.as_ref().map(|find| &find.query), Some(query));
    view
}

/// The line of the needle that is found.
fn found_line(view: &ViewerView) -> u64 {
    let Some(FindState::Found { offset, column: 0, .. }) = state_of(view) else { unreachable!("nothing: {view:?}") };
    let row = text_of(view).rows.iter().find(|row| row.offset == *offset).expect("the place found is shown");
    assert_eq!((row.text.as_str(), row.marks.as_slice()), ("needle.", [[0, 6]].as_slice()));
    offset / LINE
}

/// The offsets of the rows with a mark, and the marks.
fn marks(view: &ViewerView) -> Vec<(u64, Vec<[u32; 2]>)> {
    let rows = text_of(view).rows.iter().filter(|row| !row.marks.is_empty());
    rows.map(|row| (row.offset, row.marks.clone())).collect()
}

/// Whether the read may be a search's, of a file whose window is in its first block: those of the index are larger.
fn is_of_the_search(read: &ContentRead) -> bool {
    read.len <= BLOCK && read.offset >= BLOCK
}

fn searched(setup: &Setup) -> Vec<u64> {
    setup.content.reads().iter().filter(|read| is_of_the_search(read)).map(|read| read.offset).collect()
}

/// `a.txt` holds `bytes` and is shown with its lines counted; the reads of a search from `from` on wait at the gate.
fn held_search(bytes: &[u8], from: u64) -> (Setup, Arc<Gate>, ViewerId) {
    let gate = Arc::new(Gate::new());
    let held = Arc::clone(&gate);
    let setup = listed_over(FakeContent::new().judging(move |_, read| {
        if is_of_the_search(read) && read.offset >= from {
            held.wait_or_cancel(&CancelToken::new());
        }
        Ok(())
    }));
    setup.content.put(&a_txt(), bytes);
    open_file(&setup, "a.txt");
    let viewer = settled(&setup).viewer;
    (setup, gate, viewer)
}

mod negative {
    use super::*;

    #[test]
    fn a_place_that_is_no_place_is_refused() {
        let (setup, view) = opened(b"one\ntwo\n");

        for text in ["", "0", "0x", "+5", "1e3", "100.0001%", "18446744073709551616", "two"] {
            assert_eq!(
                go_to(&setup, view.viewer, text),
                Err(CommandError::GoToRefused { mode: ViewerMode::Text }),
                "{text:?}"
            );
        }

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn go_to_without_rows_is_refused() {
        let (setup, view) = opened(b"needle");
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        next_viewer(&setup);

        assert_eq!(go_to(&setup, view.viewer, "1"), Err(CommandError::GoToRefused { mode: ViewerMode::Info }));

        assert_no_event_before_the_barrier(&setup);
        close(&setup).unwrap();
        next_viewer(&setup);
        assert_eq!(go_to(&setup, view.viewer, "1"), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn only_go_to_says_that_a_place_was_gone_to() {
        let (setup, view) = opened(&lines_with(20_000, &[]));
        assert_eq!(text_of(&view).gone, 0);
        assert_eq!(gone_to(&setup, view.viewer, "1").gone, 1);

        show(&setup, view.viewer, offset(80_000), 0);

        assert_eq!(text_of(&next_viewer(&setup).unwrap()).gone, 1);
        // The same place once more is gone to all the same.
        assert_eq!(gone_to(&setup, view.viewer, "0x13880").gone, 3);
    }

    #[test]
    fn a_line_that_is_gone_to_is_dropped_by_a_newer_place() {
        let (setup, gate, viewer) = waiting_for_a_line(&[]);
        show(&setup, viewer, offset(80), 0);
        let newer = next_viewer(&setup).unwrap();
        assert_eq!((text_of(&newer).anchor, text_of(&newer).gone), (80, 0));

        assert_the_line_is_not_shown(&setup, &gate, 0, 80);
    }

    #[test]
    fn a_search_ends_the_wait_for_a_line_whether_it_finds_or_not() {
        for (needle, is_found) in [("needle", true), ("absent", false)] {
            let (setup, gate, viewer) = waiting_for_a_line(&[3]);

            ask(&setup, viewer, &query(needle), false).unwrap();
            let view =
                std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| view.find.is_some()).unwrap();
            assert_eq!(matches!(state_of(&view), Some(FindState::Found { .. })), is_found);

            assert_the_line_is_not_shown(&setup, &gate, text_of(&view).gone, 0);
        }
    }

    #[test]
    fn another_mode_and_another_encoding_end_the_wait_for_a_line() {
        type Act = fn(&Setup, ViewerId);
        let acts: [Act; 2] = [
            |setup, viewer| {
                set_mode(setup, viewer, ViewerMode::Info).unwrap();
                next_viewer(setup);
                set_mode(setup, viewer, ViewerMode::Text).unwrap();
            },
            |setup, viewer| {
                let encoding = Some("KOI8-R".to_owned());
                setup.engine.viewer(ViewerRequest::SetEncoding { viewer, encoding }).unwrap();
            },
        ];
        for act in acts {
            let (setup, gate, viewer) = waiting_for_a_line(&[]);

            act(&setup, viewer);

            assert_the_line_is_not_shown(&setup, &gate, 0, 0);
        }
    }

    #[test]
    fn a_search_of_a_closed_viewer_is_refused() {
        let (setup, view) = opened(b"needle");
        close(&setup).unwrap();

        assert_eq!(ask(&setup, view.viewer, &query("needle"), false), Err(CommandError::UnknownViewer));
        assert_eq!(end(&setup, view.viewer), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn a_search_in_a_mode_without_rows_does_nothing() {
        let (setup, view) = opened(b"needle");
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        next_viewer(&setup);

        ask(&setup, view.viewer, &query("needle"), false).unwrap();
        end(&setup, view.viewer).unwrap();

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_new_search_replaces_the_running_one() {
        let (setup, gate, viewer) = held_search(&lines_with(640 * 1024, &[9_000]), BLOCK);
        ask(&setup, viewer, &query("absent"), false).unwrap();
        assert!(gate.wait_until_reached());

        ask(&setup, viewer, &query("needle"), false).unwrap();
        gate.open();

        let view = next_viewer(&setup).unwrap();
        assert_eq!((view.find.as_ref().unwrap().query.text.as_str(), found_line(&view)), ("needle", 9_000));
        assert!(published_to_the_end(&setup).iter().flatten().all(|later| later.find == view.find));
        assert!(searched(&setup).iter().all(|offset| *offset < MIB), "the first one read no further");
    }

    #[test]
    fn a_search_that_ends_after_the_close_publishes_nothing() {
        let (setup, gate, viewer) = held_search(&lines_with(640 * 1024, &[9_000]), BLOCK);
        ask(&setup, viewer, &query("needle"), false).unwrap();
        assert!(gate.wait_until_reached());
        close(&setup).unwrap();
        assert_eq!(next_viewer(&setup), None);

        gate.open();

        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(searched(&setup), [BLOCK]);
    }

    #[test]
    fn an_ended_search_publishes_nothing() {
        let (setup, gate, viewer) = held_search(&lines_with(640 * 1024, &[9_000]), BLOCK);
        ask(&setup, viewer, &query("needle"), false).unwrap();
        assert!(gate.wait_until_reached());

        end(&setup, viewer).unwrap();
        gate.open();

        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(searched(&setup), [BLOCK]);
    }

    #[test]
    fn a_disk_that_holds_a_search_gets_no_second_thread() {
        let (setup, gate, viewer) = held_search(&lines_with(640 * 1024, &[9_000]), BLOCK);
        ask(&setup, viewer, &query("n"), false).unwrap();
        assert!(gate.wait_until_reached());

        for text in ["ne", "nee", "need", "needl", "needle"] {
            ask(&setup, viewer, &query(text), false).unwrap();
        }
        // The worker is not the thread that searches: it answers while the disk holds that one.
        show(&setup, viewer, offset(800), 0);
        assert_eq!(text_of(&next_viewer(&setup).unwrap()).anchor, 800);

        assert_eq!(searched(&setup), [BLOCK], "the last one waits for the read of the first");
        gate.open();
        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| view.find.is_some()).unwrap();
        assert_eq!((view.find.as_ref().unwrap().query.text.as_str(), found_line(&view)), ("needle", 9_000));
    }

    #[test]
    fn another_mode_ends_the_search() {
        let (setup, gate, viewer) = held_search(&lines_with(640 * 1024, &[9_000]), BLOCK);
        ask(&setup, viewer, &query("needle"), false).unwrap();
        assert!(gate.wait_until_reached());

        set_mode(&setup, viewer, ViewerMode::Info).unwrap();
        gate.open();

        assert_eq!(next_viewer(&setup).unwrap().find, None);
        set_mode(&setup, viewer, ViewerMode::Text).unwrap();
        let back = settled(&setup);
        assert_eq!((back.find.clone(), marks(&back)), (None, vec![]));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn another_encoding_a_reload_and_another_file_end_the_search() {
        type Act = fn(&Setup, ViewerId);
        let acts: [Act; 3] = [
            |setup, viewer| {
                let encoding = Some("KOI8-R".to_owned());
                setup.engine.viewer(ViewerRequest::SetEncoding { viewer, encoding }).unwrap();
            },
            |setup, viewer| reload(setup, viewer).unwrap(),
            |setup, _| open_file(setup, "b.txt"),
        ];
        for act in acts {
            let (setup, gate, viewer) = held_search(&lines_with(640 * 1024, &[1, 60_000]), 2 * BLOCK);
            answered(&setup, viewer, &query("needle"), false);
            ask(&setup, viewer, &query("needle"), false).unwrap();
            assert!(gate.wait_until_reached());

            act(&setup, viewer);
            gate.open();

            let views = std::iter::once(settled(&setup)).chain(published_to_the_end(&setup).into_iter().flatten());
            for view in views {
                assert_eq!((view.find.clone(), marks(&view)), (None, vec![]));
            }
        }
    }

    #[test]
    fn a_bad_pattern_is_said_and_reads_nothing() {
        let (setup, view) = opened(&"щастя\n".repeat(3).into_bytes());
        let encoding = Some("windows-1251".to_owned());
        setup.engine.viewer(ViewerRequest::SetEncoding { viewer: view.viewer, encoding }).unwrap();
        settled(&setup);
        let reads = setup.content.reads().len();
        let named = core_text(VIEWER_FIND_NOT_IN_ENCODING).with("encoding", TextArg::Text("windows-1251".to_owned()));

        for (query, reason) in [
            (pattern("("), core_text(VIEWER_FIND_BAD_PATTERN)),
            (pattern(r"\w{1000}"), core_text(VIEWER_FIND_TOO_LARGE)),
            (query(""), core_text(VIEWER_FIND_EMPTY)),
            (query("猫"), named),
        ] {
            let view = answered(&setup, view.viewer, &query, false);
            assert_eq!(state_of(&view), Some(&FindState::Invalid { reason }));
        }
        assert_eq!(setup.content.reads().len(), reads);
    }

    #[test]
    fn a_wrong_query_takes_the_marks_of_the_one_before_away() {
        let (setup, view) = opened(b"needle\n");
        assert_eq!(marks(&answered(&setup, view.viewer, &query("needle"), false)).len(), 1);

        assert_eq!(marks(&answered(&setup, view.viewer, &pattern("("), false)), []);
    }

    #[test]
    fn not_found_only_after_the_whole_file() {
        for back in [false, true] {
            let (setup, view) = opened(&lines_with(384 * 1024, &[]));
            show(&setup, view.viewer, offset(MIB + 80), 0);
            while text_of(&next_viewer(&setup).unwrap()).rows[0].line.is_none() {}
            let before = setup.content.reads().len();

            let view = answered(&setup, view.viewer, &query("needle"), back);

            assert_eq!((state_of(&view), text_of(&view).anchor), (Some(&FindState::NotFound), MIB + 80));
            let mut read: Vec<u64> = setup.content.reads()[before..].iter().map(|read| read.offset).collect();
            read.sort_unstable();
            read.dedup();
            assert_eq!(read, (0..3 * MIB / BLOCK).map(|block| block * BLOCK).collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_file_that_changed_is_searched_again_once() {
        let was_replaced = AtomicBool::new(false);
        let setup = listed_over(FakeContent::new().judging(move |content, read| {
            if is_of_the_search(read) && !was_replaced.swap(true, Ordering::SeqCst) {
                content.replace(&a_txt(), &lines_with(20_000, &[12_000]));
                return Err(ContentError::Changed);
            }
            Ok(())
        }));
        setup.content.put(&a_txt(), &lines_with(20_000, &[]));
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;

        ask(&setup, viewer, &query("needle"), false).unwrap();

        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| view.find.is_some()).unwrap();
        assert_eq!((found_line(&view), view.notes), (12_000, vec![core_text(VIEWER_NOTE_CHANGED)]));
    }

    #[test]
    fn a_file_that_changes_under_each_search_is_not_read_for_ever() {
        let setup = listed_over(FakeContent::new().judging(|content, read| {
            if is_of_the_search(read) {
                content.replace(&a_txt(), &lines_with(20_000, &[]));
                return Err(ContentError::Changed);
            }
            Ok(())
        }));
        setup.content.put(&a_txt(), &lines_with(20_000, &[]));
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;

        ask(&setup, viewer, &query("needle"), false).unwrap();

        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| view.find.is_some()).unwrap();
        assert_eq!(state_of(&view), Some(&FindState::NotFound));
        assert_eq!(view.notes, [core_text(VIEWER_NOTE_CHANGED), core_text(VIEWER_FAILED_CHANGING)]);
        assert_eq!(searched(&setup), [BLOCK, BLOCK]);
    }

    #[test]
    fn a_search_whose_read_fails_or_panics_finds_nothing_and_leaves_the_text() {
        for (panics, note) in [(false, VIEWER_FAILED_PERMISSION), (true, VIEWER_FAILED_UNREADABLE)] {
            let setup = listed_over(FakeContent::new().judging(move |_, read| {
                if !is_of_the_search(read) || read.offset == BLOCK {
                    return Ok(());
                }
                if panics {
                    std::panic::resume_unwind(Box::new("the disk breaks"));
                }
                Err(ContentError::PermissionDenied)
            }));
            setup.content.put(&a_txt(), &lines_with(20_000, &[3, 17_000]));
            open_file(&setup, "a.txt");
            let viewer = settled(&setup).viewer;
            assert_eq!(found_line(&answered(&setup, viewer, &query("needle"), false)), 3);

            let view = answered(&setup, viewer, &query("needle"), false);

            assert_eq!((state_of(&view), view.notes.clone()), (Some(&FindState::NotFound), vec![core_text(note)]));
            assert_eq!(text_of(&view).anchor, 0);
            // The thread is there for the next one, and the note goes with the search.
            end(&setup, viewer).unwrap();
            let ended = next_viewer(&setup).unwrap();
            assert_eq!((ended.find, ended.notes), (None, vec![]));
            assert_eq!(found_line(&answered(&setup, viewer, &query("NEEDLE"), false)), 3);
        }
    }

    #[test]
    fn no_window_has_more_marks_than_the_limit_but_the_found_one_is_marked() {
        let (setup, view) = opened(&b"a ".repeat(100_000));
        show(&setup, view.viewer, offset(100_000), 96);
        next_viewer(&setup);

        let view = answered(&setup, view.viewer, &query("a"), false);

        let Some(FindState::Found { offset, column, .. }) = state_of(&view) else { unreachable!("{view:?}") };
        let marks = marks(&view);
        assert_eq!(marks.iter().map(|(_, marks)| marks.len()).sum::<usize>(), WINDOW_MARKS + 1);
        assert_eq!(marks.last(), Some(&(*offset, vec![[*column, column + 1]])));
    }

    #[test]
    fn rows_that_cost_too_much_to_mark_are_shown_with_the_found_one_marked() {
        // The expression may match nothing, so it is started again at each character.
        let long = format!("{}\n", "a".repeat(8_000));
        let (setup, view) = opened(format!("{}ax\nax\n", long.repeat(12)).as_bytes());
        let last = 12 * 8_001;

        let view = answered(&setup, view.viewer, &pattern("(.*x)?"), false);
        assert_eq!(marks(&view), [(last, vec![[0, 2]])]);
        let next = answered(&setup, view.viewer, &pattern("(.*x)?"), false);

        assert_eq!(marks(&next), [(last + 3, vec![[0, 2]])]);
    }

    #[test]
    fn no_debug_text_holds_the_query() {
        let (setup, view) = opened(b"a secret");
        let view = answered(&setup, view.viewer, &query("secret"), false);

        assert!(matches!(state_of(&view), Some(FindState::Found { column: 2, .. })));
        for printed in [format!("{view:?}"), format!("{:?}", setup.engine.snapshot().unwrap().viewer)] {
            assert!(!printed.contains("secret"), "{printed}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn goes_to_a_line_a_part_and_an_offset() {
        let (setup, view) = opened(&lines_with(20_000, &[]));
        let anchor = |text| gone_to(&setup, view.viewer, text).anchor;

        assert_eq!(anchor("120"), 119 * LINE);
        assert_eq!(anchor(" 50% "), 10_000 * LINE);
        assert_eq!(anchor("0x1F00"), 0x1F00);
        assert_eq!(anchor("12.5%"), 2_500 * LINE);
        // Past the end, and past the last line: the last row.
        for text in ["100%", "0xFFFFFFFFFFFFFFFF", "18446744073709551615"] {
            assert_eq!(anchor("1"), 0);
            assert_eq!(anchor(text), 19_999 * LINE, "{text}");
        }
    }

    #[test]
    fn an_offset_in_the_middle_of_a_character_is_its_row() {
        let (setup, view) = opened("щ\nщастя\n".as_bytes());

        assert_eq!(gone_to(&setup, view.viewer, "0x4").anchor, 3);
    }

    #[test]
    fn a_line_that_is_not_counted_yet_is_gone_to_once_it_is() {
        let (setup, gate, _) = waiting_for_a_line(&[]);

        gate.open();

        let view =
            std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| text_of(view).gone == 1).unwrap();
        assert_eq!(text_of(&view).anchor, 299_999 * LINE);
    }

    #[test]
    fn rows_that_fill_the_view_and_a_refused_go_to_keep_the_wait_for_a_line() {
        let (setup, gate, viewer) = waiting_for_a_line(&[]);
        assert_eq!(go_to(&setup, viewer, "nowhere"), Err(CommandError::GoToRefused { mode: ViewerMode::Text }));
        fill(&setup, viewer, 80);
        let filled = next_viewer(&setup).unwrap();
        assert_eq!((text_of(&filled).anchor, text_of(&filled).gone), (80, 0));

        gate.open();

        let view =
            std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| text_of(view).gone == 1).unwrap();
        assert_eq!(text_of(&view).anchor, 299_999 * LINE);
    }

    #[test]
    fn finds_the_next_and_the_previous() {
        let (setup, view) = opened(&lines_with(200_000, &[2, 5, 150_000]));
        let next = |back| found_line(&answered(&setup, view.viewer, &query("needle"), back));

        assert_eq!([next(false), next(false), next(false), next(true), next(true)], [2, 5, 150_000, 5, 2]);
    }

    #[test]
    fn goes_on_from_the_other_end_once() {
        let (setup, view) = opened(&lines_with(200_000, &[2, 150_000]));
        let next = |back| found_line(&answered(&setup, view.viewer, &query("needle"), back));
        assert_eq!([next(true), next(false), next(true), next(true)], [150_000, 2, 150_000, 2]);

        // The only one is found again.
        let (setup, view) = opened(&lines_with(200_000, &[70_000]));
        let next = |back| found_line(&answered(&setup, view.viewer, &query("needle"), back));
        assert_eq!([next(false), next(false), next(true)], [70_000; 3]);
    }

    #[test]
    fn a_search_begins_at_the_last_place_asked_for() {
        let gate = Arc::new(Gate::new());
        let (is_armed, held) = (Arc::new(AtomicBool::new(false)), Arc::clone(&gate));
        let armed = Arc::clone(&is_armed);
        let setup = listed_over(FakeContent::new().before_reads(move |_| {
            if armed.swap(false, Ordering::SeqCst) {
                held.wait_or_cancel(&CancelToken::new());
            }
        }));
        setup.content.put(&a_txt(), &lines_with(200_000, &[2, 60_000, 150_000]));
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        is_armed.store(true, Ordering::SeqCst);
        show(&setup, viewer, offset(50_000 * LINE), 0);
        assert!(gate.wait_until_reached());

        // The rows of neither place were told yet.
        show(&setup, viewer, offset(100_000 * LINE), 0);
        ask(&setup, viewer, &query("needle"), false).unwrap();
        gate.open();

        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| view.find.is_some()).unwrap();
        assert_eq!(found_line(&view), 150_000);
    }

    #[test]
    fn another_query_begins_at_the_place_and_not_at_the_one_found() {
        let (setup, view) = opened(&lines_with(200_000, &[2, 5]));
        answered(&setup, view.viewer, &query("needle"), false);
        assert_eq!(found_line(&answered(&setup, view.viewer, &query("needle"), false)), 5);

        assert_eq!(found_line(&answered(&setup, view.viewer, &pattern("ne+dle"), false)), 2);
    }

    #[test]
    fn a_match_in_the_window_does_not_move_it() {
        let (setup, view) = opened(&lines_with(200_000, &[2, 5, 120_000]));

        let found = answered(&setup, view.viewer, &query("needle"), false);

        let mut unmarked = found.clone();
        let ViewerBody::Text(body) = &mut unmarked.body else { unreachable!("a text") };
        body.rows.iter_mut().for_each(|row| row.marks.clear());
        assert_eq!(unasked(unmarked.body), view.body);
        assert_eq!(marks(&found), [(2 * LINE, vec![[0, 6]]), (5 * LINE, vec![[0, 6]])]);
    }

    #[test]
    fn a_match_elsewhere_brings_the_rows_about_it() {
        let (setup, view) = opened(&lines_with(200_000, &[119_990, 120_000]));

        let view = answered(&setup, view.viewer, &pattern("needle.$"), true);

        let body = text_of(&view);
        assert_eq!((body.anchor, body.rows[0].offset), (120_000 * LINE, (120_000 - 96) * LINE));
        assert_eq!(marks(&view), [(119_990 * LINE, vec![[0, 7]]), (120_000 * LINE, vec![[0, 7]])]);
        assert_eq!(state_of(&view), Some(&found_at(point(120_000 * LINE, 0), point(120_000 * LINE, 7))));
    }

    #[test]
    fn the_rows_shown_later_are_marked_too() {
        let (setup, view) = opened(&lines_with(200_000, &[2, 120_000]));
        let found = answered(&setup, view.viewer, &query("needle"), false).find;

        show(&setup, view.viewer, offset(120_000 * LINE), 4);

        let later = next_viewer(&setup).unwrap();
        assert_eq!((later.find.clone(), marks(&later)), (found.clone(), vec![(120_000 * LINE, vec![[0, 6]])]));
        // A visit to the info takes nothing away.
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        set_mode(&setup, view.viewer, ViewerMode::Text).unwrap();
        let back = std::iter::repeat_with(|| next_viewer(&setup).unwrap())
            .find(|view| matches!(view.body, ViewerBody::Text(_)))
            .unwrap();
        assert_eq!((back.find.clone(), marks(&back)), (found, marks(&later)));
    }

    #[test]
    fn a_match_over_a_cut_is_marked_in_both_rows() {
        for shift in 1..6 {
            let line = [b"x".repeat(200 * 1024 - shift), b"needle".to_vec(), b"x".repeat(200 * 1024)].concat();
            let (setup, view) = opened(&line);

            let view = answered(&setup, view.viewer, &query("needle"), shift % 2 == 0);

            let (cut, before) = (200 * 1024, u32::try_from(shift).unwrap());
            let row = cut - 8 * 1024;
            let marked = [(row, vec![[8 * 1024 - before, 8 * 1024]]), (cut, vec![[0, 6 - before]])];
            assert_eq!(marks(&view), marked);
            assert_eq!(state_of(&view), Some(&found_at(point(row, 8 * 1024 - before), point(cut, 6 - before))));
        }
    }

    #[test]
    fn scrolling_goes_on_while_a_search_runs() {
        let (setup, gate, viewer) = held_search(&lines_with(640 * 1024, &[600_000]), MIB);
        ask(&setup, viewer, &query("needle"), false).unwrap();
        assert!(gate.wait_until_reached());

        for line in [100, 5_000, 1_000] {
            show(&setup, viewer, offset(line * LINE), 0);
            // The numbers of the rows before may still be told.
            let view = shown_at(&setup, line * LINE);
            assert_eq!(view.find, None);
        }

        gate.open();
        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| view.find.is_some()).unwrap();
        assert_eq!(found_line(&view), 600_000);
    }

    #[test]
    fn a_long_search_says_how_far_it_is() {
        let clock = Arc::new(FakeClock::at(0));
        let ticking = Arc::clone(&clock);
        let content = FakeContent::new().judging(move |_, read| {
            if is_of_the_search(read) {
                ticking.advance_millis(100);
            }
            Ok(())
        });
        let setup = engine_with_clock(&[Node::File("home/a.txt", 5)], content, clock);
        wait_both_ready(&setup);
        setup.content.put(&a_txt(), &lines_with(512 * 1024, &[2]));
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        ask(&setup, viewer, &query("needle"), false).unwrap();
        // Its first block is long too: the search says so before it is through.
        let told = [next_viewer(&setup).unwrap(), next_viewer(&setup).unwrap()];
        assert_eq!(state_of(&told[0]), Some(&FindState::Searching { done: 0 }));
        assert_eq!((found_line(&told[1]), marks(&told[1]).len()), (2, 1));

        ask(&setup, viewer, &query("absent"), false).unwrap();

        let views: Vec<_> = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).take(5).collect();
        let states: Vec<_> = views.iter().map(|view| state_of(view).unwrap().clone()).collect();
        let searching = |done| FindState::Searching { done };
        assert_eq!(states, [searching(0), searching(2_500), searching(5_000), searching(7_500), FindState::NotFound]);
        let absent = |view: &ViewerView| view.find.as_ref().is_some_and(|find| find.query == query("absent"));
        assert!(views.iter().all(|view| absent(view) && marks(view).is_empty()));
    }

    #[test]
    fn ending_the_search_takes_the_marks_away() {
        let (setup, opened) = opened(&lines_with(2_000, &[2, 1_500]));
        answered(&setup, opened.viewer, &query("needle"), false);

        end(&setup, opened.viewer).unwrap();

        let ended = next_viewer(&setup).unwrap();
        assert_eq!(ViewerView { body: unasked(ended.body.clone()), ..ended }, opened);
        end(&setup, opened.viewer).unwrap();
        assert_no_event_before_the_barrier(&setup);
        show(&setup, opened.viewer, offset(1_500 * LINE), 0);
        assert_eq!(marks(&next_viewer(&setup).unwrap()), []);
    }

    #[test]
    fn the_text_of_a_phone_is_searched() {
        let setup = listed();
        let files = MemoryZoneFiles::new(&[("/disk/log.txt", &lines_with(20_000, &[15_000]))]);
        open_phone(&setup, phone_source(&[Node::File("log.txt", 160_000)]), files);
        open_file(&setup, "log.txt");
        let viewer = settled(&setup).viewer;

        let view = answered(&setup, viewer, &query("needle"), false);

        assert_eq!(found_line(&view), 15_000);
    }
}
