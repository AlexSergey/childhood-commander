use commander_core::{Block, Document, DocumentItem, Inline, InlineStyle};
use proptest::prelude::*;

use crate::{MARKDOWN_BLOCKS, MARKDOWN_DEPTH, MARKDOWN_INLINES, Read, read_markdown};

fn blocks(text: &str) -> Vec<Block> {
    read_markdown(text).document.blocks
}

fn text(said: &str) -> Inline {
    Inline::Text { text: said.to_owned() }
}

fn paragraph(said: &str) -> Block {
    Block::Paragraph { inlines: vec![text(said)] }
}

fn styled(style: InlineStyle, said: &str) -> Inline {
    Inline::Styled { style, inlines: vec![text(said)] }
}

fn details(summary: &str, blocks: Vec<Block>) -> Block {
    Block::Details { summary: vec![text(summary)], blocks }
}

fn json(blocks: &[Block]) -> String {
    serde_json::to_string_pretty(blocks).unwrap()
}

/// Compares as JSON: the `Debug` of a block says nothing of what it holds.
fn assert_blocks(text: &str, expected: &[Block]) {
    assert_eq!(json(&blocks(text)), json(expected), "{text:?}");
}

/// The most quotes, lists, details, footnotes, styles and links one in another.
fn depth_of(blocks: &[Block]) -> usize {
    let deeper = |blocks: &[Block]| 1 + depth_of(blocks);
    let depths = blocks.iter().map(|block| match block {
        Block::Heading { inlines, .. } | Block::Paragraph { inlines } => depth_of_line(inlines),
        Block::Quote { blocks } | Block::Footnote { blocks, .. } => deeper(blocks),
        Block::List { items, .. } => 1 + items.iter().map(|item| depth_of(&item.blocks)).max().unwrap_or(0),
        Block::Details { summary, blocks } => 1 + depth_of(blocks).max(depth_of_line(summary)),
        Block::Table { head, rows, .. } => {
            head.iter().chain(rows.iter().flatten()).map(|cell| depth_of_line(cell)).max().unwrap_or(0)
        }
        Block::Code { .. } | Block::Rule => 0,
    });
    depths.max().unwrap_or(0)
}

fn depth_of_line(inlines: &[Inline]) -> usize {
    let depths = inlines.iter().map(|inline| match inline {
        Inline::Styled { inlines, .. } | Inline::Link { inlines, .. } => 1 + depth_of_line(inlines),
        _ => 0,
    });
    depths.max().unwrap_or(0)
}

/// Every inline of the document, those in others too.
fn inlines_of(blocks: &[Block]) -> Vec<&Inline> {
    fn of_line<'a>(inlines: &'a [Inline], all: &mut Vec<&'a Inline>) {
        for inline in inlines {
            all.push(inline);
            if let Inline::Styled { inlines, .. } | Inline::Link { inlines, .. } = inline {
                of_line(inlines, all);
            }
        }
    }
    fn of_blocks<'a>(blocks: &'a [Block], all: &mut Vec<&'a Inline>) {
        for block in blocks {
            match block {
                Block::Heading { inlines, .. } | Block::Paragraph { inlines } => of_line(inlines, all),
                Block::Quote { blocks } | Block::Footnote { blocks, .. } => of_blocks(blocks, all),
                Block::List { items, .. } => items.iter().for_each(|item| of_blocks(&item.blocks, all)),
                Block::Details { summary, blocks } => {
                    of_line(summary, all);
                    of_blocks(blocks, all);
                }
                Block::Table { head, rows, .. } => {
                    head.iter().chain(rows.iter().flatten()).for_each(|cell| of_line(cell, all));
                }
                Block::Code { .. } | Block::Rule => {}
            }
        }
    }
    let mut all = Vec::new();
    of_blocks(blocks, &mut all);
    all
}

/// What holds of the document of any text.
fn assert_sound(read: &Read) {
    let Document { blocks, outline, .. } = &read.document;
    assert!(depth_of(blocks) <= MARKDOWN_DEPTH);
    assert!(outline.iter().all(|item| (item.block as usize) < blocks.len() && (1..=6).contains(&item.level)));
    for inline in inlines_of(blocks) {
        match inline {
            Inline::Link { link, here, .. } => assert!((*link as usize) < read.links.len() && here.is_none()),
            Inline::Image { address, .. } => {
                assert!(address.as_ref().unwrap().parse::<usize>().unwrap() < read.images.len());
            }
            _ => {}
        }
    }
}

