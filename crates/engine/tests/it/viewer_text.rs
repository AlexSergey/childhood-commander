//! A text in the viewer: the window of its rows about the place asked for, how little is read for it, and the latest
//! place that wins over a slow disk.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};

use commander_core::{
    BrowseStep, CancelToken, CommandError, ContentError, Event, LineEndings, PanelId, PreviewError, SelectRequest,
    Text, TextArg, TextBody, VIEWER_ENCODING_GUESSED, VIEWER_ENDINGS_MIXED, VIEWER_ENDINGS_NONE, VIEWER_FACT_ENCODING,
    VIEWER_FACT_ENDINGS, VIEWER_FACT_LINES, VIEWER_FAILED_CHANGING, VIEWER_FAILED_PERMISSION, VIEWER_FAILED_UNREADABLE,
    VIEWER_NOTE_CHANGED, VIEWER_NOTE_GROWN, VIEWER_ROWS, ViewerBody, ViewerId, ViewerMode, ViewerPlace, ViewerRequest,
    ViewerView, WINDOW_BYTES, core_text,
};
use commander_testing::{ContentRead, FakeContent, FakePreviews, Gate, MemoryZoneFiles, Node};

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_with_previews, next_event, root, until, wait_both_ready,
};
use crate::viewer::helpers::*;

fn a_txt() -> PathBuf {
    root().join("home/a.txt")
}

/// `count` lines of eight bytes, each its own number.
fn numbered(count: usize) -> Vec<u8> {
    (0..count).flat_map(|line| format!("{line:07}\n").into_bytes()).collect()
}

fn offset(offset: u64) -> ViewerPlace {
    ViewerPlace::Offset { offset }
}

fn place(setup: &Setup, viewer: ViewerId, at: ViewerPlace, before: u32) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::Show { viewer, at, before, fills: false, asked: next_asked() })
}

fn text_of(view: &ViewerView) -> &TextBody {
    let ViewerBody::Text(body) = &view.body else { unreachable!("no text: {view:?}") };
    body
}

/// The rows shown once `at` was asked for, with their numbers when the lines are counted.
fn placed(setup: &Setup, viewer: ViewerId, at: ViewerPlace, before: u32) -> TextBody {
    place(setup, viewer, at, before).unwrap();
    text_of(&next_rows(setup)).clone()
}

/// The first rows shown once `at` was asked for: inside one long line, which numbers none of them, also the last.
fn first_placed(setup: &Setup, viewer: ViewerId, at: ViewerPlace, before: u32) -> TextBody {
    place(setup, viewer, at, before).unwrap();
    text_of(&next_viewer(setup).unwrap()).clone()
}

/// The rows told next. When the lines are counted and the number has to be read, the same rows come again with it.
fn next_rows(setup: &Setup) -> ViewerView {
    let view = next_viewer(setup).unwrap();
    let body = text_of(&view);
    if !is_said_counted(&view) || body.rows.is_empty() || is_counted(body) {
        return view;
    }
    let numbered = next_viewer(setup).unwrap();
    let with_them = text_of(&numbered);
    assert!(is_counted(with_them));
    assert_eq!((with_them.anchor, span(with_them), texts(with_them)), (body.anchor, span(body), texts(body)));
    numbered
}

fn texts(body: &TextBody) -> Vec<&str> {
    body.rows.iter().map(|row| row.text.as_str()).collect()
}

fn decoded(body: &TextBody) -> usize {
    body.rows.iter().map(|row| row.text.len()).sum()
}

/// The first and the last offset of the window; its rows touch.
fn span(body: &TextBody) -> (u64, u64) {
    assert!(body.rows.windows(2).all(|pair| pair[0].end == pair[1].offset), "{body:?}");
    (body.rows.first().unwrap().offset, body.rows.last().unwrap().end)
}

/// How many rows stand before the anchor.
fn above(body: &TextBody) -> usize {
    body.rows.iter().position(|row| row.offset == body.anchor).expect("the anchor is in the window")
}

const MIB: u64 = 1024 * 1024;

fn set_encoding(setup: &Setup, viewer: ViewerId, encoding: Option<&str>) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::SetEncoding { viewer, encoding: encoding.map(str::to_owned) })
}

fn lines(body: &TextBody) -> Vec<Option<u64>> {
    body.rows.iter().map(|row| row.line).collect()
}

/// The numbers from `first` for all rows of `body`.
fn numbered_from(first: u64, body: &TextBody) -> Vec<Option<u64>> {
    (first..).map(Some).take(body.rows.len()).collect()
}

/// The next viewer that shows a text `wanted`.
fn text_where(setup: &Setup, wanted: impl Fn(&TextBody) -> bool) -> ViewerView {
    std::iter::repeat_with(|| next_viewer(setup).unwrap())
        .find(|view| matches!(&view.body, ViewerBody::Text(body) if wanted(body)))
        .unwrap()
}

fn is_counted(body: &TextBody) -> bool {
    body.rows.iter().any(|row| row.line.is_some())
}

/// Whether the facts of `view` say how many lines there are.
fn is_said_counted(view: &ViewerView) -> bool {
    value_of(view, VIEWER_FACT_LINES).is_some()
}

/// Whether the read may be the index's: no window reads more than 64 KiB at once.
fn is_of_the_index(read: &ContentRead) -> bool {
    read.len > 64 * 1024
}

/// The offsets the index read of the disk.
fn blocks_read(setup: &Setup) -> Vec<u64> {
    setup.content.reads().iter().filter(|read| is_of_the_index(read)).map(|read| read.offset).collect()
}

/// `a.txt` holds `bytes` and is shown, the index held at its first read from `from` on.
pub(crate) fn held_index(bytes: &[u8], from: u64) -> (Setup, Arc<Gate>, ViewerView) {
    let gate = Arc::new(Gate::new());
    let held = Arc::clone(&gate);
    let setup = listed_over(FakeContent::new().judging(move |_, read| {
        if is_of_the_index(read) && read.offset >= from {
            held.wait_or_cancel(&CancelToken::new());
        }
        Ok(())
    }));
    setup.content.put(&a_txt(), bytes);
    open_file(&setup, "a.txt");
    let view = first_shown(&setup);
    assert!(gate.wait_until_reached());
    (setup, gate, view)
}

/// Holds the first read after `arm` at a gate.
struct Armed {
    is_armed: Arc<AtomicBool>,
    gate: Arc<Gate>,
}

impl Armed {
    /// `a.txt` holds `bytes` and is shown.
    fn opened(bytes: &[u8]) -> (Self, Setup, ViewerId) {
        let armed = Self { is_armed: Arc::default(), gate: Arc::new(Gate::new()) };
        let (is_armed, gate) = (Arc::clone(&armed.is_armed), Arc::clone(&armed.gate));
        let content = FakeContent::new().before_reads(move |_| {
            if is_armed.swap(false, Ordering::SeqCst) {
                gate.wait_or_cancel(&CancelToken::new());
            }
        });
        let setup = listed_over(content);
        setup.content.put(&a_txt(), bytes);
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        (armed, setup, viewer)
    }

