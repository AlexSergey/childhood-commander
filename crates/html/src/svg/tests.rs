use super::*;

const LINE: &str = "a line\n";

fn drawing(inside: &str) -> String {
    format!("<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'>{inside}</svg>")
}

/// `drawing` after a document type with `subset`.
fn declaring(subset: &str, inside: &str) -> String {
    format!("<!DOCTYPE svg [{subset}]>{}", drawing(inside))
}

/// Each level is ten copies of the one before, by `copy` of its name.
fn levels(count: usize, copy: impl Fn(&str) -> String) -> String {
    let level = |level: usize| {
        let inside = if level == 0 { "<path d='M0 0'/>".to_owned() } else { copy(&format!("l{}", level - 1)) };
        format!("<g id='l{level}'>{}</g>", inside.repeat(10))
    };
    (0..count).map(level).collect()
}

/// Every byte of `text` as CSS escapes it.
fn escaped(text: &str) -> String {
    let codes: Vec<String> = text.bytes().map(|byte| format!("\\{byte:x} ")).collect();
    codes.concat()
}

/// `count` markers and a line with the last, each with the one before on the line in it by `inside` its name.
fn markers(count: usize, inside: impl Fn(&str) -> String) -> String {
    let marker = |level: usize| {
        let content = if level == 0 { "<circle r='1'/>".to_owned() } else { inside(&format!("m{}", level - 1)) };
        format!("<marker id='m{level}'>{content}</marker>")
    };
    let all: String = (0..count).map(marker).collect();
    format!("<defs>{all}</defs><path d='M0 0L1 1L2 0' marker-mid='url(#m{})'/>", count - 1)
}

/// `count` markers, each a copy of a line outside of it that has the one before by `line` its attributes.
fn copied_markers(count: usize, line: impl Fn(usize) -> String) -> String {
    let marker = |level: usize| {
        let line = if level == 0 { String::new() } else { line(level - 1) };
        format!("<marker id='m{level}'><use href='#l{level}'/></marker><path id='l{level}' {line} d='M0 0L1 1L2 0'/>")
    };
    let all: String = (0..count).map(marker).collect();
    format!("<defs>{all}</defs><path d='M0 0L1 1L2 0' marker-mid='url(#m{})'/>", count - 1)
}

