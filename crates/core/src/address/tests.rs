use std::path::{Component, Path};

use super::{ADDRESS_LENGTH, Address, ascii_hosts, is_mail_address, is_web_address, read_address};

/// The address read from `readme.md` at the top of the root.
fn read(text: &str) -> Address {
    read_address(Path::new("readme.md"), text)
}

fn assert_refused(texts: &[&str]) {
    for text in texts {
        assert!(read(text) == Address::Refused, "{text:?} was not refused");
        assert!(!is_web_address(text), "{text:?} may go to the browser");
    }
}

fn inside(path: &str) -> Address {
    Address::Inside { path: path.into(), fragment: None }
}

fn here(fragment: &str) -> Address {
    Address::Here { fragment: fragment.to_owned() }
}

/// Each text of `texts` read from `page` is the file beside it.
fn assert_inside(page: &str, texts: &[(&str, &str)]) {
    for (text, path) in texts {
        assert!(read_address(Path::new(page), text) == inside(path), "{text:?} from {page} is not {path:?}");
    }
}

mod negative {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn another_scheme_is_refused() {
        assert_refused(&[
            "javascript:alert(1)",
            "JaVaScRiPt:x",
            "java\tscript:x",
            "java\nscript:x",
            "\u{1}javascript:x",
            " javascript:x",
            "vbscript:x",
            "file:///etc/passwd",
            "data:text/html,x",
            "view://localhost/x",
            "ftp://h/x",
            "blob:x",
            "x-apple.systempreferences:",
            "tel:1",
            "C:/x",
            "a:b",
            "httpss://ok.example",
        ]);
    }

    #[test]
    fn a_host_without_a_scheme_is_refused() {
        assert_refused(&["//host/x", "\\\\host\\x", "/\\host", "\\/host", "///host"]);
    }

    #[test]
    fn an_absolute_path_is_refused() {
        assert_refused(&["/etc/passwd", "/", "%2fetc/passwd", "%2Fetc%2Fpasswd"]);
    }

    #[test]
    fn a_path_that_leaves_the_root_is_refused() {
        assert_refused(&[
            "../x",
            "a/../../x",
            "%2e%2e/x",
            ".%2E/x",
            "%2e./x",
            "..%2fx",
            "a%2f..%2f..%2fx",
            "./../x",
            "a/./.././../x",
            "a//../../../x",
            "a//b/../../../../x",
            "a/..//../../x",
            "..",
            "../",
            "..?q",
            "..#f",
        ]);
        assert_eq!(read_address(Path::new("docs/a.md"), "../../x"), Address::Refused);
        assert_eq!(read_address(Path::new("docs/a.md"), "../%2e%2e/x"), Address::Refused);
    }

    #[test]
    fn a_path_with_nothing_left_is_refused() {
        assert_refused(&[".", "./", "a/..", "?q", "?"]);
        for text in ["..", "?q", "?q#f"] {
            assert!(read_address(Path::new("docs/a.md"), text) == Address::Refused, "{text}");
        }
    }

    #[test]
    fn a_broken_escape_is_refused() {
        assert_refused(&[
            "%", "%4", "a%4", "%zz", "%+1", "%ff", "%c3", "%c3/%a9", "%00", "a%0ab", "a%5cb", "a%7f", "%é",
        ]);
    }

    #[test]
    fn a_name_that_some_disks_read_as_the_folder_above_is_refused() {
        assert_refused(&[
            "..%20/x",
            "..%20",
            "a/%20../x",
            ".%20./x",
            ".../x",
            "%20/x",
            ". /x",
            "..\u{a0}/x",
            "\u{a0}",
            "\u{a0}..\u{a0}",
        ]);
    }

    #[test]
    fn a_name_that_turns_the_text_is_refused() {
        assert_refused(&["a\u{202e}dm.exe", "a%E2%80%AEdm.exe", "a\u{2066}b", "a\u{61c}b", "a\u{200f}b", "a\u{2028}b"]);
    }

    #[test]
    fn a_web_address_that_misleads_is_refused() {
        assert_refused(&[
            "https://bank.example@other.example/",
            "https://bank.example:80@other.example/",
            "https://bank.example%40other.example/",
            "https://@other.example",
            "https://",
            "https:///x",
            "https://?x",
            "https://#x",
            "https://:80/",
            "https://./",
            "http:x",
            "http:/x",
            "http:",
            "https:\\\\ok.example",
            "https://bank.example\\@other.example/",
            "https://a\u{202e}b",
            "https://ok.example/\u{202e}b",
        ]);
    }

