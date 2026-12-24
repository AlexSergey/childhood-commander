use std::cell::RefCell;
use std::path::Path;

use commander_core::ADDRESS_LENGTH;
use html5ever::tokenizer::{TagKind, Token, TokenSink, TokenSinkResult};
use proptest::prelude::*;

use super::*;
use crate::limits::Reading;
use crate::sink::go_on_after;

const LINKS_AT: &str = "view://localhost/00000000000000000000000000000000/l/";
const HOSTILE: [&str; 3] = [
    include_str!("../../../fixtures/viewer/hostile.html"),
    include_str!("../../../fixtures/viewer/hostile-refresh.html"),
    include_str!("../../../fixtures/viewer/hostile-base.html"),
];

/// The tags that are never written.
const DROPPED: [&str; 30] = [
    "animate",
    "animatemotion",
    "animatetransform",
    "applet",
    "base",
    "basefont",
    "bgsound",
    "discard",
    "embed",
    "fencedframe",
    "form",
    "frame",
    "frameset",
    "iframe",
    "isindex",
    "listing",
    "meta",
    "noembed",
    "noframes",
    "noscript",
    "object",
    "plaintext",
    "portal",
    "script",
    "selectedcontent",
    "set",
    "xmp",
    // A `link` that is no style sheet, and two names that break out of a tag.
    "link",
    "a\"b",
    "a<b",
];

/// Every element of HTML, those of old pages too, and the two that hold another language.
#[rustfmt::skip]
const NAMES: [&str; 150] = [
    "a", "abbr", "acronym", "address", "applet", "area", "article", "aside", "audio", "b", "base", "basefont", "bdi",
    "bdo", "bgsound", "big", "blink", "blockquote", "body", "br", "button", "canvas", "caption", "center", "cite",
    "code", "col", "colgroup", "command", "content", "data", "datalist", "dd", "del", "details", "dfn", "dialog", "dir",
    "div", "dl", "dt", "em", "embed", "fencedframe", "fieldset", "figcaption", "figure", "font", "footer", "form",
    "frame", "frameset", "h1", "h2", "h3", "h4", "h5", "h6", "head", "header", "hgroup", "hr", "html", "i", "iframe",
    "image", "img", "input", "ins", "isindex", "kbd", "keygen", "label", "legend", "li", "link", "listing", "main",
    "map", "mark", "marquee", "math", "menu", "menuitem", "meta", "meter", "multicol", "nav", "nextid", "nobr",
    "noembed", "noframes", "noscript", "object", "ol", "optgroup", "option", "output", "p", "param", "picture",
    "plaintext", "portal", "pre", "progress", "q", "rb", "rp", "rt", "rtc", "ruby", "s", "samp", "script", "search",
    "section", "select", "selectedcontent", "shadow", "slot", "small", "source", "spacer", "span", "strike", "strong",
    "style", "sub", "summary", "sup", "svg", "table", "tbody", "td", "template", "textarea", "tfoot", "th", "thead",
    "time", "title", "tr", "track", "tt", "u", "ul", "var", "video", "wbr", "xmp",
];

/// The attributes that are never written.
const DROPPED_ATTRIBUTES: [&str; 21] = [
    "onclick",
    "onload",
    "onbegin",
    "onanything",
    "srcdoc",
    "ping",
    "target",
    "formaction",
    "action",
    "download",
    "nonce",
    "integrity",
    "crossorigin",
    "manifest",
    "xml:base",
    "http-equiv",
    "attributionsrc",
    "imagesrcset",
    "shadowrootadoptedstylesheets",
    "other:href",
    "a\"b",
];

fn safe(html: &str) -> SafePage {
    make_safe(html, Path::new("page.html"), LINKS_AT).unwrap()
}

/// The page made of `html`, without what stands before every page.
fn body(html: &str) -> String {
    safe(html).html.strip_prefix("<meta charset=\"utf-8\">").unwrap().to_owned()
}

#[derive(Debug)]
enum Piece {
    Start(String, Vec<(String, String)>),
    /// An end tag, and how many attributes it has.
    End(String, usize),
    /// Text, and the raw element it stands in.
    Text(Option<String>, String),
    /// A comment or a document type.
    Aside,
}

/// Reads a page as the tokenizer reads it, and keeps what it finds.
#[derive(Default)]
struct Reader(RefCell<(Option<String>, Vec<Piece>)>);

impl TokenSink for Reader {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let (raw, pieces) = &mut *self.0.borrow_mut();
        match token {
            Token::TagToken(tag) if tag.kind == TagKind::StartTag => {
                let attributes = tag.attrs.iter().map(|each| (each.name.local.to_string(), each.value.to_string()));
                pieces.push(Piece::Start(tag.name.to_string(), attributes.collect()));
                let go_on = go_on_after(&tag.name);
                *raw = (go_on != TokenSinkResult::Continue).then(|| tag.name.to_string());
                return go_on;
            }
            Token::TagToken(tag) => {
                *raw = None;
                pieces.push(Piece::End(tag.name.to_string(), tag.attrs.len()));
            }
            // A text comes in parts, and what a `<` opens is told by the next one.
            Token::CharacterTokens(text) => match pieces.last_mut() {
                Some(Piece::Text(of, before)) if *of == *raw => before.push_str(&text),
                _ => pieces.push(Piece::Text(raw.clone(), text.to_string())),
            },
            Token::CommentToken(_) | Token::DoctypeToken(_) => pieces.push(Piece::Aside),
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

fn read(html: &str) -> Vec<Piece> {
    let tokenizer = Tokenizer::new(Reader::default(), TokenizerOpts::default());
    let input = BufferQueue::default();
    input.push_back(StrTendril::from_slice(html));
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0.into_inner().1
}

/// Gives a page to the builder as the tokenizer reads it.
struct Built(Builder);

impl TokenSink for Built {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        match self.0.read(token) {
            TokenSinkResult::RawData(kind) => TokenSinkResult::RawData(kind),
            _ => TokenSinkResult::Continue,
        }
    }
}

fn built(html: &str) -> Builder {
    let tokenizer = Tokenizer::new(Built(Builder::new(false)), TokenizerOpts::default());
    let input = BufferQueue::default();
    input.push_back(StrTendril::from_slice(html));
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0
}

/// Every attribute of `html`, with the name of its tag.
fn attributes(html: &str) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for piece in read(html) {
        if let Piece::Start(tag, attributes) = piece {
            found.extend(attributes.into_iter().map(|(name, value)| (tag.clone(), name, value)));
        }
    }
    found
}

/// The numbers written in `safe` as the address of a link, in their order.
fn numbers(safe: &SafePage) -> Vec<String> {
    attributes(&safe.html)
        .into_iter()
        .filter(|(_, name, _)| matches!(name.as_str(), "href" | "xlink:href"))
        .filter_map(|(_, _, value)| value.strip_prefix(LINKS_AT).map(str::to_owned))
        .collect()
}

fn assert_numbers_are_ours(safe: &SafePage) {
    assert_eq!(numbers(safe), (0..safe.links.len()).map(|each| each.to_string()).collect::<Vec<_>>());
}

/// The page without its numbered links. No attribute holds a `<` or a `>`, so a tag is told from a text by them.
fn without_numbers(safe: &SafePage) -> String {
    let without = |tag: &str| {
        (0..safe.links.len()).fold(tag.to_owned(), |tag, number| {
            let address = format!("href=\"{LINKS_AT}{number}\"");
            tag.replace(&format!(" xlink:{address}"), "").replace(&format!(" {address}"), "")
        })
    };
    let pieces = safe.html.split('<').map(|piece| match piece.split_once('>') {
        Some((tag, text)) => format!("{}>{text}", without(tag)),
        None => piece.to_owned(),
    });
    pieces.collect::<Vec<_>>().join("<")
}

/// No `<` of `style` starts a tag, wherever a browser reads it as markup.
fn assert_opens_nothing(style: &str) {
    for after in style.split('<').skip(1) {
        assert!(after.starts_with([' ', '\t', '\n', '\u{c}', '=']) || after.starts_with(char::is_numeric), "{style}");
        assert!(after.as_bytes().first().is_some_and(u8::is_ascii), "{style}");
    }
}

/// Nothing of the lists is in `safe`, however it is read, and it is made safe already.
fn assert_safe(safe: &SafePage) {
    let mut asides = 0;
    for piece in read(&safe.html) {
        match piece {
            Piece::Start(tag, attributes) => {
                let is_anew = matches!(tag.as_str(), "meta" | "link");
                assert!(is_anew || !DROPPED.contains(&tag.as_str()), "<{tag}>");
                for (name, value) in attributes {
                    assert!(!name.starts_with("on"), "{name}");
                    assert!(!DROPPED_ATTRIBUTES.contains(&name.as_str()), "{name}");
                    assert!(name != "rel" || tag != "link" || value == "stylesheet", "{value}");
                }
            }
            Piece::End(tag, _) => assert!(!DROPPED.contains(&tag.as_str()), "</{tag}>"),
            Piece::Text(Some(raw), text) if raw == "style" => assert_opens_nothing(&text),
            Piece::Text(raw, _) => assert!(!matches!(raw.as_deref(), Some("script" | "plaintext" | "xmp")), "{raw:?}"),
            Piece::Aside => asides += 1,
        }
    }
    assert!(asides <= 1);
    assert_numbers_are_ours(safe);

    let again = make_safe(&safe.html, Path::new("page.html"), LINKS_AT).unwrap();
    assert_eq!(again.html, without_numbers(safe));
    let left = (again.scripts, again.remote_images, again.remote_styles, again.frames, again.links.len());
    assert_eq!(left, (0, 0, 0, 0, 0));
    // A film of the folder keeps its address, though nothing plays it.
    assert!(again.media <= safe.media);
}

fn many(count: usize, each: impl Fn(usize) -> String) -> String {
    (0..count).map(each).collect()
}

/// An SVG in which `levels` of ten copies lie in each other: six are too much, and `mark` tells two of them apart.
fn copying(levels: usize, mark: &str) -> String {
    let level = |level: usize| {
        let inside = if level == 0 { "<path/>".to_owned() } else { format!("<use href='#l{}'/>", level - 1) };
        format!("<g id='l{level}'>{}</g>", inside.repeat(10))
    };
    format!("<svg xmlns='http://www.w3.org/2000/svg'>{}<!--{mark}--></svg>", many(levels, level))
}

fn in_percent(svg: &str) -> String {
    format!("data:image/svg+xml,{}", percent(svg.as_bytes()))
}

fn percent(bytes: &[u8]) -> String {
    let escapes: Vec<String> = bytes.iter().map(|byte| format!("%{byte:02X}")).collect();
    escapes.concat()
}

