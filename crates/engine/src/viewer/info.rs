//! The info of a file: its facts as the core's texts, and what macOS makes and says of one the viewer does not draw.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use commander_content::FileKind;
use commander_core::{
    ByteSize, CoreKey, EntryKind, FactView, FileFacts, LineEndings, Tally, Text, TextArg, VIEWER_ENCODING_GUESSED,
    VIEWER_ENDINGS_MIXED, VIEWER_ENDINGS_NONE, VIEWER_FACT_APP, VIEWER_FACT_CREATED, VIEWER_FACT_DIMENSIONS,
    VIEWER_FACT_DIMENSIONS_VALUE, VIEWER_FACT_ENCODING, VIEWER_FACT_ENDINGS, VIEWER_FACT_GROUP, VIEWER_FACT_HOLDS,
    VIEWER_FACT_HOLDS_VALUE, VIEWER_FACT_KIND, VIEWER_FACT_LINES, VIEWER_FACT_LINK, VIEWER_FACT_MODIFIED,
    VIEWER_FACT_NAME, VIEWER_FACT_OWNER, VIEWER_FACT_PERMISSIONS, VIEWER_FACT_SIZE, VIEWER_FACT_VALUE,
    VIEWER_KIND_BINARY, VIEWER_KIND_CSV, VIEWER_KIND_DRAWN, VIEWER_KIND_HTML, VIEWER_KIND_JSON, VIEWER_KIND_MARKDOWN,
    VIEWER_KIND_PICTURE, VIEWER_KIND_TEXT, VIEWER_KIND_TSV, VIEWER_KIND_XML, ViewerMode, core_text,
};

use super::reader::read;
use super::session::{Row, Session, Start};
use super::text::TextShown;
use super::worker::{Taken, change, publish};
use crate::engine::Inner;
use crate::state::State;

/// The longer side of a thumbnail, in pixels.
const PREVIEW_SIDE: u32 = 1024;

/// Tells the app that opens the file whose info is shown, then asks macOS for its thumbnail and tells that. Only a file
/// of a disk, and on the Mac by a look taken before the wait for a turn: a link is never handed over, and nothing is
/// fetched. A file named as what the viewer shows itself has its app alone. No lock and no reader is held. Another
/// mode, a reload, another file and the end of the session end the wait for the turn and for the thumbnail, and an
/// answer that comes later is dropped: the info asks for it anew. A refusal, a silence and a panic leave the info as it
/// is.
pub(super) fn ask_system(inner: &Inner, start: &Start, taken: &Taken) {
    let taken = &taken.for_mode(None);
    let begun = awaiting(&mut inner.state.lock_lenient(), start, taken).map(Session::begin_turn);
    let Some((turn, turns)) = begun.filter(|_| taken.on_disk) else { return };
    let path = &taken.file.at.path;
    let facts = read(inner, &taken.zone, &taken.work, |content| content.facts(path));
    if !facts.is_ok_and(|facts| facts.kind == EntryKind::File && !facts.in_the_cloud) {
        return;
    }
    tell_app(inner, start, taken, path);
    let taken = &taken.for_turn(ViewerMode::Info, turn.clone());
    if taken.file.is_named_as_shown() {
        drop(change(inner, start, taken, |session| session.tell_thumbnail(None)));
        return;
    }
    let Some(_permit) = turns.thumbnails.permit(&turn) else { return };
    // It may have been left, or another mode shown, since the permit was given.
    if awaiting(&mut inner.state.lock_lenient(), start, taken).is_none() {
        return;
    }
    let made = catch_unwind(AssertUnwindSafe(|| inner.ports.previews.thumbnail(path, PREVIEW_SIDE, &turn)));
    let thumbnail = made.ok().and_then(Result::ok).map(|picture| picture.png);
    let is_new = thumbnail.is_some();
    let changed = change(inner, start, taken, |session| session.tell_thumbnail(thumbnail));
    if let Some(state) = changed.filter(|_| is_new) {
        publish(inner, start.started, state);
    }
}

/// The session, while it still waits for the work `taken` and for what macOS knows of its file.
fn awaiting<'a>(state: &'a mut State, start: &Start, taken: &Taken) -> Option<&'a mut Session> {
    let session = state.viewers.worked_by(start.started)?;
    (taken.is_asked_by(session) && session.awaits_preview()).then_some(session)
}

