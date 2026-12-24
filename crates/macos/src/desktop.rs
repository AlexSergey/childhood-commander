//! What the viewer asks of the Mac: the clipboard, the browser, the app that opens a file, and the Quick Look panel.

use std::fmt::Write as _;
use std::path::Path;

use commander_core::{Desktop, DesktopError, is_web_address};
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{NSPasteboard, NSWorkspace};
use objc2_foundation::{NSFileManager, NSString, NSURL};

use crate::ffi::desktop::put_text;
use crate::ffi::{file_url, quick_look};

/// The Mac's clipboard, by `NSPasteboard`, its browser and the app of a file, by `NSWorkspace`, and its Quick Look
/// panel, by `QLPreviewPanel`. Its acts are to be called on the app's main thread, and the panel's do nothing on
/// another; `default_app` is asked on the viewer's own. Nothing here reads what the user has on the clipboard.
#[derive(Clone, Copy, Debug, Default)]
pub struct MacDesktop;

impl Desktop for MacDesktop {
    /// The one place that names the user's own clipboard: no test calls it.
    fn copy_text(&self, text: &str) -> Result<(), DesktopError> {
        let is_put = autoreleasepool(|_| put_text(&NSPasteboard::generalPasteboard(), text));
        if is_put { Ok(()) } else { Err(DesktopError::Failed) }
    }

    /// The one place that hands an address to another program: no test calls it.
    fn open_address(&self, address: &str) -> Result<(), DesktopError> {
        open_by(address, |url| NSWorkspace::sharedWorkspace().openURL(url))
    }

    /// Off the main thread: macOS looks at the file, which may be on a disk that does not answer. The class is not
    /// marked as one of the main thread alone, and `NSFileManager` is safe on any.
    fn default_app(&self, path: &Path) -> Option<String> {
        autoreleasepool(|_| {
            let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&*file_url(path)?)?;
            let shown = NSFileManager::defaultManager().displayNameAtPath(&*app.path()?).to_string();
            Some(app_name(&shown).to_owned())
        })
    }

    /// The one place that opens a panel on the user's screen: no test calls it.
    fn show_quick_look(&self, path: &Path) -> Result<(), DesktopError> {
        let is_shown = autoreleasepool(|_| quick_look::show(path));
        if is_shown { Ok(()) } else { Err(DesktopError::Failed) }
    }

    fn close_quick_look(&self) {
        autoreleasepool(|_| quick_look::close());
    }
}

/// The name of an app without its extension, which macOS shows to those who have all extensions shown.
fn app_name(shown: &str) -> &str {
    shown.strip_suffix(".app").filter(|name| !name.is_empty()).unwrap_or(shown)
}

/// Has `open`, which says whether it did, given the URL of `address` when that is one the browser may be given.
fn open_by(address: &str, open: impl FnOnce(&NSURL) -> bool) -> Result<(), DesktopError> {
    if !is_web_address(address) {
        return Err(DesktopError::Refused);
    }
    let is_opened = autoreleasepool(|_| url_of(&encoded(address)).is_some_and(|url| open(&url)));
    if is_opened { Ok(()) } else { Err(DesktopError::Failed) }
}

/// The URL that is `text` to the letter; `None` when the system would read it as another one.
fn url_of(text: &str) -> Option<Retained<NSURL>> {
    let url = NSURL::URLWithString(&NSString::from_str(text))?;
    (url.absoluteString()?.to_string() == text).then_some(url)
}

