//! The bytes of a file in the viewer: any file has them, one of unknown bytes opens on them, and they are read,
//! searched and copied by their places, which are those of the text.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use commander_core::{
    ByteSize, CancelToken, CommandError, ContentError, CopyWhat, FindHow, FindQuery, FindState, HexBody, TextArg,
    TextBody, TextPoint, VIEWER_COPIED, VIEWER_COPY_FAILED, VIEWER_COPY_TOO_LARGE, VIEWER_FACT_LINES,
    VIEWER_FAILED_CHANGING, VIEWER_FAILED_PERMISSION, VIEWER_FIND_BAD_BYTES, VIEWER_FIND_NOT_IN_ENCODING,
    VIEWER_NOTE_CHANGED, VIEWER_NOTE_GROWN, ViewerBody, ViewerId, ViewerMode, ViewerPlace, ViewerRequest, ViewerView,
    core_text,
};
use commander_testing::{FakeContent, FakeDesktop, FakePreviews, Gate, MemoryZoneFiles, Node};

use crate::support::{Setup, assert_no_event_before_the_barrier, engine_with_desktop, root};
use crate::viewer::helpers::*;

const MIB: u64 = 1024 * 1024;
const COPY_LIMIT: usize = 16 * 1024 * 1024;

fn a_txt() -> PathBuf {
    root().join("home/a.txt")
}

fn size_of(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap()
}

/// `count` lines of eight bytes, each its own number.
fn numbered(count: usize) -> Vec<u8> {
    (0..count).flat_map(|line| format!("{line:07}\n").into_bytes()).collect()
}

/// `size` bytes of no text, `needle` at each of `places`.
const REFUSED_BYTES: &str = "core.viewer.go-to.refused-bytes";

fn bytes_with(size: usize, needle: &[u8], places: &[usize]) -> Vec<u8> {
    let mut bytes = vec![0; size];
    for place in places {
        bytes[*place..place + needle.len()].copy_from_slice(needle);
    }
    bytes
}

fn hex_of(view: &ViewerView) -> &HexBody {
    let ViewerBody::Hex(body) = &view.body else { unreachable!("no bytes: {view:?}") };
    body
}

fn text_of(view: &ViewerView) -> &TextBody {
    let ViewerBody::Text(body) = &view.body else { unreachable!("no text: {view:?}") };
    body
}

/// The rows shown once the mode is `Hex`.
fn as_hex(setup: &Setup, viewer: ViewerId) -> ViewerView {
    set_mode(setup, viewer, ViewerMode::Hex).unwrap();
    std::iter::repeat_with(|| next_viewer(setup).unwrap()).find(|view| matches!(view.body, ViewerBody::Hex(_))).unwrap()
}

/// The rows of the text shown once the mode is `Text`.
fn as_text(setup: &Setup, viewer: ViewerId) -> ViewerView {
    set_mode(setup, viewer, ViewerMode::Text).unwrap();
    std::iter::repeat_with(|| next_viewer(setup).unwrap())
        .find(|view| matches!(view.body, ViewerBody::Text(_)))
        .unwrap()
}

fn offset(offset: u64) -> ViewerPlace {
    ViewerPlace::Offset { offset }
}

fn show(setup: &Setup, viewer: ViewerId, at: ViewerPlace, before: u32) {
    setup.engine.viewer(ViewerRequest::Show { viewer, at, before, fills: false, asked: next_asked() }).unwrap();
}

fn placed(setup: &Setup, viewer: ViewerId, at: ViewerPlace, before: u32) -> HexBody {
    show(setup, viewer, at, before);
    hex_of(&next_viewer(setup).unwrap()).clone()
}

fn go_to(setup: &Setup, viewer: ViewerId, text: &str) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::GoTo { viewer, text: text.to_owned(), asked: next_asked() })
}

/// The offset of the first row and the end of the last one; the rows touch.
fn span(body: &HexBody) -> (u64, u64) {
    let end = |row: &commander_core::HexRow| row.offset + size_of(&row.bytes);
    assert!(body.rows.windows(2).all(|pair| end(&pair[0]) == pair[1].offset), "{body:?}");
    (body.rows.first().unwrap().offset, end(body.rows.last().unwrap()))
}