    /// Asks for `at`, whose first read is held.
    fn held(&self, setup: &Setup, viewer: ViewerId, at: ViewerPlace) {
        self.is_armed.store(true, Ordering::SeqCst);
        place(setup, viewer, at, 0).unwrap();
        assert!(self.gate.wait_until_reached());
    }
}

/// Holds the reads of the index at a gate while it `is_held`.
struct HeldIndex {
    is_held: Arc<AtomicBool>,
    gate: Arc<Gate>,
}

impl HeldIndex {
    /// `a.txt` holds `bytes` and is shown, its lines counted.
    fn opened(bytes: &[u8]) -> (Self, Setup, ViewerId) {
        let index = Self { is_held: Arc::default(), gate: Arc::new(Gate::new()) };
        let (is_held, gate) = (Arc::clone(&index.is_held), Arc::clone(&index.gate));
        let setup = listed_over(FakeContent::new().judging(move |_, read| {
            if is_of_the_index(read) && is_held.load(Ordering::SeqCst) {
                gate.wait_or_cancel(&CancelToken::new());
            }
            Ok(())
        }));
        setup.content.put(&a_txt(), bytes);
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        (index, setup, viewer)
    }
}

/// The files a text of a language is shown in: `main.rs` and `a.txt`, both listed.
const SOURCES: &[Node<'_>] = &[Node::File("home/a.txt", 1), Node::File("home/main.rs", 1)];

/// `name` holds `bytes` in `content` and is opened.
fn open_source(name: &str, bytes: &[u8], content: FakeContent) -> Setup {
    content.put(&root().join("home").join(name), bytes);
    let previews = Arc::new(FakePreviews::refusing(PreviewError::Unreadable));
    let setup = engine_with_previews(SOURCES, content, previews);
    wait_both_ready(&setup);
    open_file(&setup, name);
    setup
}

/// `name` holds `bytes` and is shown, its lines counted.
fn source(name: &str, bytes: &[u8]) -> (Setup, ViewerView) {
    let setup = open_source(name, bytes, FakeContent::new());
    let view = settled(&setup);
    (setup, view)
}

/// The next viewer whose text is kept.
fn whole_next(setup: &Setup) -> ViewerView {
    text_where(setup, |body| body.whole)
}

/// Every row of `body` is in `text` at its `start`.
fn assert_in_the_text(body: &TextBody, text: &str) {
    let units: Vec<u16> = text.encode_utf16().collect();
    assert_ne!(body.rows.len(), 0);
    for row in &body.rows {
        let wanted: Vec<u16> = row.text.encode_utf16().collect();
        let start = usize::try_from(row.start.expect("a start")).unwrap();
        assert_eq!(units.get(start..start + wanted.len()), Some(wanted.as_slice()), "at {}", row.offset);
    }
}

/// The bytes of `text` in `encoding` behind its byte order mark.
fn marked(encoding: &str, text: &str) -> Vec<u8> {
    match encoding {
        "UTF-16LE" => std::iter::once(0xfeff).chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect(),
        "UTF-16BE" => std::iter::once(0xfeff).chain(text.encode_utf16()).flat_map(u16::to_be_bytes).collect(),
        _ => format!("\u{feff}{text}").into_bytes(),
    }
}

/// Lines ended by `\r\n`, a character of two units, and a line that is cut.
fn varied() -> String {
    format!("fn main() {{\r\n    let a = \"😀 é\";\r\n{}\r\nlast 😀\nx", "é".repeat(20_000))
}

mod negative {
    use super::*;

    #[test]
    fn an_empty_file_is_a_text_without_rows() {
        let (setup, view) = opened(b"");

        assert_eq!(
            (view.modes.as_slice(), view.mode),
            (&[ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info][..], ViewerMode::Text)
        );
        for at in [ViewerPlace::End, offset(7), ViewerPlace::Fraction { of: 5_000 }] {
            let body = placed(&setup, view.viewer, at, 96);
            assert_eq!((body.rows.len(), body.size, body.anchor), (0, 0, 0));
        }
    }

    #[test]
    fn a_folder_has_no_text() {
        let setup = listed();
        open_file(&setup, "docs");
        let view = settled(&setup);

        assert_eq!((&view.modes, &view.body), (&vec![ViewerMode::Info], &info()));
        assert_eq!(set_mode(&setup, view.viewer, ViewerMode::Text), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn a_text_that_became_a_folder_has_no_text() {
        let (setup, view) = opened(b"hello");
        setup.content.folder(&a_txt());

        reload(&setup, view.viewer).unwrap();
        next_viewer(&setup);

        assert_on_info(&settled(&setup), &[ViewerMode::Info]);
    }

    #[test]
    fn a_show_of_a_closed_viewer_is_refused() {
        let (setup, view) = opened(b"hello");
        close(&setup).unwrap();
        assert_eq!(next_viewer(&setup), None);

        assert_eq!(place(&setup, view.viewer, ViewerPlace::End, 0), Err(CommandError::UnknownViewer));

        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_show_without_rows_changes_nothing() {
        let (setup, view) = opened(&numbered(1_000));
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        let on_info = next_viewer(&setup);

        assert_eq!(place(&setup, view.viewer, ViewerPlace::End, 0), Ok(()));

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(shown(&setup), on_info);
        set_mode(&setup, view.viewer, ViewerMode::Text).unwrap();
        assert_eq!(text_of(&settled(&setup)).anchor, 0, "nor is the place another one");
    }

    #[test]
    fn a_show_overtaken_by_another_is_never_published() {
        let (armed, setup, viewer) = Armed::opened(&numbered(100_000));
        armed.held(&setup, viewer, offset(400_000));

        place(&setup, viewer, ViewerPlace::End, 0).unwrap();
        place(&setup, viewer, offset(80_000), 0).unwrap();
        armed.gate.open();

        assert_eq!(text_of(&next_rows(&setup)).anchor, 80_000);
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_failure_overtaken_by_another_show_is_never_published() {
        let (armed, setup, viewer) = Armed::opened(&numbered(100_000));
        armed.held(&setup, viewer, offset(400_000));

        place(&setup, viewer, offset(80_000), 0).unwrap();
        setup.content.fail_reads(&a_txt(), ContentError::PermissionDenied);
        armed.gate.open();

        assert_eq!(next_viewer(&setup).unwrap().body, failed(VIEWER_FAILED_PERMISSION));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_show_is_not_lost_to_a_request_of_another_kind() {
        let (armed, setup, viewer) = Armed::opened(&numbered(100_000));
        armed.held(&setup, viewer, offset(400_000));

        place(&setup, viewer, offset(80_000), 3).unwrap();
        reload(&setup, viewer).unwrap();
        armed.gate.open();

        let view = settled(&setup);
        let body = text_of(&view);
        assert_eq!((body.anchor, above(body)), (80_000, 3));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_show_and_a_change_of_mode_leave_the_place_asked_last() {
        let (armed, setup, viewer) = Armed::opened(&numbered(100_000));
        armed.held(&setup, viewer, ViewerPlace::End);

        set_mode(&setup, viewer, ViewerMode::Info).unwrap();
        assert_eq!(next_viewer(&setup).unwrap().body, info());
        armed.gate.open();
        // The same thread counts the lines anew, after the late read: once they are there, it has ended.
        set_encoding(&setup, viewer, Some("windows-1251")).unwrap();
        let mut published = std::iter::repeat_with(|| next_viewer(&setup).unwrap());
        assert!(published.by_ref().inspect(|view| assert_eq!(view.body, info())).any(|view| is_said_counted(&view)));
        set_mode(&setup, viewer, ViewerMode::Text).unwrap();

        assert_eq!(text_of(&text_where(&setup, is_counted)).anchor, 799_992);
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_read_that_ends_after_the_close_publishes_nothing() {
        let (armed, setup, viewer) = Armed::opened(&numbered(100_000));
        armed.held(&setup, viewer, ViewerPlace::End);
        close(&setup).unwrap();
        assert_eq!(next_viewer(&setup), None);

        armed.gate.open();

        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn the_close_does_not_wait_for_a_held_read() {
        let (armed, setup, viewer) = Armed::opened(&numbered(100_000));
        armed.held(&setup, viewer, ViewerPlace::End);

        close(&setup).unwrap();

        // The gate stays closed: the engine answers and another file opens all the same.
        assert_eq!((next_viewer(&setup), shown(&setup)), (None, None));
        open_file(&setup, "b.txt");
        assert_eq!(texts(text_of(&settled(&setup))), ["second"]);
        armed.gate.open();
    }

    #[test]
    fn no_window_is_larger_than_its_limits() {
        let one_line = vec![b'x'; 1024 * 1024 + 5];
        // Of two bytes each in UTF-8.
        let of_other_letters = "съешь ещё ".chars().map(cp1251).cycle().take(1024 * 1024).collect();
        let short_lines = vec![b'\n'; 100_000];
        for (bytes, rows) in [(one_line, 100), (of_other_letters, 50), (short_lines, 256)] {
            let (setup, view) = opened(&bytes);
            let size = u64::try_from(bytes.len()).unwrap();
            for at in [ViewerPlace::Start, offset(size / 2), ViewerPlace::Fraction { of: 9_000 }, ViewerPlace::End] {
                let shows = if rows == 256 { placed } else { first_placed };
                let body = shows(&setup, view.viewer, at, u32::MAX);

                assert!(body.rows.len() >= rows, "{at:?} {body:?}");
                assert!(body.rows.len() <= usize::try_from(VIEWER_ROWS).unwrap(), "{at:?} {body:?}");
                assert!(decoded(&body) <= WINDOW_BYTES, "{at:?} {}", decoded(&body));
                span(&body);
                assert!(above(&body) < body.rows.len());
            }
            // No row is read again for its number but in a block of the index.
            let of_a_row = |read: &ContentRead| read.len <= 64 * 1024 || read.offset.is_multiple_of(MIB);
            assert!(setup.content.reads().iter().all(of_a_row), "a read is a block");
        }
    }

    fn cp1251(letter: char) -> u8 {
        match letter {
            'ё' => 0xb8,
            'а'..='я' => u8::try_from(u32::from(letter) - u32::from('а') + 0xe0).unwrap(),
            _ => b' ',
        }
    }

    #[test]
    fn the_place_is_the_end_after_the_file_shrank() {
        let (setup, view) = opened(&numbered(1_000));
        placed(&setup, view.viewer, offset(7_000), 96);
        setup.content.replace(&a_txt(), &numbered(300));

        reload(&setup, view.viewer).unwrap();

        let view = settled(&setup);
        let body = text_of(&view);
        assert_eq!((body.anchor, body.size, span(body)), (299 * 8, 2_400, (44 * 8, 2_400)));
    }

    #[test]
    fn a_fraction_above_the_whole_is_the_end() {
        let (setup, view) = opened(&numbered(1_000));
        let end = placed(&setup, view.viewer, ViewerPlace::End, 0);

        for of in [10_000, 10_001, u16::MAX] {
            let fraction = placed(&setup, view.viewer, ViewerPlace::Fraction { of }, 0);
            assert_eq!(unasked(ViewerBody::Text(fraction)), unasked(ViewerBody::Text(end.clone())));
        }
    }

    #[test]
    fn a_file_replaced_while_it_is_scrolled_is_read_again_once() {
        let (setup, view) = opened(&numbered(1_000));
        setup.content.replace(&a_txt(), &numbered(500));

        place(&setup, view.viewer, offset(4_000), 0).unwrap();
        // The rows may come before their file is counted: they are told once more with their numbers.
        let is_numbered = |body: &TextBody| body.anchor != 0 && body.rows.iter().all(|row| row.line.is_some());
        let mut views = published_until(&setup, is_numbered);
        let view = views.pop().unwrap();
        let earlier: Vec<_> = views.into_iter().filter(|view| text_of(view).anchor != 0).collect();

        assert_eq!((text_of(&view).anchor, text_of(&view).size), (499 * 8, 4_000));
        assert!(earlier.len() <= 1, "read once more: {earlier:?}");
        for earlier in earlier {
            assert_eq!(uncounted(earlier), uncounted(view.clone()));
        }
        assert_eq!(view.notes, [core_text(VIEWER_NOTE_CHANGED)]);
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_file_read_anew_is_told_from_the_one_before_though_it_is_as_long() {
        let (setup, view) = opened(b"one\ntwo\n");
        let mut reads = vec![text_of(&view).read];

        // Each has the size of the one before, and the second one the note too.
        for (content, first) in [(b"two\none\n", "two"), (b"six\nten\n", "six")] {
            setup.content.replace(&a_txt(), content);
            place(&setup, view.viewer, offset(4), 0).unwrap();
            let told = text_where(&setup, |body| body.rows.first().is_some_and(|row| row.text == first));
            assert_eq!(told.notes, [core_text(VIEWER_NOTE_CHANGED)]);
            reads.push(text_of(&told).read);
        }
        assert!(reads.is_sorted_by(|before, after| before < after), "{reads:?}");

        // The rows before may be told once more, with their numbers; those of the reload come after them.
        reload(&setup, view.viewer).unwrap();
        text_where(&setup, |body| Some(&body.read) > reads.last());
    }

    #[test]
    fn the_rows_are_never_taken_away_while_a_changed_file_is_read_again() {
        let (setup, view) = opened(&numbered(1_000));
        setup.content.replace(&a_txt(), &numbered(500));

        place(&setup, view.viewer, offset(800), 0).unwrap();

        for view in published_until(&setup, |body| body.anchor == 800) {
            assert!(matches!(view.body, ViewerBody::Text(_)), "{view:?}");
        }
    }

    /// `view` without what the count of the lines adds to it.
    fn uncounted(mut view: ViewerView) -> ViewerView {
        view.facts.retain(|fact| ![VIEWER_FACT_LINES, VIEWER_FACT_ENDINGS].map(core_text).contains(&fact.label));
        let ViewerBody::Text(body) = &mut view.body else { unreachable!("no text: {view:?}") };
        body.endings = LineEndings::None;
        body.rows.iter_mut().for_each(|row| row.line = None);
        view
    }

    /// The views published up to the text that is `wanted`.
    fn published_until(setup: &Setup, wanted: impl Fn(&TextBody) -> bool) -> Vec<ViewerView> {
        let mut views = Vec::new();
        loop {
            let view = next_viewer(setup).unwrap();
            let is_last = matches!(&view.body, ViewerBody::Text(body) if wanted(body));
            views.push(view);
            if is_last {
                return views;
            }
        }
    }

    #[test]
    fn a_file_that_changes_at_each_read_is_failed_and_not_read_for_ever() {
        let is_changing = Arc::new(AtomicBool::new(false));
        let changes = Arc::clone(&is_changing);
        let setup = listed_over(FakeContent::new().before_reads(move |content| {
            if changes.load(Ordering::SeqCst) {
                content.replace(&a_txt(), &numbered(500));
            }
        }));
        setup.content.put(&a_txt(), &numbered(1_000));
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        is_changing.store(true, Ordering::SeqCst);

        place(&setup, viewer, offset(800), 0).unwrap();

        while next_viewer(&setup).unwrap().body != failed(VIEWER_FAILED_CHANGING) {}
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_text_whose_disk_panics_is_failed() {
        let (is_armed, armed) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let panics = Arc::clone(&armed);
        // The first read is of what the file is, the next one of its rows.
        let setup = listed_over(FakeContent::new().before_reads(move |_| {
            if panics.load(Ordering::SeqCst) && is_armed.swap(true, Ordering::SeqCst) {
                std::panic::resume_unwind(Box::new("the disk breaks"));
            }
        }));
        armed.store(true, Ordering::SeqCst);

        open_file(&setup, "a.txt");

        assert_eq!(settled(&setup).body, failed(VIEWER_FAILED_UNREADABLE));
    }

    #[test]
    fn a_line_end_alone_after_a_cut_is_no_row() {
        let line = "x".repeat(8 * 1024);
        for (text, rows) in [(format!("{line}\n"), vec![8_192]), (format!("{line}\r\nnext\n\n"), vec![8_192, 4, 0])] {
            let (setup, view) = opened(text.as_bytes());
            let whole = text_of(&view).clone();
            let lengths: Vec<usize> = whole.rows.iter().map(|row| row.text.len()).collect();
            assert_eq!((lengths, span(&whole)), (rows, (0, u64::try_from(text.len()).unwrap())));

            // Also when it is the very place that was asked for, or the row above it.
            let at_the_end = placed(&setup, view.viewer, offset(8_192), 9);
            assert_eq!((at_the_end.anchor, at_the_end.rows), (0, whole.rows.clone()));
            assert_eq!(placed(&setup, view.viewer, ViewerPlace::End, 9).rows, whole.rows);
        }
    }

    #[test]
    fn a_text_that_cannot_be_read_leaves_the_picture_of_its_file() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let (setup, view) = opened_with(&previews, HEIC);
        assert_eq!(view.modes, [ViewerMode::Image, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info]);
        setup.content.fail_reads(&a_txt(), ContentError::PermissionDenied);

        set_mode(&setup, view.viewer, ViewerMode::Text).unwrap();
        assert_eq!(settled(&setup).body, failed(VIEWER_FAILED_PERMISSION));
        set_mode(&setup, view.viewer, ViewerMode::Image).unwrap();

        assert_eq!(shown(&setup).map(|shown| shown.body), Some(view.body));
        assert_eq!(previews.asked().len(), 1);
    }

    #[test]
    fn a_change_of_the_panel_that_says_nothing_new_does_not_send_the_rows_again() {
        let (setup, view) = opened(&numbered(1_000));
        assert_eq!(view.browse, None);

        setup.engine.select(PanelId::Left, SelectRequest::All).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }));

        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn an_unknown_encoding_changes_nothing() {
        let (setup, view) = opened(b"\xd1\xfa\xe5\xf8\xfc \xe5\xf9\xb8\n");

        for name in ["", "utf-8", "latin1", "ISO-2022-JP"] {
            assert_eq!(set_encoding(&setup, view.viewer, Some(name)), Ok(()));
        }

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(shown(&setup).as_ref(), Some(&view));
        close(&setup).unwrap();
        assert_eq!(set_encoding(&setup, view.viewer, Some("UTF-8")), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn the_index_stops_at_the_close() {
        let (setup, gate, _) = held_index(&numbered(640 * 1024), MIB);
        assert_eq!(lines(text_of(&next_viewer(&setup).unwrap()))[..2], [Some(1), Some(2)]);
        close(&setup).unwrap();
        assert_eq!(next_viewer(&setup), None);

        gate.open();

        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(blocks_read(&setup), [0, MIB], "of the five there are");
    }

    #[test]
    fn a_disk_that_holds_the_index_gets_no_second_thread() {
        let (setup, gate, view) = held_index(&numbered(384 * 1024), 0);

        for name in ["KOI8-R", "macintosh", "UTF-16LE", "windows-1251", "IBM866"] {
            set_encoding(&setup, view.viewer, Some(name)).unwrap();
            let shown = text_where(&setup, |body| body.encoding == name);
            assert!(!is_counted(text_of(&shown)));
        }

        assert_eq!(blocks_read(&setup), [0], "the last one waits for the read of the first");
        gate.open();
        let counted = settled(&setup);
        assert_eq!((text_of(&counted).encoding.as_str(), text_of(&counted).rows[1].line), ("IBM866", Some(2)));
        assert_eq!(blocks_read(&setup), [0, 0, MIB, 2 * MIB]);
    }

    #[test]
    fn a_failed_index_leaves_the_text() {
        for panics in [false, true] {
            let setup = listed_over(FakeContent::new().judging(move |_, read| {
                if !is_of_the_index(read) || read.offset == 0 {
                    return Ok(());
                }
                if panics {
                    std::panic::resume_unwind(Box::new("the disk breaks"));
                }
                Err(ContentError::PermissionDenied)
            }));
            setup.content.put(&a_txt(), &numbered(640 * 1024));
            open_file(&setup, "a.txt");
            let viewer = first_shown(&setup).viewer;

            // What was counted stays; what was not has no number, and nothing fails.
            assert_eq!(lines(text_of(&next_viewer(&setup).unwrap()))[..2], [Some(1), Some(2)]);
            let end = placed(&setup, viewer, ViewerPlace::End, 0);

            assert_eq!((end.anchor, lines(&end)), (5 * MIB - 8, vec![None; 256]));
            let view = shown(&setup).unwrap();
            assert_eq!((value_of(&view, VIEWER_FACT_LINES), view.notes), (None, vec![]));
            assert_eq!(
                published_to_the_end(&setup)
                    .into_iter()
                    .flatten()
                    .filter(|view| view.body != ViewerBody::Text(end.clone()))
                    .count(),
                0
            );
            assert_eq!(blocks_read(&setup), [0, MIB], "it is not tried again");
        }
    }

    #[test]
    fn a_file_replaced_under_its_index_is_read_again_once() {
        for is_on_info in [false, true] {
            let setup_gate = Arc::new(Gate::new());
            let held = Arc::clone(&setup_gate);
            let was_replaced = AtomicBool::new(false);
            let setup = listed_over(FakeContent::new().judging(move |content, read| {
                if is_of_the_index(read) && !was_replaced.swap(true, Ordering::SeqCst) {
                    held.wait_or_cancel(&CancelToken::new());
                    content.replace(&a_txt(), &numbered(15_000));
                    return Err(ContentError::Changed);
                }
                Ok(())
            }));
            setup.content.put(&a_txt(), &numbered(20_000));
            open_file(&setup, "a.txt");
            let viewer = first_shown(&setup).viewer;
            assert!(setup_gate.wait_until_reached());
            if is_on_info {
                set_mode(&setup, viewer, ViewerMode::Info).unwrap();
                next_viewer(&setup);
            }

            setup_gate.open();

            let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap())
                .find(|view| value_of(view, VIEWER_FACT_LINES).is_some())
                .unwrap();
            assert_eq!(value_of(&view, VIEWER_FACT_LINES), Some(plain(TextArg::Count(15_000))));
            assert_eq!(view.notes, [core_text(VIEWER_NOTE_CHANGED)]);
            assert_eq!(view.mode, if is_on_info { ViewerMode::Info } else { ViewerMode::Text });
            assert_eq!(published_to_the_end(&setup), []);
            assert_eq!(blocks_read(&setup), [0, 0]);
        }
    }

    #[test]
    fn a_file_that_changes_under_each_index_is_not_read_for_ever() {
        let setup = listed_over(FakeContent::new().judging(|content, read| {
            if is_of_the_index(read) {
                content.replace(&a_txt(), &numbered(20_000));
                return Err(ContentError::Changed);
            }
            Ok(())
        }));
        setup.content.put(&a_txt(), &numbered(20_000));
        open_file(&setup, "a.txt");
        first_shown(&setup);

        let noted = text_where(&setup, |body| !is_counted(body));
        assert_eq!(noted.notes, [core_text(VIEWER_NOTE_CHANGED)]);
        until("the index reads again", || blocks_read(&setup).len() >= 2);

        for view in published_to_the_end(&setup).into_iter().flatten() {
            assert!(matches!(view.body, ViewerBody::Text(_)), "the text is not taken away: {view:?}");
        }
        assert_eq!(blocks_read(&setup), [0, 0]);
    }

    #[test]
    fn a_line_past_the_last_is_the_last_row() {
        let (setup, view) = opened(&numbered(1_000));

        for line in [1_001, u64::MAX] {
            let body = placed(&setup, view.viewer, ViewerPlace::Line { line }, 96);
            assert_eq!((body.anchor, body.rows.last().unwrap().line), (7_992, Some(1_000)));
        }
        assert_eq!(placed(&setup, view.viewer, ViewerPlace::Line { line: 0 }, 96).anchor, 0, "they are from 1");
    }

    #[test]
    fn a_line_waited_for_is_dropped_by_a_newer_place() {
        let (setup, gate, view) = held_index(&numbered(384 * 1024), MIB);
        next_viewer(&setup);

        place(&setup, view.viewer, ViewerPlace::Line { line: 300_000 }, 0).unwrap();
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(placed(&setup, view.viewer, offset(80), 0).anchor, 80);
        gate.open();

        assert_eq!(text_of(&settled(&setup)).anchor, 80);
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn numbers_that_come_keep_the_anchor() {
        let (setup, gate, view) = held_index(&numbered(100_000), 0);
        let before = placed(&setup, view.viewer, offset(400_000), 96);
        assert_eq!(lines(&before), vec![None; 256]);

        gate.open();

        let view = next_viewer(&setup).unwrap();
        let after = text_of(&view);
        assert_eq!((after.anchor, span(after), texts(after)), (400_000, span(&before), texts(&before)));
        assert_eq!(lines(after), numbered_from(50_001 - 96, after));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn numbers_never_come_over_a_place_asked_for() {
        let (armed, setup, viewer) = Armed::opened(&numbered(100_000));
        armed.held(&setup, viewer, offset(400_000));

        // The index is done: the rows alone are waited for, and the numbers come after them.
        assert_no_event_before_the_barrier(&setup);
        armed.gate.open();

        let view = next_rows(&setup);
        assert_eq!((text_of(&view).anchor, text_of(&view).rows[0].line), (400_000, Some(50_001)));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn rows_do_not_wait_for_a_number_that_has_to_be_read() {
        let (held, setup, viewer) = HeldIndex::opened(&numbered(100_000));
        held.is_held.store(true, Ordering::SeqCst);

        place(&setup, viewer, offset(400_000), 96).unwrap();

        let first = next_viewer(&setup).unwrap();
        let rows = text_of(&first);
        assert_eq!((rows.anchor, lines(rows)), (400_000, vec![None; 256]));
        assert!(held.gate.wait_until_reached());
        held.gate.open();
        let second = next_viewer(&setup).unwrap();
        let numbered = text_of(&second);
        assert_eq!((numbered.anchor, span(numbered), texts(numbered)), (400_000, span(rows), texts(rows)));
        assert_eq!(lines(numbered), numbered_from(50_001 - 96, numbered));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_window_inside_one_line_is_neither_read_nor_told_again_for_its_number() {
        let (setup, gate, view) = held_index(&vec![b'y'; 5 * 1024 * 1024], 4 * MIB);
        next_viewer(&setup);
        first_placed(&setup, view.viewer, offset(1_500_000), 0);
        until("the number is read", || blocks_read(&setup).iter().filter(|block| **block == MIB).count() == 2);

        gate.open();

        assert!(is_said_counted(&next_viewer(&setup).unwrap()), "the count is all that is new");
        assert_eq!(published_to_the_end(&setup), []);
        let again = blocks_read(&setup).iter().filter(|block| **block == MIB).count();
        assert_eq!((again, blocks_read(&setup).len()), (2, 6), "each block once, and one for the number");
    }

    #[test]
    fn the_next_file_is_not_read_in_the_encoding_chosen() {
        let (setup, view) = opened(b"hello\n");
        set_encoding(&setup, view.viewer, Some("KOI8-R")).unwrap();
        settled(&setup);

        open_file(&setup, "b.txt");

        assert_eq!(settled(&setup).body, a_text("second"));
    }

    #[test]
    fn a_text_that_cannot_be_read_in_another_encoding_says_why() {
        let (setup, view) = opened(b"hello\n");
        setup.content.fail_reads(&a_txt(), ContentError::PermissionDenied);

        set_encoding(&setup, view.viewer, Some("KOI8-R")).unwrap();

        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap())
            .find(|view| !matches!(view.body, ViewerBody::Text(_)))
            .unwrap();
        assert_eq!(view.body, failed(VIEWER_FAILED_PERMISSION));
    }

    #[test]
    fn a_text_above_the_limit_is_not_whole_and_not_given() {
        let (setup, view) = source("main.rs", &vec![b'a'; 2_000_001]);

        let body = text_of(&view);
        assert_eq!((body.whole, body.language.as_deref()), (false, Some("Rust")));
        assert!(body.rows.iter().all(|row| row.start.is_none()));
        assert_eq!(setup.engine.viewer_text(view.viewer), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn rows_asked_for_wait_for_one_block_of_the_whole_text_alone() {
        // Two blocks of a megabyte; the count of the lines reads as many on a thread of its own.
        let reads: Arc<Mutex<Vec<(ThreadId, ContentRead)>>> = Arc::default();
        let gate = Arc::new(Gate::new());
        let (seen, held) = (Arc::clone(&reads), Arc::clone(&gate));
        let content = FakeContent::new().judging(move |_, read| {
            seen.lock().unwrap().push((thread::current().id(), read.clone()));
            if is_of_the_index(read) {
                held.wait_or_cancel(&CancelToken::new());
            }
            Ok(())
        });
        let setup = open_source("main.rs", &numbered(250_000), content);
        let view = first_shown(&setup);
        let worker = reads.lock().unwrap()[0].0;
        let of_worker = || -> Vec<bool> {
            let reads = reads.lock().unwrap();
            reads.iter().filter(|(thread, _)| *thread == worker).map(|(_, read)| is_of_the_index(read)).collect()
        };
        until("the whole text is being read", || of_worker().contains(&true));

        place(&setup, view.viewer, ViewerPlace::End, 0).unwrap();
        gate.open();

        let end = text_where(&setup, |body| body.anchor > 0);
        let blocks_before =
            of_worker().iter().skip_while(|is_block| !**is_block).take_while(|is_block| **is_block).count();
        assert_eq!(blocks_before, 1);
        // It is read once they are told.
        assert!(text_of(&end).whole || text_of(&whole_next(&setup)).whole);
    }

    #[test]
    fn a_text_without_a_language_is_not_kept() {
        let (setup, view) = source("a.txt", b"hello");

        let body = text_of(&view);
        assert_eq!((body.whole, body.language.as_deref()), (false, None));
        assert_eq!(setup.engine.viewer_text(view.viewer), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn the_text_of_another_viewer_is_refused() {
        let (setup, view) = source("main.rs", b"fn main() {}\n");
        assert!(text_of(&view).whole);

        let other = ViewerId::new(view.viewer.get() + 1);

        assert_eq!(setup.engine.viewer_text(other), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn the_text_is_gone_with_the_close() {
        let (setup, view) = source("main.rs", b"fn main() {}\n");
        assert!(setup.engine.viewer_text(view.viewer).is_ok());

        close(&setup).unwrap();

        assert_eq!(setup.engine.viewer_text(view.viewer), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn giving_the_text_reads_nothing() {
        let (setup, view) = source("main.rs", b"fn main() {}\n");
        let reads = setup.content.reads().len();

        setup.engine.viewer_text(view.viewer).unwrap();

        assert_eq!(setup.content.reads().len(), reads);
    }
}

mod positive {
    use super::*;

    #[test]
    fn numbers_come_with_the_index() {
        let (setup, gate, view) = held_index(&numbered(640 * 1024), MIB);
        let body = text_of(&view);
        assert_eq!((lines(body), body.endings), (vec![None; 256], LineEndings::None));

        // Told twice whatever the size: once past the window, once at the end.
        let past = next_viewer(&setup).unwrap();
        assert_eq!((lines(text_of(&past)), text_of(&past).endings), (numbered_from(1, body), LineEndings::Lf));
        assert_eq!(value_of(&past, VIEWER_FACT_LINES), None);
        gate.open();
        let done = next_viewer(&setup).unwrap();
        assert_eq!(value_of(&done, VIEWER_FACT_LINES), Some(plain(TextArg::Count(640 * 1024))));
        assert_eq!(done.body, past.body);
        let end = placed(&setup, done.viewer, ViewerPlace::End, 0);
        assert_eq!(lines(&end), numbered_from(640 * 1024 - 255, &end));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn the_number_of_rows_that_overlap_those_shown_is_not_read() {
        let mut text = numbered(20_000);
        text.splice(9_991 * 8..9_991 * 8, vec![b'x'; 20_000]);
        let (held, setup, viewer) = HeldIndex::opened(&text);
        placed(&setup, viewer, offset(80_000), 96);
        held.is_held.store(true, Ordering::SeqCst);
        let blocks = blocks_read(&setup);

        // Up a row, down into the long line and past it, and up again over it.
        let places = [
            (79_920, 0, Some(9_991)),
            (90_112, 0, None),
            (99_936, 100, Some(9_993)),
            (79_600, 200, Some(9_951)),
            (79_200, 9, Some(9_901)),
        ];
        for (at, before, line) in places {
            let body = first_placed(&setup, viewer, offset(at), before);
            assert_eq!((body.anchor, body.rows[above(&body)].line), (at, line));
        }

        assert_eq!(blocks_read(&setup), blocks);
        // The number of a line that was asked for is known: the block is read once, to find it.
        held.is_held.store(false, Ordering::SeqCst);
        let body = first_placed(&setup, viewer, ViewerPlace::Line { line: 300 }, 9);
        assert_eq!(lines(&body), numbered_from(291, &body));
        assert_eq!(blocks_read(&setup).len(), blocks.len() + 1);
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_row_that_goes_on_has_no_number() {
        let line = "x".repeat(20_000);
        let (setup, view) = opened(format!("first\r\n{line}\r\nlast").as_bytes());
        let body = text_of(&view);
        assert_eq!(lines(body), [Some(1), Some(2), None, Some(3)]);
        assert_eq!(body.endings, LineEndings::Crlf);

        // Also when it is the first of its window: the numbers after it are right.
        let (long, viewer) = opened("y".repeat(3 * 1024 * 1024).as_bytes());
        let body = first_placed(&long, viewer.viewer, ViewerPlace::End, 0);
        assert_eq!(lines(&body), vec![None; body.rows.len()]);
        assert_eq!(placed(&setup, view.viewer, ViewerPlace::End, 0).rows.last().unwrap().line, Some(3));
    }

    #[test]
    fn goes_to_a_line() {
        let (setup, view) = opened(&numbered(384 * 1024));
        for line in [1, 2, 131_072, 131_073, 300_000] {
            let body = placed(&setup, view.viewer, ViewerPlace::Line { line }, 9);
            assert_eq!((body.anchor, body.rows[above(&body)].line), ((line - 1) * 8, Some(line)));
        }

        // One that is not counted yet is waited for, the rows before it stay.
        let (setup, gate, view) = held_index(&numbered(640 * 1024), 2 * MIB);
        next_viewer(&setup);
        place(&setup, view.viewer, ViewerPlace::Line { line: 300_000 }, 9).unwrap();
        assert_no_event_before_the_barrier(&setup);
        gate.open();
        let body = text_where(&setup, |body| body.anchor != 0);
        assert_eq!((text_of(&body).anchor, above(text_of(&body))), (299_999 * 8, 9));
        settled(&setup);
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn another_encoding_keeps_the_place() {
        let bytes = b"\xd1\xfa\xe5\xf8\xfc\n".repeat(10_000);
        let (setup, view) = opened(&bytes);
        let before = placed(&setup, view.viewer, offset(30_002), 9);
        assert_eq!((before.anchor, texts(&before)[0], before.encoding.as_str()), (30_000, "Съешь", "windows-1251"));

        set_encoding(&setup, view.viewer, Some("KOI8-R")).unwrap();

        // The rows stay until the new ones are there.
        let view = settled(&setup);
        let after = text_of(&view);
        assert_eq!((after.anchor, span(after), above(after)), (30_000, span(&before), 9));
        assert_eq!((after.encoding.as_str(), after.guessed, texts(after)[0]), ("KOI8-R", false, "яЗЕЬЭ"));
        assert_eq!(lines(after), numbered_from(4_992, after));
        assert_eq!(value_of(&view, VIEWER_FACT_ENCODING), Some(plain(TextArg::Text("KOI8-R".to_owned()))));
        // It is the file's while it is shown, whatever is read anew.
        reload(&setup, view.viewer).unwrap();
        assert_eq!(settled(&setup).body, read_times(2, view.body));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn detects_again() {
        let (setup, view) = opened(b"\xd1\xfa\xe5\xf8\xfc \xe5\xf9\xb8\n");
        set_encoding(&setup, view.viewer, Some("UTF-16BE")).unwrap();
        assert_eq!(text_of(&settled(&setup)).encoding, "UTF-16BE");

        set_encoding(&setup, view.viewer, None).unwrap();

        assert_eq!(settled(&setup), view);
    }

    #[test]
    fn the_facts_tell_encoding_endings_and_lines() {
        let guessed = |name: &str| core_text(VIEWER_ENCODING_GUESSED).with("encoding", TextArg::Text(name.to_owned()));
        let text = |value: &str| plain(TextArg::Text(value.to_owned()));
        for (bytes, encoding, endings, count) in [
            (&b"a\nb"[..], text("UTF-8"), text("LF"), 2),
            (b"\xd1\xfa\xe5\xf8\xfc \xe5\xf9\xb8\r\n", guessed("windows-1251"), text("CRLF"), 1),
            (b"a\rb\r", text("UTF-8"), text("CR"), 2),
            (b"a\rb\n", text("UTF-8"), core_text(VIEWER_ENDINGS_MIXED), 2),
            (b"a", text("UTF-8"), core_text(VIEWER_ENDINGS_NONE), 1),
            (b"", text("UTF-8"), core_text(VIEWER_ENDINGS_NONE), 0),
        ] {
            let (_, view) = opened(bytes);
            let facts: Vec<(&str, Text)> =
                view.facts.iter().map(|fact| (fact.label.key().as_str(), fact.value.clone())).collect();
            let last = [
                ("core.viewer.fact.encoding", encoding),
                ("core.viewer.fact.endings", endings),
                ("core.viewer.fact.lines", plain(TextArg::Count(count))),
            ];
            assert_eq!(facts[facts.len() - 3..], last);
        }
    }

    #[test]
    fn the_index_goes_on_while_the_info_is_shown() {
        let (setup, gate, view) = held_index(&numbered(384 * 1024), 0);
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        assert_eq!(value_of(&next_viewer(&setup).unwrap(), VIEWER_FACT_LINES), None);

        gate.open();

        let done = std::iter::repeat_with(|| next_viewer(&setup).unwrap())
            .find(|view| value_of(view, VIEWER_FACT_LINES).is_some());
        let done = done.unwrap();
        assert_eq!(
            (done.mode, value_of(&done, VIEWER_FACT_ENDINGS)),
            (ViewerMode::Info, Some(plain(TextArg::Text("LF".to_owned()))))
        );
        set_mode(&setup, view.viewer, ViewerMode::Text).unwrap();
        assert_eq!(text_of(&settled(&setup)).rows[1].line, Some(2));
        assert_eq!(blocks_read(&setup), [0, MIB, 2 * MIB], "the lines are counted once");
    }

    #[test]
    fn the_lines_of_a_phones_text_are_counted() {
        let setup = listed();
        let bytes = numbered(1_000);
        let files = MemoryZoneFiles::new(&[("/disk/log.txt", &bytes)]);
        open_phone(&setup, phone_source(&[Node::File("log.txt", 8_000)]), files);
        open_file(&setup, "log.txt");

        assert_eq!(value_of(&settled(&setup), VIEWER_FACT_LINES), Some(plain(TextArg::Count(1_000))));
        assert_eq!(setup.content.reads(), []);
    }

    #[test]
    fn opens_a_text_at_its_start() {
        let (setup, view) = opened(&numbered(1_000));

        assert_eq!(
            (view.modes.as_slice(), view.mode),
            (&[ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info][..], ViewerMode::Text)
        );
        let body = text_of(&view);
        assert_eq!((body.rows.len(), body.anchor, body.size, span(body)), (256, 0, 8_000, (0, 256 * 8)));
        assert_eq!((body.rows[1].offset, body.rows[1].end, body.rows[1].text.as_str()), (8, 16, "0000001"));
        assert_eq!((body.encoding.as_str(), body.guessed), ("UTF-8", false));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn every_kind_of_text_opens_on_its_text() {
        for (name, bytes) in [("a.txt", &b"{\"a\": 1}"[..]), ("b.txt", b"x,y\n")] {
            let setup = listed();
            setup.content.put(&root().join("home").join(name), bytes);
            open_file(&setup, name);

            assert_eq!(settled(&setup).mode, ViewerMode::Text);
        }
    }

    #[test]
    fn the_encoding_is_told_with_the_text() {
        for (bytes, encoding, guessed, text) in [
            (&b"\xff\xfeh\0i\0"[..], "UTF-16LE", false, "hi"),
            (b"\xef\xbb\xbfhi", "UTF-8", false, "hi"),
            (b"\xd1\xfa\xe5\xf8\xfc \xe5\xf9\xb8 \xfd\xf2\xe8\xf5", "windows-1251", true, "Съешь ещё этих"),
        ] {
            let (_, view) = opened(bytes);

            let body = text_of(&view);
            assert_eq!((body.encoding.as_str(), body.guessed, texts(body)), (encoding, guessed, vec![text]));
        }
    }

    #[test]
    fn shows_the_end_with_the_rows_before_it() {
        let (setup, view) = opened(&numbered(1_000));

        let body = placed(&setup, view.viewer, ViewerPlace::End, 0);

        assert_eq!((body.rows.len(), body.anchor, span(&body)), (256, 999 * 8, (744 * 8, 8_000)));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn shows_rows_before_and_after_an_offset() {
        let (setup, view) = opened(&numbered(1_000));

        let body = placed(&setup, view.viewer, offset(500 * 8), 96);

        assert_eq!((body.anchor, above(&body), span(&body)), (4_000, 96, (404 * 8, 660 * 8)));
        // Near an end the other side takes the room.
        let body = placed(&setup, view.viewer, offset(990 * 8), 96);
        assert_eq!((above(&body), span(&body)), (246, (744 * 8, 8_000)));
        let body = placed(&setup, view.viewer, offset(10 * 8), 96);
        assert_eq!((above(&body), span(&body)), (10, (0, 256 * 8)));
    }

    #[test]
    fn a_fraction_is_the_row_at_that_part_of_the_file() {
        let (setup, view) = opened(&numbered(1_000));

        for (of, anchor) in [(0, 0), (5_000, 4_000), (9_999, 7_992)] {
            assert_eq!(placed(&setup, view.viewer, ViewerPlace::Fraction { of }, 96).anchor, anchor);
        }
    }

    #[test]
    fn an_offset_inside_a_row_is_that_row() {
        let (setup, view) = opened(&numbered(1_000));

        for at in 800..808 {
            assert_eq!(placed(&setup, view.viewer, offset(at), 0).anchor, 800);
        }
        assert_eq!(placed(&setup, view.viewer, offset(u64::MAX), 0).anchor, 7_992);
    }

    #[test]
    fn reads_at_most_two_mib_to_show_the_end() {
        for bytes in [numbered(8 * 1024 * 1024), vec![b'x'; 64 * 1024 * 1024]] {
            let (setup, view) = opened(&bytes);
            let before = setup.content.reads().len();

            let body = first_placed(&setup, view.viewer, ViewerPlace::End, 96);

            assert_eq!(span(&body).1, 64 * 1024 * 1024);
            let read: u64 = setup.content.reads()[before..].iter().map(|read| read.len).sum();
            assert!(read <= 2 * 1024 * 1024, "{read}");
        }
    }

    #[test]
    fn the_place_stays_from_mode_to_mode() {
        let (setup, view) = opened(&numbered(1_000));
        let before = placed(&setup, view.viewer, offset(4_000), 96);

        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        next_viewer(&setup);
        set_mode(&setup, view.viewer, ViewerMode::Text).unwrap();
        assert_eq!(text_of(&text_where(&setup, is_counted)), &before);
        reload(&setup, view.viewer).unwrap();

        assert_eq!(settled(&setup).body, read_times(2, ViewerBody::Text(before)));
    }

    #[test]
    fn a_reload_of_a_text_that_grew_stays_at_the_row_that_was_its_end() {
        let (setup, view) = opened(&numbered(1_000));
        placed(&setup, view.viewer, ViewerPlace::End, 96);
        setup.content.replace(&a_txt(), &numbered(2_000));

        reload(&setup, view.viewer).unwrap();

        let view = settled(&setup);
        assert_eq!((text_of(&view).anchor, text_of(&view).size), (7_992, 16_000));
    }

    #[test]
    fn a_reload_on_the_info_of_a_text_stays_on_it() {
        let (setup, view) = opened(b"hello");
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        next_viewer(&setup);

        reload(&setup, view.viewer).unwrap();
        next_viewer(&setup);

        assert_on_info(&settled(&setup), &[ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info]);
    }

    #[test]
    fn a_text_of_a_phone_is_shown() {
        let setup = listed();
        let bytes = numbered(1_000);
        let files = MemoryZoneFiles::new(&[("/disk/log.txt", &bytes)]);
        open_phone(&setup, phone_source(&[Node::File("log.txt", 8_000)]), files);
        open_file(&setup, "log.txt");
        let view = settled(&setup);
        assert_eq!(span(text_of(&view)), (0, 256 * 8));

        assert_eq!(placed(&setup, view.viewer, ViewerPlace::End, 0).anchor, 7_992);
        assert_eq!(setup.content.reads(), [], "the disk is not read");
    }

    #[test]
    fn a_text_that_grows_while_it_is_scrolled_says_so_once() {
        let (setup, view) = opened(&numbered(1_000));
        setup.content.grow(&a_txt(), b"more\n");

        for at in [ViewerPlace::End, ViewerPlace::Start] {
            place(&setup, view.viewer, at, 0).unwrap();
            let view = next_rows(&setup);
            assert_eq!((text_of(&view).size, &view.notes), (8_000, &vec![core_text(VIEWER_NOTE_GROWN)]));
        }
    }

    #[test]
    fn a_picture_shows_its_text_and_the_next_one_opens_as_a_picture() {
        let setup = listed_with(FakeContent::new(), Arc::new(FakePreviews::refusing(PreviewError::Unreadable)));
        for name in ["a.txt", "b.txt"] {
            setup.content.put(&root().join("home").join(name), b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>");
        }
        open_file(&setup, "a.txt");
        let view = settled(&setup);
        assert_eq!(view.modes, [ViewerMode::Image, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info]);

        set_mode(&setup, view.viewer, ViewerMode::Text).unwrap();

        let body = settled(&setup);
        assert_eq!(texts(text_of(&body)), ["<svg xmlns=\"http://www.w3.org/2000/svg\"/>"]);
        // It is the only one with a picture's bytes that the panel goes through.
        let step = ViewerRequest::Browse { viewer: view.viewer, step: BrowseStep::Next };
        assert_eq!(setup.engine.viewer(step), Ok(()));
        assert_eq!(shown(&setup).map(|shown| shown.mode), Some(ViewerMode::Text), "there is none to go to");
    }

    #[test]
    fn the_rows_are_in_the_text_at_their_start() {
        let text = varied();
        for encoding in ["UTF-8", "UTF-16LE", "UTF-16BE"] {
            let (setup, view) = source("main.rs", &marked(encoding, &text));

            let body = text_of(&view);
            assert_eq!((body.encoding.as_str(), body.whole), (encoding, true));
            assert!(body.rows.len() > 4, "the long line is cut: {body:?}");
            assert_eq!(setup.engine.viewer_text(view.viewer).unwrap(), text, "without the mark");
            assert_in_the_text(body, &text);
        }
    }

    #[test]
    fn rows_far_from_the_start_are_in_the_text_too() {
        let lines: Vec<String> = (0..3_000).map(|line| format!("let é{line} = \"😀\";\r\n")).collect();
        let text = lines.concat();
        let (setup, view) = source("main.rs", text.as_bytes());

        for at in [ViewerPlace::Fraction { of: 5_000 }, ViewerPlace::End, ViewerPlace::Start] {
            let body = placed(&setup, view.viewer, at, 64);

            assert!(body.whole, "{at:?}");
            assert_in_the_text(&body, &text);
        }
    }

    #[test]
    fn a_text_at_the_limit_is_whole() {
        let (setup, view) = source("main.rs", &b"0123456\n".repeat(250_000));

        assert!(text_of(&view).whole);
        assert_eq!(setup.engine.viewer_text(view.viewer).unwrap().len(), 2_000_000);
    }

    #[test]
    fn another_encoding_gives_another_text() {
        let (setup, view) = source("main.rs", "// né\n".as_bytes());
        assert_eq!(setup.engine.viewer_text(view.viewer).unwrap(), "// né\n");

        set_encoding(&setup, view.viewer, Some("windows-1252")).unwrap();

        // The rows of the encoding before stay until the new ones are read.
        let view = text_where(&setup, |body| body.whole && body.encoding == "windows-1252");
        assert_eq!(setup.engine.viewer_text(view.viewer).unwrap(), "// nÃ©\n");
    }

    #[test]
    fn a_file_read_again_gives_its_new_text() {
        let (setup, view) = source("main.rs", b"fn old() {}\n");
        setup.content.put(&root().join("home/main.rs"), b"fn new() {}\n");

        reload(&setup, view.viewer).unwrap();

        let view = whole_next(&setup);
        assert_eq!(setup.engine.viewer_text(view.viewer).unwrap(), "fn new() {}\n");
        assert_eq!(text_of(&view).read, 2);
    }
}