mod negative {
    use super::*;

    #[test]
    fn ten_thousand_nested_quotes_are_32_deep() {
        let read = read_markdown(&format!("{} deep\n", ">".repeat(10_000)));

        assert_eq!(depth_of(&read.document.blocks), MARKDOWN_DEPTH);
        assert_eq!(inlines_of(&read.document.blocks), [&text("deep")]);
        assert!(!read.document.cut);
    }

    #[test]
    fn ten_thousand_nested_styles_are_32_deep() {
        for (start, end) in [("<sub>", "</sub>"), ("<kbd>", "</kbd>")] {
            let read = read_markdown(&format!("a{}deep{} after\n", start.repeat(10_000), end.repeat(10_000)));
            let Some(Block::Paragraph { inlines }) = read.document.blocks.first() else { unreachable!() };

            assert_eq!(depth_of(&read.document.blocks), MARKDOWN_DEPTH);
            assert!(inlines.last() == Some(&text(" after")), "each end tag has its start");
            assert!(!read.document.cut);
        }
        let read = read_markdown(&format!("{}deep{}\n", "*a ".repeat(4_000), " a*".repeat(4_000)));

        assert_eq!(depth_of(&read.document.blocks), MARKDOWN_DEPTH);
        assert!(!read.document.cut);
    }

    #[test]
    fn ten_thousand_nested_details_are_32_deep() {
        let read = read_markdown(&format!(
            "{}\n\ndeep\n\n{}\n\nafter\n",
            "<details>".repeat(10_000),
            "</details>".repeat(10_000)
        ));

        assert_eq!(depth_of(&read.document.blocks), MARKDOWN_DEPTH);
        assert_eq!(read.document.blocks.last(), Some(&paragraph("after")));
    }

    #[test]
    fn lists_in_lists_are_32_deep() {
        let read = read_markdown(&format!("{}deep\n", "- ".repeat(10_000)));

        assert_eq!(depth_of(&read.document.blocks), MARKDOWN_DEPTH);
        assert_eq!(inlines_of(&read.document.blocks), [&text("deep")]);
        assert!(!read.document.cut);
    }

    #[test]
    fn items_of_a_list_that_is_too_deep_stay_apart() {
        let read = read_markdown(&format!("{} - a\n{0} - b\n", ">".repeat(MARKDOWN_DEPTH)));

        assert_eq!(inlines_of(&read.document.blocks), [&text("a"), &text("b")]);
    }

    #[test]
    fn block_20001_cuts_the_document() {
        let whole = read_markdown(&"a\n\n".repeat(MARKDOWN_BLOCKS)).document;
        let cut = read_markdown(&"a\n\n".repeat(MARKDOWN_BLOCKS + 1)).document;

        assert_eq!((whole.blocks.len(), whole.cut), (MARKDOWN_BLOCKS, false));
        assert_eq!((cut.blocks.len(), cut.cut), (MARKDOWN_BLOCKS, true));
    }

    #[test]
    fn items_and_rows_are_counted_as_blocks() {
        let items = read_markdown(&"- a\n".repeat(MARKDOWN_BLOCKS)).document;
        let rows = read_markdown(&format!("|a|\n|-|\n{}", "|b|\n".repeat(MARKDOWN_BLOCKS))).document;

        assert!(items.cut && rows.cut);
        assert!(matches!(&items.blocks[..], [Block::List { items, .. }] if items.len() == MARKDOWN_BLOCKS / 2));
        assert!(matches!(&rows.blocks[..], [Block::Table { rows, .. }] if rows.len() == MARKDOWN_BLOCKS - 1));
    }