/// `address` with every byte that no URL may hold percent-encoded, so that the system has nothing to mend: all of a host
/// or a path that is not ASCII, a space, a quote, a `%` that begins no escape, a second `#`, and the brackets that are not
/// those of an IPv6 host. What is encoded already stays.
fn encoded(address: &str) -> String {
    let mut encoded = String::with_capacity(address.len());
    let (host_from, host_to) = host_of(address);
    let mut has_fragment = false;
    for (at, byte) in address.bytes().enumerate() {
        let is_kept = match byte {
            b'%' => address.as_bytes().get(at + 1..at + 3).is_some_and(|two| two.iter().all(u8::is_ascii_hexdigit)),
            b'#' => !std::mem::replace(&mut has_fragment, true),
            b'[' | b']' => (host_from..host_to).contains(&at),
            _ => byte.is_ascii_alphanumeric() || b"-._~:/?@!$&'()*+,;=".contains(&byte),
        };
        if is_kept {
            encoded.push(char::from(byte));
        } else {
            // Writing to a string does not fail.
            let _written = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// Where the host of `address`, with its port, begins and ends; nothing for a `mailto`.
fn host_of(address: &str) -> (usize, usize) {
    let Some(from) = address.split_once("://").map(|(scheme, _)| scheme.len() + 3) else { return (0, 0) };
    let len = address.bytes().skip(from).take_while(|byte| !b"/?#".contains(byte)).count();
    (from, from + len)
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use commander_testing::FixtureTree;

        use super::*;

        #[test]
        fn a_file_that_is_not_there_has_no_app() {
            let tree = FixtureTree::build(&[]).unwrap();

            assert_eq!(MacDesktop.default_app(&tree.root().join("gone.txt")), None);
        }

        #[test]
        fn any_other_scheme_is_refused_before_the_system_is_asked() {
            for address in [
                "javascript:alert(1)",
                "file:///etc/passwd",
                "x-apple.systempreferences:",
                "ftp://ok.example/",
                "//ok.example/",
                "ok.example",
                "",
                " https://ok.example",
                "https://bank.example@other.example/",
                "mailto:a@ok.example%0ABcc:b@ok.example",
            ] {
                let mut is_asked = false;
                let opened = open_by(address, |_| {
                    is_asked = true;
                    true
                });
                assert_eq!((opened, is_asked), (Err(DesktopError::Refused), false), "{address}");
            }
        }

        #[test]
        fn an_address_that_the_system_does_not_open_is_failed() {
            assert_eq!(open_by("https://ok.example", |_| false), Err(DesktopError::Failed));
        }

        #[test]
        fn a_text_that_the_system_would_mend_is_no_url() {
            for text in ["https://ok.example/a b", "https://пример.рф/", "https://ok.example/%zz"] {
                assert_eq!(url_of(text), None, "{text}");
            }
        }
    }

    mod positive {
        use super::*;
        use crate::ffi::desktop::{put_text, release, text_on};

        #[test]
        fn the_name_of_an_app_has_no_extension() {
            for (shown, name) in [("Preview.app", "Preview"), ("Font Book", "Font Book"), ("a.app.app", "a.app")] {
                assert_eq!(app_name(shown), name);
            }
        }

        #[test]
        fn a_host_in_cyrillic_is_encoded() {
            assert_eq!(encoded("https://пр.рф/я?я#я"), "https://%D0%BF%D1%80.%D1%80%D1%84/%D1%8F?%D1%8F#%D1%8F");
        }

        #[test]
        fn what_no_url_may_hold_is_encoded_and_what_is_encoded_stays() {
            for (address, expected) in [
                ("https://ok.example/a b\"<c>", "https://ok.example/a%20b%22%3Cc%3E"),
                ("https://ok.example/%41%zz%4", "https://ok.example/%41%25zz%254"),
                ("https://ok.example/#a#b", "https://ok.example/#a%23b"),
                ("http://[::1]:80/[a]?[b]", "http://[::1]:80/%5Ba%5D?%5Bb%5D"),
                ("https://ok.example/?a=\\", "https://ok.example/?a=%5C"),
                ("mailto:a@ok.example?subject=b c&cc=d@e.example", "mailto:a@ok.example?subject=b%20c&cc=d@e.example"),
                ("https://ok.example:8080/~a/!$&'()*+,;=:@", "https://ok.example:8080/~a/!$&'()*+,;=:@"),
            ] {
                assert!(is_web_address(address), "{address}");
                assert_eq!(encoded(address), expected);
            }
        }

        #[test]
        fn the_system_is_given_the_very_address_and_changes_nothing_of_it() {
            for address in [
                "https://пример.рф/страница?я#я",
                "HtTpS://OK.example/a/../b%zz?c=\\#d",
                "https://ok.example",
                "https://ok.example:/",
                "http://[2001:DB8::192.0.2.1]/[a]",
                "https://my_host-1.example:8080/x{y}|^`",
                "mailto:имя@пример.рф?subject=a b",
                "mailto:a@ok.example,b@ok.example",
            ] {
                let mut given = None;
                let opened = open_by(address, |url| {
                    given = url.absoluteString().map(|text| text.to_string());
                    true
                });
                assert_eq!((opened, given), (Ok(()), Some(encoded(address))), "{address}");
            }
        }

        #[test]
        fn puts_a_text_on_a_pasteboard_of_its_own() {
            autoreleasepool(|_| {
                let pasteboard = NSPasteboard::pasteboardWithUniqueName();
                let texts = ["first", "", "a\r\nb\0c\u{202e}😀e\u{301}\n"];

                let puts = texts.map(|text| (put_text(&pasteboard, text), text_on(&pasteboard)));
                release(&pasteboard);

                assert_eq!(puts, texts.map(|text| (true, Some(text.to_owned()))));
            });
        }
    }
}