/// Two ends of lines, each a copy of one shape, set by the classes of a style sheet.
const DIAGRAM: &str = "<style type='text/css'><![CDATA[
    .shape {fill:#e8eef7;stroke:#4672c4;font-family:\"A b\", 'c'}
    /* lines */ .to {fill:none;marker-end:url(#end-2);stroke-width:1}
    .both, .from { marker-start: url('#start-2') }
    ]]></style>
    <defs><g id='arrow'><path class='shape' d='M2 1L0 0L2 -1z'/></g>
    <marker id='end-2' class='shape' refX='-6' orient='auto'><use xlink:href='#arrow' transform='scale(-3)'/></marker>
    <marker id='start-2' class='shape' refX='6' orient='auto'><use xlink:href='#arrow' transform='scale(3)'/></marker>
    </defs><g><rect class='shape' width='9' height='9'/><path class='to' d='M0 0L9 9'/>
    <path class='line both to' d='M9 0L0 9'/></g>";

#[track_caller]
fn assert_too_much(text: &str) {
    assert_eq!(check_svg(text), Err(NotDrawn::TooMuch), "{text}");
}

#[track_caller]
fn assert_drawn(text: &str) {
    assert_eq!(check_svg(text), Ok(()), "{text}");
}

mod negative {
    use super::*;

    #[test]
    fn six_levels_of_ten_copies_are_too_much_however_a_use_is_written() {
        let ways: [fn(&str) -> String; 9] = [
            |name| format!("<use href='#{name}'/>"),
            |name| format!("<use xlink:href='#{name}'/>"),
            |name| format!("<use other:href='#{name}'></use>"),
            |name| format!("<s:use xmlns:s='http://www.w3.org/2000/svg' href='#{name}'/>"),
            |name| format!("<use href='&#35;{name}'/>"),
            |name| format!("<use href='#{}'/>", name.replace('l', "%6c")),
            |name| format!("<use href='\n #{name}\t'/>"),
            |name| format!("<use href='#{name}' xlink:href='#nothing'/>"),
            |name| format!("<use href = \"#{name}\" x='>'/>"),
        ];
        for way in ways {
            assert_too_much(&drawing(&levels(6, way)));
        }
    }

    #[test]
    fn copies_of_each_other_are_too_much() {
        assert_too_much(&drawing("<g id='a'><use href='#b'/></g><g id='b'><use href='#a'/></g>"));
        assert_too_much(&drawing("<g id='a'><use href='#b'/></g><g id='b'><g id='c'><use href='#a'/></g></g>"));
    }

    #[test]
    fn a_long_text_copied_often_is_too_much() {
        let text = format!("<text id='a'>{}</text>{}", LINE.repeat(10_000), "<use href='#a'/>".repeat(100));
        assert_too_much(&drawing(&text));
        // What an entity stands for is not looked at.
        let text =
            declaring("<!ENTITY a 'words'>", &format!("<text id='a'>&a;</text>{}", "<use href='#a'/>".repeat(10)));
        assert_too_much(&text);
        let shape = format!("<path id='a' d='&a;'/>{}", "<use href='#a'/>".repeat(100));
        assert_too_much(&declaring("<!ENTITY a 'M0 0'>", &shape));
    }

    #[test]
    fn a_hundred_thousand_copies_are_the_most() {
        let copied = |elements: usize| {
            let shapes = "<a/>".repeat(elements - 1);
            drawing(&format!("<g id='a'>{shapes}</g>{}", "<use href='#a'/>".repeat(100)))
        };
        assert_drawn(&copied(990));
        assert_too_much(&copied(1_000));
    }

    #[test]
    fn more_uses_than_copies_may_be_are_too_much() {
        assert_too_much(&drawing(&"<use href='#nothing'/>".repeat(100_001)));
    }

    #[test]
    fn elements_too_deep_in_each_other_are_too_much() {
        let nested = |depth: usize| drawing(&format!("{}{}", "<g>".repeat(depth - 1), "</g>".repeat(depth - 1)));
        assert_drawn(&nested(PAGE_DEPTH));
        assert_too_much(&nested(PAGE_DEPTH + 1));
        assert_too_much(&"<g>".repeat(1_000_000));
    }

    #[test]
    fn an_entity_that_may_hold_an_element_is_too_much() {
        for value in ["<g/>", "a &#60;g/>", "&#x3c;", "&#x3C;", "&#0060;", "&#38;lt;", "&#x26;", "&#", "&#x;", "&#6 0;"]
        {
            assert_too_much(&declaring(&format!("<!ENTITY a \"{value}\">"), ""));
            assert_too_much(&declaring(&format!("<!-- ' --><?a \"?><!ENTITY % a '{value}'>"), ""));
        }
    }

    #[test]
    fn a_name_that_the_tag_does_not_say_is_too_much_where_something_is_copied() {
        let copy = "<use href='#a'/>";
        for (subset, inside) in [
            ("<!ATTLIST g id CDATA 'a'>", ""),
            ("<!ATTLIST use x CDATA #IMPLIED xlink:href CDATA #FIXED '#a'>", ""),
            ("<!ATTLIST use\nhref (a|b) 'a'>", ""),
            ("<!ENTITY a 'b'>", "<g id='&a;'/>"),
            ("", "<g id='&unknown;'/>"),
            ("", "<use><set attributeName='href' to='#b'/></use>"),
            ("", "<use><animate attributeName=' xlink:href ' values='#a;#b'/></use>"),
            ("", "<use><set attributeName='&#104;ref' to='#b'/></use>"),
            ("", "<use href='#a&#10;b'/>"),
            ("", "<use href='#%ff'/>"),
            ("", "<x:use xlink:href='#a&#10;b'/>"),
        ] {
            assert_too_much(&declaring(subset, &format!("{inside}{copy}")));
        }
        assert_too_much(&declaring("<!ENTITY a '#b'>", "<use href='&a;'/>"));
    }

    fn use_by_set(name: &str) -> String {
        format!("<use><set attributeName='href' to='#{name}'/></use>")
    }

    fn use_by_animate(name: &str) -> String {
        format!("<use><animate attributeName='xlink:href' values='#{name}' dur='9s'/></use>")
    }

    #[test]
    fn a_use_whose_address_is_only_set_is_too_much() {
        assert_too_much(&drawing(&levels(6, use_by_set)));
    }

    #[test]
    fn a_use_whose_address_is_only_animated_is_too_much() {
        assert_too_much(&drawing(&levels(6, use_by_animate)));
    }

    #[test]
    fn a_use_whose_address_is_only_a_default_is_too_much() {
        // Each level has a prefix of its own, and its address by that.
        let list = |level: usize| format!("<!ATTLIST l{level}:use href CDATA '#l{level}'>");
        let lists: Vec<String> = (0..6).map(list).collect();
        let prefixed = |name: &str| format!("<{name}:use xmlns:{name}='http://www.w3.org/2000/svg'/>");
        assert_too_much(&declaring(&lists.concat(), &levels(6, prefixed)));
    }

    #[test]
    fn a_use_in_a_marker_whose_address_is_only_set_or_a_default_is_too_much() {
        let line = "<path id='l' d='M0 0L1 1L2 0' marker-mid='url(#m0)'/>";
        for copy in [use_by_set("l"), use_by_animate("l")] {
            assert_too_much(&drawing(&format!("{}{line}", markers(2, |_| copy.clone()))));
        }
        let copies = markers(2, |_| "<use/>".to_owned());
        assert_too_much(&declaring("<!ATTLIST use href CDATA '#l'>", &format!("{copies}{line}")));
    }

    #[test]
    fn an_animation_whose_attribute_is_a_default_may_set_a_marker() {
        for name in ["marker-mid", "style", "class"] {
            let list = format!("<!ATTLIST set attributeName CDATA '{name}'>");
            for count in [2, 8] {
                let lines = markers(count, |name| format!("<path d='M0 0L1 1L2 0'><set to='url(#{name})'/></path>"));
                assert_too_much(&declaring(&list, &lines));
            }
        }
    }

    #[test]
    fn a_drawing_in_an_address_is_too_much() {
        for address in [
            "data:image/svg+xml,%3Csvg/%3E",
            " DATA:image/SVG+xml;base64,AAAA",
            "da&#10;ta:image/s&#9;vg+xml,",
            "data:image/svg+xml",
        ] {
            assert_too_much(&drawing(&format!("<image href='{address}'/>")));
            assert_too_much(&drawing(&format!("<image xlink:href='{address}'/>")));
            assert_too_much(&drawing(&format!("<foreignObject><img src='{address}'/></foreignObject>")));
        }
        assert_too_much(&declaring("<!ENTITY a 'data:image/svg+xml,'>", "<image href='&a;'/>"));
    }

    #[test]
    fn a_drawing_or_a_style_sheet_in_a_style_is_too_much() {
        for style in [
            "rect{mask-image:url(data:image/svg+xml,%3Csvg/%3E)}",
            "rect{mask-image:url( 'data:image/svg+xml;base64,AAAA')}",
            "rect{mask-image:url(\\64 ata:image/svg+xml,x)}",
            "rect{mask-image:url(\\000064\nata:image/\\73\\76 g+xml,x)}",
            "rect{mask-image:url(\"da\\\nta:image/svg+xml,x\")}",
            "rect{mask-image:URL(DATA:IMAGE/SVG+XML,x)}",
            "rect{mask-image:url(data:image/%73vg+xml,x)}",
            "rect{mask-image:/**/url(/**/'data:image/svg+xml,x')}",
            "rect{mask-image:image-set('data:image/svg+xml,x' 1x)}",
            "@import url(data:text/css,rect%7B%7D);",
            "@import 'data:text/css;base64,AAAA';",
            "url(data:data:image/svg+xml,x)",
            "url(data:image/png;base64,AAAA) url(data:image/svg+xml,x)",
            &escaped("url(data:image/svg+xml,x)"),
        ] {
            let attribute = style.replace('"', "&quot;").replace('\'', "&#39;");
            for inside in [
                format!("<style>{style}</style>"),
                format!("<style type='text/css'><![CDATA[{style}]]></style>"),
                format!("<s:style xmlns:s='http://www.w3.org/2000/svg'>{style}</s:style>"),
                format!("<rect style='{attribute}'/>"),
                format!("<rect mask='{attribute}'/>"),
                format!("<rect><set attributeName='mask' to='{attribute}'/></rect>"),
                format!("<foreignObject><p xmlns='http://www.w3.org/1999/xhtml' style='{attribute}'/></foreignObject>"),
            ] {
                assert_too_much(&drawing(&inside));
            }
        }
        assert_too_much("<svg style='background:url(data:image/svg+xml,x)'/>");
    }

    #[test]
    fn a_drawing_in_the_pieces_of_a_style_is_too_much() {
        for style in [
            "url(da<!-- -->ta:image/svg+xml,x)",
            "url(da<![CDATA[ta:image/s]]>vg+xml,x)",
            "url(&#100;ata:image/s&#x76;g+xml,x)",
            "url(da<?a?>ta:image/svg+xml,x)",
            "url(<g/>)",
        ] {
            assert_too_much(&drawing(&format!("<style>{style}</style>")));
        }
        assert_too_much(&drawing("<style>rect{}</style><style>url(data:image/svg+xml,x)</style>"));
    }

    #[test]
    fn an_instruction_that_holds_a_style_sheet_is_too_much() {
        for address in ["data:text/css,x", "&#100;ata:text/css,x", "DATA:text/&#x63;ss;base64,AAAA"] {
            let instruction = format!("<?xml-stylesheet type='text/css' href='{address}'?>");
            assert_too_much(&format!("{instruction}{}", drawing("")));
            assert_too_much(&declaring(&instruction, ""));
        }
    }

    #[test]
    fn what_a_document_type_may_bring_into_a_style_is_too_much() {
        let whole = "url(data:image/svg+xml,x)";
        for (subset, inside) in [
            (format!("<!ENTITY a '{whole}'>"), ""),
            (format!("<!ENTITY a \"{}\">", whole.replace("data", "&#100;ata")), ""),
            (format!("<!ATTLIST rect mask CDATA '{whole}'>"), ""),
            (format!("<!ATTLIST rect mask CDATA #FIXED \"{}\">", whole.replace("svg", "s&#118;g")), ""),
            ("<!ENTITY a 'a'>".to_owned(), "<style>url(d&a;ta:image/svg+xml,x)</style>"),
            ("<!ENTITY a 'a'>".to_owned(), "<rect mask='url(d&a;ta:image/svg+xml,x)'/>"),
            ("<!ENTITY a 'url(da'>\n<!ENTITY b 'ta:image/s'>".to_owned(), "<rect mask='&a;&b;vg+xml,x)'/>"),
            ("<!ENTITY a 'url&#40;da'><!ENTITY b 'ta:image/s'>".to_owned(), "<rect mask='&a;&b;vg+xml,x)'/>"),
            ("<!ENTITY a 'data'>".to_owned(), "<image><set attributeName='href' to='&a;:image/svg+xml,x'/></image>"),
            ("<!ENTITY a 'a'><!ATTLIST rect x CDATA '0' mask CDATA 'url(d&a;ta:image/svg+xml,x)'>".to_owned(), ""),
        ] {
            assert_too_much(&declaring(&subset, inside));
        }
    }

    #[test]
    fn markers_in_markers_are_too_much_however_they_are_set() {
        let ways: [fn(&str) -> String; 9] = [
            |name| format!("<path marker-mid='url(#{name})'/>"),
            |name| format!("<path marker-start='url(#{name})'/>"),
            |name| format!("<path marker-end='url(#{name})'/>"),
            |name| format!("<g marker='url(#{name})'><path/></g>"),
            |name| format!("<path style='fill:red;MARKER-mid : url(#{name})'/>"),
            |name| format!("<path style='marker/**/:url(#{name})'/>"),
            |name| format!("<path style='m\\61rker-mid:url(#{name})'/>"),
            |name| format!("<path style='marker:none;marker-mid:url(#{name})'/>"),
            |name| format!("<path><set attributeName='marker-mid' to='url(#{name})'/></path>"),
        ];
        for way in ways {
            assert_too_much(&drawing(&markers(2, way)));
            assert_too_much(&drawing(&markers(8, way)));
        }
    }

    #[test]
    fn a_marker_brought_into_another_from_outside_is_too_much() {
        let two = markers(2, |_| "<path/>".to_owned());
        for inside in [
            // Inherited by what the marker holds.
            format!("<g marker-mid='url(#m0)'>{two}</g>"),
            format!("<g><g style='marker-mid:url(#m0)'>{two}</g></g>"),
            two.replace("<marker id='m1'", "<marker marker-mid='url(#m0)' id='m1'"),
            // Set by a style sheet.
            format!("<style>marker path{{marker-mid:url(#m0)}}</style>{two}"),
            format!("<style>marker path{{fill:red;/**/marker-mid/**/:url(#m0)}}</style>{two}"),
            format!("<style>marker path{{m\\61rker-mid:url(#m0)}}</style>{two}"),
            // By an animation from anywhere.
            format!("{two}<animate attributeName='marker-end' values='none;url(#m0)'/>"),
        ] {
            assert_too_much(&drawing(&inside));
        }
        assert_too_much(&declaring("<!ATTLIST path marker-mid CDATA 'url(#m0)'>", &two));
        assert_too_much(&declaring("<!ATTLIST path style CDATA 'marker-mid:url(#m0)'>", &two));
        assert_too_much(&declaring(
            "<!ENTITY a 'marker-mid'>",
            &two.replace("<path/>", "<path style='&a;:url(#m0)'/>"),
        ));
    }

    #[test]
    fn a_copy_in_a_marker_of_what_has_one_is_too_much() {
        let ways: [fn(usize) -> String; 4] = [
            |level| format!("marker-mid='url(#m{level})'"),
            |level| format!("style='marker-mid:url(#m{level})'"),
            |level| format!("class='a c{level} b'"),
            |level| format!("class='c{level}'"),
        ];
        let rules: Vec<String> = (0..9).map(|level| format!(".c{level}{{marker-mid:url(#m{level})}}")).collect();
        let sheet = format!("<style>{}</style>", rules.concat());
        for way in ways {
            for levels in [2, 9] {
                let lines = copied_markers(levels, way);
                // The sheet may come last.
                assert_too_much(&drawing(&format!("{sheet}{lines}")));
                assert_too_much(&drawing(&format!("{lines}{sheet}")));
            }
        }
        let two = |shape: &str| {
            format!("<marker id='a'><use href='#s'/></marker><marker id='b'><use xlink:href='#%73'/></marker>{shape}")
        };
        for shape in [
            "<g id='s'><g><path marker-end='url(#b)'/></g></g>",
            "<g id='s'><g><use href='#t'/></g></g><path id='t' marker-end='url(#b)'/>",
            "<use id='s' href='#t'/>",
            // Two of one name: which one is copied is not looked at.
            "<g id='s'/><g id='s'><path marker-end='url(#b)'/></g>",
            // Its name is not sure.
            "<g id='s'/><g id='&a;'/>",
            "<g id='s'/><set attributeName='id' to='s'/>",
            "<g id='s'/><marker><use href='#%ff'/></marker>",
        ] {
            assert_too_much(&declaring("<!ENTITY a 's'>", &two(shape)));
        }
        assert_too_much(&declaring("<!ATTLIST path id CDATA 's'>", &two("<g id='s'/>")));
        assert_drawn(&drawing(&two("<g id='s'/>")));
    }

    #[test]
    fn a_class_that_sets_a_marker_in_or_around_one_is_too_much() {
        let two = "<marker id='a'/><marker id='b'><path/></marker>";
        let sheet = "<style>.m{marker-mid:url(#a)}</style>";
        for inside in [
            two.replace("<path/>", "<path class='m'/>"),
            two.replace("<path/>", "<g class='x&#9;m'><path/></g>"),
            two.replace("id='b'", "id='b' class='m'"),
            format!("<g class='m'><g>{two}</g></g>"),
            format!("{two}<path><set attributeName='class' to='m'/></path>"),
        ] {
            assert_too_much(&drawing(&format!("{sheet}{inside}")));
            assert_too_much(&drawing(&format!("{inside}{sheet}")));
        }
        assert_too_much(&declaring("<!ENTITY a 'm'>", &format!("{sheet}{two}<path class='&a;'/>")));
        assert_too_much(&declaring("<!ATTLIST path class CDATA 'm'>", &format!("{sheet}{two}")));
    }

    #[test]
    fn a_sheet_that_sets_a_marker_in_another_way_than_by_plain_classes_is_too_much() {
        for sheet in [
            "path{SET}",
            "*{SET}",
            "#a{SET}",
            ".a path{SET}",
            ".a>.b{SET}",
            ".a.b{SET}",
            ".a:first-child{SET}",
            ".a,path{SET}",
            ".a,{SET}",
            ".a[x]{SET}",
            "@media all{.a{SET}}",
            "@font-face{} .a{SET}",
            ".a{.b{SET}}",
            ".a{fill:red;path{SET}}",
            ".\\61{SET}",
            ".a{m\\61rker:url(#a)}",
            ".a{SET",
            "x;.a{SET}",
            ".a{x:[}];SET}",
            ".a{x:(});SET}",
            ".a{x:url(});SET}",
            ".a{x:'}';SET} path{x:'",
            ".a{x:\"\n} path{SET} .b{x:\"}",
            "/*.a{x:'*/ path{SET} /*'}*/",
            ".a{x:url(/*)} path{SET} .b{x:url(*/)}",
        ] {
            let sheet = sheet.replace("SET", "marker-mid:url(#a)");
            assert_too_much(&drawing(&format!("<style>{sheet}</style><marker id='a'/><marker/>")));
        }
    }

    #[test]
    fn an_address_of_any_type_but_a_picture_or_a_font_is_too_much() {
        for kind in [
            "application/x-unknown-content-type",
            "application/x-unknown-content-type;x=font/woff",
            "APPLICATION/X-unknown-content-type",
            "",
            ";charset=utf-8",
            "text/plain",
            "text/",
            "x",
            "image",
            "application/xml",
            "application/xhtml+xml",
            "application/octet-stream2",
            "image/svg+xml",
            "font/svg",
            "font/css",
        ] {
            let address = format!("data:{kind};base64,AAAA");
            for inside in [
                format!("<style>@import url(\"{address}\");</style>"),
                format!("<style>@import url( {address});</style>"),
                format!("<style>@import '{address}';</style>"),
                format!("<style>@import '{}';</style>", address.replacen('d', "\\64 ", 1)),
                format!("<rect style='fill:url({address})'/>"),
                format!("<rect mask='url({address})'/>"),
                format!("<image href=' {address}'/>"),
                format!("<h:link xmlns:h='http://www.w3.org/1999/xhtml' rel='stylesheet' href='{address}'/>"),
                format!("<image><set attributeName='href' to='{address}'/></image>"),
            ] {
                assert_too_much(&drawing(&inside));
            }
            assert_too_much(&format!("<?xml-stylesheet href=\"{address}\"?>{}", drawing("")));
            assert_too_much(&declaring(&format!("<!ENTITY a '{address}'>"), ""));
        }
    }

    #[test]
    fn what_is_no_xml_is_said_with_its_line() {
        for (text, line) in [
            ("<svg>\n<g>\n</svg>", 3),
            ("<svg>\n<g>\n", 3),
            ("<svg\n", 1),
            ("<svg>\n<g a=b/></svg>", 2),
            ("<svg>\n\n<use href='#a' x/></svg>", 3),
            ("<svg>&a</svg>", 1),
        ] {
            assert_eq!(check_svg(text), Err(NotDrawn::Invalid { line }), "{text}");
        }
    }

    #[test]
    fn a_document_type_that_is_not_understood_is_no_xml() {
        for doctype in [
            "svg [<!ENTITY a 'b'>",
            "svg [<!ENTITY a 'b>]",
            "svg [<!ENTITY a 'b'>] more",
            "svg [words]",
            "svg [<!-- a ]",
            "svg [<g/>]",
            "svg [%a]",
            "svg SYSTEM 'a",
            "svg SYSTEM 'a [",
            "svg > [ ]",
        ] {
            assert_eq!(subset::check(doctype), Err(FAULT), "{doctype}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_drawing_without_copies_is_drawn_whatever_its_length() {
        assert_drawn("<svg/>");
        assert_drawn(
            "\u{feff}<?xml version='1.0'?>\n<svg xmlns='http://www.w3.org/2000/svg'><title>a &amp; b</title></svg>\n",
        );
        assert_drawn(&drawing(&"<path id='a' d='M0 0'/>".repeat(200_000)));
    }

    #[test]
    fn icons_copied_some_hundred_times_are_drawn() {
        let icons: Vec<String> =
            (0..50).map(|icon| format!("<symbol id='i{icon}'><path d='M0 0'/></symbol>")).collect();
        let copies: Vec<String> =
            (0..500).map(|copy| format!("<use xlink:href='#i{}' x='{copy}'/>", copy % 50)).collect();
        assert_drawn(&drawing(&format!("<defs>{}</defs>{}", icons.concat(), copies.concat())));
        assert_drawn(&drawing(&levels(4, |name| format!("<use href='#{name}' xlink:href='#{name}'/>"))));
    }

    #[test]
    fn names_that_are_not_sure_matter_not_where_nothing_is_copied() {
        assert_drawn(&declaring("<!ATTLIST g id CDATA #IMPLIED>", "<g/><image href='a.png'/>"));
        assert_drawn(&declaring("<!ATTLIST set attributeName CDATA 'x'>", "<marker/><rect><set to='5'/></rect>"));
        assert_drawn(&drawing("<rect><set attributeName='id' to='a'/></rect><marker/><marker/>"));
    }

    #[test]
    fn a_use_that_leads_nowhere_or_to_itself_copies_nothing() {
        assert_drawn(&drawing("<use/><use href=''/><use href='#nothing'/><use href='a.svg'/>"));
        assert_drawn(&drawing(&levels(6, |name| format!("<use href='#nothing' xlink:href='#{name}'/>"))));
        assert_drawn(&drawing("<g id='a'><g id='b'><use href='#a'/></g></g>"));
    }

    #[test]
    fn the_entities_of_a_drawing_program_are_drawn() {
        let subset = "\n<!ENTITY ns_svg \"http://www.w3.org/2000/svg\">\n<!ENTITY ns_x \"http://www.w3.org/1999/xlink\">\n\
                      <!-- it's > here ]> -->\n<!ELEMENT a (#PCDATA)>\n<!ATTLIST svg\n xmlns:x CDATA #FIXED \"&ns_x;\"\n\
                      viewBox CDATA #IMPLIED>\n%more;\n";
        let text = format!(
            "<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" 'http://www.w3.org/a>b' [{subset}] >\n\
             <svg xmlns=\"&ns_svg;\" xmlns:x=\"&ns_x;\"><g id=\"a\"/><use x:href=\"#a\"/></svg>"
        );
        assert_drawn(&text);
        assert_drawn("<!DOCTYPE svg PUBLIC '-//W3C//DTD SVG 1.1//EN' \"http://www.w3.org/a>[b\"><svg/>");
        assert_drawn("<!DOCTYPE svg><svg/>");
    }

    #[test]
    fn a_picture_in_an_address_and_an_animation_are_drawn() {
        assert_drawn(&drawing("<image href='data:image/png;base64,AAAA,svg'/><image href='svg.png'/>"));
        assert_drawn(&drawing("<g id='a'/><use href='#a'><animate attributeName='x' to='5'/></use>"));
        // Nothing is copied, so no name matters.
        assert_drawn(&drawing("<image href='a.png'><set attributeName='href' to='b.png'/></image>"));
    }

    #[test]
    fn the_address_of_a_picture_or_a_link_does_not_matter_beside_a_copy() {
        let copy = "<g id='a'/><use href='#a'/>";
        for other in [
            "<image xlink:href='data:image/png;base64,iVBORw0K&#10;GgoAAAAN&#13;&#10;SUhEUgAA'/>",
            "<image href='data:image/png;base64,iVBORw0K&#xA;GgoAAAAN'/>",
            "<a href='old.html#%ff'><rect/></a>",
        ] {
            assert_drawn(&drawing(&format!("{other}{copy}")));
        }
    }

    #[test]
    fn a_drawing_with_an_embedded_picture_or_font_is_drawn() {
        for value in [
            "url(data:font/woff2;base64,d09GMgABAAAAAsvg+css/svg)",
            "url('data:application/x-font-ttf;charset=utf-8;base64,AAAA') format('truetype')",
            "url(data:image/png;base64,iVBORw0KGgo=)",
            "url(a.svg#data) url(#svg)",
        ] {
            let attribute = value.replace('\'', "&#39;");
            assert_drawn(&drawing(&format!(
                "<style>@font-face{{font-family:a;src:{value}}} .data:hover,.svg{{}}</style>\
                 <style><![CDATA[a > b{{content:'\\201c'}}]]></style><rect style='fill:{attribute}' mask='{attribute}'/>"
            )));
        }
        assert_drawn(&drawing("<image href='data:image/jpeg;base64,/9j/'/><desc>data:image/svg+xml,</desc>"));
        assert_drawn(&format!("<?xml-stylesheet type='text/css' href='svg.css'?>{}", drawing("")));
    }

    #[test]
    fn the_styles_that_a_drawing_program_keeps_in_entities_are_drawn() {
        assert_drawn(&declaring(
            "<!ENTITY st0 'fill:none;stroke:#fff;'><!ENTITY st1 'fill:#000;'>",
            "<path style='&st0;&st1;' transform='scale(2)'/>",
        ));
    }

    #[test]
    fn a_diagram_whose_classes_set_its_markers_is_drawn() {
        assert_drawn(&drawing(DIAGRAM));
        assert_drawn(&drawing(&DIAGRAM.replace("<![CDATA[", "<!--").replace("]]>", "-->")));
        let hidden = DIAGRAM.replace("<![CDATA[", "&#60;!--").replace("]]>", "--&#62;");
        assert_drawn(&drawing(&hidden));
        assert_drawn(&drawing(&copied_markers(2, |_| "class='a' marker-mid='none'".to_owned())));
    }

    #[test]
    fn words_about_data_are_no_address() {
        assert_drawn(&drawing(
            "<style>.data:hover,.a{fill:red} .metadata{}</style>\
             <g id='data:1' class='data: x' aria-label='Sales (data: 2020, 2021)' xmlns:i='i' i:label='Data: a, b'>\
             <title>data:text/css,</title><path data-name='metadata: x'/></g>",
        ));
    }

    #[test]
    fn every_type_of_a_picture_or_a_font_is_drawn() {
        for kind in [
            "image/png",
            "IMAGE/jpeg",
            "image/x-icon",
            "font/woff2",
            "font/ttf;charset=utf-8",
            "application/font-woff",
            "application/x-font-ttf",
            "application/vnd.ms-fontobject",
            "application/octet-stream",
        ] {
            assert_drawn(&drawing(&format!(
                "<style>@font-face{{src:url(data:{kind};base64,AAAA)}}</style><image href='data:{kind};base64,AAAA'/>"
            )));
        }
    }

    #[test]
    fn plain_markers_are_drawn() {
        let ends = |name: &str| format!("<path d='M0 0L9 9' marker-start='url(#{name})' marker-end='url(#{name})'/>");
        let one = "<marker id='a'><path d='M0 0'/></marker>";
        assert_drawn(&drawing(&format!("<defs>{one}</defs>{}", ends("a").repeat(100))));
        let several = format!("<defs>{one}<marker id='b' markerWidth='3'><circle r='1'/></marker></defs>");
        assert_drawn(&drawing(&format!(
            "<style>.marker{{fill:red}} #marker-end, marker path{{stroke:red}} path{{marker:none}}</style>\
             {several}<g>{}{}</g><path style='fill:none;marker-end:url(#b)'/>",
            ends("a"),
            ends("b")
        )));
        // As one drawing program writes each of its own.
        assert_drawn(&drawing(&markers(3, |_| {
            "<path style='fill:red;marker-start:none' marker-end='none'/><g style='marker: none !important'/>"
                .to_owned()
        })));
        // One alone holds no other, whatever sets it.
        assert_drawn(&drawing(&format!("<style>.a{{marker-end:url(#a)}}</style>{one}<path class='a'/>")));
    }
}

mod properties {
    use proptest::prelude::*;

    use super::*;

    /// A text that is likely to be read further than its first character.
    fn a_drawing() -> impl Strategy<Value = String> {
        let piece = prop_oneof![
            Just("<g id='a'>"),
            Just("</g>"),
            Just("<use href='#a'/>"),
            Just("<!DOCTYPE svg ["),
            Just("]>"),
            Just("<!ENTITY a '"),
            Just("'>"),
            Just("<!--"),
            Just("-->"),
            Just("&a;"),
            Just("&#60;"),
            Just("<![CDATA["),
            Just("]]>"),
            Just("<?a"),
            Just("?>"),
            Just("%a;"),
            Just("\""),
            Just("é\u{0}"),
            Just("<!ATTLIST g id"),
        ];
        prop::collection::vec(piece, 0..24).prop_map(|pieces| pieces.concat())
    }

    proptest! {
        #[test]
        fn any_text_is_answered(text in prop_oneof![".*", a_drawing()]) {
            let _answer = check_svg(&text);
            let _answer = check_svg(&drawing(&text));
            let _answer = subset::check(&text);
        }
    }
}