    #[test]
    fn a_table_of_empty_cells_cuts_at_the_inlines() {
        let columns = 1_000;
        let row = format!("{}\n", "|".repeat(columns + 1));
        let head = format!("{}|\n{}|\n", "|a".repeat(columns), "|-".repeat(columns));
        let read = read_markdown(&format!("{head}{}", row.repeat(MARKDOWN_INLINES / columns)));

        let [Block::Table { align, head, rows }] = &read.document.blocks[..] else { unreachable!() };
        assert!(read.document.cut);
        assert_eq!((align.len(), head.len()), (columns, columns));
        assert_eq!(head.len() + rows.iter().map(Vec::len).sum::<usize>(), MARKDOWN_INLINES);
    }

    #[test]
    fn a_table_is_never_wider_than_its_head_that_was_read() {
        let columns = MARKDOWN_INLINES + 10;
        let read = read_markdown(&format!("{}|\n{}|\n", "|a".repeat(columns), "|-".repeat(columns)));

        let [Block::Table { align, head, .. }] = &read.document.blocks[..] else { unreachable!() };
        assert!(read.document.cut);
        assert_eq!((align.len(), head.len()), (MARKDOWN_INLINES, MARKDOWN_INLINES));
    }

    #[test]
    fn ordinary_text_of_many_marks_comes_whole() {
        let whole = |text: String| {
            let document = read_markdown(&text).document;
            assert!(!document.cut);
            document.blocks
        };

        let table = whole(format!("|a|b|\n|-|-|\n{}", "|**c**|**d**|\n".repeat(1_300)));
        let [Block::Table { rows, .. }] = &table[..] else { unreachable!("no table") };
        assert_eq!(rows.len(), 1_300);

        let list = whole("* **scope:** a **bold** word\n".repeat(2_500));
        let [Block::List { items, .. }] = &list[..] else { unreachable!("no list") };
        assert_eq!(items.len(), 2_500);

        let fence = whole(format!("```\n{}```\n\nafter", "/** a **/\n".repeat(3_000)));
        let [Block::Code { text, .. }, after] = &fence[..] else { unreachable!("no code") };
        assert_eq!(text.lines().count(), 3_000);
        assert_eq!(json(std::slice::from_ref(after)), json(&[paragraph("after")]));
    }

    #[test]
    fn a_long_line_in_brackets_is_no_name_of_a_footnote() {
        let numbers = "1, ".repeat(5_000);
        let after = "a\n".repeat(12_000);

        assert!(!read_markdown(&format!("```\n[{numbers}]\n{after}```\n")).document.cut);
        assert!(read_markdown(&format!("```\n[^{numbers}]\n{after}```\n")).document.cut);
    }

    #[test]
    fn lines_under_too_many_open_lists_cut_before_them() {
        let deep = |lines: usize, line: &str| {
            read_markdown(&format!("before\n\n{}```\n{}", "- ".repeat(20_000), line.repeat(lines))).document
        };

        assert!(!deep(2_000, "\n").cut);
        for line in ["\n", " \n", "\r", "a\n"] {
            let document = deep(20_000, line);
            assert!(document.cut, "{line:?}");
            assert_eq!(json(&document.blocks[..1]), json(&[paragraph("before")]));
        }
    }

    #[test]
    fn a_script_is_text() {
        for tag in [
            "<script>x</script>",
            "<img src=x onerror=y>",
            "<a href=\"javascript:x\">",
            "<a href='<br>'>",
            "<svg/onload=x>",
            "<iframe src=\"x\"></iframe>",
            "<BR-x>",
            "<breeze>",
        ] {
            assert_blocks(tag, &[paragraph(tag)]);
            assert_blocks(&format!("a {tag}"), &[paragraph(&format!("a {tag}"))]);
        }
        assert_blocks("<script>\nx\n</script>", &[paragraph("<script> x </script>")]);
    }

    #[test]
    fn details_left_open_end_with_the_text() {
        assert_blocks(
            "<details>\n<summary>a</summary>\n\nb\n\nc",
            &[details("a", vec![paragraph("b"), paragraph("c")])],
        );
        assert_blocks(
            "> <details><summary>a\n>\n> b\n\nc",
            &[Block::Quote { blocks: vec![details("a", vec![paragraph("b")])] }, paragraph("c")],
        );
    }