    #[test]
    fn a_web_address_with_a_character_that_is_not_seen_is_refused() {
        for unseen in ['\u{ad}', '\u{200b}', '\u{2060}', '\u{2064}', '\u{3164}', '\u{feff}', '\u{e0041}'] {
            assert_refused(&[
                &format!("https://ok.example/a{unseen}b"),
                &format!("https://ok.example/?a={unseen}"),
                &format!("mailto:a@ok.example?subject=a{unseen}b"),
            ]);
        }
    }

    #[test]
    fn a_web_address_with_a_selector_or_a_sign_that_is_not_seen_is_refused() {
        for unseen in [
            // A selector after a letter, after a digit that is no key, and one that no emoji has.
            "a\u{fe0f}",
            "1\u{fe0f}",
            "1\u{fe0f}a",
            "\u{2764}\u{fe01}",
            // A second one, and one after a joiner.
            "\u{2764}\u{fe0f}\u{fe0f}",
            "\u{2764}\u{200d}\u{fe0f}",
            "\u{1d173}",
            "\u{1d17a}",
            "\u{1bca0}",
        ] {
            assert_refused(&[
                &format!("https://ok.example/{unseen}"),
                &format!("https://ok.example/?a={unseen}"),
                &format!("https://ok.example/#{unseen}"),
                &format!("mailto:a@ok.example?subject={unseen}"),
            ]);
        }
        assert_refused(&["https://ok.example/\u{fe0f}", "https:\u{fe0f}//ok.example/"]);
    }

    #[test]
    fn a_joiner_in_a_host_is_refused() {
        for joiner in ['\u{200c}', '\u{200d}'] {
            assert_refused(&[
                &format!("https://bank{joiner}.example/"),
                &format!("https://\u{915}\u{94d}{joiner}\u{937}.example/"),
                &format!("mailto:a@bank{joiner}.example"),
            ]);
        }
    }

    /// The question shows the ASCII form whole, and no name server knows a longer one.
    #[test]
    fn a_host_whose_ascii_form_is_too_long_is_refused() {
        // Letters far from each other: their ASCII form is much longer than they are.
        let label: String = (0..20).filter_map(|at| char::from_u32(0x4e00 + at * 997)).collect();
        let labels = |count: usize| vec![label.as_str(); count].join(".");
        let shown = |address: &str| ascii_hosts(address).first().map(String::len);
        let (fits, long) = (format!("https://{}/", labels(3)), format!("https://{}/", labels(6)));

        assert!(is_web_address(&fits) && shown(&fits).is_some_and(|length| length <= 253));
        assert!(labels(6).chars().count() <= 253);
        assert_refused(&[&long, &format!("mailto:a@{}", labels(6))]);
    }

    #[test]
    fn mailto_with_a_host_that_is_none_is_refused() {
        assert_refused(&[
            "mailto:a@b.example[я.рф]",
            "mailto:a@b.example/я.рф",
            "mailto:?cc=a@b.example%5B%D1%8F.%D1%80%D1%84]",
            "mailto:a@",
            "mailto:a@[я.рф]",
            "mailto:a@ok.example,b@",
            "mailto:a@@ok.example",
            "mailto:a@,b@ok.example",
            "mailto:a@.",
            "mailto:a@-",
            "mailto:a@%5B%D1%8F.%D1%80%D1%84%5D",
            "mailto:a@ok.example?cc=b@",
            "mailto:?to=b@[я.рф]",
        ]);
    }

    #[test]
    fn a_host_that_is_not_what_it_looks_like_is_refused() {
        assert_refused(&[
            "https://bank.example\u{ff0f}.other.example/",
            "https://bank.example\u{2044}.other.example/",
            "https://bank.example\u{2215}.other.example/",
            "https://bank.example\u{29f8}.other.example/",
            "https://bank.example\u{2571}.other.example/",
            "https://bank.example\u{ff20}other.example/",
            "https://bank.example\u{ff1f}.other.example/",
            "https://bank.example\u{ff03}.other.example/",
            "https://bank\u{ff0e}example/",
            "https://bank\u{2024}example/",
            "https://\u{ff42}ank.example/",
            "https://bank.example\u{2105}.other.example/",
            "https://bank.example\u{2100}.other.example/",
            "https://bank\u{200b}.example/",
            "https://bank\u{ad}.example/",
            "https://bank\u{feff}.example/",
            "https://bank\u{e0041}.example/",
            "https://bank.example .other.example/",
            "https://bank.example\u{3000}.other.example/",
            "https://%6fther.example/",
            "https://bank.example%2f.other.example/",
            "https://bank.example;.other.example/",
        ]);
    }