/// Says which app opens the file or the folder `path`, when macOS names one that is not said yet.
pub(super) fn tell_app(inner: &Inner, start: &Start, taken: &Taken, path: &Path) {
    let Some(app) = app_of(inner, taken, path) else { return };
    let mut is_new = false;
    let changed = change(inner, start, taken, |session| {
        let before = session.view.facts.clone();
        set_app(&mut session.view.facts, app);
        is_new = session.view.facts != before;
    });
    if let Some(state) = changed.filter(|_| is_new) {
        publish(inner, start.started, state);
    }
}

/// The app that opens `path`, unless nobody waits for it any more; a panic of the desktop's is none.
fn app_of(inner: &Inner, taken: &Taken, path: &Path) -> Option<String> {
    if taken.work.is_cancelled() {
        return None;
    }
    catch_unwind(AssertUnwindSafe(|| inner.ports.desktop.default_app(path))).ok()?
}

/// What the system says of the file, the folder or the link `name`, in the order shown, and where a link leads
/// (`points_to`). A time that is not known is left out, and a folder's size, which only a walk tells.
pub(super) fn facts_of(name: &str, facts: &FileFacts, points_to: Option<&Path>) -> Vec<FactView> {
    let size = (facts.kind != EntryKind::Folder).then(|| ByteSize::new(facts.stamp.size));
    let path = |path: &Path| TextArg::Path(path.to_string_lossy().into_owned());
    let text = |value: &str| Some(TextArg::Text(value.to_owned()));
    let lines = [
        (VIEWER_FACT_NAME, text(name)),
        (VIEWER_FACT_SIZE, size.map(TextArg::Size)),
        (VIEWER_FACT_CREATED, facts.created.map(TextArg::Date)),
        (VIEWER_FACT_MODIFIED, facts.modified.map(TextArg::Date)),
        (VIEWER_FACT_PERMISSIONS, text(&permissions(facts.mode))),
        (VIEWER_FACT_OWNER, text(&facts.owner)),
        (VIEWER_FACT_GROUP, text(&facts.group)),
        (VIEWER_FACT_LINK, points_to.map(path)),
    ];
    known(lines)
}

/// What the panel's row says of the entry `name` of a phone, in the order shown: of a folder its name alone.
pub(super) fn facts_of_row(name: &str, row: Option<Row>) -> Vec<FactView> {
    let row = row.filter(|row| row.kind != EntryKind::Folder);
    known([
        (VIEWER_FACT_NAME, Some(TextArg::Text(name.to_owned()))),
        (VIEWER_FACT_SIZE, row.and_then(|row| row.size).map(TextArg::Size)),
        (VIEWER_FACT_MODIFIED, row.and_then(|row| row.modified).map(TextArg::Date)),
    ])
}

/// The facts that have a value.
fn known(lines: impl IntoIterator<Item = (CoreKey, Option<TextArg>)>) -> Vec<FactView> {
    lines.into_iter().filter_map(|(label, value)| value.map(|value| plain(label, value))).collect()
}

/// A fact whose value is `value` as it is.
fn plain(label: CoreKey, value: TextArg) -> FactView {
    FactView { label: core_text(label), value: core_text(VIEWER_FACT_VALUE).with("value", value) }
}

/// Puts what the file is after its name, in place of what was said of it before.
pub(super) fn set_kind(facts: &mut Vec<FactView>, kind: CoreKey) {
    let label = core_text(VIEWER_FACT_KIND);
    facts.retain(|fact| fact.label != label);
    facts.insert(facts.len().min(1), FactView { label, value: core_text(kind) });
}

/// Puts the sides of a picture after its size, in place of what was said of them before; nothing when its header says
/// none.
pub(super) fn set_dimensions(facts: &mut Vec<FactView>, size: Option<(u32, u32)>) {
    let label = core_text(VIEWER_FACT_DIMENSIONS);
    facts.retain(|fact| fact.label != label);
    let Some(size) = size else { return };
    let value = with_sides(VIEWER_FACT_DIMENSIONS_VALUE, size);
    let of_size = core_text(VIEWER_FACT_SIZE);
    let at = facts.iter().position(|fact| fact.label == of_size).map_or(facts.len(), |found| found + 1);
    facts.insert(at, FactView { label, value });
}