fn query(text: &str, how: FindHow) -> FindQuery {
    FindQuery { text: text.to_owned(), how, match_case: false, whole_words: false }
}

fn bytes(text: &str) -> FindQuery {
    query(text, FindHow::Bytes)
}

fn ask(setup: &Setup, viewer: ViewerId, query: &FindQuery, back: bool) {
    let request = ViewerRequest::Find { viewer, query: query.clone(), back, asked: next_asked() };
    setup.engine.viewer(request).unwrap();
}

/// The next viewer published: what the search came to.
fn answered(setup: &Setup, viewer: ViewerId, query: &FindQuery, back: bool) -> ViewerView {
    ask(setup, viewer, query, back);
    next_viewer(setup).unwrap()
}

/// Where the match that is found starts and ends.
fn found(view: &ViewerView) -> (u64, u64) {
    let Some(FindState::Found { offset, column: 0, to: TextPoint { offset: to, column: 0 } }) =
        view.find.as_ref().map(|find| &find.state)
    else {
        unreachable!("nothing found: {view:?}")
    };
    (*offset, *to)
}

fn invalid(view: &ViewerView) -> &commander_core::Text {
    let Some(FindState::Invalid { reason }) = view.find.as_ref().map(|find| &find.state) else {
        unreachable!("no reason: {view:?}")
    };
    reason
}

/// The offsets of the rows with a mark, and the marks.
fn marks(view: &ViewerView) -> Vec<(u64, Vec<[u8; 2]>)> {
    let rows = hex_of(view).rows.iter().filter(|row| !row.marks.is_empty());
    rows.map(|row| (row.offset, row.marks.clone())).collect()
}

/// `home/a.txt` holds `file` and is shown as hex over `content`; what is copied goes to the clipboard given.
fn opened_with_clipboard(content: FakeContent, file: &[u8]) -> (Setup, Arc<FakeDesktop>, ViewerId) {
    let desktop = Arc::new(FakeDesktop::new());
    let given = Arc::clone(&desktop);
    let setup = listed_by(content, |content| engine_with_desktop(TREE, content, given));
    setup.content.put(&a_txt(), file);
    open_file(&setup, "a.txt");
    let view = settled(&setup);
    if view.mode != ViewerMode::Hex {
        as_hex(&setup, view.viewer);
    }
    (setup, desktop, view.viewer)
}

const fn part(from: u64, to: u64, as_text: bool) -> CopyWhat {
    CopyWhat::Bytes { from, to, as_text }
}

fn copy(setup: &Setup, viewer: ViewerId, what: CopyWhat) {
    let read = match shown(setup).map(|view| view.body) {
        Some(ViewerBody::Hex(body)) => body.read,
        Some(ViewerBody::Text(body)) => body.read,
        _ => 1,
    };
    setup.engine.viewer(ViewerRequest::Copy { viewer, what, read }).unwrap();
}

/// What is said once `what` was asked for.
fn said_of(setup: &Setup, viewer: ViewerId, what: CopyWhat) -> commander_core::Text {
    copy(setup, viewer, what);
    std::iter::repeat_with(|| next_viewer(setup).unwrap()).find_map(|view| view.said).unwrap()
}

/// Holds the read `nth` after it is armed at a gate.
struct Armed {
    left: Arc<AtomicU32>,
    gate: Arc<Gate>,
}

impl Armed {
    fn content() -> (Self, FakeContent) {
        let armed = Self { left: Arc::default(), gate: Arc::new(Gate::new()) };
        let (left, gate) = (Arc::clone(&armed.left), Arc::clone(&armed.gate));
        let content = FakeContent::new().before_reads(move |_| {
            let count = |left: u32| left.checked_sub(1);
            if left.try_update(Ordering::SeqCst, Ordering::SeqCst, count) == Ok(1) {
                gate.wait_or_cancel(&CancelToken::new());
            }
        });
        (armed, content)
    }