    #[test]
    fn an_end_tag_without_its_start_is_dropped() {
        assert_blocks("a</sub></kbd></br></summary></details> b", &[paragraph("a b")]);
        assert_blocks("</details>\n\na", &[paragraph("a")]);
        // It closes nothing the parser has still to end.
        assert_blocks(
            "<sub>a *b</sub> c* d",
            &[Block::Paragraph {
                inlines: vec![Inline::Styled {
                    style: InlineStyle::Sub,
                    inlines: vec![text("a "), styled(InlineStyle::Emphasis, "b c"), text(" d")],
                }],
            }],
        );
    }

    #[test]
    fn a_tag_that_can_make_no_node_is_text() {
        assert_blocks("a <summary>b</summary>", &[paragraph("a <summary>b")]);
        assert_blocks(
            "*a <details> b*",
            &[Block::Paragraph { inlines: vec![styled(InlineStyle::Emphasis, "a <details> b")] }],
        );
    }

    #[test]
    fn a_comment_is_dropped_and_one_without_an_end_is_text() {
        assert_blocks("a <!-- <b> --> b", &[paragraph("a  b")]);
        assert_blocks("<!-- a\n\nb -->\n\nc", &[paragraph("c")]);
        assert_blocks("<div>a<!-->b<!--->c</div>", &[paragraph("<div>abc</div>")]);
        assert_blocks("<!-- a\n\nb", &[paragraph("<!-- a  b")]);
    }

    #[test]
    fn front_matter_that_is_not_closed_is_text() {
        let read = read_markdown("---\na: b\n\nc");

        assert_eq!(read.document.front_matter, Vec::<[String; 2]>::new());
        assert_eq!(json(&read.document.blocks), json(&[Block::Rule, paragraph("a: b"), paragraph("c")]));
    }

    #[test]
    fn lines_between_two_rules_are_no_front_matter() {
        for text in
            ["---\n\na: b\n\n---\n", "---\na\n\n---\n", "---\n---\n", "a\n\n---\nb: c\n\n---\n", "----\na: b\n\n---\n"]
        {
            let read = read_markdown(text);

            assert!(read.document.front_matter.is_empty(), "{text:?}");
            assert!(read.document.blocks.contains(&Block::Rule), "{text:?}");
        }
    }

    #[test]
    fn a_document_between_two_rules_is_no_front_matter() {
        for heading in ["# One", "###### Six", "##", "# One\nDate: today", "# One\n\nDate: today\n\n# Two\nTo: you"] {
            let read = read_markdown(&format!("---\nAuthor: me\n\n{heading}\n\nwords\n\n---\nend")).document;

            assert!(read.front_matter.is_empty(), "{heading:?}");
            assert!(read.blocks.iter().any(|block| matches!(block, Block::Heading { .. })), "{heading:?}");
            assert_eq!(json(&read.blocks[read.blocks.len() - 1..]), json(&[paragraph("end")]), "{heading:?}");
        }
    }

    #[test]
    fn a_heading_that_no_pair_follows_at_once_is_no_comment() {
        for text in ["---\na: b\n\n# c\n---\n", "---\na: b\n\n# c\n\nd: e\n---\n"] {
            assert!(read_markdown(text).document.front_matter.is_empty(), "{text:?}");
        }
    }

    #[test]
    fn pair_101_is_dropped_and_cuts() {
        let pairs: String = (0..101).flat_map(|at| [format!("k{at}: v\n"), " more\n".to_owned()]).collect();
        let read = read_markdown(&format!("---\n{pairs}---\na")).document;

        assert_eq!(read.front_matter.len(), 100);
        assert_eq!(read.front_matter.last(), Some(&["k99".to_owned(), "v more".to_owned()]));
        assert_eq!(json(&read.blocks), json(&[paragraph("a")]));
        assert!(read.cut);
    }

    #[test]
    fn a_task_of_an_item_that_is_too_deep_marks_no_other() {
        fn tasks(blocks: &[Block], found: &mut Vec<Option<bool>>) {
            for block in blocks {
                if let Block::List { items, .. } = block {
                    for item in items {
                        found.push(item.task);
                        tasks(&item.blocks, found);
                    }
                }
            }
        }

        for after in ["", "\n    b\n"] {
            let lists = "- ".repeat(MARKDOWN_DEPTH - 1);
            let deepest = " ".repeat(2 * MARKDOWN_DEPTH);
            let after = after.replace("    ", &format!("{deepest}  "));
            let mut found = Vec::new();
            tasks(&blocks(&format!("{lists}- [ ] a\n{deepest}- [x] b\n{after}")), &mut found);

            assert_eq!(found.len(), MARKDOWN_DEPTH);
            assert_eq!(found.last(), Some(&Some(false)), "{after:?}");
        }
    }