/// Puts the app that opens the file after its times, in place of the one said before.
pub(super) fn set_app(facts: &mut Vec<FactView>, app: String) {
    forget(facts, &[VIEWER_FACT_APP]);
    let after = [VIEWER_FACT_MODIFIED, VIEWER_FACT_CREATED, VIEWER_FACT_SIZE, VIEWER_FACT_KIND, VIEWER_FACT_NAME];
    let after = after.map(core_text);
    let at = facts.iter().rposition(|fact| after.contains(&fact.label)).map_or(facts.len(), |found| found + 1);
    facts.insert(at, plain(VIEWER_FACT_APP, TextArg::Text(app)));
}

/// Says the encoding a text is read in after what was said before, unless it is said already.
pub(super) fn set_encoding(facts: &mut Vec<FactView>, text: &TextShown) {
    let label = core_text(VIEWER_FACT_ENCODING);
    if facts.iter().any(|fact| fact.label == label) {
        return;
    }
    let name = TextArg::Text(text.encoding().name().to_owned());
    facts.push(if text.is_guessed() {
        FactView { label, value: core_text(VIEWER_ENCODING_GUESSED).with("encoding", name) }
    } else {
        plain(VIEWER_FACT_ENCODING, name)
    });
}

/// Says last how the lines of a text end and how many there are, as far as either is known, in place of what was said
/// of them before.
pub(super) fn set_lines(facts: &mut Vec<FactView>, endings: Option<LineEndings>, count: Option<u64>) {
    forget(facts, &[VIEWER_FACT_ENDINGS, VIEWER_FACT_LINES]);
    let as_it_is = |name: &str| core_text(VIEWER_FACT_VALUE).with("value", TextArg::Text(name.to_owned()));
    let endings = endings.map(|endings| match endings {
        LineEndings::Lf => as_it_is("LF"),
        LineEndings::Crlf => as_it_is("CRLF"),
        LineEndings::Cr => as_it_is("CR"),
        LineEndings::Mixed => core_text(VIEWER_ENDINGS_MIXED),
        LineEndings::None => core_text(VIEWER_ENDINGS_NONE),
    });
    facts.extend(endings.map(|value| FactView { label: core_text(VIEWER_FACT_ENDINGS), value }));
    facts.extend(count.map(|count| plain(VIEWER_FACT_LINES, TextArg::Count(count))));
}

/// Takes back what was said of a text read in another encoding.
pub(super) fn forget_text(facts: &mut Vec<FactView>) {
    forget(facts, &[VIEWER_FACT_ENCODING, VIEWER_FACT_ENDINGS, VIEWER_FACT_LINES]);
}

fn forget(facts: &mut Vec<FactView>, labels: &[CoreKey]) {
    facts.retain(|fact| labels.iter().all(|label| fact.label != core_text(*label)));
}

/// The text `key` with the sides of a picture as its `width` and `height`.
pub(super) fn with_sides(key: CoreKey, (width, height): (u32, u32)) -> Text {
    let pixels = |count: u32| TextArg::Text(count.to_string());
    core_text(key).with("width", pixels(width)).with("height", pixels(height))
}

/// Puts what a walk found in a folder after its other facts, in place of what an earlier walk found.
pub(super) fn set_contents(facts: &mut Vec<FactView>, found: &Tally) {
    let count = found.files.saturating_add(found.folders).saturating_add(found.links);
    let holds: Text = core_text(VIEWER_FACT_HOLDS_VALUE).with("count", TextArg::Count(count));
    let contents = [
        FactView { label: core_text(VIEWER_FACT_HOLDS), value: holds },
        plain(VIEWER_FACT_SIZE, TextArg::Size(found.bytes)),
    ];
    facts.retain(|fact| contents.iter().all(|new| new.label != fact.label));
    facts.extend(contents);
}

pub(super) fn kind_key(kind: FileKind) -> CoreKey {
    match kind {
        FileKind::Picture(_) => VIEWER_KIND_PICTURE,
        FileKind::Markdown => VIEWER_KIND_MARKDOWN,
        FileKind::Html => VIEWER_KIND_HTML,
        FileKind::Csv => VIEWER_KIND_CSV,
        FileKind::Tsv => VIEWER_KIND_TSV,
        FileKind::Json => VIEWER_KIND_JSON,
        FileKind::Xml => VIEWER_KIND_XML,
        FileKind::Text => VIEWER_KIND_TEXT,
        FileKind::Drawn => VIEWER_KIND_DRAWN,
        FileKind::Binary => VIEWER_KIND_BINARY,
    }
}