fn in_base64(svg: &str) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut written = String::from("data:image/svg+xml;base64,");
    for three in svg.as_bytes().chunks(3) {
        let bits = (0..3).fold(0, |bits, at| bits << 8 | usize::from(three.get(at).copied().unwrap_or(0)));
        for at in 0..4 {
            let digit = char::from(DIGITS[bits >> (18 - 6 * at) & 63]);
            written.push(if at > three.len() { '=' } else { digit });
        }
    }
    written
}

mod negative {
    use super::*;

    #[test]
    fn nothing_of_the_list_is_written() {
        for name in DROPPED {
            for (before, after) in [("", ""), ("<svg>", "</svg>"), ("<math><mtext>", "</mtext></math>")] {
                for tag in [name.to_owned(), name.to_ascii_uppercase()] {
                    for slash in ["", "/"] {
                        let safe = safe(&format!("{before}<{tag} a=b {slash}>x</{tag}>{after}y"));
                        assert_safe(&safe);
                        assert!(!safe.html.contains(&format!("<{name}")) || name == "meta", "{tag}: {}", safe.html);
                    }
                }
            }
        }
        for name in DROPPED_ATTRIBUTES {
            for tag in ["a", "img", "button", "video", "path", "mrow", "body", "template"] {
                for name in [name.to_owned(), name.to_ascii_uppercase()] {
                    assert_eq!(body(&format!("<{tag} {name}='x' id=y>")), format!("<{tag} id=\"y\">"));
                }
            }
        }
    }

    #[test]
    fn what_holds_a_program_goes_with_its_content() {
        for tag in ["script", "iframe", "frameset", "object", "applet", "portal", "fencedframe", "noembed", "noframes"]
        {
            assert_eq!(body(&format!("a<{tag}>b<p>c</p></{tag}>d")), "ad", "{tag}");
            assert_eq!(body(&format!("a<{tag}>b<p>c")), "a", "{tag} left open");
        }
        assert_eq!(body("a<object><object></object>b</object>c"), "ac");
        assert_eq!(body("a<object><script></object></script>b</object>c"), "ac");
        assert_eq!(body("a<embed>b<frame>c"), "abc");
    }

    #[test]
    fn every_link_but_a_style_sheet_is_dropped() {
        for kind in ["dns-prefetch", "preconnect", "prefetch", "preload", "modulepreload", "icon", "manifest", "other"]
        {
            for rel in [
                kind.to_owned(),
                kind.to_ascii_uppercase(),
                format!("stylesheet {kind}"),
                format!("{kind}\nstylesheet"),
                format!("stylesheet\t{kind}"),
            ] {
                assert_eq!(body(&format!("<link rel='{rel}' href='a.css'>")), "", "{rel}");
            }
        }
        for link in [
            "<link>",
            "<link href=a.css>",
            "<link rel=stylesheet>",
            "<link rel='stylesheet stylesheet' href=a>",
            "<link rel=stylesheet href=a.css disabled>",
            "<link rel=stylesheet href=//a disabled=''>",
        ] {
            let safe = safe(link);
            assert_eq!(safe.html, "<meta charset=\"utf-8\">", "{link}");
            assert_eq!(safe.remote_styles, 0, "{link}");
        }
        for href in
            ["http://a/b.css", "HTTPS://a", "//a/b.css", "\\\\a/b.css", "file:///b.css", " java\nscript:x", "view:a"]
        {
            let safe = safe(&format!("<link rel=stylesheet href='{href}'>"));
            assert!(!safe.html.contains("<link"), "{href}");
            assert_eq!(safe.remote_styles, 1, "{href}");
        }
    }

    #[test]
    fn a_ping_is_dropped() {
        assert_eq!(body("<a href='#a' ping='http://a/'>x</a>"), "<a href=\"#a\">x</a>");
        assert_eq!(body("<area href='#a' PING=b>"), "<area href=\"#a\">");
    }

    #[test]
    fn a_refresh_is_dropped_however_written() {
        for meta in [
            "<meta http-equiv=refresh content='0;url=http://a/'>",
            "<META HTTP-EQUIV=' refresh' CONTENT='0;url=http://a/'>",
            "<meta http-equiv='&#114;efresh' content=0>",
            "<meta name=viewport http-equiv=refresh content='0;url=http://a/'>",
            "<meta/http-equiv=refresh/content=0>",
            "<svg><meta http-equiv=refresh content=0></svg>",
            "<meta name=referrer content=unsafe-url>",
            "<meta name=viewport>",
            "<meta charset=utf-7>",
        ] {
            assert!(!body(meta).contains("meta"), "{meta}");
        }
        assert_eq!(
            body("<meta name=viewport http-equiv=refresh charset=utf-7 content=0>"),
            "<meta name=\"viewport\" content=\"0\">"
        );
    }

    #[test]
    fn a_scheme_is_found_through_controls_white_space_case_and_references() {
        for value in [
            "javascript:x",
            "java\tscript:x",
            "java\n\rscript:x",
            "\u{1}javascript:x",
            " \u{a0}javascript:x",
            "java\u{b}script\u{1f}:x",
            "&#106;avascript:x",
            "&#x6A&#x61;vascript&colon;x",
            "java&Tab;script&NewLine;:x",
            "JAVASCRIPT:x",
            "vbscript:x",
            "VBScript:x",
            "data:text/html,x",
            "da\nta:text/html,x",
            "data:x",
            "data:image/svg+xml,x",
        ] {
            for name in ["href", "xlink:href", "to", "values", "from", "other"] {
                let page = format!("<a {name}=\"{value}\">x</a>");
                assert_eq!(body(&page), "<a>x</a>", "{page}");
            }
        }
        for tag in ["img", "input", "source"] {
            assert_eq!(body(&format!("<{tag} src='data:text/html,x'>")), format!("<{tag}>"));
            assert_eq!(body(&format!("<{tag} srcset='data:text/html,x'>")), format!("<{tag}>"));
            assert_eq!(body(&format!("<{tag} srcset='data:image/png,x 1x, data:text/html,x 2x'>")), format!("<{tag}>"));
        }
        assert_eq!(body("<video src='data:image/png,x'></video>"), "<video></video>");
    }

    #[test]
    fn what_the_page_would_load_from_the_web_is_dropped() {
        let web = ["http://a/b", " HTTPS://a", "//a/b", "\\\\a\\b", "/\\a", "\\/a", "\t/\n/a", "ht\ntp:a", "&#47;/a"];
        for value in web {
            for (tag, name) in [
                ("img", "src"),
                ("img", "srcset"),
                ("input", "src"),
                ("mglyph", "src"),
                ("source", "srcset"),
                ("video", "poster"),
                ("body", "background"),
                ("td", "background"),
                ("div", "background"),
                ("image", "href"),
                ("image", "xlink:href"),
                ("use", "href"),
                ("feimage", "href"),
                ("cursor", "xlink:href"),
            ] {
                // A line end parts the addresses of a `srcset`: these are of the folder then.
                if name == "srcset" && value.trim().contains('\n') {
                    continue;
                }
                let safe = safe(&format!("<{tag} {name}='{value}'>"));
                assert!(safe.html.ends_with(&format!("<{tag}>")), "{tag} {name} {value:?}: {}", safe.html);
                assert_eq!(safe.remote_images, 1, "{tag} {name} {value:?}");
                assert_eq!(safe.links.len(), 0);
            }
            for page in [
                format!("<video src='{value}'>"),
                format!("<audio src='{value}'>"),
                format!("<source src='{value}'>"),
                format!("<track src='{value}'>"),
                format!("<q cite='{value}'>"),
                format!("<img longdesc='{value}'>"),
                format!("<img usemap='{value}'>"),
                format!("<svg><font-face-uri xlink:href='{value}'>"),
                format!("<svg><linearGradient href='{value}'>"),
                format!("<svg><mpath xlink:href='{value}'>"),
                format!("<svg><filter href='{value}'>"),
                format!("<model environmentmap='{value}'>"),
                format!("<video data='{value}'>"),
                format!("<p unknown='{value}'>"),
            ] {
                let safe = safe(&page);
                assert_eq!(attributes(&safe.html).len(), 1, "{page}: {}", safe.html);
                assert_eq!((safe.remote_images, safe.links.len()), (0, 0), "{page}");
            }
        }
        for value in ["file:///a", "view://localhost/a", "blob:a", "ftp://a/b", "c:\\a"] {
            let safe = safe(&format!("<img src='{value}'>"));
            assert!(safe.html.ends_with("<img>"), "{value}");
            assert_eq!(safe.remote_images, 0, "{value}");
        }
    }

    #[test]
    fn one_address_on_the_web_drops_a_set_of_pictures() {
        for set in ["a.png, http://a/b 2x", "a.png 1x,//a/b", "//a/b", "a.png 1x,\n\t\\\\a", "a.png (x, http:b) 2x"] {
            let safe = safe(&format!("<img srcset='{set}' src='http://a/'>"));
            assert!(safe.html.ends_with("<img>"), "{set}: {}", safe.html);
            assert_eq!(safe.remote_images, 1, "{set}");
        }
    }

    #[test]
    fn a_tag_with_a_name_that_breaks_out_is_dropped() {
        for name in ["a<b", "a\"b", "a'b", "a\0b", "a=b", "a:b", "a_b", "aé", "script\0", "a\u{1}"] {
            assert_eq!(body(&format!("1<{name} id=x>2</{name}>3")), "123", "{name:?}");
        }
    }

    #[test]
    fn an_attribute_with_a_name_that_breaks_out_is_dropped() {
        for name in ["a<b", "a\"b", "a'b", "a\0b", "@a", "\"", "'", "<", "=a", "1a", "-a", "aé", "a\u{1}", "`"] {
            assert_eq!(body(&format!("<p {name}=x id=y>")), "<p id=\"y\">", "{name:?}");
        }
    }

    #[test]
    fn a_name_is_never_written_twice() {
        assert_eq!(body("<p id=a ID=b id=c>"), "<p id=\"a\">");
        assert_eq!(body("<a href='#a' href='javascript:x'>x</a>"), "<a href=\"#a\">x</a>");
        assert_eq!(body("<a href='javascript:x' href='#a'>x</a>"), "<a>x</a>");
    }

