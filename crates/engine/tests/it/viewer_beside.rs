//! What a document or a page names beside it, through the channel: a file that is not on this Mac is never fetched for
//! it, in the full viewer or in the quick view, and a drawing of which a browser would make too much is given nowhere.

use std::path::PathBuf;

use commander_core::{
    Block, Event, Inline, PanelId, Text, TextArg, VIEWER_NOTE_NOT_XML, VIEWER_NOTE_TOO_DEEP, ViewerBody, ViewerMode,
    ViewerRequest, ViewerView, core_text,
};
use commander_engine::Served;
use commander_testing::{FakeContent, Node};

use crate::support::{Setup, engine_with_content, next_event, root};
use crate::viewer::helpers::*;

const FILES: &[Node<'_>] = &[
    Node::File("home/a.txt", 5),
    Node::File("home/drawing.svg", 5),
    Node::File("home/page.html", 5),
    Node::File("home/photo.png", 5),
    Node::File("home/readme.md", 5),
    Node::Folder("home/far"),
];
const DOCUMENT: &str = "![a](photo.png)\n";
const PAGE: &str = "<link rel=stylesheet href=x.css><img src=photo.png><img src=far/photo.png>";

/// How a file is shown.
#[derive(Clone, Copy, Debug)]
enum View {
    Full,
    Quick,
}

const VIEWS: [View; 2] = [View::Full, View::Quick];

fn in_home(name: &str) -> PathBuf {
    root().join("home").join(name)
}

/// A document and a page with a style, two pictures and a drawing beside them.
fn listed() -> Setup {
    let setup = listed_by(FakeContent::new(), |content| engine_with_content(FILES, content));
    let content = &setup.content;
    content.put(&in_home("readme.md"), DOCUMENT.as_bytes());
    content.put(&in_home("page.html"), PAGE.as_bytes());
    content.put(&in_home("x.css"), b"h1 { color: teal }");
    content.folder(&in_home("far"));
    for picture in ["photo.png", "far/photo.png"] {
        content.put(&in_home(picture), &png(3, 4));
    }
    setup
}

/// The file `name`, shown in `view`.
fn shown_in(setup: &Setup, view: View, name: &str) -> ViewerView {
    cursor_on(setup, PanelId::Left, name);
    let request = match view {
        View::Full => ViewerRequest::Open { panel: PanelId::Left },
        View::Quick => ViewerRequest::ToggleQuickView,
    };
    setup.engine.viewer(request).unwrap();
    loop {
        let told = match (view, next_event(&setup.events, |_| true)) {
            (View::Full, Event::ViewerChanged { viewer }) => viewer,
            (View::Quick, Event::QuickViewChanged { quick_view }) => quick_view,
            _ => None,
        };
        if let Some(told) = told.filter(|told| told.body != ViewerBody::Opening) {
            return told;
        }
    }
}

/// The address of the page, of the picture or of the first image of the document shown.
fn address_in(view: &ViewerView) -> String {
    match &view.body {
        ViewerBody::Html { address } | ViewerBody::Image { address, .. } => address.clone(),
        ViewerBody::Markdown { document, .. } => match document.blocks.first() {
            Some(Block::Paragraph { inlines }) => match inlines.first() {
                Some(Inline::Image { address: Some(address), .. }) => address.clone(),
                other => unreachable!("no image: {other:?}"),
            },
            other => unreachable!("no paragraph: {other:?}"),
        },
        other => unreachable!("nothing with an address: {other:?}"),
    }
}

/// What the channel gives for the file `inside` beside the one `view` shows.
fn beside(setup: &Setup, view: &ViewerView, inside: &str) -> Served {
    let address = address_in(view);
    let (before, _) = address.split_once("/f/").unwrap();
    served(setup, &format!("{before}/f/{inside}"))
}

/// Each level is ten copies of the one before, the first of ten circles.
fn drawing_of(levels: usize) -> String {
    let level = |level: usize| {
        let drawn = if level == 0 { "<circle r='1'/>".to_owned() } else { format!("<use href='#l{}'/>", level - 1) };
        format!("<g id='l{level}'>{}</g>", drawn.repeat(10))
    };
    drawing(&(0..levels).map(level).collect::<String>())
}

fn drawing(inside: &str) -> String {
    format!("<svg xmlns='http://www.w3.org/2000/svg'>{inside}</svg>")
}

/// Drawings of which a browser would make too much, or nobody knows how much, and what is said of each.
fn not_drawn() -> [(String, Text); 4] {
    let entity = "<!DOCTYPE svg [<!ENTITY a \"<g id='b'/>\">]><svg xmlns='http://www.w3.org/2000/svg'>&a;</svg>";
    let too_deep = || core_text(VIEWER_NOTE_TOO_DEEP);
    [
        (drawing_of(6), too_deep()),
        (drawing("<g id='a'><use href='#b'/></g><g id='b'><use href='#a'/></g>"), too_deep()),
        (entity.to_owned(), too_deep()),
        (drawing("\n<g>"), core_text(VIEWER_NOTE_NOT_XML).with("line", TextArg::Count(2))),
    ]
}

mod negative {
    use super::*;

    #[test]
    fn a_drawing_of_which_a_browser_would_make_too_much_opens_as_its_text() {
        for view in VIEWS {
            for (text, note) in not_drawn() {
                let setup = listed();
                setup.content.put(&in_home("drawing.svg"), text.as_bytes());

                let shown = shown_in(&setup, view, "drawing.svg");

                assert!(matches!(shown.body, ViewerBody::Text(_)), "{view:?} {text}: {:?}", shown.body);
                assert_eq!(shown.modes, [ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info], "{view:?} {text}");
                assert_eq!(shown.notes, [note], "{view:?} {text}");
            }
        }
    }

