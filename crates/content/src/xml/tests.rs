use commander_core::{CancelToken, TreeKind};
use proptest::prelude::*;
use quick_xml::events::Event;
use quick_xml::reader::Reader;

use super::{Document, reference_end};
use crate::tree::{Growing, NoTree, PARTS_A_LOOK, TREE_DEPTH, TREE_NODES, Tree, fault};

fn read(text: &str) -> Result<Tree, NoTree> {
    Tree::xml(text.to_owned(), &CancelToken::new())
}

/// The line of the fault; 0 for a text that is valid.
fn line_of_fault(text: &str) -> u64 {
    match read(text) {
        Ok(_) => 0,
        Err(NoTree::Invalid { line }) => line,
        Err(other) => unreachable!("{other:?}: {text:?}"),
    }
}

/// The kind, the name and the value of each node in the order of the text.
fn seen(text: &str) -> Vec<(TreeKind, Option<String>, String)> {
    let tree = read(text).unwrap();
    let nodes = (0..tree.nodes()).filter_map(|node| tree.node(node, usize::MAX));
    nodes.map(|node| (node.kind, node.name, node.value)).collect()
}

fn element(name: &str) -> (TreeKind, Option<String>, String) {
    (TreeKind::Element, Some(name.to_owned()), String::new())
}

fn attribute(name: &str, value: &str) -> (TreeKind, Option<String>, String) {
    (TreeKind::Attribute, Some(name.to_owned()), value.to_owned())
}

fn text(value: &str) -> (TreeKind, Option<String>, String) {
    (TreeKind::Text, None, value.to_owned())
}

fn comment(value: &str) -> (TreeKind, Option<String>, String) {
    (TreeKind::Comment, None, value.to_owned())
}

/// `deep` elements, each in the one before it.
fn nested(deep: usize) -> String {
    format!("{}{}", "<a>".repeat(deep), "</a>".repeat(deep))
}

/// An element with `count` attributes.
fn with_attributes(count: u32) -> String {
    let attributes: Vec<String> = (0..count).map(|at| format!(" a{at}=\"\"")).collect();
    format!("<a{}/>", attributes.concat())
}

mod negative {
    use super::*;

    #[test]
    fn an_entity_bomb_expands_nothing() {
        let entities: Vec<String> = (1..10)
            .map(|level| {
                let below = if level == 1 { "lol".to_owned() } else { format!("lol{}", level - 1) };
                format!("<!ENTITY lol{level} \"{}\">", format!("&{below};").repeat(10))
            })
            .collect();
        let bomb = format!(
            "<?xml version=\"1.0\"?>\n<!DOCTYPE lolz [<!ENTITY lol \"lol\">{}]>\n<lolz><q>&lol9;</q></lolz>",
            entities.concat()
        );

        assert_eq!(seen(&bomb), [element("lolz"), element("q"), text("&lol9;")]);
    }

    #[test]
    fn an_external_entity_is_not_read() {
        let outside = "<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><a b=\"&x;\">&x;</a>";

        assert_eq!(seen(outside), [element("a"), attribute("b", "&x;"), text("&x;")]);
    }

    #[test]
    fn an_element_left_open_names_its_line() {
        for (open, line) in
            [("<a>", 1), ("<a>\n<b>\n", 2), ("<a>\r\n<b>\r\n</b>\r\n", 1), ("<r>\n\n<s x=\"1\">text", 3)]
        {
            assert_eq!(line_of_fault(open), line, "{open:?}");
        }
    }

    #[test]
    fn markup_left_open_names_the_line_where_it_begins() {
        for open in ["<a>\n<!-- never\n\n", "<a>\n<![CDATA[\n\n", "<a>\n<b c=\"\n\n"] {
            assert_eq!(line_of_fault(open), 2, "{open:?}");
        }
    }

    #[test]
    fn an_element_without_a_name_is_refused() {
        for (nameless, line) in [("<></>", 1), ("<a>\n<></></a>", 2), ("<a>\n</a>\n</>", 3), ("<a>\n<b/>\n</></a>", 3)]
        {
            assert_eq!(line_of_fault(nameless), line, "{nameless:?}");
        }
    }

