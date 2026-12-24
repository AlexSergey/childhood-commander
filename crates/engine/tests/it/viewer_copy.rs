//! What is selected in the viewer's text, copied to the clipboard: read from the file by its place, never from the rows
//! shown, and told once it is there.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use commander_core::{
    ByteSize, CancelToken, CommandError, ContentError, CopyWhat, Desktop, DesktopError, FindHow, FindQuery, Text,
    TextArg, TextPoint, VIEWER_COPIED, VIEWER_COPY_FAILED, VIEWER_COPY_TOO_LARGE, VIEWER_FAILED_CHANGING,
    VIEWER_NOTE_CHANGED, ViewerBody, ViewerId, ViewerMode, ViewerPlace, ViewerRequest, ViewerView, core_text,
};
use commander_testing::{FakeContent, FakeDesktop, Gate, MemoryZoneFiles, Node};

use crate::support::{Setup, assert_no_event_before_the_barrier, engine_with_desktop, root};
use crate::viewer::helpers::*;

const LIMIT: usize = 16 * 1024 * 1024;

fn a_txt() -> PathBuf {
    root().join("home/a.txt")
}

/// `home/a.txt` holds `bytes` and is opened as a text; what is copied goes to `desktop`.
fn opened_to(desktop: Arc<dyn Desktop>, content: FakeContent, bytes: &[u8]) -> (Setup, ViewerView) {
    let setup = listed_by(content, |content| engine_with_desktop(TREE, content, desktop));
    setup.content.put(&a_txt(), bytes);
    open_file(&setup, "a.txt");
    let view = settled(&setup);
    (setup, view)
}

/// `opened_to` a clipboard that takes all.
fn opened_with_clipboard(bytes: &[u8]) -> (Setup, Arc<FakeDesktop>, ViewerView) {
    let desktop = Arc::new(FakeDesktop::new());
    let (setup, view) = opened_to(Arc::clone(&desktop) as _, FakeContent::new(), bytes);
    (setup, desktop, view)
}

fn point(offset: u64, column: u32) -> TextPoint {
    TextPoint { offset, column }
}

/// How many times the file of the text shown now was read; 0 for no text.
fn read_of(setup: &Setup) -> u32 {
    match setup.engine.snapshot().unwrap().viewer.map(|view| view.body) {
        Some(ViewerBody::Text(body)) => body.read,
        _ => 0,
    }
}

/// Copies `what` of the text shown now.
fn copy(setup: &Setup, viewer: ViewerId, what: CopyWhat) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::Copy { viewer, what, read: read_of(setup) })
}

fn between(from: TextPoint, to: TextPoint) -> CopyWhat {
    CopyWhat::Text { from, to }
}

/// What is said once `what` was asked for.
fn said_of(setup: &Setup, viewer: ViewerId, what: CopyWhat) -> Text {
    copy(setup, viewer, what).unwrap();
    next_said(setup)
}

/// What the next viewer that says something says.
fn next_said(setup: &Setup) -> Text {
    std::iter::repeat_with(|| next_viewer(setup).expect("an open viewer")).find_map(|view| view.said).unwrap()
}

fn copied() -> Text {
    core_text(VIEWER_COPIED)
}

fn not_copied() -> Text {
    core_text(VIEWER_COPY_FAILED)
}

fn too_large() -> Text {
    let limit = u64::try_from(LIMIT).unwrap();
    core_text(VIEWER_COPY_TOO_LARGE).with("limit", TextArg::Size(ByteSize::new(limit)))
}

/// What comes to the clipboard of a file of `bytes` when `what` is copied.
fn copy_of(bytes: &[u8], what: CopyWhat) -> String {
    let (setup, desktop, view) = opened_with_clipboard(bytes);
    assert_eq!(said_of(&setup, view.viewer, what), copied());
    let mut texts = desktop.copied();
    assert_eq!(texts.len(), 1);
    texts.remove(0)
}

/// The offsets of the rows shown.
fn rows_of(view: &ViewerView) -> Vec<u64> {
    let ViewerBody::Text(body) = &view.body else { unreachable!("no text: {view:?}") };
    body.rows.iter().map(|row| row.offset).collect()
}

/// Reads the text in `encoding`, until its rows are shown.
fn read_in(setup: &Setup, viewer: ViewerId, encoding: &str) {
    setup.engine.viewer(ViewerRequest::SetEncoding { viewer, encoding: Some(encoding.to_owned()) }).unwrap();
    let is_shown = |view: &ViewerView| matches!(&view.body, ViewerBody::Text(body) if body.encoding == encoding);
    while !is_shown(&next_viewer(setup).unwrap()) {}
}

