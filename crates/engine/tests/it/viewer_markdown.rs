//! A Markdown file in the viewer: it opens as a finished document whose pictures come from its folder and from nowhere
//! else, and what cannot be shown so is shown as its text and says why.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use commander_core::{
    Block, ByteSize, ContentError, CopyWhat, CoreKey, Document, Inline, Text, TextArg, VIEWER_COPIED,
    VIEWER_FAILED_PERMISSION, VIEWER_KIND_MARKDOWN, VIEWER_NOTE_CUT, VIEWER_NOTE_REMOTE_IMAGES, VIEWER_NOTE_TOO_LARGE,
    ViewerBody, ViewerId, ViewerMode, ViewerRequest, ViewerView, core_text,
};
use commander_engine::Served;
use commander_testing::{FakeContent, FakeDesktop, Gate, MemoryZoneFiles, Node};

use crate::support::{Setup, assert_no_event_before_the_barrier, engine_with_desktop, root};
use crate::viewer::helpers::*;

const FILES: &[Node<'_>] = &[
    Node::File("home/a.txt", 5),
    Node::File("home/link.md", 5),
    Node::File("home/readme.md", 5),
    Node::Folder("home/docs"),
];
const MIB: u64 = 1024 * 1024;
const LIMIT: u64 = 8 * MIB;
const WITH_DOCUMENT: [ViewerMode; 4] = [ViewerMode::Markdown, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info];
const TEXT: &str = "# Hello\n\n![a picture](pics/a%20b.png) and [more](#hello)\n";

fn in_home(name: &str) -> PathBuf {
    root().join("home").join(name)
}

/// `home/readme.md` holds `text` over `content`, with one picture beside it; what is copied goes to the clipboard given.
fn listed_with(content: FakeContent, text: &[u8]) -> (Setup, Arc<FakeDesktop>) {
    let desktop = Arc::new(FakeDesktop::new());
    let given = Arc::clone(&desktop);
    let setup = listed_by(content, |content| engine_with_desktop(FILES, content, given));
    setup.content.put(&in_home("readme.md"), text);
    setup.content.put(&in_home("pics/a b.png"), &png(3, 4));
    (setup, desktop)
}

fn opened_as_document(text: &str) -> (Setup, ViewerView) {
    let (setup, _) = listed_with(FakeContent::new(), text.as_bytes());
    open_file(&setup, "readme.md");
    let view = first_shown(&setup);
    (setup, view)
}

fn document_of(view: &ViewerView) -> &Document {
    let ViewerBody::Markdown { document, .. } = &view.body else { unreachable!("no document: {view:?}") };
    document
}

fn words(inlines: &[Inline]) -> String {
    let word = |inline: &Inline| match inline {
        Inline::Text { text } => text.clone(),
        _ => String::new(),
    };
    inlines.iter().map(word).collect()
}

/// The words of the first block.
fn first_words(view: &ViewerView) -> String {
    match document_of(view).blocks.first() {
        Some(Block::Heading { inlines, .. } | Block::Paragraph { inlines }) => words(inlines),
        other => unreachable!("no words: {other:?}"),
    }
}

/// The addresses of the images of the paragraphs.
fn pictures(view: &ViewerView) -> Vec<Option<String>> {
    let paragraphs = document_of(view).blocks.iter().filter_map(|block| match block {
        Block::Paragraph { inlines } => Some(inlines),
        _ => None,
    });
    let address = |inline: &Inline| match inline {
        Inline::Image { address, .. } => Some(address.clone()),
        _ => None,
    };
    paragraphs.flatten().filter_map(address).collect()
}

fn picture(view: &ViewerView) -> String {
    pictures(view).into_iter().next().flatten().expect("a picture with an address")
}

/// The address of the file `inside` by the token of `address`.
fn beside(address: &str, inside: &str) -> String {
    let (before, _) = address.split_once("/f/").unwrap();
    format!("{before}/f/{inside}")
}

fn turned_to(setup: &Setup, viewer: ViewerId, mode: ViewerMode) -> ViewerView {
    set_mode(setup, viewer, mode).unwrap();
    std::iter::repeat_with(|| first_shown(setup)).find(|view| view.mode == mode).unwrap()
}

fn read_in(setup: &Setup, viewer: ViewerId, encoding: &str) {
    setup.engine.viewer(ViewerRequest::SetEncoding { viewer, encoding: Some(encoding.to_owned()) }).unwrap();
}

