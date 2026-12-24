use std::path::Path;
use std::time::{Duration, Instant};

use commander_html::make_safe;
use html5ever::LocalName;

mod negative {
    use super::*;

    const SIZE: usize = 16 * 1024 * 1024;
    /// The longest one file may keep the thread of a viewer: nothing stops a call of the tokenizer.
    const LONGEST: Duration = Duration::from_secs(2);
    /// For names made to stand in one list of the parser's table. It is linear in the length of the page and cannot be
    /// shortened here, so it is accepted (V91).
    const LONGEST_OF_ONE_LIST: Duration = Duration::from_secs(4);

    fn repeated(unit: &str) -> String {
        repeated_to(SIZE, unit)
    }

    fn after(start: &str, unit: &str) -> String {
        format!("{start}{}", unit.repeat((SIZE - start.len()) / unit.len()))
    }

    fn repeated_to(size: usize, unit: &str) -> String {
        unit.repeat(size / unit.len())
    }

    /// `unit` for each number below `count`, written in the place of its `#`.
    fn each(count: usize, unit: &str) -> String {
        (0..count).map(|each| unit.replace('#', &each.to_string())).collect::<Vec<_>>().concat()
    }

    /// Tags of `count` attributes, each with a name of its own.
    fn tags(start: &str, count: usize, end: &str) -> String {
        let names = (0..count).map(|each| format!(" a{each}")).collect::<Vec<_>>().concat();
        repeated(&format!("{start}{names}{end}"))
    }

    /// The first `count` names that the parser keeps in one and the same list of its table, which has 4 096 of them: it
    /// then goes through all of them for each. The hash has a fixed key, so a file can be made of such names.
    fn names_of_one_list(count: usize) -> Vec<String> {
        const LISTS: u64 = 4_096;
        const THREADS: usize = 8;
        let find = |first: usize| {
            let names = (first..).step_by(THREADS).map(|each| format!("name{each:x}zzz"));
            names.filter(|name| LocalName::from(name.as_str()).get_hash() % LISTS == 0).take(count.div_ceil(THREADS))
        };
        std::thread::scope(|scope| {
            let found: Vec<_> =
                (0..THREADS).map(|first| scope.spawn(move || find(first).collect::<Vec<_>>())).collect();
            found.into_iter().flat_map(|names| names.join().unwrap()).take(count).collect()
        })
    }

    fn elements(names: &[String]) -> String {
        names.iter().map(|name| format!("<{name}></{name}>")).collect::<Vec<_>>().concat()
    }

    fn open_elements_of_one_list() -> String {
        let names = names_of_one_list(510);
        let open = names.iter().map(|name| format!("<{name}>")).collect::<Vec<_>>().concat();
        after(&open, &elements(&names[..1]))
    }

    /// `<p>`, `kept` formats of `count` attributes and an `id`, and `after` more that are compared with all of them.
    fn formats_of_attributes(kept: usize, count: usize, after: usize) -> String {
        let attributes = each(count, " a#=b");
        format!("<p>{}{}", each(kept, &format!("<b id=#{attributes}>")), "<b></b>".repeat(after))
    }

    /// Half of them are kept, and the others are compared with all of those, which differ only at the end.
    fn formats_that_differ_at_the_end() -> String {
        let format = format!("<b title={}#>", "a".repeat(SIZE / 1_024));
        format!("<p>{}{}", each(500, &format), each(500, &format!("{format}</b>")))
    }

    fn assert_is_not_slow(text: &str, longest: Duration) {
        let start = Instant::now();
        let safe = make_safe(text, Path::new("page.html"), "view://localhost/00000000000000000000000000000000/l/");
        let took = start.elapsed();
        println!("{:>6} ms  {} bytes  {safe:?}", took.as_millis(), text.len());

        assert!(took <= longest, "{took:?}");
    }

    /// A test for each kind, as each then has a process, and so a peak of memory, of its own.
    macro_rules! kinds {
        ($longest:expr; $($name:ident: $text:expr;)*) => {$(
            #[test]
            #[ignore = "measures a page of 16 MiB; run in a release build when the tokenizer is updated (docs/testing.md)"]
            fn $name() {
                assert_is_not_slow(&$text, $longest);
            }
        )*};
    }

    kinds! {
        LONGEST_OF_ONE_LIST;
        names_of_attributes_of_one_list: repeated(&format!("<p {}>", names_of_one_list(1_024).join(" ")));
    }

