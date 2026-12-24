use std::path::{Path, PathBuf};

use commander_html::{SafePage, make_safe};

const LINKS_AT: &str = "view://localhost/00000000000000000000000000000000/l/";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/viewer").join(name)
}

/// The page of `<name>.html`, which is as its golden.
fn golden(name: &str) -> SafePage {
    let file = format!("{name}.html");
    let safe = make_safe(&std::fs::read_to_string(fixture(&file)).unwrap(), Path::new(&file), LINKS_AT).unwrap();
    let golden = fixture(&format!("{name}.safe.html"));
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&golden, &safe.html).unwrap();
    }
    assert_eq!(safe.html, std::fs::read_to_string(&golden).unwrap());
    safe
}

mod negative {
    use super::*;

    #[test]
    fn the_hostile_page_keeps_nothing_of_its_list() {
        let safe = golden("hostile");

        let links = ["l01", "l02", "w01", "w02", "w03"].map(|number| format!("http://outside.test/{number}"));
        assert_eq!(safe.links, links);
        // What is left of a script is text, or the title of the two that hide one there.
        for tag in safe.html.split('<').filter_map(|piece| piece.split_once('>')).map(|(tag, _)| tag) {
            let (before, title) = tag.split_once(" title=\"").unwrap_or((tag, "\""));
            let after = title.split_once('"').unwrap().1;
            assert!(!before.contains("postMessage") && !after.contains("postMessage"), "{tag}");
        }
        let mut asked: Vec<&str> = safe.html.split("outside.test/").skip(1).filter_map(|rest| rest.get(..3)).collect();
        asked.sort_unstable();
        assert_eq!(asked, ["c01", "c02", "c03", "c04", "c05", "c06"]);
    }

    #[test]
    fn no_other_file_becomes_a_part_of_the_page() {
        let safe = golden("hostile");

        assert!(fixture("hostile.svg").is_file());
        assert!(!safe.html.contains("hostile.svg"));
        assert!(safe.html.contains("<use id=\"s40\"/>"));
    }

    #[test]
    fn no_link_leaves_its_frame_or_downloads() {
        let safe = golden("hostile");

        assert!(safe.html.contains(&format!("<a id=\"w02\" href=\"{LINKS_AT}3\">")));
        assert!(!safe.html.contains(" target=") && !safe.html.contains(" download"));
    }

    #[test]
    fn a_refresh_is_dropped() {
        let safe = golden("hostile-refresh");

        assert!(!safe.html.contains("outside.test"));
        assert_eq!(safe.html.matches("<meta").count(), 1);
    }

    #[test]
    fn a_base_is_dropped() {
        let safe = golden("hostile-base");

        assert!(!safe.html.contains("<base"));
        assert!(safe.html.contains("<img src=\"b01\">"));
        assert!(safe.html.contains("href=\"b02\""));
    }

    #[test]
    fn the_counts_name_what_was_left_out() {
        let safe = golden("hostile");

        assert_eq!((safe.scripts, safe.remote_images, safe.remote_styles, safe.frames, safe.media), (24, 16, 1, 9, 4));
    }
}

mod positive {
    use super::*;

    #[test]
    fn an_ordinary_page_keeps_its_look() {
        let safe = golden("page");

        assert_eq!(safe.links, ["https://example.com/?a=1&b=2"]);
        assert!(safe.html.contains(&format!("<a href=\"{LINKS_AT}0\">the web</a>")));
        assert_eq!((safe.scripts, safe.remote_images, safe.remote_styles, safe.frames, safe.media), (0, 0, 0, 0, 0));
    }
}
