//! Which request the rows of a text answer: the number of the last one is told with them, whatever became of it.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use commander_core::{
    CancelToken, CopyWhat, FindHow, FindQuery, FindState, TextBody, ViewerBody, ViewerId, ViewerMode, ViewerPlace,
    ViewerRequest, ViewerView,
};
use commander_testing::{FakeContent, Gate};

use crate::support::{Setup, assert_no_event_before_the_barrier, root};
use crate::viewer::helpers::*;
use crate::viewer_text::held_index;

/// The most that is read at once for rows and for a search; the count of the lines reads more.
const BLOCK: u64 = 64 * 1024;

fn a_txt() -> PathBuf {
    root().join("home/a.txt")
}

/// `count` lines of eight bytes; those of `at` hold a needle.
fn lines_with(count: u64, at: &[u64]) -> Vec<u8> {
    let line = |line| if at.contains(&line) { "needle.\n".to_owned() } else { format!("{line:07}\n") };
    (0..count).flat_map(|number| line(number).into_bytes()).collect()
}

fn offset(offset: u64) -> ViewerPlace {
    ViewerPlace::Offset { offset }
}

fn show(setup: &Setup, viewer: ViewerId, at: ViewerPlace, asked: u32) {
    setup.engine.viewer(ViewerRequest::Show { viewer, at, before: 0, fills: false, asked }).unwrap();
}

fn fill(setup: &Setup, viewer: ViewerId, at: ViewerPlace, asked: u32) {
    setup.engine.viewer(ViewerRequest::Show { viewer, at, before: 0, fills: true, asked }).unwrap();
}

fn go_to(setup: &Setup, viewer: ViewerId, text: &str, asked: u32) {
    setup.engine.viewer(ViewerRequest::GoTo { viewer, text: text.to_owned(), asked }).unwrap();
}

fn find(setup: &Setup, viewer: ViewerId, text: &str, asked: u32) {
    let query = FindQuery { text: text.to_owned(), how: FindHow::Text, match_case: false, whole_words: false };
    setup.engine.viewer(ViewerRequest::Find { viewer, query, back: false, asked }).unwrap();
}

fn text_of(view: &ViewerView) -> &TextBody {
    let ViewerBody::Text(body) = &view.body else { unreachable!("no text: {view:?}") };
    body
}

/// The next viewer whose rows answer the request `asked`, and nothing newer.
fn answered(setup: &Setup, asked: u32) -> ViewerView {
    let answers = |view: &ViewerView| matches!(&view.body, ViewerBody::Text(body) if body.answers >= asked);
    let view = std::iter::repeat_with(|| next_viewer(setup).unwrap()).find(answers).unwrap();
    assert_eq!(text_of(&view).answers, asked);
    view
}

/// The number the rows answer, that of the last place gone to and the row they are about.
fn told(view: &ViewerView) -> (u32, u32, u64) {
    let body = text_of(view);
    (body.answers, body.gone, body.anchor)
}

/// `a.txt` holds `bytes` and is shown, its lines counted; a read from the byte `from` on, once armed, waits at the gate.
struct Held {
    /// Which of the next reads is held; 0 for none.
    armed: Arc<AtomicU32>,
    gate: Arc<Gate>,
    setup: Setup,
    viewer: ViewerId,
}

impl Held {
    fn opened(bytes: &[u8], from: u64) -> Self {
        let (armed, gate) = (Arc::new(AtomicU32::new(0)), Arc::new(Gate::new()));
        let (left, held) = (Arc::clone(&armed), Arc::clone(&gate));
        let setup = listed_over(FakeContent::new().judging(move |_, read| {
            let count = |left: u32| left.checked_sub(1);
            let is_one = read.len <= BLOCK && read.offset >= from;
            if is_one && left.try_update(Ordering::SeqCst, Ordering::SeqCst, count) == Ok(1) {
                held.wait_or_cancel(&CancelToken::new());
            }
            Ok(())
        }));
        setup.content.put(&a_txt(), bytes);
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        Self { armed, gate, setup, viewer }
    }

    /// Does `act`, whose first read is held once this returns.
    fn hold(&self, act: impl FnOnce(&Setup, ViewerId)) {
        self.hold_read(1, act);
    }