    #[test]
    fn a_port_that_is_no_number_is_refused() {
        assert_refused(&["https://a:b/", "https://a:1:2/", "https://a:123456/", "https://a:-1/", "https://a:\u{661}/"]);
    }

    #[test]
    fn a_broken_ipv6_host_is_refused() {
        assert_refused(&[
            "http://[::1",
            "http://::1/",
            "http://[]/",
            "http://[g::1]/",
            "http://[::1]x/",
            "http://x[::1]/",
        ]);
    }

    #[test]
    fn an_address_that_is_too_long_is_refused() {
        let web = "https://ok.example/";
        let longest = format!("{web}{}", "a".repeat(ADDRESS_LENGTH - web.len()));

        assert!(is_web_address(&longest));
        assert_refused(&[&format!("{longest}a"), &"a".repeat(ADDRESS_LENGTH + 1), &format!("#{}", "é".repeat(1_024))]);
    }

    #[test]
    fn a_host_without_an_ascii_form_is_refused() {
        let long = format!("https://{}.example/", "а".repeat(254));

        assert_refused(&[
            // A mark with nothing before it, a letter that no host may have, and a label that no name server knows.
            "https://\u{301}банк.example/",
            "https://\u{fffd}.example/",
            &long,
            "mailto:a@\u{301}банк.example",
            "mailto:a@ok.example?cc=b@%CC%81%D0%B1.example",
        ]);
    }

    #[test]
    fn mailto_with_an_escape_that_hides_whom_it_goes_to_is_refused() {
        assert_refused(&[
            "mailto:a%EF%BC%A0bank.example",
            "mailto:a@bank%E2%80%8B.example",
            "mailto:%ff@ok.example",
            "mailto:a@ok.example?bcc=b%EF%BC%A0bank.example",
            "mailto:?%74o=a@bank%E2%80%8B.example",
        ]);
    }

    #[test]
    fn mailto_with_nothing_is_refused() {
        assert_refused(&["mailto:", "mailto: ", "MAILTO:"]);
    }

    #[test]
    fn mailto_with_an_unseen_character_is_refused() {
        assert_refused(&["mailto:a@bank\u{200b}.example", "mailto:a\u{ff20}bank.example"]);
    }

    #[test]
    fn mailto_with_the_escape_of_a_line_end_or_a_nul_is_refused() {
        assert_refused(&[
            "mailto:a%0aBcc:b@ok.example",
            "mailto:a%0Db@ok.example",
            "MAILTO:a@ok.example%00",
            "mailto:a@ok.example?subject=b%0D%0ABcc:c@ok.example",
            "mailto:?body=a%0A",
        ]);
    }

    #[test]
    fn mailto_loses_the_headers_that_attach_a_file() {
        for (text, left) in [
            ("mailto:a@ok.example?attach=/etc/passwd", "mailto:a@ok.example"),
            ("mailto:a@ok.example?attachment=/etc/passwd&subject=b", "mailto:a@ok.example?subject=b"),
            ("MailTo:a@ok.example?subject=b&ATTACH=x&body=c&Attachment=y", "MailTo:a@ok.example?subject=b&body=c"),
            ("mailto:a@ok.example?%61ttach=x&attach%6Dent=y&%20attach%20=z", "mailto:a@ok.example"),
            ("mailto:a@ok.example?attach&subject=b", "mailto:a@ok.example?subject=b"),
            // A mail program may know of no fragment.
            ("mailto:a@ok.example#b?attach=x&subject=c", "mailto:a@ok.example#b?subject=c"),
            ("mailto:a@ok.example?subject=b#c&attach=x", "mailto:a@ok.example?subject=b#c"),
        ] {
            assert!(read(text) == Address::Web { address: left.to_owned() }, "{text:?} is not {left:?}");
            assert!(!is_web_address(text), "{text:?} may go to the mail program as it is written");
            assert!(is_web_address(left), "{left:?}");
        }
        assert_refused(&["mailto:?attach=x", "mailto:?attachment=x&attach=y"]);
    }

