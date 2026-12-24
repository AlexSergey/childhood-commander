use std::time::Duration;

use commander_content::FileKind;
use commander_core::{ContentSource, Location, PanelId, VIEWER_FAILED_UNREADABLE, ViewerRequest, ViewerView};
use commander_testing::{FakeContent, Node};

use super::super::session::{Work, begin};
use super::super::text::TextShown;
use super::super::worker::{fail, reason_of, taken};
use super::*;
use crate::testing::{Setup, engine_over_content, home};

/// A session on `home/readme.md` that waits for its document, with no worker: the test does its work.
fn waiting() -> (Setup, Start) {
    waiting_for(ViewerMode::Markdown)
}

/// `waiting` on `home/readme.md`, or for `Html` on `home/page.html`.
fn waiting_for(mode: ViewerMode) -> (Setup, Start) {
    let content = FakeContent::new();
    let (path, kind, bytes) = match mode {
        ViewerMode::Html => (home().join("page.html"), FileKind::Html, &b"<script></script><p>secret"[..]),
        _ => (home().join("readme.md"), FileKind::Markdown, &b"# Hello"[..]),
    };
    content.put(&path, bytes);
    let stamp = content.facts(&path).unwrap().stamp;
    let setup = engine_over_content(&[Node::Folder("home")], Arc::new(content));
    let mut state = setup.engine.inner().state.lock_lenient();
    let zone = state.panels.get(PanelId::Left).location().zone;
    let at = Location { zone, path };
    let (mut session, start) = begin(&mut state, PanelId::Left, at, "a file".to_owned()).unwrap();
    session.found(stamp);
    session.file.kind = Some(kind);
    session.file.text = Some(TextShown::chosen(TextEncoding::UTF_8));
    session.view.modes = vec![mode, ViewerMode::Text, ViewerMode::Info];
    session.view.mode = mode;
    state.viewers.show(session);
    drop(state);
    (setup, start)
}