    #[test]
    fn a_link_in_a_link_is_its_text() {
        let read = read_markdown("[a <https://b.example>](c)");

        assert_sound(&read);
        assert_eq!(
            inlines_of(&read.document.blocks).iter().filter(|each| matches!(each, Inline::Link { .. })).count(),
            1
        );
    }

    #[test]
    fn what_is_read_never_prints_what_it_holds() {
        let read = read_markdown("[secret](secret) ![secret](secret)");

        assert_eq!(
            format!("{read:?}"),
            "Read { document: Document { front_matter: 0, blocks: 1, outline: 0, cut: false }, links: 1, images: 1 }"
        );
    }

    /// Marks put together, where a fault would be found sooner than in any text.
    fn marks() -> impl Strategy<Value = String> {
        let mark = prop::sample::select(vec![
            "*",
            "**",
            "_",
            "~~",
            "`",
            "```",
            "[",
            "]",
            "(",
            ")",
            "](a)",
            "![",
            "[^a]",
            "[^a]: ",
            "<sub>",
            "</sub>",
            "<kbd>",
            "</kbd>",
            "<br>",
            "<details>",
            "</details>",
            "<summary>",
            "</summary>",
            "<!--",
            "-->",
            "<b",
            ">",
            "> ",
            "- ",
            "1. ",
            "- [x] ",
            "# ",
            "---\n",
            "\n",
            "\n\n",
            "\r\n",
            "  ",
            "    ",
            "\t",
            "|",
            "|-|\n",
            "a",
            "é",
            "a: b\n",
            "\\",
            "&amp;",
            "<https://a.example>",
            "<a@b.example>",
            "\"",
        ]);
        prop::collection::vec(mark, 0..60).prop_map(|marks| marks.concat())
    }

    proptest! {
        #[test]
        fn any_text_is_read(any in any::<String>(), marks in marks()) {
            assert_sound(&read_markdown(&any));
            assert_sound(&read_markdown(&marks));
        }
    }