    /// Does `act`, whose first read is held once this returns.
    fn hold(&self, act: impl FnOnce()) {
        self.left.store(1, Ordering::SeqCst);
        act();
        assert!(self.gate.wait_until_reached());
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_folder_has_no_hex() {
        let setup = listed();
        open_file(&setup, "docs");
        let view = settled(&setup);

        assert_on_info(&view, &[ViewerMode::Info]);
        assert_eq!(set_mode(&setup, view.viewer, ViewerMode::Hex), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn an_empty_file_has_no_rows() {
        let (setup, view) = opened(b"");
        let body = hex_of(&as_hex(&setup, view.viewer)).clone();
        assert_eq!((body.rows.len(), body.size, body.anchor), (0, 0, 0));

        for at in [ViewerPlace::End, offset(7), ViewerPlace::Fraction { of: 5_000 }] {
            assert_eq!(placed(&setup, view.viewer, at, 96).rows, []);
        }
        assert_eq!(go_to(&setup, view.viewer, "0x10"), Ok(()));
        assert_eq!(hex_of(&next_viewer(&setup).unwrap()).answers, next_asked() - 1);
        let nothing = answered(&setup, view.viewer, &bytes("00"), false);
        assert_eq!(nothing.find.map(|find| find.state), Some(FindState::NotFound));
    }

    #[test]
    fn a_show_overtaken_by_another_is_never_published() {
        let (armed, content) = Armed::content();
        let setup = listed_over(content);
        setup.content.put(&a_txt(), &bytes_with(80_000, b"", &[]));
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        armed.hold(|| show(&setup, viewer, offset(40_000), 0));

        show(&setup, viewer, ViewerPlace::End, 0);
        show(&setup, viewer, offset(8_000), 0);
        armed.gate.open();

        assert_eq!(hex_of(&next_viewer(&setup).unwrap()).anchor, 8_000);
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_mode_left_before_its_rows_are_read_shows_none_of_them() {
        let (armed, content) = Armed::content();
        let setup = listed_over(content);
        setup.content.put(&a_txt(), &numbered(1_000));
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        armed.hold(|| set_mode(&setup, viewer, ViewerMode::Hex).unwrap());

        set_mode(&setup, viewer, ViewerMode::Text).unwrap();
        armed.gate.open();

        let after = published_to_the_end(&setup);
        assert!(after.iter().flatten().all(|view| !matches!(view.body, ViewerBody::Hex(_))), "{after:?}");
    }

    #[test]
    fn every_request_for_a_place_is_answered() {
        let (setup, view) = opened(&bytes_with(80_000, b"MZ", &[70_000]));
        let viewer = view.viewer;
        let asks: [&dyn Fn(u32) -> ViewerRequest; 4] = [
            &|asked| ViewerRequest::Show { viewer, at: ViewerPlace::End, before: 0, fills: false, asked },
            &|asked| ViewerRequest::Show { viewer, at: offset(32), before: 0, fills: true, asked },
            &|asked| ViewerRequest::GoTo { viewer, text: "0x100".to_owned(), asked },
            &|asked| ViewerRequest::Find { viewer, query: bytes("4D5A"), back: false, asked },
        ];
        for (index, ask) in asks.iter().enumerate() {
            let asked = next_asked();
            setup.engine.viewer(ask(asked)).unwrap();

            let body = hex_of(&next_viewer(&setup).unwrap()).clone();
            assert_eq!((body.answers, body.gone == asked, body.read), (asked, index > 1, 1), "{index}");
        }
        // One that a newer one overtook is answered by the rows that are there.
        let late = ViewerRequest::Show { viewer, at: ViewerPlace::Start, before: 0, fills: false, asked: 1 };
        setup.engine.viewer(late).unwrap();
        assert_no_event_before_the_barrier(&setup);
        // A line is no place of bytes: the start is shown, and nobody waits for a count.
        assert_eq!(placed(&setup, viewer, ViewerPlace::Line { line: 9 }, 0).anchor, 0);
    }

    #[test]
    fn bytes_are_never_counted_for_lines() {
        let (setup, view) = opened(&bytes_with(80_000, b"\n", &[70_000]));

        placed(&setup, view.viewer, ViewerPlace::End, 0);

        let after = published_to_the_end(&setup);
        assert_eq!(after, []);
        assert!(setup.content.reads().iter().all(|read| read.len <= 64 * 1024), "{:?}", setup.content.reads());
        assert_eq!(value_of(&view, VIEWER_FACT_LINES), None);
    }

    #[test]
    fn a_place_that_is_no_place_is_refused() {
        let (setup, view) = opened(&[0; 64]);

        for text in ["", "-1", "0xG", "101%"] {
            let refused = go_to(&setup, view.viewer, text).unwrap_err();
            assert_eq!((refused.code(), refused.text().key().as_str()), ("go-to-refused", REFUSED_BYTES), "{text}");
        }
        // The words are those of the mode shown now.
        as_text(&setup, view.viewer);
        let refused = go_to(&setup, view.viewer, "-1").unwrap_err();
        assert_eq!((refused.code(), refused.text().key().as_str()), ("go-to-refused", "core.viewer.go-to.refused"));
    }

    #[test]
    fn bytes_above_the_limit_are_not_read_and_not_copied() {
        let limit = COPY_LIMIT / 3;
        let (setup, desktop, viewer) = opened_with_clipboard(FakeContent::new(), &vec![0; COPY_LIMIT + 1]);
        let too_large = core_text(VIEWER_COPY_TOO_LARGE)
            .with("limit", TextArg::Size(ByteSize::new(u64::try_from(COPY_LIMIT).unwrap())));
        let past = u64::try_from(limit).unwrap() + 1;
        for what in [CopyWhat::All, part(0, past, false), part(u64::MAX, 0, true)] {
            let reads = setup.content.reads().len();

            assert_eq!(said_of(&setup, viewer, what), too_large, "{what:?}");

            assert_eq!(setup.content.reads().len(), reads);
        }
        assert_eq!(desktop.copied(), [""; 0]);
        assert_eq!(said_of(&setup, viewer, part(1, past, false)), core_text(VIEWER_COPIED), "the limit itself");
        assert_eq!(desktop.copied()[0].len(), limit * 3 - 1);
    }

    #[test]
    fn what_is_selected_in_another_mode_is_not_copied() {
        let (setup, desktop, viewer) = opened_with_clipboard(FakeContent::new(), b"hello");
        let text = CopyWhat::Text { from: TextPoint { offset: 0, column: 0 }, to: TextPoint { offset: 0, column: 3 } };

        copy(&setup, viewer, text);
        copy(&setup, viewer, part(3, 3, false));
        as_text(&setup, viewer);
        copy(&setup, viewer, part(0, 3, false));
        set_mode(&setup, viewer, ViewerMode::Info).unwrap();
        copy(&setup, viewer, part(0, 3, false));

        let after = published_to_the_end(&setup);
        assert!(after.iter().flatten().all(|view| view.said.is_none()), "{after:?}");
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn a_copy_and_its_word_end_with_the_mode() {
        for mode in [ViewerMode::Text, ViewerMode::Info] {
            let (armed, content) = Armed::content();
            let (setup, desktop, viewer) = opened_with_clipboard(content, b"hello");
            armed.hold(|| copy(&setup, viewer, CopyWhat::All));

            set_mode(&setup, viewer, mode).unwrap();
            armed.gate.open();

            let after = published_to_the_end(&setup);
            assert!(after.iter().flatten().all(|view| view.mode == mode && view.said.is_none()), "{after:?}");
            assert_eq!(desktop.copied(), [""; 0]);
        }
    }

    #[test]
    fn nothing_is_copied_from_a_file_that_changed() {
        let (setup, desktop, viewer) = opened_with_clipboard(FakeContent::new(), b"\0hello");
        setup.content.replace(&a_txt(), b"\0other");
        copy(&setup, viewer, CopyWhat::All);

        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap())
            .find(|view| matches!(&view.body, ViewerBody::Hex(body) if body.read == 2))
            .unwrap();

        assert_eq!(view.said, Some(core_text(VIEWER_COPY_FAILED)));
        // What was selected in the file before is not of this one.
        setup.engine.viewer(ViewerRequest::Copy { viewer, what: CopyWhat::All, read: 1 }).unwrap();
        assert_eq!(next_viewer(&setup).unwrap().said, Some(core_text(VIEWER_COPY_FAILED)));
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn bad_bytes_are_said_and_read_nothing() {
        let (setup, view) = opened(&[0; 64]);
        let reads = setup.content.reads().len();
        let named = core_text(VIEWER_FIND_NOT_IN_ENCODING).with("encoding", TextArg::Text("windows-1251".to_owned()));
        let encoding = Some("windows-1251".to_owned());
        setup.engine.viewer(ViewerRequest::SetEncoding { viewer: view.viewer, encoding }).unwrap();
        next_viewer(&setup);

        for (query, reason) in [
            (bytes("4D5"), core_text(VIEWER_FIND_BAD_BYTES)),
            (bytes("4G"), core_text(VIEWER_FIND_BAD_BYTES)),
            (bytes("0x"), core_text(VIEWER_FIND_BAD_BYTES)),
            (query("猫", FindHow::Text), named),
        ] {
            assert_eq!(invalid(&answered(&setup, view.viewer, &query, false)), &reason);
        }
        assert_eq!(setup.content.reads().len(), reads);
    }

    #[test]
    fn another_mode_ends_the_search() {
        let (setup, view) = opened(b"needle, needle\n");
        let text = query("needle", FindHow::Text);
        as_hex(&setup, view.viewer);
        assert_eq!(found(&answered(&setup, view.viewer, &text, false)), (0, 6));

        let as_a_text = as_text(&setup, view.viewer);
        assert_eq!(as_a_text.find, None);
        assert!(text_of(&as_a_text).rows.iter().all(|row| row.marks.is_empty()));
        ask(&setup, view.viewer, &text, false);
        std::iter::repeat_with(|| next_viewer(&setup).unwrap()).find(|view| view.find.is_some()).unwrap();
        // Also over the info, where what was found in the text is kept for the way back to it.
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        let bytes = as_hex(&setup, view.viewer);
        assert_eq!((bytes.find.clone(), marks(&bytes)), (None, vec![]));
    }

    #[test]
    fn a_search_under_way_ends_with_the_mode() {
        let gate = Arc::new(Gate::new());
        let held = Arc::clone(&gate);
        let setup = listed_over(FakeContent::new().judging(move |_, read| {
            if read.offset >= MIB {
                held.wait_or_cancel(&CancelToken::new());
            }
            Ok(())
        }));
        setup.content.put(&a_txt(), &bytes_with(3 << 20, b"MZ", &[2 << 20]));
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        ask(&setup, viewer, &bytes("4D5A"), false);
        assert!(gate.wait_until_reached());

        set_mode(&setup, viewer, ViewerMode::Info).unwrap();
        gate.open();

        assert!(published_to_the_end(&setup).iter().flatten().all(|view| view.find.is_none()));
    }

    #[test]
    fn rows_that_cannot_be_read_say_why_and_come_back() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let (setup, view) = opened_with(&previews, HEIC);
        setup.content.fail_reads(&a_txt(), ContentError::PermissionDenied);

        set_mode(&setup, view.viewer, ViewerMode::Hex).unwrap();
        assert_eq!(settled(&setup).body, failed(VIEWER_FAILED_PERMISSION));
        set_mode(&setup, view.viewer, ViewerMode::Image).unwrap();

        assert_eq!(shown(&setup).map(|shown| shown.body), Some(view.body), "the picture is still given out");
        assert_eq!(previews.asked().len(), 1);
    }

    #[test]
    fn a_file_that_changes_at_each_read_is_failed_and_not_read_for_ever() {
        let changes = Arc::new(AtomicU32::new(0));
        let changing = Arc::clone(&changes);
        let setup = listed_over(FakeContent::new().before_reads(move |content| {
            let count = |left: u32| left.checked_sub(1);
            if changing.try_update(Ordering::SeqCst, Ordering::SeqCst, count).is_ok() {
                content.replace(&a_txt(), &[0; 64]);
            }
        }));
        setup.content.put(&a_txt(), &[0; 64]);
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        changes.store(u32::MAX, Ordering::SeqCst);

        show(&setup, viewer, ViewerPlace::End, 0);

        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap())
            .find(|view| matches!(view.body, ViewerBody::Failed { .. }))
            .unwrap();
        assert_eq!(view.body, failed(VIEWER_FAILED_CHANGING));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_file_that_became_shorter_has_the_rows_it_has() {
        let (setup, view) = opened(&[0; 640]);
        setup.content.replace(&a_txt(), &[0; 40]);

        show(&setup, view.viewer, ViewerPlace::End, 0);

        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap())
            .find(|view| matches!(&view.body, ViewerBody::Hex(body) if body.read == 2))
            .unwrap();
        assert_eq!((hex_of(&view).size, hex_of(&view).anchor, span(hex_of(&view))), (40, 32, (0, 40)));
        assert!(view.notes.contains(&core_text(VIEWER_NOTE_CHANGED)));
    }

    #[test]
    fn no_event_of_a_search_or_a_copy_and_no_debug_text_holds_a_byte() {
        let (setup, desktop, viewer) = opened_with_clipboard(FakeContent::new(), b"\0secret");
        let what = part(1, 7, true);
        assert_eq!(said_of(&setup, viewer, what), core_text(VIEWER_COPIED));
        assert_eq!(desktop.copied(), ["secret"]);

        let view = answered(&setup, viewer, &query("secret", FindHow::Text), false);

        let printed = format!("{view:?}");
        assert!(!printed.contains("secret") && !printed.contains("115"), "{printed}");
    }
}

mod positive {
    use super::*;

    #[test]
    fn unknown_bytes_open_as_hex() {
        let (setup, view) = opened(b"\0\x01\x02hello\n\xff");

        assert_eq!(view.modes, [ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info]);
        assert_eq!(view.mode, ViewerMode::Hex);
        let body = hex_of(&view);
        assert_eq!((body.rows.len(), body.size, body.anchor, body.read), (1, 10, 0, 1));
        assert_eq!(body.rows[0].bytes, b"\0\x01\x02hello\n\xff");
        assert_eq!(body.rows[0].text, "...hello..");
        assert_eq!(view.notes, []);
        // Its text is still there.
        let text = as_text(&setup, view.viewer);
        assert_eq!((text_of(&text).rows[0].text.as_str(), text_of(&text).guessed), ("\0\x01\x02hello", true));
    }

    #[test]
    fn a_window_has_the_rows_before_the_place() {
        let (setup, view) = opened(&vec![0; 64 * 1024]);
        for (at, before, anchor, rows) in [
            (ViewerPlace::Start, 96, 0, (0, 4_096)),
            (offset(40), 96, 32, (0, 4_096)),
            (offset(16_000), 96, 16_000, (16_000 - 96 * 16, 16_000 + 160 * 16)),
            (offset(16_015), 1_000, 16_000, (16_000 - 255 * 16, 16_016)),
            (offset(65_000), 3, 64_992, (65_536 - 4_096, 65_536)),
            (ViewerPlace::Fraction { of: 5_000 }, 0, 32_768, (32_768, 32_768 + 4_096)),
            (ViewerPlace::End, 0, 65_520, (65_536 - 4_096, 65_536)),
        ] {
            let body = placed(&setup, view.viewer, at, before);

            assert_eq!((body.anchor, span(&body)), (anchor, rows), "{at:?}");
        }
    }

    #[test]
    fn text_and_hex_show_the_same_place() {
        // Lines of twenty bytes: a row of the text begins in the middle of a row of bytes.
        let file: Vec<u8> = (0..5_000).flat_map(|line| format!("{line:019}\n").into_bytes()).collect();
        let (setup, view) = opened(&file);
        let viewer = view.viewer;
        for (line, row) in [(20_100, 20_096), (20_120, 20_112), (99_980, 99_968)] {
            show(&setup, viewer, offset(line), 0);
            while text_of(&next_viewer(&setup).unwrap()).anchor != line {}

            assert_eq!(hex_of(&as_hex(&setup, viewer)).anchor, row);
            // The window says the row that is at its top once it is drawn: it is where it was.
            assert_eq!(placed(&setup, viewer, offset(row), 9).anchor, row);
            assert_eq!(text_of(&as_text(&setup, viewer)).anchor, line, "and not the row before it");
            assert_eq!(hex_of(&as_hex(&setup, viewer)).anchor, row);
            as_text(&setup, viewer);
        }
        // Another row of the bytes is another place.
        as_hex(&setup, viewer);
        placed(&setup, viewer, offset(40_048), 0);
        assert_eq!(text_of(&as_text(&setup, viewer)).anchor, 40_040);
        show(&setup, viewer, offset(40_040), 0);
        assert_eq!(hex_of(&as_hex(&setup, viewer)).anchor, 40_048);
        // What was gone to is a place of its own.
        go_to(&setup, viewer, "40032").unwrap();
        next_viewer(&setup);
        go_to(&setup, viewer, "40048").unwrap();
        assert_eq!(hex_of(&next_viewer(&setup).unwrap()).anchor, 40_048);
    }

    #[test]
    fn a_reload_keeps_the_mode_and_the_place() {
        let (setup, view) = opened(&vec![0; 80_000]);
        let before = placed(&setup, view.viewer, offset(40_000), 9);

        reload(&setup, view.viewer).unwrap();

        let view = settled(&setup);
        assert_eq!((view.mode, hex_of(&view)), (ViewerMode::Hex, &HexBody { read: 2, ..before }));
    }

    #[test]
    fn shows_the_end_of_a_large_file_with_one_small_read() {
        let (setup, view) = opened(&vec![0; 64 << 20]);
        let before = setup.content.reads().len();

        let body = placed(&setup, view.viewer, ViewerPlace::End, 96);

        assert_eq!((body.anchor, span(&body).1), ((64 << 20) - 16, 64 << 20));
        let reads = setup.content.reads().split_off(before);
        assert_eq!(reads.iter().map(|read| read.len).collect::<Vec<_>>(), [4_096]);
    }

    #[test]
    fn goes_to_an_offset() {
        let (setup, view) = opened(&vec![0; 80_000]);
        for (text, anchor) in
            [("0x1F05", 0x1f00), ("40000", 40_000), ("50%", 40_000), ("0xFFFFFFFFFFFF", 79_984), ("80000", 79_984)]
        {
            go_to(&setup, view.viewer, text).unwrap();

            let body = hex_of(&next_viewer(&setup).unwrap()).clone();
            assert_eq!((body.anchor, body.gone), (anchor, body.answers), "{text}");
        }
    }

    #[test]
    fn finds_bytes_and_goes_on_from_the_other_end() {
        // The third one is over the border of what is read at once.
        let places = [100, 101, (1 << 20) + 99, 2 << 20];
        let (setup, view) = opened(&bytes_with(3 << 20, b"MMZ", &[100, (1 << 20) + 99, 2 << 20]));
        placed(&setup, view.viewer, offset(96), 0);
        let mz = bytes("4D 5A");
        let expected = [101, (1 << 20) + 100, (2 << 20) + 1, 101];
        for place in expected {
            let view = answered(&setup, view.viewer, &mz, false);

            assert_eq!(found(&view), (place, place + 2));
            let is_seen = |row: &commander_core::HexRow| (row.offset..row.offset + 16).contains(&place);
            assert!(hex_of(&view).rows.iter().any(|row| is_seen(row) && !row.marks.is_empty()));
        }
        for place in [(2 << 20) + 1, (1 << 20) + 100, 101] {
            assert_eq!(found(&answered(&setup, view.viewer, &mz, true)).0, place);
        }
        // Each of the matches that overlap is one.
        let m = bytes("4D");
        assert_eq!([(); 3].map(|()| found(&answered(&setup, view.viewer, &m, false)).0), [100, 101, places[2]]);
    }

    #[test]
    fn a_match_goes_to_its_row_and_is_marked_in_both() {
        let (setup, view) = opened(&bytes_with(80_000, b"MZ", &[40_015]));

        let view = answered(&setup, view.viewer, &bytes("4D5A"), false);

        assert_eq!((found(&view), hex_of(&view).anchor), ((40_015, 40_017), 40_000));
        assert_eq!(marks(&view), [(40_000, vec![[15, 16]]), (40_016, vec![[0, 1]])]);
        // It is where the text goes on from: a line without an end is cut into rows of 32 KiB.
        assert_eq!(text_of(&as_text(&setup, view.viewer)).anchor, 32_768);
    }

    #[test]
    fn the_found_place_is_marked_though_the_window_has_too_many() {
        let (setup, view) = opened(&[0; 4_096]);
        let last = answered(&setup, view.viewer, &bytes("00"), true);

        assert_eq!(found(&last), (4_095, 4_096));
        assert!(marks(&last).last().is_some_and(|(row, marks)| *row == 4_080 && marks.contains(&[15, 16])));
    }

    #[test]
    fn finds_a_text_in_the_encoding_of_the_text_mode() {
        // "Щастя" in windows-1251.
        let (setup, view) = opened(&bytes_with(64, b"\xd9\xe0\xf1\xf2\xff", &[20]));
        let text = query("щастя", FindHow::Text);
        let nothing = answered(&setup, view.viewer, &text, false);
        assert_eq!(nothing.find.map(|find| find.state), Some(FindState::NotFound), "in UTF-8");
        let encoding = Some("windows-1251".to_owned());

        setup.engine.viewer(ViewerRequest::SetEncoding { viewer: view.viewer, encoding }).unwrap();

        assert_eq!(next_viewer(&setup).unwrap().find, None);
        assert_eq!(found(&answered(&setup, view.viewer, &text, false)), (20, 25));
    }

    #[test]
    fn ending_the_search_takes_the_marks_away() {
        let (setup, view) = opened(&bytes_with(64, b"MZ", &[20]));
        assert_eq!(marks(&answered(&setup, view.viewer, &bytes("4D5A"), false)).len(), 1);

        setup.engine.viewer(ViewerRequest::EndFind { viewer: view.viewer }).unwrap();

        let view = next_viewer(&setup).unwrap();
        assert_eq!((view.find.clone(), marks(&view)), (None, vec![]));
    }

    #[test]
    fn copies_as_hex_and_as_text() {
        let file = "\0Привіт, 😀".as_bytes();
        let (setup, desktop, viewer) = opened_with_clipboard(FakeContent::new(), file);
        let end = size_of(file);
        for (what, copied) in [
            (part(0, 3, false), "00 D0 9F"),
            (part(3, 0, false), "00 D0 9F"),
            (part(1, 13, true), "Привіт"),
            (part(end - 4, u64::MAX, true), "😀"),
            (part(end - 4, u64::MAX, false), "F0 9F 98 80"),
        ] {
            assert_eq!(said_of(&setup, viewer, what), core_text(VIEWER_COPIED));
            assert_eq!(desktop.copied().last().map(String::as_str), Some(copied), "{what:?}");
        }
        said_of(&setup, viewer, CopyWhat::All);
        let all = desktop.copied().pop().unwrap();
        assert_eq!((all.len(), all.starts_with("00 D0 9F D1")), (file.len() * 3 - 1, true));
    }

    /// The text is read in steps: no character is cut at one of them.
    #[test]
    fn a_long_part_is_decoded_as_one_text() {
        let text = "я😀漢".repeat(30_000);
        let (setup, desktop, viewer) = opened_with_clipboard(FakeContent::new(), text.as_bytes());

        said_of(&setup, viewer, part(0, u64::MAX, true));

        let copied = desktop.copied().pop().unwrap();
        assert_eq!((copied.len(), copied == text), (text.len(), true));
    }

    #[test]
    fn a_file_that_grew_says_so() {
        let (setup, view) = opened(&[0; 80]);
        setup.content.grow(&a_txt(), b"more");

        show(&setup, view.viewer, ViewerPlace::End, 0);

        let view = next_viewer(&setup).unwrap();
        assert_eq!((hex_of(&view).size, &view.notes), (80, &vec![core_text(VIEWER_NOTE_GROWN)]));
    }

    #[test]
    fn a_file_of_a_phone_is_shown_as_hex() {
        let desktop = Arc::new(FakeDesktop::new());
        let given = Arc::clone(&desktop);
        let setup = listed_by(FakeContent::new(), |content| engine_with_desktop(TREE, content, given));
        let file = bytes_with(8_000, b"MZ", &[6_000]);
        let files = MemoryZoneFiles::new(&[("/disk/film.bin", &file)]);
        let files = open_phone(&setup, phone_source(&[Node::File("film.bin", 8_000)]), files);
        open_file(&setup, "film.bin");
        let view = settled(&setup);
        assert_eq!((view.mode, span(hex_of(&view))), (ViewerMode::Hex, (0, 4_096)));

        assert_eq!(placed(&setup, view.viewer, ViewerPlace::End, 0).anchor, 7_984);
        assert_eq!(found(&answered(&setup, view.viewer, &bytes("4D5A"), false)), (6_000, 6_002));
        said_of(&setup, view.viewer, part(6_000, 6_002, true));
        assert_eq!(desktop.copied(), ["MZ"]);
        assert_eq!((setup.content.reads(), files.reads().len()), (vec![], 1), "it is read once, and no disk is");
    }
}
