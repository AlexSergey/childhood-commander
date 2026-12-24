use std::time::{Duration, Instant};

use commander_markdown::{MARKDOWN_LIMIT, read_markdown};

/// In groups, as each test has a process of its own: one that reads them all keeps gigabytes.
mod negative {
    use super::*;

    const SIZE: usize = 8 * 1024 * 1024;
    /// The longest one file may keep the thread of a viewer: nothing stops a call of the parser.
    const LONGEST: Duration = Duration::from_secs(2);

    fn repeated(unit: &str) -> String {
        unit.repeat(SIZE / unit.len())
    }

    /// Half a file of `first`, then `middle`, then half a file of `last`.
    fn halves(first: &str, middle: &str, last: &str) -> String {
        let half = |unit: &str| unit.repeat((SIZE - middle.len()) / 2 / unit.len());
        [&half(first), middle, &half(last)].concat()
    }

    /// Reads each of `files`, of `MARKDOWN_LIMIT` bytes or a little less, and prints how long it took.
    fn assert_none_is_slow(files: &[(&str, String)]) {
        assert_eq!(MARKDOWN_LIMIT, SIZE as u64);
        let mut slow = Vec::new();
        for (name, text) in files {
            assert!(text.len() <= SIZE, "{name}: {} bytes", text.len());
            let start = Instant::now();
            let read = read_markdown(text);
            let cut = if read.document.cut { ", cut" } else { "" };
            drop(read);
            let took = start.elapsed();
            println!("{:>6} ms  {name}{cut}", took.as_millis());
            if took > LONGEST {
                slow.push(*name);
            }
        }

        assert!(slow.is_empty(), "slower than {LONGEST:?}: {slow:?}");
    }

    #[test]
    #[ignore = "measures the parser over 8 MiB files; run in a release build when the parser is updated (docs/testing.md)"]
    fn marks_never_keep_the_parser_for_two_seconds() {
        assert_none_is_slow(&[
            ("marks in one paragraph", repeated("*a_ ")),
            ("marks in many paragraphs", repeated(&format!("{}\n\n", "*a_ ".repeat(5_000)))),
            ("stars", repeated("*")),
            ("stars apart", repeated("*a ")),
            ("stars that open and close", repeated("a**b*")),
            ("stars, then underscores", halves("*a ", "", "_a ")),
            ("strikes", repeated("~a ")),
            ("strikes that open and close", repeated("a~~b~")),
            ("marks line by line", repeated("**a** _b_\n")),
            ("underscores", repeated("_a ")),
        ]);
    }

    #[test]
    #[ignore = "measures the parser over 8 MiB files; run in a release build when the parser is updated (docs/testing.md)"]
    fn links_and_tables_never_keep_the_parser_for_two_seconds() {
        assert_none_is_slow(&[
            ("[", repeated("[")),
            ("back quotes", repeated("`")),
            ("back quotes apart", repeated("` ")),
            ("open links", repeated("[a](")),
            ("nested links", halves("[", "a", "](b)")),
            ("nested images", halves("![", "a", "](b)")),
            ("references", format!("[a]: {}\n\n{}", "b".repeat(SIZE / 2 - 16), "[a] ".repeat(SIZE / 8))),
            ("definitions", repeated("[a]: b\n(\n")),
            ("columns", halves("|a", "|\n|-|\n", "|b")),
            ("rows", format!("|a|b|\n|-|-|\n{}", "|c|d|\n".repeat(SIZE / 6 - 4))),
            ("footnotes", repeated("[^a]")),
            ("footnotes in footnotes", repeated("[^a]: ")),
        ]);
    }

    #[test]
    #[ignore = "measures the parser over 8 MiB files; run in a release build when the parser is updated (docs/testing.md)"]
    fn tags_never_keep_the_parser_for_two_seconds() {
        assert_none_is_slow(&[
            ("<", repeated("<")),
            ("automatic links", repeated("<a:b>")),
            ("entities", repeated("&amp;")),
            ("numbers of characters", repeated("&#1")),
            ("tags without an end", repeated("<a b=\"")),
            ("comments without an end", repeated("<!--")),
            ("raw tags", repeated("<sub>")),
            ("details", repeated("<details>\n\n")),
        ]);
    }

    #[test]
    #[ignore = "measures the parser over 8 MiB files; run in a release build when the parser is updated (docs/testing.md)"]
    fn open_lists_and_quotes_never_keep_the_parser_for_two_seconds() {
        assert_none_is_slow(&[
            ("nested quotes", repeated(">")),
            ("nested lists", halves("- ", "", "a")),
            ("rules", repeated("---\n")),
            ("quoted rules", repeated("> ---\n")),
            ("lines that end with a return", repeated("```</b>\r")),
            ("code under open lists", halves("- ", "```\n", "\n")),
            ("HTML under open lists", halves("- ", "<!--\n", "\n")),
            ("lines under open lists", halves("- ", "[a\n", "a\n")),
            ("lines under open quotes", halves(">", "a\n", "a\n")),
            ("lists that go deeper line by line", {
                let deeper: String = (0..2_000).flat_map(|depth| ["  ".repeat(depth), "- a\n".to_owned()]).collect();
                format!("{deeper}{}```\n{}", "  ".repeat(2_000), "\n".repeat(SIZE / 2 - 10_000))
            }),
        ]);
    }
}