    #[test]
    fn an_escape_is_decoded_once() {
        assert_inside("readme.md", &[("%252e%252e/x", "%2e%2e/x"), ("%2525", "%25"), ("a%252fb", "a%2fb")]);
    }

    #[test]
    fn a_scheme_in_an_escape_is_a_name() {
        assert_inside(
            "readme.md",
            &[("%6aavascript:x", "javascript:x"), ("javascript%3Ax", "javascript:x"), ("./a:b", "a:b")],
        );
    }

    #[test]
    fn a_page_that_is_not_below_its_root_leads_nowhere() {
        for page in ["/docs/a.md", "../a.md", "a/../b.md"] {
            assert!(read_address(Path::new(page), "x.md") == Address::Refused, "{page}");
        }
    }

    #[test]
    fn a_text_that_is_not_as_it_is_opened_is_not_for_the_browser() {
        assert_eq!(read(" https://ok.example "), Address::Web { address: "https://ok.example".to_owned() });
        assert!(!is_web_address(" https://ok.example "));
        assert!(!is_web_address("readme.md"));
        assert!(!is_web_address("#x"));
        assert!(!is_web_address(""));
    }

    #[test]
    fn an_address_never_prints_what_it_holds() {
        let printed = ["secret.md#secret", "#secret", "https://secret.example"].map(|text| format!("{:?}", read(text)));

        assert_eq!(
            printed,
            ["Inside { path: 9, fragment: Some(6) }", "Here { fragment: 6 }", "Web { address: 22 }"].map(str::to_owned)
        );
    }

    /// Pieces of addresses put together, where a hole would be found sooner than in any text.
    fn pieces() -> impl Strategy<Value = String> {
        let piece = prop::sample::select(vec![
            "..",
            ".",
            "/",
            "//",
            "\\",
            "%2e",
            "%2E",
            "%2f",
            "%5c",
            "%",
            "%00",
            "%25",
            "a",
            "é",
            " ",
            "%20",
            ":",
            "?",
            "#",
            "@",
            "https://",
            "http:",
            "mailto:",
            "file:",
            "\u{202e}",
            "\t",
            "ok.example",
            "[",
            "]",
            "\u{ff0f}",
            "~",
        ]);
        prop::collection::vec(piece, 0..12).prop_map(|pieces| pieces.concat())
    }

    fn assert_stays_inside(page: &str, text: &str) {
        if let Address::Inside { path, .. } = read_address(Path::new(page), text) {
            assert!(path.components().next().is_some(), "{text:?} leads to nothing");
            assert!(path.components().all(|part| matches!(part, Component::Normal(_))), "{text:?}");
            let text = path.to_str().unwrap();
            assert!(text.split('/').all(|part| !matches!(part, "" | "." | "..")), "{text:?}");
            assert!(!text.contains(['\\', '\0']), "{text:?}");
        }
    }

    proptest! {
        #[test]
        fn any_text_stays_inside_or_is_refused(text in any::<String>(), made in pieces()) {
            for page in ["a.md", "docs/a.md", "docs/deep/a.md"] {
                assert_stays_inside(page, &text);
                assert_stays_inside(page, &made);
            }
        }
    }
}

mod positive {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn a_file_beside_the_page() {
        assert_inside(
            "readme.md",
            &[("x.md", "x.md"), ("./x.md", "x.md"), ("a/b/x.md", "a/b/x.md"), (" x.md\n", "x.md")],
        );
        assert_inside("docs/a.md", &[("x.md", "docs/x.md"), (".", "docs"), ("a/../x.md", "docs/x.md")]);
    }

    #[test]
    fn a_file_above_the_page_and_below_the_root() {
        assert_inside("docs/a.md", &[("../x.md", "x.md"), ("%2e%2E/x.md", "x.md"), ("../docs/./b.md", "docs/b.md")]);
        assert_inside("a/b/c.md", &[("../../x.md", "x.md"), ("..", "a")]);
    }

    #[test]
    fn an_empty_part_is_no_folder() {
        assert_inside("readme.md", &[("a//b", "a/b"), ("a/", "a"), ("a///", "a")]);
    }