    #[test]
    fn a_style_in_svg_holds_no_markup() {
        for (before, after) in [
            ("<svg>", "</svg>"),
            ("<svg/>", ""),
            ("<math>", "</math>"),
            ("<svg><foreignObject>", "</foreignObject></svg>"),
            ("<math><annotation-xml encoding='text/html'>", "</annotation-xml></math>"),
            ("<select>", "</select>"),
            ("<table>", "</table>"),
            ("<template>", "</template>"),
        ] {
            for tag in ["style", "style/"] {
                let safe = safe(&format!("{before}<{tag}><img src=x onerror=y></x><!--</style>{after}"));
                assert_safe(&safe);
                assert!(
                    safe.html.contains("<style>\\3c img src=x onerror=y>\\3c /x>\\3c !--</style>"),
                    "{}",
                    safe.html
                );
            }
        }
    }

    /// The addresses of drawings that are never given to a browser.
    fn dear_drawings() -> Vec<String> {
        let six = copying(6, "");
        let wide: Vec<u8> = six.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let wide = percent(&wide);
        vec![
            in_percent(&six),
            in_base64(&six),
            in_base64(&six).trim_end_matches('=').to_owned(),
            in_percent(&six).replace("data:image/svg+xml", "DATA:image/SVG+XML;charset=utf-8"),
            in_percent(&six).replace("svg+xml", "%73vg+xml"),
            // Drawn up to the fault by some browsers.
            in_percent(&six.replace("</svg>", "<g")),
            // Not decoded, or not surely.
            format!("data:image/svg+xml,{wide}"),
            format!("data:image/svg+xml;charset=utf-16le,{wide}"),
            in_base64(&six).replace("base64,", "base64,*"),
            in_base64(&six).replace(";base64", ";base64;x=y"),
            in_percent(&six.replace("<svg", "<?xml version='1.0' encoding='iso-2022-jp'?><svg")),
            in_percent(&copying(1, "").replace("<path/>", "\u{e9}")).replace("%C3%A9", "%E9"),
            // It holds another, or markers in markers.
            in_percent("<svg><image href='data:image/svg+xml,x'/></svg>"),
            in_percent("<svg><marker/><marker><path marker-mid='url(#a)'/></marker></svg>"),
        ]
    }

    #[test]
    fn a_picture_that_is_a_dear_drawing_loses_its_address() {
        for address in dear_drawings() {
            for (tag, written) in [
                (format!("<img src=\"{address}\">"), "<img>"),
                (format!("<img src=\" {address}\">"), "<img>"),
                (format!("<img srcset=\"a.png 1x,{address} 2x\">"), "<img>"),
                (format!("<img srcset=\"{address}, a.png 2x\">"), "<img>"),
                (format!("<input src=\"{address}\">"), "<input>"),
                (format!("<svg><image href=\"{address}\"/></svg>"), "<svg><image/></svg>"),
                (format!("<svg><image xlink:href=\"{address}\"/></svg>"), "<svg><image/></svg>"),
            ] {
                assert_eq!(body(&tag), written, "{tag}");
            }
        }
        let quoted = copying(6, "").replace('#', "%23");
        assert_eq!(body(&format!("<img src=\"data:image/svg+xml,{quoted}\">")), "<img>");
        assert_eq!(body(&format!("<img src=\"data:image/svg+xml;utf8,{}\">", copying(6, "#"))), "<img>");
    }

    #[test]
    fn a_style_that_holds_a_dear_drawing_is_left_out() {
        for address in dear_drawings() {
            for value in [
                format!("url({address})"),
                format!("url( '{address}' )"),
                format!("url(\"{address}\")"),
                format!("image-set('a.png' 1x, '{address}' 2x)"),
                format!("url({})", address.replacen('a', "\\61 ", 1)),
                format!("url({})", address.replacen(':', "\\3A", 1)),
                format!("url('{}')", address.replacen("image", "im\\\nage", 1)),
                format!("url(data:image/png;base64,AA) '\\'' url({address})"),
            ] {
                let page = format!("<style>p {{ background: {value} }}</style><p>x");
                assert_eq!(body(&page), "<style></style><p>x", "{page}");
                let value = value.replace('"', "&quot;");
                assert_eq!(body(&format!("<p style=\"background: {value}\">x")), "<p>x", "{value}");
                assert_eq!(body(&format!("<svg><g mask=\"{value}\"/></svg>")), "<svg><g/></svg>", "{value}");
            }
        }
    }

    /// In a drawing a browser reads the references of a `style`, and outside of one it does not.
    #[test]
    fn a_reference_in_a_style_is_read_in_one_way() {
        for (style, written) in [
            ("&#100;ata", "\\26 #100;ata"),
            ("&#x64;", "\\26 #x64;"),
            ("&#X64;", "\\26 #X64;"),
            ("&colon;", "\\26 colon;"),
            ("url(a?b=1&c=2)", "url(a?b=1\\26 c=2)"),
            ("\\&lt;", "\\26 lt;"),
            (
                ".a { &:hover { } & b { } &.c { } && { } &#id { } }",
                ".a { &:hover { } & b { } &.c { } && { } &#id { } }",
            ),
        ] {
            for (before, after) in [("", ""), ("<svg>", "</svg>")] {
                let page = format!("{before}<style>{style}</style>{after}");
                assert_eq!(body(&page), format!("{before}<style>{written}</style>{after}"));
            }
        }
    }

    #[test]
    fn drawings_that_copy_too_much_together_are_left_out_from_there_on() {
        let page = |count| many(count, |each| format!("<img src=\"{}\">", in_percent(&copying(4, &each.to_string()))));
        assert_eq!(body(&page(4)).matches("src=").count(), 4);
        let left = body(&page(30));
        let kept = left.matches("src=").count();
        assert!((4..12).contains(&kept), "{kept}");
        assert_eq!(left.matches("<img").count(), 30);
        let styles = many(30, |each| format!("<p style=\"src:url({})\">", in_base64(&copying(4, &each.to_string()))));
        assert_eq!(body(&styles).matches("style=").count(), kept);
    }

    /// Each begins an address that ends with the text.
    #[test]
    fn addresses_in_each_other_are_no_long_work() {
        let style = format!("<style>{})</style>", "(data:image/svg+xml,".repeat(200_000));
        assert_eq!(body(&style), "<style></style>");
        let set = format!("<img srcset='{}'>", "data:image/svg+xml,".repeat(200_000));
        assert_eq!(body(&set), "<img>");
    }

    #[test]
    fn a_marker_in_a_page_holds_no_other() {
        const NONE: &str = "marker-start=\"none\" marker-mid=\"none\" marker-end=\"none\"";
        for (inside, written) in [
            ("<path marker-mid='url(#a)' d='M0 0'/>", "<path d=\"M0 0\"/>"),
            ("<g><path MARKER-START='url(#a)' marker-end='url(#a)'/></g>", "<g><path/></g>"),
            ("<path style='marker:url(#a)'/><path style='fill:red'/>", "<path/><path style=\"fill:red\"/>"),
            ("<path style='m\\61rker:url(#a)'/>", "<path/>"),
            ("<use href='#a' x='1'/>", "<use x=\"1\"/>"),
            (
                "<foreignObject><div></marker><svg><path marker-mid='url(#a)'/></svg></div></foreignObject>",
                "<foreignObject><div></marker><svg><path/></svg></div></foreignObject>",
            ),
        ] {
            let page = format!("<svg><marker id='b'>{inside}</marker><path marker-mid='url(#b)'/></svg>");
            let written =
                format!("<svg><marker id=\"b\" {NONE}>{written}</marker><path marker-mid=\"url(#b)\"/></svg>");
            assert_eq!(body(&page).to_lowercase(), written.to_lowercase(), "{page}");
        }
        assert_eq!(
            body("<svg><marker marker-mid='url(#a)' style='marker-mid:url(#a)' /></svg>"),
            format!("<svg><marker {NONE}/></svg>")
        );
    }

    #[test]
    fn a_sign_in_a_style_that_could_open_a_tag_is_escaped() {
        for (style, written) in [
            ("<", "\\3c "),
            ("a<", "a\\3c "),
            ("<<1", "\\3c <1"),
            ("<a", "\\3c a"),
            ("<!", "\\3c !"),
            ("<?", "\\3c ?"),
            ("<\0a", "\\3c \u{fffd}a"),
            ("<é", "\\3c é"),
            ("<\u{a0}", "\\3c \u{a0}"),
            ("<\u{661}", "\\3c \u{661}"),
            ("<!--<!--", "\\3c !--"),
            ("<![CDATA[<![CDATA[]]>]]>", "\\3c ![CDATA[]]>"),
            // The sign is escaped already: a second backslash would be one of the text.
            (".\\<sm", ".\\3c sm"),
            ("\\\\<sm", "\\\\\\3c sm"),
            ("\\\\\\<sm", "\\\\\\3c sm"),
        ] {
            for (before, after) in [("", ""), ("<svg>", "</svg>")] {
                let safe = safe(&format!("{before}<style>{style}</style>{after}"));
                assert_safe(&safe);
                assert!(
                    safe.html.ends_with(&format!("{before}<style>{written}</style>{after}")),
                    "{style}: {}",
                    safe.html
                );
            }
        }
    }

    #[test]
    fn a_part_drawn_from_another_file_is_dropped() {
        for tag in ["use", "filter", "pattern", "linearGradient", "radialGradient", "mpath", "textPath", "tref"] {
            for name in ["href", "xlink:href"] {
                for value in
                    ["a.svg#b", "a.svg", "./#b", "?#b", "../a.svg#b", "\u{a0}#b", "data:image/svg+xml,x#b", "view:#b"]
                {
                    let safe = safe(&format!("<svg><{tag} {name}='{value}'>"));
                    assert_eq!(attributes(&safe.html).len(), 1, "{tag} {value}: {}", safe.html);
                }
            }
        }
    }

    /// Some browsers drop the character and find the element, and some do not.
    #[test]
    fn the_address_of_a_part_with_a_control_character_is_dropped() {
        for address in ["#a&#9;b", "#a%2&#10;0b", "#&#9;a", "#a&#1;"] {
            assert_eq!(body(&format!("<svg><use href='{address}'/></svg>")), "<svg><use/></svg>", "{address}");
        }
    }

    /// One browser reads such an address with U+FFFD and another as Latin-1, so it names two elements.
    #[test]
    fn the_address_of_a_part_that_is_no_text_once_decoded_is_dropped() {
        for address in [
            "#g1%FF",
            "#%FF",
            "#%E9",
            "#a%80",
            "#%F0%9F",
            "#%C0%80",
            "#%ED%A0%80",
            "#%F4%90%80%80",
            "#&#xfffd;%FF",
            "#&#xe9;%FF",
            // Decoded once more these would be text.
            "#%C3%25A9",
            "#%C3%%419",
        ] {
            for name in ["href", "xlink:href"] {
                assert_eq!(body(&format!("<svg><use {name}='{address}'/></svg>")), "<svg><use/></svg>", "{address}");
            }
        }
        // What the other names is written, and counted.
        assert_eq!(body("<svg><use href='#%FF' xlink:href='#a'/></svg>"), "<svg><use xlink:href=\"#a\"/></svg>");
        let page =
            format!("<svg><g id=a>{}</g>{}", "<g/>".repeat(999), "<use href='#%FF' xlink:href='#a'/>".repeat(101));
        assert_eq!(make_safe(&page, Path::new("a"), ""), Err(TooDeep));
    }