/// `text` in UTF-16LE after its byte order mark.
fn utf_16(text: &str) -> Vec<u8> {
    [0xfeff].into_iter().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect()
}

/// A clipboard whose act panics.
struct Panicking;

impl Desktop for Panicking {
    fn copy_text(&self, _: &str) -> Result<(), DesktopError> {
        unreachable!("a clipboard that panics");
    }

    fn open_address(&self, _: &str) -> Result<(), DesktopError> {
        unreachable!("no address is opened here")
    }

    fn default_app(&self, _: &Path) -> Option<String> {
        unreachable!("a text is asked about nothing")
    }

    fn show_quick_look(&self, _: &Path) -> Result<(), DesktopError> {
        unreachable!("no panel is opened here")
    }

    fn close_quick_look(&self) {
        unreachable!("no panel is closed here")
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_copy_of_another_viewer_is_refused() {
        let (setup, desktop, view) = opened_with_clipboard(b"hello");

        assert_eq!(copy(&setup, ViewerId::new(99), CopyWhat::All), Err(CommandError::UnknownViewer));
        close(&setup).unwrap();
        assert_eq!(copy(&setup, view.viewer, CopyWhat::All), Err(CommandError::UnknownViewer));

        published_to_the_end(&setup);
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn a_selection_above_the_limit_is_not_read_and_says_so() {
        let bytes = b"0123456\n".repeat(LIMIT / 8 + 1);
        let (setup, desktop, view) = opened_with_clipboard(&bytes);
        let end = u64::try_from(bytes.len() - 8).unwrap();
        for what in [CopyWhat::All, between(point(0, 0), point(end + 8, 0)), between(point(u64::MAX, 0), point(0, 0))] {
            let reads = setup.content.reads().len();

            assert_eq!(said_of(&setup, view.viewer, what), too_large());

            assert_eq!(setup.content.reads().len(), reads);
        }
        assert_eq!(desktop.copied(), [""; 0]);
        assert_eq!(said_of(&setup, view.viewer, between(point(0, 0), point(end, 0))), copied(), "the limit itself");
        assert_eq!(desktop.copied()[0].len(), LIMIT);
    }

    #[test]
    fn a_text_that_grows_above_the_limit_as_it_is_decoded_is_not_copied() {
        // A euro sign is one byte here and three in UTF-8.
        let mut line = b"\x80".repeat(99);
        line.push(b'\n');
        let (setup, desktop, view) = opened_with_clipboard(&line.repeat(LIMIT / 250));
        read_in(&setup, view.viewer, "windows-1252");

        assert_eq!(said_of(&setup, view.viewer, CopyWhat::All), too_large());

        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn nothing_is_copied_after_the_close() {
        let gate = Arc::new(Gate::new());
        let (is_held, held) = (Arc::new(AtomicBool::new(false)), Arc::clone(&gate));
        let holds = Arc::clone(&is_held);
        let content = FakeContent::new().before_reads(move |_| {
            if holds.load(Ordering::SeqCst) {
                held.wait_or_cancel(&CancelToken::new());
            }
        });
        let desktop = Arc::new(FakeDesktop::new());
        let (setup, view) = opened_to(Arc::clone(&desktop) as _, content, b"hello");
        is_held.store(true, Ordering::SeqCst);
        copy(&setup, view.viewer, CopyWhat::All).unwrap();
        assert!(gate.wait_until_reached());

        close(&setup).unwrap();
        gate.open();

        let published = published_to_the_end(&setup);
        assert!(published.iter().flatten().all(|view| view.said.is_none()));
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn nothing_is_copied_from_a_file_that_changed() {
        let (setup, desktop, view) = opened_with_clipboard(b"hello\n");
        setup.content.replace(&a_txt(), b"other\n");
        copy(&setup, view.viewer, CopyWhat::All).unwrap();

        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap())
            .find(|view| view.notes.contains(&core_text(VIEWER_NOTE_CHANGED)) && !rows_of(view).is_empty())
            .unwrap();

        assert_eq!(view.said, Some(not_copied()));
        assert_ne!(view.body, failed(VIEWER_FAILED_CHANGING));
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn nothing_is_copied_from_a_text_that_was_read_again_while_its_rows_are_still_shown() {
        // The first read finds that the file is another one; held is that of its first bytes, or that of its new rows.
        for held_read in [2, 3] {
            for what in [CopyWhat::All, between(point(0, 0), point(6, 2))] {
                let gate = Arc::new(Gate::new());
                let (left, held) = (Arc::new(AtomicU32::new(0)), Arc::clone(&gate));
                let counted = Arc::clone(&left);
                let content = FakeContent::new().before_reads(move |_| {
                    let before = counted.try_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1));
                    if before == Ok(1) {
                        held.wait_or_cancel(&CancelToken::new());
                    }
                });
                let desktop = Arc::new(FakeDesktop::new());
                let (setup, view) = opened_to(Arc::clone(&desktop) as _, content, b"hello\nyou\n");
                setup.content.replace(&a_txt(), b"other\nall\n");
                left.store(held_read, Ordering::SeqCst);
                let (viewer, at) = (view.viewer, ViewerPlace::End);
                let show = ViewerRequest::Show { viewer, at, before: 0, fills: false, asked: 1 };
                setup.engine.viewer(show).unwrap();
                assert!(gate.wait_until_reached());
                let shown = setup.engine.snapshot().unwrap().viewer.unwrap();
                assert_eq!(shown.body, view.body, "the rows of the file before");

                copy(&setup, view.viewer, what).unwrap();
                gate.open();

                assert_eq!(next_said(&setup), not_copied(), "{held_read} {what:?}");
                while read_of(&setup) == 1 {
                    next_viewer(&setup);
                }
                assert_eq!(desktop.copied(), [""; 0]);
                // What is selected in the text that is there now is copied.
                copy(&setup, view.viewer, CopyWhat::All).unwrap();
                while next_said(&setup) != copied() {}
                assert_eq!(desktop.copied(), ["other\nall\n"]);
            }
        }
    }

    #[test]
    fn a_read_that_fails_is_said_and_the_rows_stay() {
        let (setup, desktop, view) = opened_with_clipboard(b"hello\n");
        setup.content.fail_reads(&a_txt(), ContentError::PermissionDenied);

        copy(&setup, view.viewer, CopyWhat::All).unwrap();

        let after = next_viewer(&setup).unwrap();
        assert_eq!(after, ViewerView { said: Some(not_copied()), ..view });
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn an_empty_selection_leaves_the_clipboard() {
        let (setup, desktop, view) = opened_with_clipboard(b"hello\nyou\n");
        let empty = [
            between(point(0, 2), point(0, 2)),
            // Both past the text of the row.
            between(point(6, 3), point(6, 9)),
            between(point(10, 0), point(u64::MAX, 0)),
        ];
        for what in empty {
            copy(&setup, view.viewer, what).unwrap();
        }

        assert_eq!(said_of(&setup, view.viewer, between(point(0, 0), point(0, 1))), copied());

        assert_eq!(desktop.copied(), ["h"]);
    }

    #[test]
    fn nothing_is_copied_where_no_text_is_shown() {
        let (setup, desktop, view) = opened_with_clipboard(b"hello");
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        assert_eq!(next_viewer(&setup).unwrap().mode, ViewerMode::Info);

        copy(&setup, view.viewer, CopyWhat::All).unwrap();

        assert_no_event_before_the_barrier(&setup);
        published_to_the_end(&setup);
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn a_clipboard_that_fails_is_said() {
        for desktop in [Arc::new(FakeDesktop::failing()) as Arc<dyn Desktop>, Arc::new(Panicking)] {
            let (setup, view) = opened_to(desktop, FakeContent::new(), b"hello");

            copy(&setup, view.viewer, CopyWhat::All).unwrap();

            assert_eq!(next_viewer(&setup).unwrap(), ViewerView { said: Some(not_copied()), ..view });
        }
    }

    #[test]
    fn a_clipboard_that_does_not_answer_holds_neither_the_engine_nor_the_close() {
        let (desktop, gate) = FakeDesktop::held();
        let desktop = Arc::new(desktop);
        let (setup, view) = opened_to(Arc::clone(&desktop) as _, FakeContent::new(), b"hello");
        copy(&setup, view.viewer, CopyWhat::All).unwrap();
        assert!(gate.wait_until_reached());

        cursor_on(&setup, commander_core::PanelId::Right, "b.txt");
        close(&setup).unwrap();
        while next_viewer(&setup).is_some() {}
        open_file(&setup, "b.txt");
        assert_eq!(settled(&setup).name, "b.txt");

        gate.open();
        assert!(published_to_the_end(&setup).iter().flatten().all(|view| view.said.is_none()));
    }

    #[test]
    fn no_event_and_no_debug_text_holds_what_was_copied() {
        let row = "0123456\n".repeat(2_000);
        let (setup, desktop, view) = opened_with_clipboard(format!("{row}secret\n").as_bytes());
        let what = between(point(16_000, 0), point(16_000, 6));
        let request = ViewerRequest::Copy { viewer: view.viewer, what, read: read_of(&setup) };
        let printed = format!("{request:?}");
        setup.engine.viewer(request).unwrap();

        let after = next_viewer(&setup).unwrap();

        assert_eq!(desktop.copied(), ["secret"]);
        assert_eq!(after.said, Some(copied()));
        assert!(!serde_json::to_string(&after).unwrap().contains("secret"));
        assert!(![printed, format!("{after:?}"), format!("{desktop:?}")].concat().contains("secret"));
    }
}

mod positive {
    use super::*;

    #[test]
    fn copies_from_point_to_point_in_either_order() {
        let (from, to) = (point(0, 1), point(6, 5));
        for what in [between(from, to), between(to, from)] {
            assert_eq!(copy_of(b"first\nsecond\nthird\n", what), "irst\nsecon");
        }
        // In one row, its columns in either order.
        assert_eq!(copy_of(b"first\nsecond\n", between(point(6, 4), point(6, 1))), "eco");
    }

    #[test]
    fn an_offset_inside_a_row_is_of_the_row_and_a_column_past_it_is_its_end() {
        assert_eq!(copy_of(b"first\nsecond\nthird\n", between(point(3, 99), point(8, 99))), "\nsecond");
        // The columns are ordered once the rows are known.
        assert_eq!(copy_of(b"first\nsecond\n", between(point(1, 4), point(4, 0))), "firs");
    }

    #[test]
    fn copies_over_a_cut_without_a_line_end() {
        let long = "0123456789".repeat(3_000);
        let bytes = format!("{long}\nend\n");
        let (setup, desktop, view) = opened_with_clipboard(bytes.as_bytes());
        let rows = rows_of(&view);
        assert!(rows.len() > 3, "the line is cut: {rows:?}");
        let last = *rows.last().unwrap();

        assert_eq!(said_of(&setup, view.viewer, between(point(0, 1), point(last, 2))), copied());
        assert_eq!(said_of(&setup, view.viewer, between(point(rows[1], 0), point(rows[2], 0))), copied());

        let part = usize::try_from(rows[1]).unwrap()..usize::try_from(rows[2]).unwrap();
        assert_eq!(desktop.copied(), [format!("{}\nen", long.get(1..).unwrap()), long.get(part).unwrap().to_owned()]);
    }

    #[test]
    fn a_line_end_alone_behind_a_cut_is_copied() {
        // The line ends right where it is cut, so its end is a row of its own that is not shown.
        let long = "0".repeat(8 * 1024 * 2);
        let bytes = format!("{long}\nend");
        let next = u64::try_from(long.len() + 1).unwrap();

        assert_eq!(copy_of(bytes.as_bytes(), between(point(0, 0), point(next, 3))), bytes);
        assert_eq!(copy_of(bytes.as_bytes(), between(point(0, 0), point(next, 0))), format!("{long}\n"));
    }

    #[test]
    fn keeps_the_line_ends_of_the_file() {
        let text = "a\r\nb\rc\n\n\r\nd";
        assert_eq!(copy_of(text.as_bytes(), between(point(0, 0), point(99, 0))), text);
        assert_eq!(copy_of(&utf_16(text), CopyWhat::All), text);
        // Up to the start of a row: the end of the one before is of it.
        assert_eq!(copy_of(text.as_bytes(), between(point(0, 0), point(3, 0))), "a\r\n");
    }

    #[test]
    fn keeps_the_characters_that_are_not_shown() {
        let text = "a\u{1b}[1m\u{1}\u{202e}b\tc\n";
        assert_eq!(copy_of(text.as_bytes(), CopyWhat::All), text);
    }

    #[test]
    fn never_splits_a_pair() {
        // A pair is the columns 1 and 2; the accent is a character of its own.
        let text = "a😀e\u{301}b\n";
        for (from, to, expected) in [(0, 2, "a"), (2, 3, "😀"), (1, 3, "😀"), (3, 4, "e"), (4, 5, "\u{301}")] {
            assert_eq!(copy_of(text.as_bytes(), between(point(0, from), point(0, to))), expected, "{from}..{to}");
            let marked = utf_16(text);
            assert_eq!(copy_of(&marked, between(point(0, from), point(0, to))), expected, "{from}..{to}");
        }
    }

    #[test]
    fn copies_all_without_the_byte_order_mark() {
        assert_eq!(copy_of(b"\xef\xbb\xbfa\nb\n", CopyWhat::All), "a\nb\n");
        assert_eq!(copy_of(&utf_16("a\nb"), CopyWhat::All), "a\nb");
        // Beside the mark the columns are those of the row shown.
        assert_eq!(copy_of(b"\xef\xbb\xbfab\n", between(point(0, 1), point(0, 2))), "b");
    }

    #[test]
    fn copies_rows_that_are_not_in_the_window() {
        let bytes = (0..60_000).map(|line| format!("{line:07}\n")).collect::<Vec<_>>().concat();
        let (setup, desktop, view) = opened_with_clipboard(bytes.as_bytes());
        assert!(rows_of(&view).len() < 300);

        assert_eq!(said_of(&setup, view.viewer, between(point(8, 0), point(8 * 59_000, 7))), copied());

        assert_eq!(desktop.copied(), [bytes.get(8..8 * 59_000 + 7).unwrap()]);
    }

    #[test]
    fn copies_in_the_encoding_shown() {
        let (setup, desktop, view) = opened_with_clipboard(b"\xcf\xf0\xe8\xe2\xb3\xf2\n");
        read_in(&setup, view.viewer, "windows-1251");

        assert_eq!(said_of(&setup, view.viewer, CopyWhat::All), copied());

        assert_eq!(desktop.copied(), ["Привіт\n"]);
    }

    #[test]
    fn copies_a_file_of_a_phone() {
        let desktop = Arc::new(FakeDesktop::new());
        let to = Arc::clone(&desktop) as Arc<dyn Desktop>;
        let setup = listed_by(FakeContent::new(), |content| engine_with_desktop(TREE, content, to));
        let files = MemoryZoneFiles::new(&[("/disk/notes.txt", b"one\ntwo\n")]);
        open_phone(&setup, phone_source(&[Node::File("notes.txt", 8)]), files);
        open_file(&setup, "notes.txt");
        let view = settled(&setup);

        assert_eq!(said_of(&setup, view.viewer, CopyWhat::All), copied());

        assert_eq!(desktop.copied(), ["one\ntwo\n"]);
    }

    #[test]
    fn the_next_request_empties_what_was_said() {
        let (setup, _, view) = opened_with_clipboard(b"hello");
        let viewer = view.viewer;
        let query = FindQuery { text: "l".to_owned(), how: FindHow::Text, match_case: false, whole_words: false };
        let next = [
            ViewerRequest::Copy { viewer, what: between(point(0, 0), point(0, 0)), read: read_of(&setup) },
            ViewerRequest::Show { viewer, at: ViewerPlace::Start, before: 0, fills: false, asked: 1 },
            // Also one that is refused, and one that changes nothing else.
            ViewerRequest::GoTo { viewer, text: "nowhere".to_owned(), asked: 2 },
            ViewerRequest::SetMode { viewer, mode: ViewerMode::Text },
            ViewerRequest::Find { viewer, query, back: false, asked: 3 },
        ];
        for request in next {
            assert_eq!(said_of(&setup, viewer, CopyWhat::All), copied());
            let printed = format!("{request:?}");

            let _accepted_or_not = setup.engine.viewer(request);

            assert_eq!(next_viewer(&setup).unwrap().said, None, "{printed}");
        }
    }

    #[test]
    fn a_copy_ends_the_wait_for_a_line() {
        let gate = Arc::new(Gate::new());
        let held = Arc::clone(&gate);
        // The count of the lines reads the largest parts.
        let content = FakeContent::new().judging(move |_, read| {
            if read.len > 64 * 1024 {
                held.wait_or_cancel(&CancelToken::new());
            }
            Ok(())
        });
        let desktop = Arc::new(FakeDesktop::new());
        let to = Arc::clone(&desktop) as Arc<dyn Desktop>;
        let setup = listed_by(content, |content| engine_with_desktop(TREE, content, to));
        setup.content.put(&a_txt(), &b"0123456\n".repeat(60_000));
        open_file(&setup, "a.txt");
        let view = first_shown(&setup);
        let request = ViewerRequest::GoTo { viewer: view.viewer, text: "50000".to_owned(), asked: 1 };
        setup.engine.viewer(request).unwrap();

        assert_eq!(said_of(&setup, view.viewer, between(point(0, 0), point(0, 3))), copied());
        gate.open();

        let ViewerBody::Text(body) = settled(&setup).body else { unreachable!("a text") };
        assert_eq!((body.anchor, body.gone), (0, 0));
        assert_eq!(desktop.copied(), ["012"]);
    }
}