/// The next view that says something, once `what` of the document shown was asked for.
fn said_of(setup: &Setup, view: &ViewerView, what: CopyWhat) -> Text {
    let ViewerBody::Markdown { read, .. } = view.body else { unreachable!("no document: {view:?}") };
    setup.engine.viewer(ViewerRequest::Copy { viewer: view.viewer, what, read }).unwrap();
    std::iter::repeat_with(|| next_viewer(setup).unwrap()).find_map(|view| view.said).unwrap()
}

fn remote_images(count: u64) -> Text {
    core_text(VIEWER_NOTE_REMOTE_IMAGES).with("count", TextArg::Count(count))
}

fn notes(keys: &[CoreKey]) -> Vec<Text> {
    keys.iter().map(|key| core_text(*key)).collect()
}

/// A document whose whole read stops at the gate after its first MiB.
fn held_document() -> (Setup, Arc<Gate>) {
    let (content, gate) = FakeContent::new().held_after_a_block();
    let text = format!("# Hello\n\n```\n{}\n```\n", "x".repeat(1_200_000));
    let (setup, _) = listed_with(content, text.as_bytes());
    open_file(&setup, "readme.md");
    assert!(gate.wait_until_reached());
    (setup, gate)
}

mod negative {
    use super::*;

    #[test]
    fn a_file_above_8_mib_is_shown_as_text_and_says_so() {
        let (setup, view) = opened_as_document(&"a line\n".repeat(1_200_000));

        assert_eq!((view.mode, view.modes.as_slice()), (ViewerMode::Text, &WITH_DOCUMENT[1..]));
        let limit = TextArg::Size(ByteSize::new(LIMIT));
        assert_eq!(view.notes, [core_text(VIEWER_NOTE_TOO_LARGE).with("limit", limit)]);
        assert!(setup.content.reads().iter().all(|read| read.len < LIMIT), "none of it is read whole");
    }

    #[test]
    fn the_channel_serves_a_markdown_session_no_page_and_no_style() {
        let (setup, view) = opened_as_document(TEXT);
        let address = picture(&view);
        setup.content.put(&in_home("x.html"), b"<!doctype html><p>a</p>");
        setup.content.put(&in_home("x.css"), b"p { color: red }");
        setup.content.put(&in_home("x.js"), b"alert(1)");
        setup.content.put(&in_home("x.pdf"), b"%PDF-1.7");

        for inside in ["readme.md", "x.html", "x.css", "x.js", "x.pdf", "docs", "", "nothing.png"] {
            assert_eq!(served(&setup, &beside(&address, inside)), Served::NotFound, "{inside}");
        }
        assert_eq!(served(&setup, &address.replace("/f/", "/p/")), Served::NotFound);
    }

    #[test]
    fn an_image_through_a_link_that_leads_out_is_not_served() {
        let (setup, view) = opened_as_document("![a](out.png) ![b](way/secret.png)");
        setup.content.put(&root().join("Applications/secret.png"), &png(3, 4));
        setup.content.link(&in_home("out.png"), &root().join("Applications/secret.png"));
        setup.content.link(&in_home("way"), &root().join("Applications"));

        let addresses = pictures(&view);

        assert_eq!(addresses.len(), 2);
        for address in addresses {
            assert_eq!(served(&setup, &address.unwrap()), Served::NotFound);
        }
    }

    #[test]
    fn a_path_that_leads_up_is_not_served() {
        let (setup, view) = opened_as_document(TEXT);
        setup.content.put(&root().join("secret.png"), &png(3, 4));
        let address = picture(&view);

        for inside in ["../secret.png", "%2e%2e/secret.png", "pics/../../secret.png", "%2Fdisk%2Fsecret.png"] {
            assert_eq!(served(&setup, &beside(&address, inside)), Served::NotFound, "{inside}");
        }
    }

    #[test]
    fn a_file_beside_that_is_no_picture_is_not_served() {
        let (setup, view) = opened_as_document("![a](secret.png) ![b](page.svg)");
        setup.content.put(&in_home("secret.png"), b"a secret");
        setup.content.put(&in_home("page.svg"), b"<!doctype html><p>a</p>");

        for address in pictures(&view) {
            assert_eq!(served(&setup, &address.unwrap()), Served::NotFound);
        }
    }