    /// Nine levels of ten: never to be given to a browser.
    #[test]
    fn levels_named_by_what_is_no_text_copy_nothing() {
        for (end, escape) in [("&#xfffd;", "%FF"), ("&#xff;", "%FF"), ("&#xfffd;", "%C3")] {
            for name in ["href", "xlink:href"] {
                let level = |each: usize| {
                    format!("<g id='g{each}{end}'>{}</g>", format!("<use {name}='#g{}{escape}'/>", each + 1).repeat(10))
                };
                assert!(!body(&format!("<svg>{}</svg>", many(9, level))).contains("href"), "{name} {escape}");
            }
        }
    }

    #[test]
    fn what_is_raw_to_html_alone_holds_no_markup() {
        for tag in ["title", "textarea", "title/", "textarea/"] {
            let name = tag.trim_end_matches('/');
            assert_eq!(
                body(&format!("<svg><{tag}><img onerror=x></{name}></svg>")),
                format!("<svg><{name}>&lt;img onerror=x&gt;</{name}></svg>")
            );
        }
        for tag in ["xmp", "XMP", "xmp/"] {
            assert_eq!(
                body(&format!("<svg><{tag}><img onerror=x></xmp></svg>")),
                "<svg><pre>&lt;img onerror=x&gt;</pre></svg>"
            );
        }
        assert_eq!(
            body("<plaintext><img onerror=x></plaintext>"),
            "<pre>&lt;img onerror=x&gt;&lt;/plaintext&gt;</pre>"
        );
        assert_eq!(body("<textarea><b>x"), "<textarea>&lt;b&gt;x</textarea>");
    }

    #[test]
    fn a_style_that_is_not_closed_ends_the_page() {
        assert_eq!(body("<style>p { }<p>x"), "<style>p { }\\3c p>x</style>");
        assert_eq!(body("<style>p { }</sty"), "<style>p { }\\3c /sty</style>");
        assert_eq!(body("<style>"), "<style></style>");
    }

    #[test]
    fn a_script_that_is_not_closed_takes_the_rest() {
        let safe = safe("a<script>b<p>c</p><!-- </scrip>");
        assert_eq!(safe.html, "<meta charset=\"utf-8\">a");
        assert_eq!(safe.scripts, 1);
    }

    #[test]
    fn comments_and_instructions_are_dropped() {
        for aside in [
            "<!-- <b> -->",
            "<!-->",
            "<!--->",
            "<!x>",
            "<?php x ?>",
            "</ x>",
            "</>",
            "<![CDATA[x>",
            "<!DOCTYPE x>",
            "\0",
        ] {
            assert_eq!(body(&format!("<p>a{aside}b")), "<p>ab", "{aside:?}");
        }
        assert_eq!(body("<p>a<!-- b"), "<p>a");
        assert_eq!(body("<p>a<b title='x"), "<p>a");
    }

    #[test]
    fn element_513_is_too_deep() {
        for (before, tag, after) in [
            ("", "<div>", "x"),
            ("", "<b>", ""),
            ("<svg>", "<g>", ""),
            ("<svg>", "<td>", ""),
            ("<svg>", "<a>", ""),
            ("<svg>", "<source>", ""),
            ("<math>", "<mrow>", ""),
            ("", "<optgroup>", ""),
            ("", "<rt>", ""),
            ("", "<unknown>", ""),
        ] {
            let count = PAGE_DEPTH - usize::from(!before.is_empty());
            let page = |count: usize| format!("{before}{}{after}", tag.repeat(count));
            assert!(make_safe(&page(count), Path::new("a"), "").is_ok(), "{tag}");
            assert_eq!(make_safe(&page(count + 1), Path::new("a"), ""), Err(TooDeep), "{tag}");
        }
        // In a browser too each of these is deeper than the last.
        for page in [
            "<span><div></span>",
            "<b><div></b>",
            "<div><table><tr><td></div>",
            "<ul><li><p>",
            "<p><ul><li>",
            "<table><tr><td><b>",
            "<dl><dd>",
            "<li><ul>",
            "<svg><foreignObject><p></svg>",
            "<li><section>",
            "<optgroup><option>",
            "<math><annotation-xml encoding=text/html><p>",
        ] {
            assert_eq!(make_safe(&page.repeat(PAGE_DEPTH + 1), Path::new("a"), ""), Err(TooDeep), "{page}");
        }
        let level = "<div>".repeat(PAGE_DEPTH);
        assert_eq!(make_safe(&format!("{level}<svg/>"), Path::new("a"), ""), Err(TooDeep));
        assert_eq!(make_safe(&format!("{}</div>", "<div>".repeat(PAGE_DEPTH + 1)), Path::new("a"), ""), Err(TooDeep));
    }

    /// Pages of a few kilobytes from which a browser makes millions of elements.
    #[test]
    fn formats_that_a_browser_opens_again_and_again_are_too_deep() {
        let different = |before: &str, after: &str| many(1_000, |each| format!("{before}<b id=a{each}>x{after}"));
        let open = |tag: &str| many(500, |each| format!("<{tag} id=a{each}>"));
        let after = |start: String, unit: &str| start + &unit.repeat(400);
        for page in [
            different("<p>", ""),
            different("<p>", "</p>"),
            different("<li>", "</li>"),
            different("<li>", ""),
            different("<div>", "</div>"),
            different("<dt></dd>", "</dt>"),
            different("<rt>", "<rp></rt>"),
            different("<p><svg>", "</p>").replace("b id", "font size"),
            different("<table><tr><td>x</table><p>", "</p>"),
            // Below more than eight blocks a browser keeps the format, whatever its end tag says.
            many(1_000, |each| {
                format!("<section><b id=a{each}>{}</b>{}</section>", "<div>".repeat(9), "</div>".repeat(9))
            }) + &"<p>x</p>".repeat(100),
            many(1_000, |each| format!("<section><b id=a{each}><select></b></select></section><p>x</p>")),
            after(format!("<p>{}x</p>", open("b")), "<p>x</p>"),
            after(format!("<p><b id={}>x</p>", "a".repeat(300_000)), "<p>x</p>"),
            after(format!("<p>{}</p>", open("i")), "<p><br></p>"),
            after(format!("<p>{}<hr>", open("i")), "<p>x</p>"),
            after(format!("<section><button>{}<button></section>", open("u")), "<p>x</p>"),
            after(format!("<select>{}</select>", open("u")), "<p>x</p>"),
            many(1_000, |each| format!("<select><b id=a{each}><table></select>")) + &"<p>x</p>".repeat(1_000),
            many(1_000, |each| format!("<section><select><nobr id=a{each}></select></section>"))
                + &"<p>x</p>".repeat(1_000),
            different("<div>", "<select></div>").replacen("<div>", "<select><div>", 1),
            after(format!("<span><dialog>{}</span>", open("u")), "<p>x</p>"),
            after(format!("<table>{}", open("tt")), "<caption></caption>x"),
            after(format!("<table>{}", open("tt")), "<col>x"),
            after(format!("<table>{}", open("tt")), "<table>x"),
            after(format!("<li><menu>{}</li>", open("em")), "<p>x</p>"),
            after(format!("<div><math><desc>{}</div>", open("s")), "<p>x</p>"),
            after(
                format!("<math><annotation-xml encoding=text/html><section>{}</section>", open("s")),
                "<section>x</section>",
            ),
            // The end of a part of a table that nobody wrote ends the cell.
            many(1_000, |each| format!("<table><td></tbody><b id=a{each}></table>")) + &"<p>x</p>".repeat(1_000),
            many(1_000, |each| format!("<table><tbody><td></tr><b id=a{each}></table>")) + &"<p>x</p>".repeat(1_000),
            // After the eighth block the web view keeps the `i` before the `u`, and the standard after it.
            after(
                format!("<section><i><u>{}</i></section>x</i><table>x{}</u>", "<div>".repeat(8), open("b")),
                "<p>x</p>",
            ),
            // What is no cell to a browser keeps no format of the page out.
            after(format!("<p>{}</p><td>", open("b")), "<p>x</p>"),
            after(format!("<p>{}</p><section><svg><td/></svg></section><td>", open("b")), "<p>x</p>"),
            after(format!("<table><th><p>{}</p></td>", open("b")), "<p>x</p>"),
            after(format!("<table><tbody><tr><td><p>{}</p></thead>", open("b")), "<p>x</p>"),
            after(format!("<p>{}</p><section><select><table><td></select></section>", open("b")), "<p>x</p>"),
            after(format!("<table><td><p>{}</p><template><td></template></td>", open("b")), "x<tr>"),
            after(format!("<table><td><p>{}</p><marquee></td>", open("b")), "x<tr>"),
            // An element of `MathML` where most are of HTML: the end tag of what is around ends it.
            after(format!("<p>{}<math><mi><mglyph></mi></math></p>", open("b")), "<p>x</p>"),
            after(format!("<p>{}<math><mo><malignmark></mo></math></p>", open("b")), "<p>x</p>"),
            after(format!("<svg><var><section>{}</section>", open("b")), "<section>x</section>"),
            // Without a document type a table stands in the paragraph.
            after(format!("<p>{}<table></table>x</p>", open("b")), "<p>x</p>"),
            after(format!("<li>{}<button><li></li></button>x</li>", open("b")), "<p>x</p>"),
            after(format!("<dd>{}<button><dd></dd></button>x</dd>", open("b")), "<p>x</p>"),
            after(format!("<span>{}<button></span></button>x</span>", open("b")), "<p>x</p>"),
            after(format!("<span>{}<marquee></span></marquee>x</span>", open("b")), "<p>x</p>"),
            // No end tag of HTML, and no next item, passes a part of a drawing that holds HTML.
            after(format!("<span>{}<svg><desc></span></desc></svg>x</span>", open("b")), "<p>x</p>"),
            after(format!("<span>{}<svg><desc><svg><g></span></svg></desc></svg>x</span>", open("b")), "<p>x</p>"),
            after(format!("<li>{}<svg><title><li></li></title></svg>x</li>", open("b")), "<p>x</p>"),
            after(format!("<li>{}<math><mi><li></li></mi></math>x</li>", open("b")), "<p>x</p>"),
            after(format!("<span>{}<math><annotation-xml><mrow></span></math>x</span>", open("b")), "<p>x</p>"),
            after(format!("<ms>{}<math><ms></ms><ms><br></ms></math>x</ms>", open("b")), "<p>x</p>"),
            // In a drawing the end tag gets the name that the part has in SVG, which no element of HTML has.
            after(format!("<foreignobject>{}<svg></foreignobject>x<br></foreignobject>", open("b")), "<p>x</p>"),
            // Of the marks in the list of formats that of the `caption` goes with the `template`, and that of the
            // `template` stays.
            after(format!("<template><thead>{}<caption></template>", open("b")), "<p>x</p>"),
            after(
                format!("<p>{}<math><annotation-xml encoding=text/html></p></annotation-xml></math>x</p>", open("b")),
                "<p>x</p>",
            ),
        ] {
            assert_eq!(make_safe(&page, Path::new("a"), ""), Err(TooDeep), "{page:.120}");
        }
    }

