//! The navigation hook: no frame of the window goes anywhere but to the app's own page, and to the page the viewer
//! shows.

use commander_engine::Engine;
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime, Url};

/// The plugin `links`: no frame leaves the app. Before the engine is in the app's state no page is shown.
pub(crate) fn links<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("links")
        .on_navigation(|webview, url| {
            let dev = webview.config().build.dev_url.as_ref().filter(|_| tauri::is_dev());
            may_go(url, dev, |address| {
                webview.try_state::<Engine>().is_some_and(|engine| engine.page_navigates(address))
            })
        })
        .build()
}

/// Whether a frame may go to `url`: where `may_open` says, or where `is_the_page_shown` says of the address as it came.
fn may_go(url: &Url, dev: Option<&Url>, is_the_page_shown: impl FnOnce(&str) -> bool) -> bool {
    may_open(url, dev) || is_the_page_shown(url.as_str())
}

/// Pure: whether `url` is the app's own. `dev`: the address of the development server, in a development run alone.
pub(crate) fn may_open(url: &Url, dev: Option<&Url>) -> bool {
    let is_the_apps = url.scheme() == "tauri" && url.host_str() == Some("localhost") && url.port().is_none();
    let is_the_dev_servers = dev.is_some_and(|dev| url.origin() == dev.origin());
    is_the_apps || is_the_dev_servers || url.as_str() == "about:blank"
}

#[cfg(test)]
mod tests {
    use tauri::plugin::Plugin;
    use tauri::test::{mock_builder, mock_context, noop_assets};
    use tauri::{WebviewUrl, WebviewWindowBuilder};

    use super::*;

    fn url(address: &str) -> Url {
        address.parse().unwrap()
    }

    fn dev() -> Url {
        url("http://localhost:1420")
    }

    const PAGE: &str = "view://localhost/0123456789abcdef0123456789abcdef/f/a%20b.html";

    /// The answer of an engine that shows `PAGE`.
    fn is_page(address: &str) -> bool {
        address.split('#').next() == Some(PAGE)
    }

    mod negative {
        use super::*;

        #[test]
        fn no_frame_leaves_the_app() {
            for address in [
                "http://localhost:1421/",
                "http://localhost/",
                "https://localhost:1420/",
                "http://127.0.0.1:1420/",
                "http://localhost.evil:1420/",
                "http://example.com/",
                "https://example.com/",
                "tauri://evil/",
                "tauri://localhost:1420/",
                "tauri://localhost.evil/",
                "tauri:localhost",
                "file:///etc/hosts",
                "file://localhost/etc/hosts",
                "data:text/html,a",
                "blob:tauri://localhost/0f",
                "javascript:alert(1)",
                "about:srcdoc",
                "about:blank#x",
                "about:blank?x",
                "view://localhost/0123456789abcdef0123456789abcdef/f/a.html",
                "ipc://localhost/hello",
                "mailto:a@example.com",
            ] {
                assert!(!may_open(&url(address), Some(&dev())), "{address} in a development run");
                assert!(!may_open(&url(address), None), "{address} in a release");
            }
        }

        #[test]
        fn every_other_address_is_refused_and_handed_over() {
            for address in [
                "view://localhost/0123456789abcdef0123456789abcdef/f/b.html",
                "view://localhost/0123456789abcdef0123456789abcdef/l/0",
                "view://localhost/0123456789abcdef0123456789abcdef/f/a%20b%2Ehtml?q#part",
                "view://LOCALHOST:80/0123456789abcdef0123456789abcdef/%6C/0",
                "view://localhost/0123456789abcdef0123456789abcdee/f/a.html",
                "view://other/0123456789abcdef0123456789abcdef/f/a.html",
                "https://example.com/",
                "mailto:a@example.com",
                "file:///etc/hosts",
                "javascript:alert(1)",
                "data:text/html,a",
                "about:srcdoc",
            ] {
                for dev in [Some(&dev()), None] {
                    let mut handed = Vec::new();
                    let may_go = may_go(&url(address), dev, |address| {
                        handed.push(address.to_owned());
                        is_page(address)
                    });
                    assert_eq!((may_go, handed.as_slice()), (false, [address.to_owned()].as_slice()));
                }
            }
        }

        #[test]
        fn the_development_server_never_opens_in_a_release() {
            assert!(!may_open(&url("http://localhost:1420/"), None));
        }

        #[test]
        fn the_plugin_asks_the_table() {
            let mut context = mock_context(noop_assets());
            context.config_mut().build.dev_url = Some(dev());
            let app = mock_builder().build(context).unwrap();
            let window = WebviewWindowBuilder::new(&app, "main", WebviewUrl::default()).build().unwrap();
            let mut links = links();

            assert!(!links.on_navigation(window.as_ref(), &url("https://example.com/")));
            assert!(!links.on_navigation(window.as_ref(), &url("view://localhost/t/f/a.html")));
            assert!(links.on_navigation(window.as_ref(), &url("tauri://localhost/")));
            // A test is a development run.
            assert!(links.on_navigation(window.as_ref(), &url("http://localhost:1420/")));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_shown_page_is_let_through() {
            for fragment in ["", "#part", "#%C3%A9"] {
                let address = format!("{PAGE}{fragment}");
                assert!(may_go(&url(&address), None, is_page), "{address}");
            }
            assert!(may_go(&url("tauri://localhost/"), None, |_| unreachable!(
                "the app's own page is not asked about"
            )));
        }

        #[test]
        fn the_apps_own_page_and_a_blank_one_open() {
            for address in ["tauri://localhost", "tauri://localhost/", "tauri://localhost/index.html", "about:blank"] {
                assert!(may_open(&url(address), None), "{address}");
                assert!(may_open(&url(address), Some(&dev())), "{address}");
            }
        }

        #[test]
        fn the_development_server_opens_in_a_development_run() {
            for address in ["http://localhost:1420", "http://localhost:1420/", "http://localhost:1420/a/b?t=1#x"] {
                assert!(may_open(&url(address), Some(&dev())), "{address}");
            }
        }
    }
}