    #[test]
    fn a_reference_is_looked_for_no_further_than_the_next_mark() {
        for (after, end) in [("x&amp;", 1), ("x<y;", 1), ("amp;&", 3)] {
            assert_eq!(reference_end(after), Some(end), "{after:?}");
        }
    }

    #[test]
    fn a_cancelled_read_ends_between_two_attributes() {
        let text = "<a b=\"1\" c=\"2\"/>";
        let Ok(Event::Empty(tag)) = Reader::from_str(text).read_event() else { unreachable!("an empty element") };
        let cancel = CancelToken::new();
        cancel.cancel();
        let mut document = Document { text, cancel: &cancel, nodes: Growing::default(), run: None, has_root: false };

        assert_eq!(document.begin(&tag, 0), Err(NoTree::Cancelled));
    }

    #[test]
    fn a_wrong_end_tag_is_refused() {
        for (wrong, line) in [("<a>\n</b>", 2), ("</a>", 1), ("<a></a>\n\n</a>", 3), ("<a>\n</a", 2)] {
            assert_eq!(line_of_fault(wrong), line, "{wrong:?}");
        }
    }

    #[test]
    fn two_roots_are_refused() {
        for two in ["<a/>\n<b/>", "<a></a>\n<a></a>", "<a/>\n<b>"] {
            assert_eq!(line_of_fault(two), 2, "{two:?}");
        }
    }

    #[test]
    fn text_beside_the_root_is_refused() {
        for (beside, line) in
            [("x\n<a/>", 1), ("<a/>\n\n x", 3), ("<a/>\n&amp;", 2), ("<![CDATA[x]]><a/>", 1), ("<!-- c -->\nx<a/>", 2)]
        {
            assert_eq!(line_of_fault(beside), line, "{beside:?}");
        }
    }

    #[test]
    fn a_text_without_an_element_is_refused() {
        for none in ["", "  \n ", "words", "<?xml version=\"1.0\"?>", "<!-- c -->", "<!DOCTYPE a>"] {
            assert!(matches!(read(none), Err(NoTree::Invalid { .. })), "{none:?}");
        }
    }

    #[test]
    fn an_unquoted_attribute_is_refused() {
        for (unquoted, line) in [("<a b=1/>", 1), ("<a>\n<c d=\"1\"\n b=1></c></a>", 3), ("<a b/>", 1), ("<a b=/>", 1)]
        {
            assert_eq!(line_of_fault(unquoted), line, "{unquoted:?}");
        }
    }

    #[test]
    fn a_doubled_attribute_is_refused() {
        assert_eq!(line_of_fault("<a b=\"1\"\n b=\"2\"/>"), 2);

        let many: Vec<String> = (0..100).map(|at| format!(" a{at}=\"\"")).collect();
        assert_eq!(line_of_fault(&format!("<a{}\n a7=\"\"/>", many.concat())), 2);
    }

    #[test]
    fn markup_that_is_broken_is_refused_not_a_panic() {
        for broken in [
            "<",
            "<>",
            "<a",
            "<a b=\">",
            "<a><!--></a>",
            "<a><!---></a>",
            "<a><![CDATA[x]]</a>",
            "<a>& </a>",
            "<a>&</a>",
            "<!x><a/>",
            "<!DOCTYPE><a/>",
            "<!DOCTYPE a [<!E",
            "<?><a/>",
        ] {
            assert!(matches!(read(broken), Err(NoTree::Invalid { .. })), "{broken:?}");
        }
    }

    #[test]
    fn element_513_is_refused() {
        let deep = usize::from(TREE_DEPTH) + 1;

        assert_eq!(read(&nested(deep)).err(), Some(NoTree::TooDeep));
        let empty = format!("{}<b/>{}", "<a>".repeat(deep - 1), "</a>".repeat(deep - 1));
        assert_eq!(read(&empty).err(), Some(NoTree::TooDeep));

        // What comes after the 513th is wrong, and was not looked at.
        assert_eq!(read(&format!("{}</b>", "<a>".repeat(deep))).err(), Some(NoTree::TooDeep));
    }