    #[test]
    fn a_drawing_that_copies_itself_too_often_is_too_deep() {
        let level =
            |each: usize| format!("<g id=\"g{each}\">{}</g>", format!("<use href=\"#g{}\"/>", each + 1).repeat(10));
        let groups = |from: usize| (from..9).map(level).collect::<Vec<_>>().concat();
        let use_of = |id: &str, href: &str| {
            format!("<svg><g id='{id}'>{}</g>{}</svg>", "<g/>".repeat(999), format!("<use {href}/>").repeat(101))
        };
        for page in [
            format!("<svg>{}<g id=g9><path/></g></svg>", groups(0)),
            // The order of the groups, and svg elements apart, change nothing.
            format!(
                "<svg><g id=g9><path/></g></svg><svg>{}</svg><svg>{}</svg>",
                groups(4),
                (0..4).map(level).collect::<String>()
            ),
            use_of("a", "href='#a'"),
            use_of("a", "xlink:href=' #a '"),
            use_of("a b", "href='#a%20b'"),
            use_of("a%62", "href='#a%2562'"),
            use_of("a%62", "href='#a%62'"),
            use_of("ab", "href='#%61%62'"),
            use_of("a&#1;", "href='#a%01'"),
            use_of("a ", "href='#a%20'"),
            use_of("a ", "href='#a'"),
            use_of(" a", "xlink:href='#%20a'"),
            use_of("a&#10;", "href='#a%0A'"),
            use_of("a%20", "href='#a%2520'"),
            // A NUL and half of a pair are U+FFFD in both, and a sign that is no escape is itself.
            use_of("a&#0;", "href='#a&#xD800;'"),
            use_of("a\0", "href='#a%EF%BF%BD'"),
            use_of("a&#x80;", "href='#a%E2%82%AC'"),
            use_of("%G1", "href='#%25G1'"),
            use_of("%G1", "xlink:href='#%G1'"),
            use_of("%FF", "href='#%25FF'"),
            use_of("a%4", "href='#a%4'"),
            use_of("&#xe9;", "href='#%C3%A9'"),
            use_of("&#xfeff;a", "href='#%EF%BB%BFa'"),
            use_of("a#b", "href='#a%23b'"),
            // Nine levels of ten: never to be given to a browser.
            format!(
                "<svg>{}<g id='g9 '><path/></g></svg>",
                many(9, |each| {
                    format!("<g id='g{each} '>{}</g>", format!("<use href='#g{}%20'/>", each + 1).repeat(10))
                })
            ),
            // An `a` of the drawing is no format.
            use_of("a", "href='#a'").replace("<g id='a'>", "<a class=b id='a'>").replace("</g><use", "</a><use"),
            // The larger of two with one name, and a group inside another.
            use_of("a", "href='#a'").replace("<svg><g", "<svg><g id=a></g><g"),
            // A few elements of a great length.
            format!("<svg><path id=a d='{}'/>{}</svg>", "1".repeat(300_000), "<use href='#a'/>".repeat(400)),
            format!(
                "<svg><g id=a><text>{}</text></g>{}</svg>",
                "1&amp;".repeat(10_000),
                "<use href='#a'/>".repeat(400)
            ),
            format!("<svg><g id=a><style>{}</style></g>{}</svg>", "a{}".repeat(5_000), "<use href='#a'/>".repeat(400)),
            use_of("a", "href='#o'").replace("<svg>", "<svg><g id=o>").replacen("</g><use", "</g></g><use", 1),
            use_of("a", "href='#s'").replace("<svg>", "<svg id=s>").replacen("</g><use", "</g></svg><svg><use", 1),
            // What is of HTML or of `MathML` in a drawing is copied too.
            format!("<svg><desc><math><mi><mglyph></mi></math></desc>{}<g id=g9><path/></g></svg>", groups(0)),
            use_of("a", "href='#a'")
                .replace(&"<g/>".repeat(999), &format!("<foreignObject>{}</foreignObject>", "<br>".repeat(999))),
            use_of("a", "href='#a'")
                .replace(&"<g/>".repeat(999), &format!("<desc><math>{}</math></desc>", "<mi>1</mi>".repeat(999))),
            // Two of one name, of which the second names it.
            format!("<svg><g id=a>{}</g>{}</svg>", "<g/>".repeat(999), "<g id=a><use href='#a'/></g>".repeat(101)),
        ] {
            assert_eq!(make_safe(&page, Path::new("a"), ""), Err(TooDeep), "{page:.120}");
        }
    }

    #[test]
    fn elements_that_copy_each_other_are_too_deep() {
        for page in [
            "<svg><g id=a><use href=#b /></g><g id=b><use href=#a /></g></svg>".to_owned(),
            "<svg><g id=a><use href=#b /></g><g id=b><use href=#c /></g><g id=c><use href=#a /></g></svg>".to_owned(),
            "<svg><g id=a><g id=b><use href=#a /></g></g><use href=#b /></svg>".to_owned(),
            format!(
                "<svg>{}<g id=x>{}<use href=#y /></g><g id=y><use href=#x /></g></svg>",
                "<use href=#y />".repeat(1_000),
                "<path/>".repeat(1_000)
            ),
        ] {
            assert_eq!(make_safe(&page, Path::new("a"), ""), Err(TooDeep), "{page:.120}");
        }
        // One that names itself is drawn once, and copied with what it holds.
        let itself =
            format!("<svg><g id=a>{}<use href=#a /></g>{}</svg>", "<g/>".repeat(999), "<use href=#a />".repeat(101));
        assert_eq!(make_safe(&itself, Path::new("a"), ""), Err(TooDeep));
    }

    /// The standard has a list of the elements that no end tag of another passes. An element that is a wall to the builder
    /// and to no browser hides what the browser opens again.
    #[test]
    fn no_name_is_a_wall_that_is_none_to_a_browser() {
        #[rustfmt::skip]
        let walls = [
            "address", "article", "aside", "blockquote", "button", "center", "dd", "details", "dir", "div", "dl", "dt",
            "fieldset", "figcaption", "figure", "footer", "h1", "h2", "h3", "h4", "h5", "h6", "header", "hgroup", "li",
            "listing", "main", "marquee", "menu", "nav", "ol", "p", "pre", "search", "section", "select", "summary",
            "table", "template", "ul",
        ];
        // What follows one of these is its text, or goes with it.
        let ends = [
            "applet",
            "fencedframe",
            "frameset",
            "iframe",
            "noembed",
            "noframes",
            "object",
            "plaintext",
            "portal",
            "script",
            "style",
            "textarea",
            "title",
            "xmp",
        ];
        let format = format!("<b title={}>", "a".repeat(300_000));
        for name in NAMES {
            let page = format!("<around>{format}<{name}></around>{}", "<p>x</p>".repeat(400));
            let is_shown = walls.contains(&name) || ends.contains(&name);
            assert_eq!(make_safe(&page, Path::new("a"), "").is_ok(), is_shown, "{name}");
        }
    }

    /// Each moves as long as the page is shown, and thousands of them hold the browser, whether they are closed or not.
    #[test]
    fn running_text_513_is_too_deep() {
        for (before, text) in [
            ("", "<marquee>x</marquee>"),
            ("<table>", "<caption><marquee></caption>"),
            ("<svg><desc>", "<marquee></marquee>"),
        ] {
            let page = |count: usize| format!("{before}{}", text.repeat(count));
            assert!(make_safe(&page(512), Path::new("a"), "").is_ok(), "{text}");
            assert_eq!(make_safe(&page(513), Path::new("a"), ""), Err(TooDeep), "{text}");
        }
    }

    /// What the parser looks through at each tag stays short, or a page of 16 MiB would keep it for minutes.
    #[test]
    fn a_long_list_of_what_is_open_is_too_deep() {
        for page in [
            many(19, |part| format!("<p>{}</p>", many(500, |each| format!("<i id=a{part}-{each}>")))),
            many(10, |part| format!("<p>{}</p><table><tr><td>", many(400, |each| format!("<i id=a{part}-{each}>")))),
            "<template><td></template>".repeat(30_000),
        ] {
            assert_eq!(make_safe(&page, Path::new("a"), ""), Err(TooDeep), "{page:.120}");
        }
    }

    #[test]
    fn attribute_1025_is_too_deep() {
        for tag in ["p", "script", "object", "!"] {
            let page = |count| format!("<{tag}{}>", many(count, |each| format!(" a{each}=1")));
            assert!(make_safe(&page(PAGE_ATTRIBUTES), Path::new("a"), "").is_ok(), "{tag}");
            assert_eq!(make_safe(&page(PAGE_ATTRIBUTES + 1), Path::new("a"), "").is_err(), tag != "!", "{tag}");
        }
        for attribute in ["/a", " a", "/\"", " a=''", "\na =\n'b'", "\ta=b", "/=", "\u{c}a=\"\"", "/é"] {
            let page = |count| format!("<<p{} >", attribute.repeat(count));
            assert!(make_safe(&page(PAGE_ATTRIBUTES), Path::new("a"), "").is_ok(), "{attribute:?}");
            assert_eq!(make_safe(&page(PAGE_ATTRIBUTES + 1), Path::new("a"), ""), Err(TooDeep), "{attribute:?}");
        }
        assert!(make_safe(&format!("<p{}>", "a=''".repeat(PAGE_ATTRIBUTES + 1)), Path::new("a"), "").is_ok());
        assert!(make_safe(&format!("<p {}>", "a=''".repeat(PAGE_ATTRIBUTES + 1)), Path::new("a"), "").is_err());
    }