/// The twelve permission bits as letters, `s` and `t` where those bits are set, then as the number: `rwxr-xr-x (755)`.
fn permissions(mode: u32) -> String {
    let bit = |mask: u32, letter: char| if mode & mask == 0 { '-' } else { letter };
    let run = |mask: u32, special: u32, letter: char| if mode & special == 0 { bit(mask, 'x') } else { letter };
    let letters = [
        bit(0o400, 'r'),
        bit(0o200, 'w'),
        run(0o100, 0o4000, 's'),
        bit(0o040, 'r'),
        bit(0o020, 'w'),
        run(0o010, 0o2000, 's'),
        bit(0o004, 'r'),
        bit(0o002, 'w'),
        run(0o001, 0o1000, 't'),
    ];
    format!("{} ({:03o})", letters.iter().collect::<String>(), mode & 0o7777)
}

#[cfg(test)]
mod preview_tests;

#[cfg(test)]
mod tests {
    use commander_content::PictureKind;
    use commander_core::FileStamp;

    use super::*;

    fn facts() -> FileFacts {
        FileFacts {
            kind: EntryKind::File,
            stamp: FileStamp { device: 1, inode: 1, size: 5, modified_ns: 0 },
            created: None,
            modified: None,
            mode: 0o644,
            owner: "user".to_owned(),
            group: "staff".to_owned(),
            link_to: None,
            in_the_cloud: false,
        }
    }

    fn labels(facts: &[FactView]) -> Vec<&str> {
        facts.iter().map(|fact| fact.label.key().as_str().rsplit('.').next().unwrap()).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_time_that_is_not_known_is_left_out() {
            assert_eq!(labels(&facts_of("a", &facts(), None)), ["name", "size", "permissions", "owner", "group"]);
        }

        #[test]
        fn a_file_nobody_may_touch_is_all_dashes() {
            assert_eq!(permissions(0), "--------- (000)");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn permissions_are_letters_and_the_number() {
            let forms = [
                (0o755, "rwxr-xr-x (755)"),
                (0o640, "rw-r----- (640)"),
                (0o4755, "rwsr-xr-x (4755)"),
                (0o2755, "rwxr-sr-x (2755)"),
                (0o1777, "rwxrwxrwt (1777)"),
            ];
            for (mode, written) in forms {
                assert_eq!(permissions(mode), written);
            }
        }

        #[test]
        fn the_kind_comes_after_the_name() {
            let mut lines = facts_of("a", &facts(), None);
            set_kind(&mut lines, VIEWER_KIND_CSV);
            assert_eq!(labels(&lines)[..3], ["name", "kind", "size"]);
        }

        #[test]
        fn what_is_found_later_takes_the_place_of_what_was_said() {
            let mut lines = facts_of("a", &FileFacts { kind: EntryKind::Folder, ..facts() }, Some(Path::new("/b")));
            for (kind, files) in [(VIEWER_KIND_CSV, 1), (VIEWER_KIND_TEXT, 2)] {
                set_kind(&mut lines, kind);
                set_contents(&mut lines, &Tally { files, ..Tally::default() });
            }

            assert_eq!(labels(&lines), ["name", "kind", "permissions", "owner", "group", "link", "holds", "size"]);
            assert_eq!(lines[1].value, core_text(VIEWER_KIND_TEXT));
            assert_eq!(lines[6].value.args().get("count"), Some(&TextArg::Count(2)));
        }

        #[test]
        fn every_kind_has_its_own_text() {
            let kinds = [
                (FileKind::Picture(PictureKind::Svg), "picture"),
                (FileKind::Markdown, "markdown"),
                (FileKind::Html, "html"),
                (FileKind::Csv, "csv"),
                (FileKind::Tsv, "tsv"),
                (FileKind::Json, "json"),
                (FileKind::Xml, "xml"),
                (FileKind::Text, "text"),
                (FileKind::Drawn, "drawn"),
                (FileKind::Binary, "binary"),
            ];
            for (kind, name) in kinds {
                assert_eq!(kind_key(kind).as_str(), format!("core.viewer.kind.{name}"));
            }
        }
    }
}