/// The worker's one read of the document or the page, parsed by `parse`; a failure is told as the worker tells it.
fn read_by(setup: &Setup, start: &Start, parse: impl Fn(ViewerMode, &str, &Place<'_>) -> Result<Made, NotShown>) {
    let inner = setup.engine.inner();
    let taken = taken(inner, start, &Work::Show).unwrap();
    let bytes = taken.bytes(inner, &taken.file, &taken.work).unwrap();
    if let Err(unread) = show_by((inner, start, &taken), &bytes, parse) {
        fail(inner, start, &unread.taken, reason_of(unread.error));
    }
}

fn shown(setup: &Setup) -> ViewerView {
    setup.engine.snapshot().unwrap().viewer.unwrap()
}

/// Changes the session as a request does.
fn ask(setup: &Setup, start: &Start, change: impl FnOnce(&mut Session)) {
    change(setup.engine.inner().state.lock_lenient().viewers.worked_by(start.started).unwrap());
}

fn read(text: &str) -> (DocumentRead, Token) {
    let token = Token::new();
    (document(text, Path::new("readme.md"), Some(&token)), token)
}

/// The address of each image, in the order of the document.
fn images(read: &DocumentRead) -> Vec<Option<String>> {
    fn of(inlines: &[Inline], found: &mut Vec<Option<String>>) {
        for inline in inlines {
            match inline {
                Inline::Image { address, .. } => found.push(address.clone()),
                Inline::Styled { inlines, .. } | Inline::Link { inlines, .. } => of(inlines, found),
                Inline::Text { .. } | Inline::Code { .. } | Inline::Break | Inline::FootnoteRef { .. } => {}
            }
        }
    }
    let mut found = Vec::new();
    for block in &read.document.blocks {
        if let Block::Paragraph { inlines } = block {
            of(inlines, &mut found);
        }
    }
    found
}

mod negative {
    use super::*;

    #[test]
    fn a_parser_that_panics_is_a_failed_read_and_the_other_modes_stay() {
        for mode in [ViewerMode::Markdown, ViewerMode::Html] {
            let (setup, start) = waiting_for(mode);

            read_by(&setup, &start, |_, _, _| std::panic::resume_unwind(Box::new("the parser was told to panic")));

            let view = shown(&setup);
            let reason = core_text(VIEWER_FAILED_UNREADABLE);
            assert_eq!((view.mode, view.body), (mode, ViewerBody::Failed { reason }));
            assert_eq!(view.modes, [mode, ViewerMode::Text, ViewerMode::Info]);
        }
    }

    #[test]
    fn what_was_parsed_too_late_is_dropped() {
        let changes: [fn(&mut Session); 3] = [
            |session| session.show_mode(ViewerMode::Text),
            |session| assert!(session.set_encoding(Some(TextEncoding::named("windows-1251").unwrap()))),
            |session| drop(session.read_again()),
        ];
        for mode in [ViewerMode::Markdown, ViewerMode::Html] {
            for change in changes {
                let (setup, start) = waiting_for(mode);

                read_by(&setup, &start, |mode, text, place| {
                    ask(&setup, &start, change);
                    make(mode, text, place)
                });

                assert_eq!(shown(&setup).body, ViewerBody::Opening);
                ask(&setup, &start, |session| {
                    assert!(!session.file.paged.is_kept() && !session.has_channel(), "nothing of it is kept");
                });
            }
        }
    }

    #[test]
    fn a_page_made_after_the_viewer_closed_is_dropped() {
        let (setup, start) = waiting_for(ViewerMode::Html);

        read_by(&setup, &start, |mode, text, place| {
            setup.engine.viewer(ViewerRequest::Close).unwrap();
            make(mode, text, place)
        });

        assert_eq!(setup.engine.snapshot().unwrap().viewer, None);
    }

    #[test]
    fn no_lock_and_no_reader_is_held_while_a_page_is_made() {
        let (setup, start) = waiting_for(ViewerMode::Html);
        let inner = setup.engine.inner();
        let zone = taken(inner, &start, &Work::Show).unwrap().zone;

        read_by(&setup, &start, |mode, text, place| {
            // The panel may still read its folder, and leaves; a reader of this very thread never would.
            let limit = Duration::from_secs(10);
            assert!(inner.readers.wait(std::slice::from_ref(&zone), limit, &CancelToken::new()), "no reader");
            ask(&setup, &start, |_| {});
            make(mode, text, place)
        });

        assert!(matches!(shown(&setup).body, ViewerBody::Html { .. }));
    }

    #[test]
    fn a_failure_drops_the_page_with_its_channel() {
        let (setup, start) = waiting_for(ViewerMode::Html);
        read_by(&setup, &start, make);

        ask(&setup, &start, Session::give_nothing);

        ask(&setup, &start, |session| {
            assert!(!session.file.paged.is_kept() && !session.has_channel());
            assert_eq!(session.at_hand(), None);
        });
    }

    #[test]
    fn nothing_prints_a_page_its_address_or_its_token() {
        let (setup, start) = waiting_for(ViewerMode::Html);
        read_by(&setup, &start, make);
        let ViewerBody::Html { address } = shown(&setup).body else { unreachable!("no page") };
        let token = address.split('/').nth(3).unwrap();
        let served = format!("{:?}", setup.engine.serve(&address.replace("view://localhost", "")));

        let mut session = String::new();
        ask(&setup, &start, |now| session = format!("{now:?}"));
        let printed = served + &session;

        assert!(!printed.contains("secret") && !printed.contains(token) && !printed.contains("view://"), "{printed}");
    }

    #[test]
    fn an_image_on_the_web_is_counted_and_has_no_address() {
        let (read, _) = read(
            "![a](https://a.test/x.png) [![b](http://a.test/y.png)](z.md) ![c][one]\n\n\
             ![c][one]\n\n[one]: https://a.test/z.png",
        );

        assert_eq!((images(&read), read.remote_images), (vec![None, None, None, None], 4));
    }

    #[test]
    fn an_image_outside_the_folder_has_no_address_and_is_not_counted() {
        for address in [
            "../x.png",
            "/x.png",
            "file:///x.png",
            "data:image/png;base64,AA==",
            "data:image/svg+xml,%3Csvg/%3E",
            "javascript:x",
            "#x",
            "",
        ] {
            let (read, _) = read(&format!("![a]({address})"));

            assert_eq!((images(&read), read.remote_images), (vec![None], 0), "{address}");
        }
    }

    #[test]
    fn nothing_given_out_leaves_an_image_without_an_address() {
        let read = document("![a](x.png)", Path::new("readme.md"), None);

        assert_eq!(images(&read), [None]);
    }

    #[test]
    fn the_view_holds_no_address_of_a_link() {
        let (read, token) = read(
            "[a](https://secret.test/) [b](secret.md#c) <https://a.test> ![d](https://secret.test/x.png) \
             ![e](/secret.png)",
        );
        let paged = Paged { kept: Some(Kept::Document(Arc::new(read))), base: Base::default() };
        let body = paged.body(1).unwrap();

        let view = serde_json::to_string(&body).unwrap();

        assert!(!view.contains("secret"), "{view}");
        assert_eq!(paged.document().unwrap().links.len(), 3);
        for printed in [format!("{paged:?}"), format!("{body:?}")] {
            assert!(!printed.contains("secret") && !printed.contains(token.as_str()), "{printed}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_document_is_shown_once_it_is_parsed() {
        let (setup, start) = waiting();

        read_by(&setup, &start, make);

        assert!(matches!(shown(&setup).body, ViewerBody::Markdown { .. }));
        ask(&setup, &start, |session| assert!(session.has_channel()));
    }

    #[test]
    fn a_look_that_gives_nothing_out_leaves_what_is_kept() {
        for mode in [ViewerMode::Markdown, ViewerMode::Html] {
            let (setup, start) = waiting_for(mode);
            read_by(&setup, &start, make);
            let before = shown(&setup).body;

            ask(&setup, &start, |session| {
                session.show_mode(ViewerMode::Info);
                session.give_out(None);
                session.show_mode(mode);
            });

            assert_eq!(shown(&setup).body, before);
        }
    }

    #[test]
    fn a_link_of_the_web_is_an_address_of_the_channel_of_its_page() {
        let token = Token::new();
        let place = Place { page: Path::new("page.html"), token: &token, has_folder: false };

        let made = make(ViewerMode::Html, "<a href='https://ok.example/'>a</a>", &place);

        let Ok(Made::Page(page)) = made else { unreachable!("no page") };
        let link = format!("href=\"view://localhost/{}/l/0\"", token.as_str());
        assert!(page.html.contains(&link), "{}", page.html);
    }

    #[test]
    fn an_image_of_the_folder_is_an_address_of_the_channel() {
        for (written, asked) in [
            ("x.png", "x.png"),
            ("pics/a%20b.png", "pics/a%20b.png"),
            ("<a b.png>", "a%20b.png"),
            ("a%23b.png", "a%23b.png"),
            ("a%3Fb.png", "a%3Fb.png"),
            ("a%25b.png", "a%25b.png"),
            ("r\u{e9}sum\u{e9}.png", "r%C3%A9sum%C3%A9.png"),
        ] {
            let (read, token) = read(&format!("**![a]({written})**"));

            let address = format!("view://localhost/{}/f/{asked}", token.as_str());
            assert_eq!((images(&read), read.remote_images), (vec![Some(address)], 0), "{written}");
        }
    }

    #[test]
    fn an_image_in_every_place_of_a_document_has_its_address() {
        let image = "![a](x.png)";
        let text = format!(
            "# {image}\n\n> {image}\n\n- {image}\n\n| {image} |\n|---|\n| {image} |\n\n[^1]\n\n[^1]: {image}\n\n\
             <details><summary>s</summary>\n\n{image}\n\n</details>\n"
        );

        let (read, token) = read(&text);

        let json = serde_json::to_string(&*read.document).unwrap();
        assert_eq!(json.matches(token.as_str()).count(), 7, "{json}");
    }

    #[test]
    fn a_link_into_the_document_has_its_anchor() {
        let (read, _) = read("[a](#the-end) [b](other.md#x) [c](#%C3%A9t%C3%A9)");

        let Some(Block::Paragraph { inlines }) = read.document.blocks.first() else { unreachable!("no paragraph") };
        let here = inlines.iter().filter_map(|inline| match inline {
            Inline::Link { here, .. } => Some(here.as_deref()),
            _ => None,
        });
        assert_eq!(here.collect::<Vec<_>>(), [Some("the-end"), None, Some("\u{e9}t\u{e9}")]);
    }

    #[test]
    fn a_link_finds_its_heading_in_either_form_of_its_letters() {
        for (heading, link) in [("e\u{301}te\u{301}", "\u{e9}t\u{e9}"), ("\u{e9}t\u{e9}", "e%CC%81te%CC%81")] {
            let (read, _) = read(&format!("# {heading}\n\n[a](#{link})"));

            let [Block::Heading { anchor, .. }, Block::Paragraph { inlines }] = &read.document.blocks[..] else {
                unreachable!("no heading with a paragraph")
            };
            let [Inline::Link { here, .. }] = &inlines[..] else { unreachable!("no link") };
            assert_eq!(here.as_ref(), Some(anchor));
        }
    }
}