    #[test]
    fn the_deepest_document_is_written_and_dropped() {
        let list = "- ".repeat(MARKDOWN_DEPTH / 2);
        let read = read_markdown(&format!("{list}{}a", "<sub>".repeat(MARKDOWN_DEPTH)));

        assert_eq!(depth_of(&read.document.blocks), MARKDOWN_DEPTH);
        assert!(serde_json::to_string(&read.document).unwrap().ends_with(r#""outline":[],"cut":false}"#));
        drop(read);
    }
}

mod positive {
    use super::*;

    fn item(blocks: Vec<Block>) -> DocumentItem {
        DocumentItem { task: None, blocks }
    }

    /// The level, the text and the block of each heading.
    fn outline(text: &str) -> Vec<(u8, String, u32)> {
        read_markdown(text).document.outline.into_iter().map(|item| (item.level, item.text, item.block)).collect()
    }

    fn anchors(text: &str) -> Vec<String> {
        let anchor = |block| if let Block::Heading { anchor, .. } = block { Some(anchor) } else { None };
        blocks(text).into_iter().filter_map(anchor).collect()
    }

    #[test]
    fn an_empty_text_is_an_empty_document() {
        for text in ["", "\n \n", "<!-- a -->"] {
            let read = read_markdown(text);
            let empty = Document { front_matter: Vec::new(), blocks: Vec::new(), outline: Vec::new(), cut: false };

            assert!(read == Read { document: empty, links: Vec::new(), images: Vec::new() }, "{text:?}");
        }
    }

    #[test]
    fn a_tight_item_has_a_paragraph() {
        assert_blocks(
            "- a\n- b\n  - c\n",
            &[Block::List {
                start: None,
                items: vec![
                    item(vec![paragraph("a")]),
                    item(vec![paragraph("b"), Block::List { start: None, items: vec![item(vec![paragraph("c")])] }]),
                ],
            }],
        );
    }

    #[test]
    fn a_task_is_done_or_not_in_a_tight_and_a_loose_list() {
        for text in ["- [x] a\n- [ ] b\n", "- [x] a\n\n- [ ] b\n"] {
            let task = |is_done, said| DocumentItem { task: Some(is_done), blocks: vec![paragraph(said)] };

            assert_blocks(text, &[Block::List { start: None, items: vec![task(true, "a"), task(false, "b")] }]);
        }
    }

    #[test]
    fn headings_with_one_text_have_their_own_anchors() {
        assert_eq!(anchors("# A b\n# A-1\n# a B\n# A\n# a\n# a\n"), ["a-b", "a-1", "a-b-1", "a", "a-2", "a-3"]);
        assert_eq!(anchors("# `C++` & *Ünï_code*!\n# !\n# ?\n"), ["c--ünï_code", "", "-1"]);
    }

    #[test]
    fn an_anchor_keeps_its_marks_in_one_form() {
        assert_eq!(anchors("# नमस्ते\n# การ์ตูน เป็น\n# E\u{301}\n"), ["नमस्ते", "การ์ตูน-เป็น", "\u{e9}"]);
        assert_eq!(anchors("# \u{e9}\n# e\u{301}\n"), ["\u{e9}", "\u{e9}-1"]);
    }

    #[test]
    fn a_heading_in_a_quote_is_in_the_outline() {
        assert_eq!(
            outline("a\n\n> b\n>\n> # In a *quote*\n\n- ## In a list\n\n### Last\n"),
            [(1, "In a quote".to_owned(), 1), (2, "In a list".to_owned(), 2), (3, "Last".to_owned(), 3)]
        );
    }

    #[test]
    fn a_heading_without_words_is_not_in_the_outline() {
        assert_eq!(outline("#\n# a\n"), [(1, "a".to_owned(), 1)]);
    }

    #[test]
    fn a_reference_link_has_its_address() {
        let read = read_markdown("[a][b], ![c][b] and <me@ok.example>\n\n[b]: d%20e \"title\"\n");

        assert_eq!(read.links, ["d%20e", "mailto:me@ok.example"]);
        assert_eq!(read.images, ["d%20e"]);
        assert_eq!(
            json(&read.document.blocks),
            json(&[Block::Paragraph {
                inlines: vec![
                    Inline::Link { link: 0, here: None, inlines: vec![text("a")] },
                    text(", "),
                    Inline::Image { address: Some("0".to_owned()), alt: "c".to_owned() },
                    text(" and "),
                    Inline::Link { link: 1, here: None, inlines: vec![text("me@ok.example")] },
                ],
            }])
        );
    }

    #[test]
    fn the_words_of_an_image_are_plain() {
        let read = read_markdown("![a *b* `c` [d](e) ![f](g) <br> <sub>h](i)");

        assert_eq!(read.images, ["i"]);
        assert_eq!(read.links, Vec::<String>::new());
        assert_eq!(
            json(&read.document.blocks),
            json(&[Block::Paragraph {
                inlines: vec![Inline::Image { address: Some("0".to_owned()), alt: "a b c d f   h".to_owned() }],
            }])
        );
    }

    #[test]
    fn a_line_end_is_a_space_and_a_hard_one_a_break() {
        assert_blocks(
            "a\nb\\\nc  \nd<BR class=x />e",
            &[Block::Paragraph {
                inlines: vec![
                    text("a b"),
                    Inline::Break,
                    text("c"),
                    Inline::Break,
                    text("d"),
                    Inline::Break,
                    text("e"),
                ],
            }],
        );
    }

    #[test]
    fn the_tags_that_are_known_are_nodes() {
        assert_blocks(
            "H<sub>2</sub>O<SUP>3</SUP> <kbd>⌘ <b>K</kbd>",
            &[Block::Paragraph {
                inlines: vec![
                    text("H"),
                    styled(InlineStyle::Sub, "2"),
                    text("O"),
                    styled(InlineStyle::Sup, "3"),
                    text(" "),
                    styled(InlineStyle::Key, "⌘ <b>K"),
                ],
            }],
        );
    }

    #[test]
    fn details_hold_the_blocks_up_to_their_end() {
        let expected = [
            Block::Details {
                summary: vec![text("a "), styled(InlineStyle::Key, "b")],
                blocks: vec![paragraph("c"), details("d", vec![paragraph("e")]), paragraph("f")],
            },
            paragraph("g"),
        ];

        assert_blocks(
            "<details open>\n  <summary>\n  a <kbd>b</kbd>\n  </summary>\n\nc\n\n<details>\n<summary>d</summary>\ne\n</details>\n\n\
             f</details>\n\ng",
            &expected,
        );
    }

    #[test]
    fn a_details_in_a_line_ends_the_paragraph_before_it() {
        assert_blocks(
            "a <details><summary>b</summary>c</details> d",
            &[paragraph("a "), details("b", vec![paragraph("c")]), paragraph("d")],
        );
        assert_blocks(
            "a <details>\n<summary>b</summary>\nc\n</details>\nd",
            &[paragraph("a "), details("b", vec![paragraph("c")]), paragraph("d")],
        );
    }

    #[test]
    fn a_details_begun_in_a_line_ends_with_the_block_it_stands_in() {
        let expected =
            [Block::Quote { blocks: vec![paragraph("a "), details("b", vec![paragraph("c")])] }, paragraph("d")];

        assert_blocks("> a <details><summary>b</summary>\n>\n> c\n\nd", &expected);
    }

    #[test]
    fn a_long_text_of_indented_lines_is_whole() {
        let read = read_markdown(&format!("- a\n\n{}", format!("{}b\n", " ".repeat(40)).repeat(100_000)));

        assert!(!read.document.cut);
    }

    #[test]
    fn every_line_end_ends_a_line() {
        let expected = json(&blocks("---\na: b\n---\nc\nd\n\n<div>\ne\n\n```\nf\n"));

        for end in ["\r", "\r\n"] {
            let text = "---\na: b\n---\nc\nd\n\n<div>\ne\n\n```\nf\n".replace('\n', end);
            assert_eq!(json(&blocks(&text)), expected);
        }
    }

    #[test]
    fn code_keeps_its_lines_and_the_word_after_its_fence() {
        let code = |language: Option<&str>, text: &str| Block::Code {
            language: language.map(str::to_owned),
            text: text.to_owned(),
        };

        assert_blocks("```rust,ignore x\r\na\r\n\r\n  <b>\r\n```", &[code(Some("rust"), "a\n\n  <b>")]);
        assert_blocks("```\n\n```\n\n    a\n\n    b\n", &[code(None, ""), code(None, "a\n\nb")]);
    }

    #[test]
    fn the_lines_of_front_matter_are_pairs() {
        let read = read_markdown(
            "---\r\ntitle: \"A: b\"\r\nurl: https://a.example\r\ntags:\r\n  - 'c'\r\n\r\n  - d: e\r\n# f\r\nlast: 'g'\r\n--- \r\nh",
        );
        let pairs = [("title", "A: b"), ("url", "https://a.example"), ("tags", "- 'c' - d: e # f"), ("last", "g")];

        assert_eq!(read.document.front_matter, pairs.map(|(name, value)| [name.to_owned(), value.to_owned()]));
        assert_eq!(json(&read.document.blocks), json(&[paragraph("h")]));
    }

    #[test]
    fn a_comment_after_an_empty_line_is_in_front_matter() {
        let text = "---\na: b\n\n# one\n# two\nc:\n  - d\n\n# three\ne: f\n---\ng";
        let read = read_markdown(text).document;

        let names: Vec<_> = read.front_matter.iter().map(|[name, _]| name.as_str()).collect();
        assert_eq!(names, ["a", "c", "e"]);
        assert_eq!(json(&read.blocks), json(&[paragraph("g")]));
    }

    #[test]
    fn three_dots_end_front_matter() {
        let read = read_markdown("---\na: b\n\n#c\n...\nd\n\n---\n").document;

        assert_eq!(read.front_matter, [["a".to_owned(), "b #c".to_owned()]]);
        assert_eq!(json(&read.blocks), json(&[paragraph("d"), Block::Rule]));
        assert!(!read.cut);
    }
}