    #[test]
    fn attributes_count_as_nodes() {
        assert_eq!(read(&with_attributes(TREE_NODES - 1)).unwrap().nodes(), TREE_NODES);

        assert_eq!(read(&with_attributes(2_000_001)).err(), Some(NoTree::TooManyNodes));
    }

    #[test]
    fn a_cancelled_read_ends() {
        let cancel = CancelToken::new();
        cancel.cancel();

        assert_eq!(Tree::xml("<a/>".to_owned(), &cancel).err(), Some(NoTree::Cancelled));
    }

    #[test]
    fn a_value_of_many_references_is_joined_no_further_once_cancelled() {
        let tree = read(&format!("<a>{}</a>", "&b;".repeat(4 * PARTS_A_LOOK))).unwrap();
        let cancel = CancelToken::new();
        cancel.cancel();

        assert_eq!(tree.texts(1, &cancel)[1], "");
    }

    #[test]
    fn a_count_of_the_lines_of_a_fault_ends_when_cancelled() {
        let cancel = CancelToken::new();
        cancel.cancel();

        assert_eq!(fault(&"\n".repeat(64), 64, &cancel), NoTree::Cancelled);
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 4096, ..ProptestConfig::default() })]

        #[test]
        fn any_text_is_read_or_refused(
            pieces in prop::collection::vec(
                "[<>/=\"'&;!\\[\\]\\-? a\n]|<a|</a>|<!--|-->|<!\\[CDATA\\[|\\]\\]>|<!DOCTYPE |<\\?|\u{feff}|é",
                0..24,
            ),
        ) {
            let text = pieces.concat();
            if let Ok(tree) = read(&text) {
                for node in 0..tree.nodes() {
                    prop_assert!(tree.node(node, 8).is_some());
                    prop_assert!(tree.source(node).is_some());
                    let _ = tree.texts(node, &CancelToken::new());
                }
            }
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn reads_elements_attributes_text_and_comments() {
        let feed = "<?xml version=\"1.0\"?>\n<feed lang='en' id=\"7\">\n  <!-- news -->\n  <entry>One</entry>\n  \
                    <empty/>\n</feed>";

        assert_eq!(
            seen(feed),
            [
                element("feed"),
                attribute("lang", "en"),
                attribute("id", "7"),
                comment("news"),
                element("entry"),
                text("One"),
                element("empty"),
            ]
        );
        let tree = read(feed).unwrap();
        let root = tree.node(0, 8).unwrap();
        assert_eq!((root.children, root.open, tree.shown()), (5, true, 6));
        assert_eq!(tree.source(2), Some("id=\"7\""));
        assert_eq!(tree.source(3), Some("<!-- news -->"));
        assert_eq!(tree.source(4), Some("<entry>One</entry>"));
        assert_eq!(tree.source(6), Some("<empty/>"));
        assert!(tree.source(0).unwrap().starts_with("<feed") && tree.source(0).unwrap().ends_with("</feed>"));
    }

    #[test]
    fn text_cdata_and_references_are_one_node() {
        let mixed =
            "<a b=\"&lt;x&gt; & y &quot;&apos;\">1 &amp;<![CDATA[ <2> &amp; ]]>&#51;&#x34; &other; &#0; &#+5;</a>";

        assert_eq!(
            seen(mixed),
            [element("a"), attribute("b", "<x> & y \"'"), text("1 & <2> &amp; 34 &other; &#0; &#+5;"),]
        );
        let tree = read(mixed).unwrap();
        assert_eq!(tree.source(2), Some("1 &amp;<![CDATA[ <2> &amp; ]]>&#51;&#x34; &other; &#0; &#+5;"));
        assert_eq!(tree.node(2, 5).unwrap().value, "1 & <");
        assert_eq!(tree.texts(2, &CancelToken::new())[1], "1 & <2> &amp; 34 &other; &#0; &#+5;");
    }

    #[test]
    fn a_section_inside_an_attribute_stays_as_written() {
        let section = "<a b=\"<![CDATA[x]]>&amp;\"/>";

        assert_eq!(seen(section), [element("a"), attribute("b", "<![CDATA[x]]>&")]);
        assert_eq!(read(section).unwrap().texts(1, &CancelToken::new())[1], "<![CDATA[x]]>&");
    }

    #[test]
    fn a_row_of_a_text_or_a_comment_leaves_out_the_white_space_at_its_ends() {
        let indented = "<a b=\" x \">\n  <!--\n note\n -->\n  one\n  two &#32;<![CDATA[\t]]>\n</a>";
        let tree = read(indented).unwrap();
        let row = |node: u32, characters: usize| tree.node(node, characters).unwrap().value;

        assert_eq!([row(1, 99), row(2, 99), row(3, 99)], [" x ", "note", "one\n  two"]);
        // The value held, the search and a copy keep it.
        assert_eq!(tree.texts(3, &CancelToken::new())[1], "\n  one\n  two  \t\n");
        assert_eq!(tree.texts(2, &CancelToken::new())[1], "\n note\n ");
        assert_eq!(tree.source(3), Some("\n  one\n  two &#32;<![CDATA[\t]]>\n"));
        // A cut is made of what is left, and more than white space after it says there is more.
        assert_eq!([row(3, 3), row(3, 4), row(3, 9)], ["one", "one\n", "one\n  two"]);
        assert_eq!(read("<a><![CDATA[ ]]></a>").unwrap().node(1, 9).unwrap().value, "");
    }

    #[test]
    fn what_is_no_node_ends_a_text() {
        let split = "<a>one<!--two-->three<?pi?>four</a>";

        assert_eq!(seen(split), [element("a"), text("one"), comment("two"), text("three"), text("four")]);
    }

    #[test]
    fn white_space_between_elements_is_no_node() {
        let spaced = "\n<a>\n  <b>  </b>\r\n\t<![CDATA[]]>\n</a>\n";

        assert_eq!(seen(spaced), [element("a"), element("b")]);
        assert_eq!(seen("<a><![CDATA[ ]]></a>"), [element("a"), text("")]);
        assert_eq!(seen("<a> x </a>"), [element("a"), text("x")]);
    }

    #[test]
    fn a_prefix_stays_in_the_name() {
        let prefixed = "<a:feed xmlns:a=\"urn:x\"><a:b/></a:feed>";

        assert_eq!(seen(prefixed), [element("a:feed"), attribute("xmlns:a", "urn:x"), element("a:b")]);
    }

    #[test]
    fn a_comment_beside_the_root_is_a_node_of_the_top() {
        let tree = read("<!--before-->\n<a><b/></a>\n<!--after-->").unwrap();

        let tops: Vec<_> = [0, 1, 3]
            .map(|node| tree.node(node, 8).map(|node| (node.depth, node.parent, node.place, node.siblings, node.open)))
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(tops, [(0, None, 0, 3, false), (0, None, 1, 3, true), (0, None, 2, 3, false)]);
        assert_eq!((tree.shown(), tree.node(0, 8).unwrap().name), (4, None));
    }

    #[test]
    fn a_mark_at_the_start_and_a_named_encoding_are_no_fault() {
        let marked = "\u{feff}<?xml version=\"1.0\" encoding=\"windows-1251\"?><a>é</a>";

        assert_eq!(seen(marked), [element("a"), text("é")]);
        assert_eq!(read(marked).unwrap().source(1), Some("é"));
        assert_eq!(line_of_fault("\u{feff}<a>\n</b>"), 2);
    }

    #[test]
    fn element_512_is_read() {
        let tree = read(&nested(usize::from(TREE_DEPTH))).unwrap();

        assert_eq!(tree.node(tree.nodes() - 1, 8).unwrap().depth, TREE_DEPTH - 1);
    }
}