    kinds! {
        LONGEST;
        text: repeated("some words of a page ");
        line_ends: repeated("\r");
        nulls: repeated("\0");
        controls: repeated("\u{1}");
        lone_starts: repeated("<");
        lone_starts_apart: repeated("< ");
        lone_ends: repeated(">");
        ampersands: repeated("&");
        references: repeated("&amp;");
        references_without_an_end: repeated("&ampx");
        numbers_without_an_end: repeated("&#1");
        numbers_without_digits: repeated("&#");
        one_unknown_reference: after("&", "a");
        nearly_a_reference: repeated("&CounterClockwiseContourIntegra");
        one_tag_of_attributes: after("<p", " a");
        tags_of_1024_attributes: tags("<p", 1_024, ">");
        end_tags_of_1024_attributes: tags("</p", 1_024, ">");
        tags_of_1024_attributes_twice_the_same: repeated(&format!("<p{}>", " a".repeat(1_024)));
        one_tag_of_quotes: after("<p ", "\"");
        one_attribute: after("<p a=\"", "b");
        one_attribute_without_an_end_of_ends: after("<p a=\"", ">");
        one_attribute_of_references: after("<p a='", "&quot;");
        one_attribute_of_ampersands: after("<p a=", "&");
        one_address: after("<img src='data:image/png;base64,", "QUJD") + "'>";
        one_scheme: after("<img src='", "a") + "'>";
        one_set_of_pictures: after("<img srcset='", "a,") + "'>";
        one_link: after("<a href='http://a/", "b") + "'>";
        one_name: after("<", "a") + ">";
        one_name_of_an_attribute: after("<p ", "a") + ">";
        names: (0..SIZE / 12).map(|each| format!("<name{each:07}>")).take(500).chain([repeated("</name0000001>")]).collect::<String>();
        names_each_another: (0..SIZE / 27).map(|each| format!("<name{each:07}></name{each:07}>")).collect::<Vec<_>>().concat();
        names_of_one_list_each_another: elements(&names_of_one_list(160_000));
        names_of_one_list_that_are_open: open_elements_of_one_list();
        names_of_attributes: (0..SIZE / 16).map(|each| format!("<p name-{each:07}>")).collect::<Vec<_>>().concat();
        an_open_script: after("<script>", "a<b>");
        an_open_script_of_ends: after("<script>", "</script");
        a_script_of_hidden_ends: after("<script><!--<script>", "</script -->");
        an_open_style: after("<style>", "<");
        an_open_style_of_ends: after("<style>", "</st");
        an_open_title: after("<title>", "&lt;");
        an_open_plain_text: after("<plaintext>", "<a>");
        an_open_object: after("<object>", "<object>");
        ends_without_a_start: repeated("</a>");
        ends_of_an_open_page: after(&"<div>".repeat(512), "</a>");
        old_ends_past_a_block: after(&format!("<x><div>{}", "<span>".repeat(509)), "</x>");
        old_ends_of_a_format: repeated("<b><div></b></div>");
        old_cells: after("<table>", "<tr><td><b>");
        old_items: after("<ul>", "<li><p><b>");
        old_cells_after_a_select: after("<select></select><table>", "<tr><td><b>");
        formats_past_the_open_ones: after(&format!("<p>{}", each(500, "<i id=#>")), "<b></b>");
        formats_alike_to_none: after(&format!("<p>{}", each(500, "<b id=#>")), "<b></b>");
        formats_of_100_attributes: formats_of_attributes(100, 100, 7_000);
        formats_of_1000_attributes: formats_of_attributes(100, 1_000, 1_000);
        many_formats_of_1000_attributes: formats_of_attributes(400, 1_000, 1_000);
        many_formats_of_100_attributes: formats_of_attributes(400, 100, 20_000);
        many_formats_of_1000_attributes_often: formats_of_attributes(400, 1_000, 58_000);
        formats_of_attributes_each_opened_again: formats_of_attributes(400, 1_000, 0) + &"</p><p>x".repeat(10_000);
        formats_of_a_long_attribute: formats_that_differ_at_the_end();
        formats_past_a_cell: after(&format!("<b><table><td>{}", each(500, "<i id=#>")), "</b>");
        formats_out_of_reach: after(&format!("<b><svg><foreignObject>{}", each(500, "<i id=#>")), "</b>");
        formats_out_of_reach_in_a_select: after(&format!("<b><select>{}", each(500, "<i id=#>")), "</b>");
        formats_opened_again: after("<p><b><i><u>x</p>", "</p><p>x");
        formats_moved_below_blocks: repeated(&format!("<i><u>{}</i></u>{}", "<div>".repeat(7), "</div>".repeat(7)));
        ends_in_a_drawing: after(&format!("<svg><desc>{}<svg>", "<span>".repeat(500)), "</g>");
        ends_in_a_drawing_of_formats: after(&format!("<svg><desc>{}<svg>", each(500, "<i id=#>")), "</b>");
        options_of_a_deep_select: after(&format!("{}<select>", "<span>".repeat(505)), "<option>x</option>");
        old_tags_of_a_deep_select: after(&format!("{}<select>", "<span>".repeat(505)), "<i></i>");
        cells_that_end_with_a_template: repeated("<template><td></template>");
        running_texts: repeated("<marquee></marquee>");
        names_of_a_drawing: format!("<svg>{}", each(SIZE / 18, "<g id='a#'/>"));
        copies_of_one_name: format!("<svg>{}{}", repeated_to(SIZE / 2, "<g id=a />"), repeated_to(SIZE / 2, "<use href='#a'/>"));
        copies_in_a_row: format!("<svg>{}", (0..SIZE / 46).map(|at| format!("<g id=a{at}><use href='#a{}'/></g>", at + 1)).collect::<Vec<_>>().concat());
        deep_and_back: repeated(&("<b>".repeat(512) + &"</b>".repeat(512)));
        deep_in_svg_and_out: repeated(&format!("<svg>{}<p>", "<g>".repeat(511)));
        shapes: after("<svg>", "<g/>");
        paragraphs: repeated("<p>");
        links: repeated("<a href=http://a></a>");
        inner_links: repeated("<a href=b>");
        one_comment: after("<!--", "-");
        one_comment_of_ends: after("<!--", "a>");
        comments: repeated("<!-->");
        one_document_type: after("<!DOCTYPE ", "a");
        document_types: repeated("<!DOCTYPE>");
        instructions: repeated("<?>");
    }
}