    /// Does `act`, whose read `nth` is held once this returns.
    fn hold_read(&self, nth: u32, act: impl FnOnce(&Setup, ViewerId)) {
        self.armed.store(nth, Ordering::SeqCst);
        act(&self.setup, self.viewer);
        assert!(self.gate.wait_until_reached());
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_request_overtaken_by_a_newer_one_on_its_way_changes_nothing() {
        let (setup, view) = opened(&lines_with(20_000, &[]));
        show(&setup, view.viewer, offset(80_000), 3);
        assert_eq!(told(&answered(&setup, 3)), (3, 0, 80_000));
        assert_eq!(told(&next_viewer(&setup).unwrap()), (3, 0, 80_000), "the numbers of the same rows");

        show(&setup, view.viewer, offset(800), 2);
        fill(&setup, view.viewer, offset(800), 2);
        go_to(&setup, view.viewer, "1", 1);

        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn rows_told_while_a_newer_place_is_read_do_not_answer_it() {
        let held = Held::opened(&lines_with(20_000, &[]), 0);
        held.hold(|setup, viewer| show(setup, viewer, offset(80_000), 1));

        // Something else is told meanwhile: what the last act came to.
        let what = CopyWhat::All;
        held.setup.engine.viewer(ViewerRequest::Copy { viewer: held.viewer, what, read: 0 }).unwrap();

        assert_eq!(told(&next_viewer(&held.setup).unwrap()), (0, 0, 0));
        held.gate.open();
        assert_eq!(told(&answered(&held.setup, 1)), (1, 0, 80_000));
    }

    #[test]
    fn a_search_that_goes_on_is_not_answered_by_the_rows_shown_meanwhile() {
        let held = Held::opened(&lines_with(100_000, &[90_000]), 400_000);
        held.hold(|setup, viewer| {
            show(setup, viewer, offset(80), 1);
            find(setup, viewer, "absent", 2);
        });

        assert_eq!(told(&answered(&held.setup, 1)), (1, 0, 80));

        held.gate.open();
        let view = answered(&held.setup, 2);
        assert_eq!(told(&view), (2, 0, 80));
        assert_eq!(view.find.map(|find| find.state), Some(FindState::NotFound));
    }

    #[test]
    fn a_place_found_whose_rows_give_way_to_a_newer_place_is_not_said_to_be_shown() {
        let held = Held::opened(&lines_with(100_000, &[90_000]), 600_000);
        // The search reads the last three blocks, then the rows about the place found are read.
        held.hold_read(4, |setup, viewer| find(setup, viewer, "needle", 1));

        show(&held.setup, held.viewer, offset(80), 2);
        held.gate.open();

        let view = answered(&held.setup, 2);
        assert_eq!(told(&view), (2, 0, 80));
        assert!(view.find.is_some(), "it was found before");
        for view in published_to_the_end(&held.setup).iter().flatten() {
            assert_eq!(told(view), (2, 0, 80));
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn rows_that_are_those_held_answer_all_the_same() {
        let (setup, view) = opened(&lines_with(20_000, &[]));
        show(&setup, view.viewer, ViewerPlace::Start, 1);

        let view = answered(&setup, 1);

        assert_eq!(told(&view), (1, 0, 0));
        show(&setup, view.viewer, ViewerPlace::Start, 2);
        let ViewerBody::Text(body) = answered(&setup, 2).body else { unreachable!("a text") };
        assert_eq!(ViewerBody::Text(TextBody { answers: 1, ..body }), view.body);
    }

    #[test]
    fn a_request_that_a_newer_one_replaced_is_answered_with_it() {
        let held = Held::opened(&lines_with(20_000, &[]), 0);
        held.hold(|setup, viewer| show(setup, viewer, ViewerPlace::End, 1));

        show(&held.setup, held.viewer, offset(80), 2);
        held.gate.open();

        assert_eq!(told(&answered(&held.setup, 2)), (2, 0, 80));
    }

    #[test]
    fn a_request_overtaken_by_a_line_that_is_waited_for_is_answered_at_once() {
        let (setup, gate, view) = held_index(&lines_with(100_000, &[]), 0);
        go_to(&setup, view.viewer, "90000", 2);
        assert_no_event_before_the_barrier(&setup);

        show(&setup, view.viewer, ViewerPlace::End, 1);

        assert_eq!(told(&answered(&setup, 2)), (2, 0, 0));
        gate.open();
        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| text_of(view).gone == 2);
        assert_eq!(told(&view.unwrap()), (2, 2, 89_999 * 8));
    }

    #[test]
    fn a_request_overtaken_by_a_search_and_its_end_is_answered_at_once() {
        let held = Held::opened(&lines_with(20_000, &[]), 0);
        held.hold(|setup, viewer| find(setup, viewer, "needle", 2));
        let viewer = held.viewer;
        held.setup.engine.viewer(ViewerRequest::EndFind { viewer }).unwrap();
        assert_no_event_before_the_barrier(&held.setup);

        show(&held.setup, viewer, ViewerPlace::End, 1);

        assert_eq!(told(&answered(&held.setup, 2)), (2, 0, 0));
        held.gate.open();
    }

    #[test]
    fn a_request_overtaken_by_a_counted_line_that_a_copy_ended_is_answered_at_once() {
        let copy = |setup: &Setup, viewer| {
            setup.engine.viewer(ViewerRequest::Copy { viewer, what: CopyWhat::All, read: 1 }).unwrap();
        };
        let held = Held::opened(&lines_with(20_000, &[]), 0);
        // The worker is held, so the rows about the line are not read before the wait for them ends.
        held.hold(copy);
        go_to(&held.setup, held.viewer, "15000", 2);
        copy(&held.setup, held.viewer);
        assert_no_event_before_the_barrier(&held.setup);

        show(&held.setup, held.viewer, ViewerPlace::End, 1);

        assert_eq!(told(&answered(&held.setup, 2)), (2, 0, 0));
        held.gate.open();
    }

    #[test]
    fn a_place_gone_to_that_only_a_filling_request_overtook_is_shown() {
        let held = Held::opened(&lines_with(20_000, &[]), 0);
        held.hold(|setup, viewer| fill(setup, viewer, offset(80), 2));

        go_to(&held.setup, held.viewer, "0x13880", 1);
        held.gate.open();

        assert_eq!(told(&answered(&held.setup, 2)), (2, 1, 80_000));
    }

    #[test]
    fn a_place_found_after_a_newer_request_is_told_under_its_own_number() {
        let held = Held::opened(&lines_with(100_000, &[90_000]), 600_000);
        held.hold(|setup, viewer| find(setup, viewer, "needle", 1));
        show(&held.setup, held.viewer, offset(80), 2);
        assert_eq!(told(&answered(&held.setup, 2)), (2, 0, 80));

        held.gate.open();

        let view =
            std::iter::repeat_with(|| next_viewer(&held.setup).unwrap()).find(|view| view.find.is_some()).unwrap();
        assert_eq!(told(&view), (2, 1, 720_000));
    }

    #[test]
    fn a_place_gone_to_and_what_fills_the_view_meanwhile_are_answered_by_the_same_rows() {
        let held = Held::opened(&lines_with(20_000, &[]), 0);
        held.hold(|setup, viewer| go_to(setup, viewer, "0x13880", 1));

        fill(&held.setup, held.viewer, offset(80), 2);
        held.gate.open();

        assert_eq!(told(&answered(&held.setup, 2)), (2, 1, 80_000));
    }

    #[test]
    fn a_search_says_its_number_whatever_it_comes_to() {
        let (setup, view) = opened(&lines_with(100_000, &[3, 90_000]));
        let viewer = view.viewer;
        // In the rows shown, in others, and nowhere.
        for (asked, text, gone, anchor) in
            [(1, "needle", 1, 0), (2, "needle", 2, 720_000), (3, "absent", 2, 720_000), (4, "", 2, 720_000)]
        {
            find(&setup, viewer, text, asked);

            assert_eq!(told(&answered(&setup, asked)), (asked, gone, anchor), "{asked}");
        }
        // The only one, found again: it is gone to again.
        find(&setup, viewer, "0090001", 5);
        assert_eq!(told(&answered(&setup, 5)), (5, 5, 720_000));
        find(&setup, viewer, "0090001", 6);
        assert_eq!(told(&answered(&setup, 6)), (6, 6, 720_000));
    }

    #[test]
    fn a_reload_a_new_encoding_and_another_mode_answer_what_was_asked_before() {
        type Act = fn(&Setup, ViewerId);
        let acts: [Act; 3] = [
            |setup, viewer| reload(setup, viewer).unwrap(),
            |setup, viewer| {
                let encoding = Some("KOI8-R".to_owned());
                setup.engine.viewer(ViewerRequest::SetEncoding { viewer, encoding }).unwrap();
            },
            |setup, viewer| {
                set_mode(setup, viewer, ViewerMode::Info).unwrap();
                // It is asked in a mode without rows: nothing happens, but its number is known.
                show(setup, viewer, offset(800), 2);
                set_mode(setup, viewer, ViewerMode::Text).unwrap();
            },
        ];
        for (act, asked) in acts.into_iter().zip([1, 1, 2]) {
            let held = Held::opened(&lines_with(20_000, &[]), 0);
            held.hold(|setup, viewer| show(setup, viewer, offset(80_000), 1));

            act(&held.setup, held.viewer);
            held.gate.open();

            assert_eq!(told(&answered(&held.setup, asked)), (asked, 0, 80_000));
        }
    }

    #[test]
    fn a_changed_file_answers_with_its_own_rows_and_is_searched_again_under_the_same_number() {
        let (setup, view) = opened(&lines_with(1_000, &[]));
        setup.content.replace(&a_txt(), &lines_with(500, &[]));
        show(&setup, view.viewer, offset(4_000), 1);
        assert_eq!(told(&answered(&setup, 1)), (1, 0, 499 * 8));

        setup.content.replace(&a_txt(), &lines_with(100_000, &[90_000]));
        find(&setup, view.viewer, "needle", 2);

        let view =
            std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| text_of(view).gone == 2).unwrap();
        assert_eq!(told(&view), (2, 2, 720_000));
        assert!(view.find.is_some());
    }
}
