//! What macOS makes and says of a file the viewer does not draw: its thumbnail and the app that opens it, in the info,
//! which waits for neither.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    Text, TextArg, Timestamp, VIEWER_FACT_APP, VIEWER_FACT_KIND, VIEWER_FACT_LINK, VIEWER_FACT_MODIFIED,
    VIEWER_FACT_PERMISSIONS, VIEWER_KIND_TEXT, ViewerBody, ViewerView, core_text,
};
use commander_engine::Served;
use commander_testing::{FakeContent, FakeDesktop, FakePreviews, Gate, Node};

use crate::support::{Setup, engine_with_mac, root};
use crate::viewer::helpers::*;

const PDF: &[u8] = b"%PDF-1.7\n";

fn pdf() -> PathBuf {
    root().join("home/a.pdf")
}

/// `home` over `previews`, `a.pdf` a PDF that opens with Preview.
fn listed_over_mac(previews: &Arc<FakePreviews>) -> Setup {
    let desktop = Arc::new(FakeDesktop::new().with_app("Preview"));
    let tree = [TREE, &[Node::File("home/a.pdf", 9)]].concat();
    let setup =
        listed_by(FakeContent::new(), |content| engine_with_mac(&tree, content, Arc::clone(previews) as _, desktop));
    setup.content.put(&pdf(), PDF);
    setup.content.link(&root().join("home/link"), Path::new("a.pdf"));
    setup.content.with_facts(&pdf(), |facts| facts.modified = Some(Timestamp::from_secs(5)));
    setup
}

/// The next view, which has what macOS made of the file; the one before it had the app alone.
fn previewed(setup: &Setup) -> ViewerView {
    settled(setup);
    let with_app = next_viewer(setup).unwrap();
    assert_eq!((&with_app.body, value_of(&with_app, VIEWER_FACT_APP)), (&info(), Some(preview_app())));
    next_viewer(setup).unwrap()
}

/// The PDF opened, its info shown while the thumbnail waits at the gate, which a cancel does not end.
fn opened_and_held() -> (Setup, Arc<Gate>, ViewerView) {
    let (previews, gate) = FakePreviews::of(724, 1_024).deaf().held();
    let setup = listed_over_mac(&Arc::new(previews));
    open_file(&setup, "a.pdf");
    let view = settled(&setup);
    assert!(gate.wait_until_reached());
    (setup, gate, view)
}

fn preview_of(view: &ViewerView) -> &str {
    let ViewerBody::Info { preview: Some(address), .. } = &view.body else { unreachable!("no preview: {view:?}") };
    address
}

fn preview_app() -> Text {
    plain(TextArg::Text("Preview".to_owned()))
}

mod negative {
    use super::*;

    #[test]
    fn the_info_is_shown_before_its_preview() {
        let (setup, gate, view) = opened_and_held();

        assert_eq!((&view.body, value_of(&view, VIEWER_FACT_APP)), (&info(), None));
        assert!(value_of(&view, VIEWER_FACT_MODIFIED).is_some());

        let with_app = next_viewer(&setup).unwrap();
        assert_eq!((&with_app.body, value_of(&with_app, VIEWER_FACT_APP)), (&info(), Some(preview_app())));
        // The engine answers meanwhile: no lock is held over the wait.
        assert_eq!(shown(&setup), Some(with_app));

        gate.open();
        assert!(preview_of(&next_viewer(&setup).unwrap()).ends_with("/p/0"));
    }

    #[test]
    fn a_preview_after_the_close_is_dropped() {
        let (setup, gate, _) = opened_and_held();
        next_viewer(&setup);

        close(&setup).unwrap();

        assert_eq!(next_viewer(&setup), None);
        gate.open();
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_preview_from_before_a_reload_is_dropped() {
        let (setup, gate, view) = opened_and_held();
        next_viewer(&setup);
        reload(&setup, view.viewer).unwrap();
        assert_eq!(next_viewer(&setup).unwrap().facts, []);
        setup.content.put(&pdf(), b"a text now");

        gate.open();

        let mut again = next_viewer(&setup).unwrap();
        while again.body == ViewerBody::Opening {
            // The look told its facts: a view without any would be the late thumbnail's.
            assert_ne!(again.facts, []);
            assert_eq!(value_of(&again, VIEWER_FACT_APP), None);
            again = next_viewer(&setup).unwrap();
        }
        assert_eq!((&again.body, value_of(&again, VIEWER_FACT_APP)), (&info(), None));
        assert_eq!(value_of(&again, VIEWER_FACT_KIND), Some(core_text(VIEWER_KIND_TEXT)));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn the_address_of_a_preview_is_dead_after_the_close() {
        let previews = Arc::new(FakePreviews::of(724, 1_024));
        let setup = listed_over_mac(&previews);
        open_file(&setup, "a.pdf");
        let address = preview_of(&previewed(&setup)).to_owned();

        close(&setup).unwrap();

        assert_eq!(served(&setup, &address), Served::NotFound);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_pdf_has_its_preview_and_its_app() {
        let previews = Arc::new(FakePreviews::of(724, 1_024));
        let setup = listed_over_mac(&previews);
        open_file(&setup, "a.pdf");

        let told = previewed(&setup);

        assert_ne!(preview_of(&told), "");
        let at = |label| told.facts.iter().position(|fact| fact.label == core_text(label)).unwrap();
        assert_eq!(value_of(&told, VIEWER_FACT_APP), Some(preview_app()));
        assert_eq!(at(VIEWER_FACT_APP), at(VIEWER_FACT_MODIFIED) + 1);
        assert_eq!(at(VIEWER_FACT_PERMISSIONS), at(VIEWER_FACT_APP) + 1);
        assert_eq!(previews.thumbnails(), [pdf()]);
    }

    #[test]
    fn the_preview_is_served_by_the_channel() {
        let previews = Arc::new(FakePreviews::of(724, 1_024));
        let setup = listed_over_mac(&previews);
        open_file(&setup, "a.pdf");

        assert_serves_a_png(&setup, preview_of(&previewed(&setup)));
    }

    #[test]
    fn a_links_target_is_what_is_asked() {
        let previews = Arc::new(FakePreviews::of(724, 1_024));
        let setup = listed_over_mac(&previews);
        open_file(&setup, "link");

        let told = previewed(&setup);

        assert_eq!((previews.thumbnails(), value_of(&told, VIEWER_FACT_LINK)), (vec![pdf()], Some(a_path(&pdf()))));
        assert_ne!(preview_of(&told), "");
    }

    #[test]
    fn a_folder_has_its_app_and_no_preview() {
        let previews = Arc::new(FakePreviews::of(724, 1_024));
        let setup = listed_over_mac(&previews);
        open_file(&setup, "docs");
        assert_eq!(value_of(&settled(&setup), VIEWER_FACT_APP), None);

        let told = next_viewer(&setup).unwrap();

        assert_eq!((value_of(&told, VIEWER_FACT_APP), &told.body), (Some(preview_app()), &info()));
        assert_eq!(previews.thumbnails().len(), 0);
    }
}