    #[test]
    fn a_drawing_that_became_too_much_is_not_given_any_more() {
        let setup = listed();
        setup.content.put(&in_home("drawing.svg"), drawing_of(2).as_bytes());
        let shown = shown_in(&setup, View::Full, "drawing.svg");
        let address = address_in(&shown);
        assert!(matches!(served(&setup, &address), Served::Found { .. }));

        setup.content.replace(&in_home("drawing.svg"), drawing_of(6).as_bytes());

        assert_eq!(served(&setup, &address), Served::NotFound);
        reload(&setup, shown.viewer).unwrap();
        let mut views = std::iter::repeat_with(|| first_shown(&setup));
        let shown = views.find(|view| view.mode == ViewerMode::Text).unwrap();
        assert_eq!(shown.notes, [core_text(VIEWER_NOTE_TOO_DEEP)]);

        // Another encoding of its text changes nothing of that; a drawing that may be drawn is one again.
        let encoding = Some("windows-1251".to_owned());
        setup.engine.viewer(ViewerRequest::SetEncoding { viewer: shown.viewer, encoding }).unwrap();
        let shown = views.next().unwrap();
        assert_eq!((shown.mode, shown.notes), (ViewerMode::Text, vec![core_text(VIEWER_NOTE_TOO_DEEP)]));
        setup.content.replace(&in_home("drawing.svg"), drawing_of(2).as_bytes());
        reload(&setup, shown.viewer).unwrap();
        let shown = views.find(|view| view.modes.contains(&ViewerMode::Image)).unwrap();
        assert!(shown.notes.is_empty(), "{:?}", shown.notes);
    }

    #[test]
    fn a_drawing_of_which_a_browser_would_make_too_much_is_not_given_beside_a_document_or_a_page() {
        for view in VIEWS {
            for name in ["readme.md", "page.html"] {
                let setup = listed();
                let shown = shown_in(&setup, view, name);
                for (text, _) in not_drawn() {
                    // Its bytes say what it is, whatever its name does.
                    for inside in ["drawing.svg", "photo.png"] {
                        setup.content.put(&in_home(inside), text.as_bytes());
                        assert_eq!(beside(&setup, &shown, inside), Served::NotFound, "{view:?} {name} {inside} {text}");
                    }
                }
            }
        }
    }

    #[test]
    fn what_a_document_or_a_page_names_is_not_fetched_from_the_cloud() {
        for view in VIEWS {
            for (name, neighbours) in
                [("readme.md", ["photo.png", "far/photo.png"].as_slice()), ("page.html", &["photo.png", "x.css"])]
            {
                let setup = listed();
                for inside in neighbours {
                    setup.content.with_facts(&in_home(inside), |facts| facts.in_the_cloud = true);
                }
                let shown = shown_in(&setup, view, name);

                for inside in neighbours {
                    let before = setup.content.reads_here().len();
                    assert_eq!(beside(&setup, &shown, inside), Served::NotFound, "{view:?} {name} {inside}");
                    assert_eq!(setup.content.reads_here().len(), before, "{view:?} {name} {inside} was read");
                }
            }
        }
    }

    #[test]
    fn a_picture_that_left_for_the_cloud_is_not_fetched_for_the_quick_view_and_is_once_it_is_opened() {
        let setup = listed();
        let quick = shown_in(&setup, View::Quick, "photo.png");
        setup.content.with_facts(&in_home("photo.png"), |facts| facts.in_the_cloud = true);

        assert_eq!(served(&setup, &address_in(&quick)), Served::NotFound);

        let full = shown_in(&setup, View::Full, "photo.png");
        assert_eq!(served(&setup, &address_in(&full)), found(png(3, 4), "image/png"));
    }

    #[test]
    fn a_folder_in_the_cloud_is_not_listed_for_what_is_in_it() {
        for view in VIEWS {
            for name in ["readme.md", "page.html"] {
                let setup = listed();
                setup.content.with_facts(&in_home("far"), |facts| facts.in_the_cloud = true);
                let shown = shown_in(&setup, view, name);
                let before = setup.content.reads_here().len();

                assert_eq!(beside(&setup, &shown, "far/photo.png"), Served::NotFound, "{view:?} {name}");
                assert_eq!(setup.content.reads_here().len(), before, "{view:?} {name}");
            }
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_drawing_with_some_copies_is_given_wherever_it_stands() {
        for view in VIEWS {
            let text = drawing_of(4);
            for name in ["drawing.svg", "readme.md", "page.html"] {
                let setup = listed();
                setup.content.put(&in_home("drawing.svg"), text.as_bytes());
                let shown = shown_in(&setup, view, name);
                let given = beside(&setup, &shown, "drawing.svg");
                assert_eq!(given, found(text.clone().into_bytes(), "image/svg+xml"), "{view:?} {name}");
            }
        }
    }

    #[test]
    fn what_is_on_this_mac_is_given_beside_a_document_and_a_page() {
        for view in VIEWS {
            for name in ["readme.md", "page.html"] {
                let setup = listed();
                let shown = shown_in(&setup, view, name);

                for inside in ["photo.png", "far/photo.png"] {
                    let given = beside(&setup, &shown, inside);
                    assert_eq!(given, found(png(3, 4), "image/png"), "{view:?} {name} {inside}");
                }
            }
        }
    }

    #[test]
    fn a_picture_in_the_cloud_that_the_user_opens_is_shown() {
        for name in ["photo.png", "readme.md", "page.html"] {
            let setup = listed();
            setup.content.with_facts(&in_home(name), |facts| facts.in_the_cloud = true);

            let shown = shown_in(&setup, View::Full, name);

            let address = address_in(&shown);
            assert!(matches!(served(&setup, &address), Served::Found { .. }), "{name}");
        }
    }
}