    #[test]
    fn a_cut_document_says_so() {
        let (_setup, view) = opened_as_document(&"a\n\n".repeat(20_001));

        assert!(document_of(&view).cut);
        assert_eq!((view.mode, view.notes), (ViewerMode::Markdown, notes(&[VIEWER_NOTE_CUT])));
    }

    #[test]
    fn images_on_the_web_are_counted_and_have_no_address() {
        let (_setup, view) = opened_as_document("![a](https://a.test/x.png) ![b](http://a.test/y.png) ![c](../z.png)");

        assert_eq!(pictures(&view), [None, None, None]);
        assert_eq!(view.notes, [remote_images(2)]);
    }

    #[test]
    fn the_notes_of_a_document_go_with_its_mode() {
        let (setup, view) = opened_as_document("![a](https://a.test/x.png)");

        let text = turned_to(&setup, view.viewer, ViewerMode::Text);
        let back = turned_to(&setup, view.viewer, ViewerMode::Markdown);

        assert_eq!(text.notes, []);
        assert_eq!((back.notes, back.body), (vec![remote_images(1)], view.body));
    }

    #[test]
    fn a_close_while_it_is_read_ends_it() {
        let (setup, gate) = held_document();

        close(&setup).unwrap();

        while next_viewer(&setup).is_some() {}
        gate.open();
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn another_mode_drops_the_document_under_way() {
        let (setup, gate) = held_document();
        let viewer = shown(&setup).unwrap().viewer;

        set_mode(&setup, viewer, ViewerMode::Info).unwrap();
        gate.open();

        assert_eq!(first_shown(&setup).mode, ViewerMode::Info);
        assert_no_event_before_the_barrier(&setup);
        // It is read when it is asked for, and never left at its opening.
        assert_eq!(first_words(&turned_to(&setup, viewer, ViewerMode::Markdown)), "Hello");
    }

    #[test]
    fn a_reload_while_it_is_read_reads_it_again() {
        let (setup, gate) = held_document();
        let viewer = shown(&setup).unwrap().viewer;
        setup.content.replace(&in_home("readme.md"), b"# Another");

        reload(&setup, viewer).unwrap();
        gate.open();

        assert_eq!(first_words(&first_shown(&setup)), "Another");
    }

    #[test]
    fn a_file_that_cannot_be_read_is_failed_and_keeps_its_other_modes() {
        let failing = Arc::new(AtomicBool::new(false));
        let fails = Arc::clone(&failing);
        let content = FakeContent::new().before_resolves(move |content| {
            if !fails.swap(true, Ordering::Relaxed) {
                content.fail_reads(&in_home("readme.md"), ContentError::PermissionDenied);
            }
        });
        let (setup, _) = listed_with(content, TEXT.as_bytes());
        open_file(&setup, "readme.md");

        let view = first_shown(&setup);

        assert_eq!((view.mode, view.body), (ViewerMode::Markdown, failed(VIEWER_FAILED_PERMISSION)));
        assert_eq!(view.modes, WITH_DOCUMENT);
        assert!(failing.load(Ordering::Relaxed));
    }

    #[test]
    fn a_file_that_changed_after_its_look_is_looked_at_again() {
        let changed = AtomicBool::new(false);
        let content = FakeContent::new().before_resolves(move |content| {
            if !changed.swap(true, Ordering::Relaxed) {
                content.replace(&in_home("readme.md"), b"# Another");
            }
        });
        let (setup, _) = listed_with(content, TEXT.as_bytes());
        open_file(&setup, "readme.md");

        assert_eq!(first_words(&first_shown(&setup)), "Another");
    }

    #[test]
    fn what_was_given_out_is_not_after_a_reload_or_a_close() {
        let (setup, view) = opened_as_document(TEXT);
        let before = picture(&view);

        reload(&setup, view.viewer).unwrap();
        let again = picture(&first_shown(&setup));

        assert_ne!(before, again);
        assert_eq!(served(&setup, &before), Served::NotFound);
        assert_eq!(served(&setup, &again), found(png(3, 4), "image/png"));
        close(&setup).unwrap();
        assert_eq!(served(&setup, &again), Served::NotFound);
    }

    #[test]
    fn a_part_of_a_document_is_not_the_cores_to_copy() {
        let (setup, desktop) = listed_with(FakeContent::new(), TEXT.as_bytes());
        open_file(&setup, "readme.md");
        let view = first_shown(&setup);

        let ViewerBody::Markdown { read, .. } = view.body else { unreachable!("no document: {view:?}") };
        for what in [CopyWhat::Node { node: 0 }, CopyWhat::Row { row: 0 }] {
            setup.engine.viewer(ViewerRequest::Copy { viewer: view.viewer, what, read }).unwrap();
        }

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(desktop.copied(), [""; 0]);
    }

    #[test]
    fn a_phones_document_has_no_picture() {
        let setup = listed();
        let files = MemoryZoneFiles::new(&[("/disk/readme.md", TEXT.as_bytes())]);
        open_phone(&setup, phone_source(&[Node::File("readme.md", 5)]), files);
        open_file(&setup, "readme.md");

        let view = first_shown(&setup);

        assert_eq!((first_words(&view), pictures(&view)), ("Hello".to_owned(), vec![None]));
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_markdown_file_opens_as_a_document() {
        let (_setup, view) = opened_as_document(TEXT);

        assert_eq!((view.mode, view.modes.as_slice()), (ViewerMode::Markdown, WITH_DOCUMENT.as_slice()));
        assert_eq!((kind_of(&view), first_words(&view)), (Some(core_text(VIEWER_KIND_MARKDOWN)), "Hello".to_owned()));
        assert_eq!((document_of(&view).outline.len(), view.notes.len()), (1, 0));
    }

    #[test]
    fn its_picture_is_served() {
        let (setup, view) = opened_as_document(TEXT);

        let address = picture(&view);

        assert!(address.ends_with("/f/pics/a%20b.png"), "{address}");
        assert_eq!(served(&setup, &address), found(png(3, 4), "image/png"));
        turned_to(&setup, view.viewer, ViewerMode::Text);
        assert_eq!(served(&setup, &address), found(png(3, 4), "image/png"), "it is kept with the document");
    }

    #[test]
    fn a_link_to_a_document_has_the_pictures_beside_its_target() {
        let (setup, _) = listed_with(FakeContent::new(), TEXT.as_bytes());
        setup.content.put(&in_home("docs/inner.md"), b"![a](b.png)");
        setup.content.put(&in_home("docs/b.png"), &png(5, 6));
        setup.content.link(&in_home("link.md"), Path::new("docs/inner.md"));
        open_file(&setup, "link.md");

        let view = first_shown(&setup);

        assert_eq!(served(&setup, &picture(&view)), found(png(5, 6), "image/png"));
    }

    #[test]
    fn the_document_is_not_read_again_after_another_mode() {
        let (setup, view) = opened_as_document(TEXT);
        turned_to(&setup, view.viewer, ViewerMode::Info);
        let before = setup.content.reads().len();

        let back = turned_to(&setup, view.viewer, ViewerMode::Markdown);

        assert_eq!((back.body, setup.content.reads().len()), (view.body, before));
    }

    #[test]
    fn another_encoding_reads_it_again() {
        let (setup, _) = listed_with(FakeContent::new(), b"# r\xe9sum\xe9\n\n![a](pics/a%20b.png)");
        open_file(&setup, "readme.md");
        let view = first_shown(&setup);

        read_in(&setup, view.viewer, "windows-1251");
        let again = first_shown(&setup);

        assert_eq!((first_words(&view), first_words(&again)), ("r\u{e9}sum\u{e9}".into(), "r\u{439}sum\u{439}".into()));
        assert_eq!(served(&setup, &picture(&view)), Served::NotFound);
        assert_eq!(served(&setup, &picture(&again)), found(png(3, 4), "image/png"));
    }

    #[test]
    fn an_encoding_chosen_in_the_text_holds_for_the_document() {
        let (setup, _) = listed_with(FakeContent::new(), b"# r\xe9sum\xe9");
        open_file(&setup, "readme.md");
        let viewer = first_shown(&setup).viewer;
        turned_to(&setup, viewer, ViewerMode::Text);

        read_in(&setup, viewer, "windows-1251");

        assert_eq!(first_words(&turned_to(&setup, viewer, ViewerMode::Markdown)), "r\u{439}sum\u{439}");
    }

    #[test]
    fn all_of_it_is_copied_as_its_text() {
        let (setup, desktop) = listed_with(FakeContent::new(), TEXT.as_bytes());
        open_file(&setup, "readme.md");
        let view = first_shown(&setup);

        assert_eq!(said_of(&setup, &view, CopyWhat::All), core_text(VIEWER_COPIED));
        assert_eq!(desktop.copied(), [TEXT]);
    }
}