    #[test]
    fn attributes_split_by_a_quoted_end_are_counted_together() {
        let half = PAGE_ATTRIBUTES / 2;
        let page = |second| {
            format!(
                "<p{} x=\">\"{}>",
                many(half - 1, |each| format!(" a{each}")),
                many(second, |each| format!(" b{each}"))
            )
        };
        assert!(make_safe(&page(half), Path::new("a"), "").is_ok());
        assert_eq!(make_safe(&page(half + 1), Path::new("a"), ""), Err(TooDeep));
        // The `>` of a reference in the text before ends no tag.
        let page = format!("&gt;<p x=\">\"{}>", " a".repeat(PAGE_ATTRIBUTES));
        assert_eq!(make_safe(&page, Path::new("a"), ""), Err(TooDeep));
    }

    #[test]
    fn attributes_of_an_end_tag_are_counted() {
        let words = many(PAGE_ATTRIBUTES + 1, |each| format!(" a{each}"));
        for start in ["</p", "<style></style", "<title>&gt;</TITLE", "<textarea>&gt;</textarea x='>'", "<xmp></xmp/"] {
            assert_eq!(make_safe(&format!("{start}{words}>"), Path::new("a"), ""), Err(TooDeep), "{start}");
        }
        for start in [
            "<script></script",
            "<script>if (a > b) </script x='>'",
            // To the tokenizer the first `</script ` of these is text, whatever is quoted after it.
            "<script><!--<script></script x='</script",
            "<script><!--<script></script x='></script --></script",
        ] {
            assert_eq!(make_safe(&format!("{start}{words}>"), Path::new("a"), ""), Err(TooDeep), "{start}");
        }
    }

    #[test]
    fn a_tag_of_a_million_attributes_is_refused_before_it_is_read() {
        let mut counter = Attributes::default();
        let tag = format!("<p{}", many(1_000_000, |each| format!(" a{each}")));

        assert_eq!(counter.read(&tag, &Reading::Markup), Err(TooDeep));
        assert_eq!(make_safe(&tag, Path::new("a"), ""), Err(TooDeep));
    }

    #[test]
    fn a_link_that_is_refused_loses_its_href_and_keeps_its_text() {
        let long = format!("https://a/{}", "b".repeat(ADDRESS_LENGTH + 1 - "https://a/".len()));
        let number = format!("{LINKS_AT}0");
        for value in [
            "file:///a",
            &number,
            "view:a",
            "//host/a",
            "../l/0",
            "/a",
            "https://user@host/",
            "a\\b",
            "https:\\\\a",
            "java&#10;script:x",
            "other\n.html",
            "tel:1",
            &long,
        ] {
            for (before, tag, name, after) in [
                ("", "a", "href", ""),
                ("", "area", "href", ""),
                ("<svg>", "a", "href", "</svg>"),
                ("<svg>", "a", "xlink:href", "</svg>"),
                ("<math>", "mrow", "href", "</math>"),
            ] {
                let end = if tag == "area" { String::new() } else { format!("</{tag}>") };
                let safe = safe(&format!("{before}<{tag} {name}=\"{value}\">x{end}{after}"));
                assert!(safe.html.ends_with(&format!("{before}<{tag}>x{end}{after}")), "{value}: {}", safe.html);
                assert_eq!(safe.links.len(), 0);
            }
        }
    }

    #[test]
    fn link_10001_loses_its_href() {
        let safe = safe(&many(PAGE_LINKS + 1, |each| format!("<a href=http://a/{each}>x</a>")));

        assert_eq!(safe.links.len(), PAGE_LINKS);
        assert_eq!(safe.links.last().unwrap(), "http://a/9999");
        assert_numbers_are_ours(&safe);
        assert!(safe.html.ends_with("l/9999\">x</a><a>x</a>"));
    }

    #[test]
    fn a_page_cannot_write_a_number_itself() {
        let number = format!("{LINKS_AT}0");
        for tag in ["a", "link rel=stylesheet", "image", "use", "feimage", "mrow", "base", "animate"] {
            for name in ["href", "xlink:href", "x:href"] {
                for value in [&number, "VIEW://localhost/00000000000000000000000000000000/l/0", "../l/0", "../../0/l/0"]
                {
                    let safe = safe(&format!("<{tag} {name}='{value}'>x<a href=http://a/>y</a>"));
                    assert_numbers_are_ours(&safe);
                    assert_eq!(safe.links, ["http://a/"]);
                }
            }
        }
    }

    #[test]
    fn a_number_ends_where_it_is_written() {
        let safe = safe("<a href=\"http://a/&quot; onclick=&quot;x\">y</a>");

        assert_eq!(safe.links, ["http://a/\" onclick=\"x"]);
        assert_eq!(safe.html, format!("<meta charset=\"utf-8\"><a href=\"{LINKS_AT}0\">y</a>"));
    }

    #[test]
    fn nothing_of_the_page_is_in_its_debug_form() {
        let page = safe("<a href='https://secret.test/'>private</a><script></script>");

        assert_eq!(
            format!("{page:?}"),
            format!(
                "SafePage {{ html: {}, links: 1, scripts: 1, remote_images: 0, remote_styles: 0, frames: 0, media: 0 }}",
                page.html.len()
            )
        );
        assert_eq!(TooDeep.to_string(), "the page is nested too deep");
    }

    /// The hostile files cut at the characters that mean something, and a few pieces they lack.
    fn pieces() -> Vec<String> {
        let mut pieces: Vec<String> = HOSTILE
            .iter()
            .flat_map(|page| page.split_inclusive(['<', '>', '"', '\'', ' ', '=', '/', '\n']))
            .map(str::to_owned)
            .chain(HOSTILE.iter().flat_map(|page| page.lines()).map(str::to_owned))
            .chain(
                ["\\", "<br", "</br>", "</b>", "</span>", "<td>", "<li>", "<![CDATA[", "< ", "<1", "disabled "]
                    .map(str::to_owned),
            )
            .chain(
                ["\0", "\r", "&#13;", "&#0;", "\u{feff}", "&", "&lt;", "]]>", "-->", "<!--", "</", "<plaintext>", "/>"]
                    .map(str::to_owned),
            )
            .chain(
                ["<svg>", "</svg>", "<math>", "<select>", "<table>", "<template>", "<foreignObject>", "<ruby>"]
                    .map(str::to_owned),
            )
            .chain(
                ["<object>", "<frameset>", "<style>", "</style ", "<title>", "<textarea>", "</script "]
                    .map(str::to_owned),
            )
            .chain(
                ["<a href=http://a/>", " href=\"http://a/\" ", " xlink:href=//b ", "<!DOCTYPE html>"]
                    .map(str::to_owned),
            )
            .collect();
        pieces.extend(NAMES.iter().flat_map(|name| [format!("<{name}>"), format!("</{name}>")]));
        pieces.sort();
        pieces.dedup();
        pieces
    }

    /// What makes a browser open formats again, and what keeps it from that.
    const PARTS: [&str; 28] = [
        "x",
        "\n",
        "<p>",
        "</p>",
        "<li>",
        "<div>",
        "</div>",
        "<b>",
        "</b>",
        "<i id=a>",
        "</i>",
        "<a>",
        "<nobr>",
        "<table>",
        "<tr>",
        "<td>",
        "</table>",
        "<caption>",
        "<template>",
        "</template>",
        "<button>",
        "<marquee>",
        "<svg>",
        "<desc>",
        "</svg>",
        "<mi>",
        "<select>",
        "</select>",
    ];

    /// One of those, or the start or the end of any element.
    fn part() -> impl Strategy<Value = String> {
        prop_oneof![
            prop::sample::select(PARTS.to_vec()).prop_map(str::to_owned),
            prop::sample::select(NAMES.to_vec()).prop_map(|name| format!("<{name}>")),
            prop::sample::select(NAMES.to_vec()).prop_map(|name| format!("</{name}>")),
        ]
    }

    /// What one tag may add before the builder stops: every format is opened again, and a few elements more.
    const ONE_PIECE: u64 = 2 * PAGE_DEPTH as u64;

    fn assert_is_built_as_written(page: &str) {
        let sink = Sink::new(Path::new("page.html"), LINKS_AT, Builder::new(false));
        if let Ok((safe, builder)) = rewrite(page, sink) {
            assert_eq!(built(&safe.html).figures(), builder.figures(), "{}", safe.html);
        }
    }