    /// What a browser makes of each, looked up in one: `f/` stands for the root there.
    #[test]
    fn a_path_is_the_one_a_browser_opens() {
        assert_inside(
            "readme.md",
            &[
                ("a//../b", "a/b"),
                ("a//../../x", "x"),
                ("a//b/../../../x", "x"),
                ("a/b/..//../c", "a/c"),
                ("a//%2e%2e/b", "a/b"),
                ("a///../../b", "a/b"),
                (".//../x", "x"),
                ("a//..", "a"),
                ("a/./../b", "b"),
                ("a//./../b", "a/b"),
                // Of the white space around it a browser takes that of ASCII alone away.
                ("\u{a0}x.md", "\u{a0}x.md"),
                ("x.md\u{a0}", "x.md\u{a0}"),
                ("\u{3000}javascript:x", "\u{3000}javascript:x"),
                (" \t\r\n\u{c}x.md\u{2003} ", "x.md\u{2003}"),
            ],
        );
        assert_inside("docs/a.md", &[("x//../../b.md", "docs/b.md"), ("..//../b.md", "b.md")]);
    }

    #[test]
    fn a_name_with_spaces_and_accents() {
        assert_inside(
            "readme.md",
            &[
                ("my%20caf%C3%A9.md", "my café.md"),
                ("my café.md", "my café.md"),
                ("cafe\u{301}.md", "cafe\u{301}.md"),
                ("%F0%9F%98%80.png", "😀.png"),
                ("a%23b%3Fc.md", "a#b?c.md"),
                ("~/x", "~/x"),
                ("a+b@c.md", "a+b@c.md"),
                (".hidden", ".hidden"),
                ("..a/b..", "..a/b.."),
                ("a%20/b.", "a /b."),
                ("java script:x", "java script:x"),
            ],
        );
    }

    #[test]
    fn a_fragment_alone_is_here() {
        assert_eq!(read(""), here(""));
        assert_eq!(read("  "), here(""));
        assert_eq!(read("#"), here(""));
        assert_eq!(read("#a-part"), here("a-part"));
        assert_eq!(read("#%C3%A9t%C3%A9"), here("été"));
        assert_eq!(read("#a/b?c#d"), here("a/b?c#d"));
        assert_eq!(read("#a\\b"), here("a\\b"));
    }

    #[test]
    fn a_fragment_that_does_not_decode_stays_as_it_is_written() {
        assert_eq!(read("#100%"), here("100%"));
        assert_eq!(read("#%00"), here("%00"));
        assert_eq!(read("#%E2%80%AE"), here("%E2%80%AE"));
        assert_eq!(read("a.md#100%"), Address::Inside { path: "a.md".into(), fragment: Some("100%".to_owned()) });
    }

    #[test]
    fn a_fragment_after_a_file() {
        let with =
            |path: &str, fragment: &str| Address::Inside { path: path.into(), fragment: Some(fragment.to_owned()) };

        assert_eq!(read("a.md#b%20c"), with("a.md", "b c"));
        assert_eq!(read("a.md#"), with("a.md", ""));
        assert_eq!(read("a.md?x=/../..#b"), with("a.md", "b"));
        assert_eq!(read("a.md#b?c"), with("a.md", "b?c"));
        assert_eq!(read("a.md#../x\\y"), with("a.md", "../x\\y"));
    }

    #[test]
    fn a_query_is_dropped() {
        assert_inside("readme.md", &[("a.md?b=c", "a.md"), ("a.md?", "a.md"), ("a.md?\\..//:", "a.md")]);
    }

    #[test]
    fn web_addresses_as_they_are_written() {
        for text in [
            "https://ok.example",
            "http://ok.example/a/../b%zz?c=\\#d",
            "HtTpS://OK.example/",
            "https://пример.рф/страница",
            "https://bu\u{308}cher.example/",
            "https://例え.テスト/",
            "https://हिन्दी.example/",
            "https://ok.example./",
            "https://my_host-1.example:8080/x",
            "https://ok.example:/",
            "http://localhost:3000",
            "http://127.0.0.1/",
            "http://[::1]:8080/x",
            "http://[2001:DB8::192.0.2.1]",
            "https://ok.example/@name",
            "https://ok.example?a@b",
            "https://ok.example#a@b",
            "https://ok.example/a b",
            "mailto:a@ok.example",
            "MailTo:a@ok.example?subject=b c",
            "mailto:a@ok.example?subject=100%25%20b",
            "mailto:a@ok.example,b@ok.example;%20c%20%3Cc@ok.example%3E",
            "mailto:a@ok.example?subject=attach=b&x-attach=c&&attached=d",
            "https://ok.example/?attach=b",
        ] {
            assert!(read(text) == Address::Web { address: text.to_owned() }, "{text:?}");
            assert!(is_web_address(text), "{text:?}");
        }
    }

    #[test]
    fn the_ascii_form_of_a_host_that_is_not_ascii() {
        for (address, hosts) in [
            ("https://пример.рф/страница", ["xn--e1afmkfd.xn--p1ai"].as_slice()),
            ("https://BU\u{308}CHER.example:8080", &["xn--bcher-kva.example"]),
            // The first letter is a Cyrillic one.
            ("https://\u{430}pple.example/", &["xn--pple-43d.example"]),
            ("https://faß.example/", &["xn--fa-hia.example"]),
            ("mailto:a@пример.рф,b@ok.example", &["xn--e1afmkfd.xn--p1ai"]),
            ("mailto:?to=a%40%D0%BF%D1%80%D0%B8%D0%BC%D0%B5%D1%80.example", &["xn--e1afmkfd.example"]),
            ("mailto:a@ok.example?CC=b@bücher.example&subject=c@пример.рф", &["xn--bcher-kva.example"]),
        ] {
            assert!(is_web_address(address), "{address}");
            assert_eq!(ascii_hosts(address), hosts, "{address}");
        }
    }

    #[test]
    fn a_host_named_many_times_is_shown_once() {
        let people = vec!["a@я.рф"; 204].join(",");

        assert_eq!(ascii_hosts(&format!("mailto:{people}")), ["xn--41a.xn--p1ai"]);
        assert_eq!(
            ascii_hosts("mailto:a@я.рф,b@bücher.example,c@Я.РФ?cc=d@BÜCHER.example"),
            ["xn--41a.xn--p1ai", "xn--bcher-kva.example"]
        );
    }

    #[test]
    fn an_address_with_what_an_emoji_or_a_script_needs() {
        for text in [
            "https://ok.example/\u{2764}\u{fe0f}",
            "https://ok.example/\u{2764}\u{fe0e}?a=1\u{fe0f}\u{20e3}",
            // A family, and a heart on fire.
            "https://ok.example/#\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
            "https://ok.example/\u{2764}\u{fe0f}\u{200d}\u{1f525}",
            // A word of Persian and one of Hindi.
            "https://ok.example/\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}",
            "https://ok.example/?a=\u{915}\u{94d}\u{200d}\u{937}",
            "mailto:a@ok.example?subject=\u{2600}\u{fe0f}",
        ] {
            assert!(is_web_address(text), "{text:?}");
        }
    }

    #[test]
    fn mailto_is_told_from_a_page() {
        for (text, is_mail) in
            [("mailto:a@ok.example", true), ("MailTo:a@ok.example", true), ("https://ok.example/mailto:a", false)]
        {
            assert_eq!(is_mail_address(text), is_mail, "{text}");
        }
        assert!(!is_mail_address("mailto.md"));
    }

    #[test]
    fn a_host_in_ascii_has_no_other_form_to_show() {
        for address in
            ["https://ok.example/страница", "http://[::1]/", "https://xn--e1afmkfd.example", "mailto:имя@ok.example"]
        {
            assert!(is_web_address(address), "{address}");
            assert!(ascii_hosts(address).is_empty(), "{address}");
        }
    }

    proptest! {
        #[test]
        fn a_host_shown_is_ascii(text in "(https?://|mailto:a@)[a-zа-яé.@:?=& -]{0,16}") {
            for host in ascii_hosts(&text) {
                prop_assert!(host.is_ascii() && !host.is_empty());
            }
        }

        #[test]
        fn is_web_address_agrees_with_read_address(
            text in prop_oneof![any::<String>(), "(https?://|mailto:| )?[a-zа-я.@:/\\\\#?% -]{0,12}"],
        ) {
            let web = Address::Web { address: text.clone() };
            prop_assert_eq!(is_web_address(&text), read(&text) == web);
            if let Address::Web { address } = read(&text) {
                prop_assert!(is_web_address(&address));
            }
        }
    }
}