    fn assert_is_safe_or_refused(page: &str) {
        assert_is_built_as_written(page);
        if let Ok(safe) = make_safe(page, Path::new("page.html"), LINKS_AT) {
            assert_safe(&safe);
            assert!(safe.html.len() <= 64 + 6 * page.len() + safe.links.len() * (LINKS_AT.len() + 5));
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]

        #[test]
        fn no_more_is_made_than_the_bound_and_one_piece(
            count in 0..600_usize,
            start in prop::collection::vec(part(), 0..6),
            unit in prop::collection::vec(part(), 1..12),
        ) {
            let formats = many(count, |each| format!("<b id=a{each}>"));
            let page = format!("{}{formats}{}", start.concat(), unit.concat().repeat(1_500));
            let builder = built(&page);
            let (made, extra, _) = builder.figures();
            let written = page.matches('<').count() - page.matches("</").count();

            prop_assert!(extra <= PAGE_COPIES + ONE_PIECE, "{extra}");
            prop_assert!(made as u64 <= written as u64 + PAGE_COPIES + ONE_PIECE, "{made}");
            prop_assert!(builder.is_over() || extra <= PAGE_COPIES);
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1_000))]

        #[test]
        fn any_text_is_made_safe_or_refused(page in any::<String>()) {
            assert_is_safe_or_refused(&page);
        }

        #[test]
        fn any_pieces_of_a_hostile_page_are_made_safe_or_refused(
            page in prop::collection::vec(prop::sample::select(pieces()), 0..40)
        ) {
            assert_is_safe_or_refused(&page.concat());
        }

        #[test]
        fn no_tag_of_too_many_attributes_is_read(
            before in prop::collection::vec(prop::sample::select(pieces()), 0..12)
        ) {
            let page = format!("{}{}>", before.concat(), many(PAGE_ATTRIBUTES + 1, |each| format!(" a{each}")));
            let is_over = read(&page).iter().any(|piece| match piece {
                Piece::Start(_, attributes) => attributes.len() > PAGE_ATTRIBUTES,
                Piece::End(_, count) => *count > PAGE_ATTRIBUTES,
                _ => false,
            });

            prop_assert!(!is_over || make_safe(&page, Path::new("page.html"), LINKS_AT).is_err());
        }

        #[test]
        fn any_marks_are_made_safe_or_refused(page in "[<>/!?='\"&;# \r\n\0a-e-]{0,60}") {
            assert_is_safe_or_refused(&page);
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_link_to_the_web_is_a_number_of_the_list() {
        let safe = safe(
            "<a href='http://a/?b=1&amp;c'>1</a><area href=HTTPS://A><a href=' mailto:a@b.test '>2</a>\
             <svg><a xlink:href=http://a/?b=1&amp;c>3</a></svg><math><mi href='https://m/'>4</mi></math>",
        );

        assert_eq!(safe.links, ["http://a/?b=1&c", "HTTPS://A", "mailto:a@b.test", "http://a/?b=1&c", "https://m/"]);
        assert_eq!(numbers(&safe), ["0", "1", "2", "3", "4"]);
        assert!(safe.html.contains(&format!("<a xlink:href=\"{LINKS_AT}3\">3</a>")));
    }

    #[test]
    fn a_link_of_the_page_and_of_its_folder_stays() {
        let page =
            "<a href=\"#part\">1</a><a href=\"other.html?q#p\">2</a><a href=\"../x.html\">3</a><a href=\"\">4</a>";
        let safe = make_safe(page, Path::new("docs/a.html"), LINKS_AT).unwrap();

        assert_eq!(safe.html, format!("<meta charset=\"utf-8\">{page}"));
        assert_eq!(safe.links.len(), 0);
    }

    #[test]
    fn what_is_of_the_folder_is_loaded() {
        for tag in [
            "<img src=\"a/b.png\" srcset=\"a.png 1x, b.png 2x\" alt=\"A: b\">",
            "<body background=\"../a.gif\">",
            "<video src=\"a.mp4\" poster=\"a.png\"></video>",
            "<svg><use href=\"#a\"></use><image xlink:href=\"a.png\"></image></svg>",
            "<svg><pattern xlink:href=\" #a\"></pattern><textpath href=\"#a\">x</textpath></svg>",
            "<link rel=\"stylesheet\" href=\"a.css\" media=\"print\" title=\"A: b\">",
            "<img src=\"a.png\" usemap=\"#m\">",
        ] {
            assert_eq!(body(tag), tag);
        }
        assert_eq!(
            body("<LINK HREF=a.css REL=StyleSheet type=text/css title=x>"),
            "<link rel=\"stylesheet\" href=\"a.css\" title=\"x\">"
        );
    }

    #[test]
    fn a_picture_written_in_its_address_is_kept() {
        for tag in [
            "<img srcset=\"data:image/png;base64,/9j/AA== 1x, b.png 2x\">",
            "<img srcset=\"a.png, data:image/gif;base64,AA 2x\">",
            "<svg><image href=\"data:image/png;base64,AA\"></image></svg>",
            "<svg><image xlink:href=\"data:image/jpeg;base64,/9j/\"></image></svg>",
        ] {
            assert_eq!(body(tag), tag);
        }
    }

    #[test]
    fn a_small_drawing_and_a_picture_or_font_in_an_address_are_kept() {
        let icon =
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><path fill='#343a40' d='M2 5l6 6'/></svg>";
        for address in [
            in_percent(icon),
            in_base64(icon),
            in_percent(icon).replace("svg+xml", "svg+xml;charset=UTF-8"),
            in_percent(&icon.replace("<svg", "<?xml version='1.0' encoding='iso-8859-1'?><svg")),
            in_percent(&copying(4, "")),
            "data:image/png;base64,iVBORw0KGgo=".to_owned(),
            "data:image/gif;base64,R0lGODlhAQABAAAAACw=".to_owned(),
            "data:font/woff2;base64,d09GMgABAAAAAA".to_owned(),
        ] {
            if !address.contains("font") {
                assert_eq!(body(&format!("<img src=\"{address}\">")), format!("<img src=\"{address}\">"));
            }
            let style = format!("p {{ background: url(\"{address}\") }} b {{ src: url({address}) }}");
            assert_eq!(body(&format!("<style>{style}</style>")), format!("<style>{style}</style>"));
            let tag = format!("<p style=\"background: url('{address}')\">");
            assert_eq!(body(&tag), tag);
        }
        let plain = icon.replace('#', "%23");
        let tag = format!("<img src=\"data:image/svg+xml;utf8,{}\">", plain.replace('<', "&lt;").replace('>', "&gt;"));
        assert!(body(&format!("<img src=\"data:image/svg+xml;utf8,{plain}\">")).contains("src="), "{tag}");
        let style = format!("<style>p {{ background: url(\"data:image/svg+xml,{plain}\") }}</style>");
        assert!(body(&style).contains("viewBox"));
    }

    #[test]
    fn the_markers_of_a_page_are_kept_on_its_lines() {
        let line = "<path marker-start=\"url(#a)\" marker-end=\"url(#b)\" style=\"marker-mid:url(#a)\"/>";
        let page = body(&format!("<svg><marker id=a><path d='M0 0'/></marker><marker id=b></marker>{line}</svg>"));
        assert!(page.ends_with(&format!("{line}</svg>")), "{page}");
    }

    #[test]
    fn words_that_look_like_an_address_are_kept() {
        for name in [
            "alt",
            "title",
            "value",
            "content",
            "placeholder",
            "label",
            "aria-label",
            "data-x",
            "xmlns",
            "xmlns:xlink",
            "class",
            "id",
            "name",
            "for",
            "style",
            "requiredextensions",
            "slot",
        ] {
            for words in ["JavaScript: an introduction", "Data: a number", "http://a/b", "//a", "color: red", "md:flex"]
            {
                let tag = format!("<p {name}=\"{words}\">");
                let safe = safe(&tag);
                assert_eq!(safe.html, format!("<meta charset=\"utf-8\">{tag}"));
                assert_eq!((safe.scripts, safe.remote_images), (0, 0), "{tag}");
            }
        }
    }

    #[test]
    fn a_format_that_ends_below_seven_blocks_or_passes_no_other_is_fine() {
        for page in [
            format!("<i><u>{}x</i>", "<div>".repeat(7)),
            format!("<i>{}x</i>", "<div>".repeat(30)),
            format!("<a><u>{}x<a>", "<div>".repeat(7)),
        ] {
            assert!(make_safe(&page, Path::new("a"), "").is_ok(), "{page}");
        }
    }

    /// Of formats alike in their attributes, in any order, three are opened again.
    #[test]
    fn formats_are_alike_as_the_standard_compares_them() {
        let long = "c".repeat(3_000);
        for (formats, opened) in [
            (["<b>"; 4].concat(), 3),
            (["<b class=a title=b>"; 4].concat(), 3),
            ("<b class=a title=b lang=c><b title=b lang=c class=a>".repeat(2), 3),
            ("<b class=a title=b><b class=b title=a>".repeat(2), 4),
            ("<b class=a title=b><b class=a title=a>".repeat(2), 4),
            ("<b class=a><b class=a title=''>".repeat(2), 4),
            ("<b class=ab><b classa=b>".repeat(2), 4),
            ("<b class=a><i class=a>".repeat(2), 4),
            ("<b class=a><b class=A>".repeat(2), 4),
            (format!("<b class={long}>").repeat(4), 3 * 4),
        ] {
            let (_, before, _) = built(&format!("<p>{formats}</p>")).figures();
            let (_, after, _) = built(&format!("<p>{formats}</p><p>x")).figures();
            assert_eq!(after - before, opened, "{formats:.80}");
        }
    }

    #[test]
    fn a_font_of_a_drawing_stays_in_it_when_it_says_no_look() {
        let page = |font: &str| many(1_000, |each| format!("<p><svg><font {font}=a{each}>x</font></svg></p>"));
        assert!(make_safe(&page("class=b id"), Path::new("a"), "").is_ok());
    }

    #[test]
    fn what_browsers_read_in_two_ways_is_written_in_one() {
        assert_eq!(body("<search>a</search>"), "<div>a</div>");
        assert_eq!(body("<selectedcontent>a</selectedcontent><bgsound><basefont><isindex>"), "a");
    }

    #[test]
    fn the_end_of_the_page_is_left_out() {
        assert_eq!(body("<html><body>a</body></html>\nb"), "<html><body>a\nb");
        assert_eq!(body("<svg><body></svg>"), "<svg><body></svg>");
    }

    #[test]
    fn a_line_end_written_as_an_end_tag_stays_one() {
        assert_eq!(body("one</br>two</BR x=y>three"), "one<br>two<br>three");
        assert_eq!(body("<svg><g></br>x"), "<svg><g><br>x");
        assert_eq!(body("a</hr>b</img>c"), "a</hr>b</img>c");
    }

    #[test]
    fn old_pages_that_leave_elements_open_are_not_deep() {
        for page in [
            "<tr><td><font color=red>x</td></tr>",
            "<li><b>x</li>",
            "<p><span class=a>x",
            "<tr><td><font color=red>x",
            "<tr><th><b>x</td>",
            "<li><b><div>x",
            "<dt><b>x<dd><i>y",
            "<p><b>x<div>y</div>",
            "<table><tr><td><font>x</table>",
            "<table><caption><b>x<tr><td><i>y</table>",
            "<ul><li><b>x</ul>",
            "<b><p>x</b>",
            "<a href=a><div>x</div>",
            "<h1>x</h2>",
            "<div><span>x</div>",
            "<body><p>x</body>",
        ] {
            for (before, after) in [("", ""), ("<table><tbody>", "</table>"), ("<ul>", "</ul>")] {
                // Outside of a table a row is nothing to a browser.
                if page.starts_with("<tr>") && !before.starts_with("<table>") {
                    continue;
                }
                let page = format!("{before}{}{after}", page.repeat(600));
                assert!(make_safe(&page, Path::new("a"), "").is_ok(), "{page:.60}");
            }
        }
    }

    #[test]
    fn a_few_formats_left_open_are_opened_again_in_a_long_page() {
        for page in [
            many(300, |each| format!("<p><font size={}>x</p>\n", each % 3)),
            many(3_000, |each| format!("<p><font size={}>x</p>", each % 3)),
            "<font><table><tr><td>x</td></tr></font></table>".repeat(500),
            many(3_000, |each| format!("<p><a name=a{each}>x</p>\n")),
            format!("<font face=a><b><center>{}", "<p>x</p>\n<hr>".repeat(20_000)),
            format!("<table>{}</table>", many(3_000, |each| format!("<tr>\n<td id=a{each}><b id=b{each}>x\n<td><i>y"))),
            many(3_000, |each| format!("<p><b id=b{each}>x</b></p>")),
            many(3_000, |each| format!("<p><b id=b{each}><i>x</b></i></p>")),
            many(3_000, |each| format!("<b id=b{each}><p>x</p></b>")),
        ] {
            assert!(make_safe(&page, Path::new("a"), "").is_ok(), "{page:.60}");
        }
    }

    #[test]
    fn a_page_of_many_icons_is_drawn() {
        let symbol = format!("<symbol id=i>{}</symbol>", "<path d=M0 />".repeat(10));
        let icons = "<svg><use href='#i' xlink:href='#i'/></svg>".repeat(5_000);
        for page in [
            format!("<svg>{symbol}</svg>{icons}"),
            format!("{icons}<svg>{symbol}</svg>"),
            // Those that name themselves, and a name that nothing has.
            "<svg><use id=a href=#a /><g id=b><use href=#b /></g><use href=#b /><use href=#c /></svg>".to_owned(),
            // What no `use` names costs nothing.
            format!("<svg>{}</svg>", "<g id=a><path/></g>".repeat(60_000)),
        ] {
            assert!(make_safe(&page, Path::new("a"), "").is_ok(), "{page:.60}");
        }
    }

    #[test]
    fn a_film_or_a_sound_is_counted_once() {
        for (page, count) in [
            ("<video src=http://a>", 1),
            ("<audio src=a.mp3></audio>", 1),
            ("<video src='javascript:x'></video>", 1),
            ("<video src=a><source src=b><source src=c></video>", 1),
            ("<video><source src=b><source src=c></video><source src=d>", 1),
            ("<audio><source src=b></audio><audio><source src=c></audio>", 2),
            ("<video src=a><video src=b>", 2),
            ("<video></video>", 0),
            ("<video src='' poster=a><source srcset=a></video>", 0),
            ("<picture><source src=a><img src=b></picture>", 0),
            ("<object><video src=a></video></object>", 0),
        ] {
            assert_eq!(safe(page).media, count, "{page}");
        }
    }

    #[test]
    fn level_512_is_written() {
        let page = format!("{}x{}", "<div>".repeat(PAGE_DEPTH), "</div>".repeat(PAGE_DEPTH));

        assert_eq!(body(&page), page);
    }

    #[test]
    fn ten_thousand_paragraphs_left_open_are_not_deep() {
        for page in [
            "<p>x",
            "<li>x",
            "<br>",
            "<br/>",
            "<tr><td>x<td>y",
            "<dt>x<dd>y",
            "<div/></div>",
            "<a name=b>c",
            "</b>",
            "<image src=a>",
        ] {
            assert!(make_safe(&page.repeat(10_000), Path::new("a"), "").is_ok(), "{page}");
        }
        for page in ["<path d=x />", "<g><path/></g>", "<image/>"] {
            assert!(make_safe(&format!("<svg>{}", page.repeat(10_000)), Path::new("a"), "").is_ok(), "{page}");
        }
        assert!(make_safe(&format!("<ruby>{}", "<rb>a</rb><rt>b".repeat(10_000)), Path::new("a"), "").is_ok());
        assert!(make_safe(&format!("<select>{}", "<optgroup><option>b".repeat(10_000)), Path::new("a"), "").is_ok());
        // An `svg` left open ends where the text of the page goes on.
        assert!(make_safe(&format!("<svg><g>{}", "<p>x<br>".repeat(10_000)), Path::new("a"), "").is_ok());
    }

    #[test]
    fn a_tag_that_ends_itself_keeps_its_slash() {
        let page = "<svg><path d=\"M0\"/><g/></svg><div/>x<br/>";
        assert_eq!(body(page), page);
        assert_eq!(body("<svg/>x<math/>"), "<svg/>x<math/>");
        // What follows one of these is its text, whatever its slash says.
        assert_eq!(body("<title/>x</title>"), "<title>x</title>");
    }

    #[test]
    fn templates_that_end_are_no_long_list() {
        for page in [
            "<template><tr><td>x</td></tr></template>".repeat(3_000),
            "<table><tr><td><template><li>x</template></table>".repeat(3_000),
            "<template><td></template>".repeat(600),
        ] {
            assert!(make_safe(&page, Path::new("a"), "").is_ok(), "{page:.60}");
        }
    }

    #[test]
    fn words_in_a_script_are_not_attributes() {
        let script = "for (let i = 0; i<n; i += 1) { a = b </c d } ".repeat(10_000);

        assert_eq!(body(&format!("<script>{script}</script>x")), "x");
        assert_eq!(body(&format!("<!-- {script} -->x")), "x");
        assert_eq!(body(&format!("<script><!-- {script} --></script>x")), "x");
        assert!(body(&format!("<style>{script}</style>x")).ends_with("</style>x"));
        assert!(body(&format!("<p>{}", "a < b ".repeat(10_000))).ends_with("a &lt; b "));
    }

    #[test]
    fn a_large_picture_in_an_address_is_kept() {
        let picture = format!("<img src=\"data:image/png;base64,{}\">", "QUJD".repeat(3 * 1024 * 1024 / 4));

        assert_eq!(body(&picture), picture);
        assert_eq!(body("<img src=' DATA:image/gif,x'>"), "<img src=\" DATA:image/gif,x\">");
    }

    #[test]
    fn a_noscript_shows_its_content() {
        assert_eq!(body("<noscript><p>x</p></noscript>"), "<p>x</p>");
        assert_eq!(body("<form action=a><input name=b></form>"), "<input name=\"b\">");
    }

    #[test]
    fn an_old_style_in_a_comment_still_works() {
        assert_eq!(body("<style>\n<!--\np > a { }\n-->\n</style>"), "<style>\np > a { }\n-->\n</style>");
        assert_eq!(body("<style>p::after { content: '<' }</style>"), "<style>p::after { content: '\\3c ' }</style>");
    }

    #[test]
    fn a_style_in_a_cdata_section_still_works() {
        assert_eq!(
            body("<svg><style> <![CDATA[ .a{fill:red} ]]>\n</style></svg>"),
            "<svg><style> .a{fill:red} </style></svg>"
        );
        assert_eq!(body("<style><![CDATA[\n<!-- p { } -->]]></style>"), "<style> p { } --></style>");
        assert_eq!(body("<style><![CDATA[p { }</style>"), "<style>p { }</style>");
        assert_eq!(body("<style>p { } ]]></style>"), "<style>p { } ]]></style>");
    }

    #[test]
    fn a_query_that_compares_still_holds() {
        for query in ["(width < 600px)", "(400px <= width <= 600px)", "(width<600px)", "(width<\n600px)"] {
            let page = format!("<style>@media {query} {{ p {{ }} }}</style>");
            assert_eq!(body(&page), page);
        }
        assert_eq!(body("<style>.\\< a</style>"), "<style>.\\< a</style>");
    }

    #[test]
    fn a_document_type_is_the_one_of_today() {
        for doctype in [
            "<!doctype html>",
            "<?xml version='1.0'?>\n<!DOCTYPE html>",
            "\u{feff} <!-- a --><!DOCTYPE html SYSTEM 'about:legacy-compat'>",
            "<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.01//EN\">",
            "<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.01 Transitional//EN\" \"http://www.w3.org/TR/html4/loose.dtd\">",
            "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Transitional//EN\">",
            "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Strict//EN\" \"http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd\">",
            "<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.1//EN\">",
        ] {
            assert_eq!(
                safe(&format!("{doctype}\n<p>x")).html,
                "<!DOCTYPE html><meta charset=\"utf-8\">\n<p>x",
                "{doctype}"
            );
        }
    }

    #[test]
    fn a_document_type_of_an_old_page_is_left_out() {
        for doctype in [
            "<!DOCTYPE>",
            "<!DOCTYPE htm>",
            "<!DOCTYPE html PUBLIC 'a' 'b'>",
            "<!DOCTYPE html SYSTEM 'a'>",
            "<!DOCTYPE html PUBLIC 'a' \"b>",
            "<!DOCTYPE html PUBLIC>",
            "<!DOCTYPE html PUBLIC 'html'>",
            "<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 3.2//EN\">",
            "<!DOCTYPE HTML PUBLIC \"-//w3c//dtd html 3.2 Final//EN\">",
            "<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.0 Transitional//EN\" \"http://www.w3.org/TR/REC-html40/loose.dtd\">",
            "<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.01 Transitional//EN\">",
            "<!DOCTYPE HTML PUBLIC \"-//W3C//DTD HTML 4.01 Frameset//EN\">",
            "<!DOCTYPE HTML PUBLIC \"-//IETF//DTD HTML//EN\">",
            "<!DOCTYPE HTML PUBLIC \"-//IETF//DTD HTML 2.0//EN\">",
        ] {
            // The first one decides, as in a browser.
            assert_eq!(body(&format!("{doctype}<!DOCTYPE html><p>x")), "<p>x", "{doctype}");
        }
    }

    #[test]
    fn a_page_without_a_document_type_gets_none() {
        for page in ["<p>x", " \n<p>x", "<!-- a --><p>x"] {
            assert_eq!(safe(page).html, "<meta charset=\"utf-8\"><p>x");
        }
        assert_eq!(safe("").html, "<meta charset=\"utf-8\">");
    }

    #[test]
    fn the_charset_comes_first() {
        assert_eq!(
            safe("<!DOCTYPE html><html lang=en><meta charset=latin1><title>é</title>").html,
            "<!DOCTYPE html><meta charset=\"utf-8\"><html lang=\"en\"><title>é</title>"
        );
        assert_eq!(body("x<!DOCTYPE html>"), "x");
    }

    #[test]
    fn a_text_reads_the_same() {
        assert_eq!(
            body("a &amp; b &lt; c&nbsp;&copy; 1 < 2 &unknown; &#13;"),
            "a &amp; b &lt; c\u{a0}© 1 &lt; 2 &amp;unknown; &#13;"
        );
        assert_eq!(body("<p title='\"a\" &amp; <b>'>"), "<p title=\"&quot;a&quot; &amp; &lt;b&gt;\">");
        assert_eq!(body("<p hidden>\u{feff}\u{feff}x"), "<p hidden=\"\">\u{feff}\u{feff}x");
    }

    #[test]
    fn what_was_left_out_is_counted() {
        let safe = safe(
            "<body onload=a><script>b</script><form onsubmit=c></form><a href=javascript:d>x</a><link onload=e>\
             <img src=//a srcset=//b><video poster=http://a src=http://b></video><img src=ftp://a>\
             <link rel=stylesheet href=//a><object><embed><script></script></object><embed>\
             <frameset><frame><frame></frameset>",
        );

        assert_eq!((safe.scripts, safe.remote_images, safe.remote_styles, safe.frames), (5, 2, 1, 4));
    }
}
