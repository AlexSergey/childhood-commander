# HTML files as live sites on F3

**Since:** 2026-12-06

## Problem

F3 on an HTML file should show it as a working website, with its styles, pictures and scripts, rather than as source
text (the user, 2026-12-06). This is one kind of file the [viewer](./viewer.md) handles.

## Direction

- **The page runs in an isolated frame** inside the viewer: its own origin, no access to the app's page, its IPC or
  its storage. It sees only the files of its own folder, read-only, through the viewer's channel, so relative links
  to CSS, images, scripts and the site's other pages work.
- **Network: off by default.** The app never goes to the network on its own
  ([`../restrictions/privacy.md`](../restrictions/privacy.md)), and opening a file does not count as setting up a
  place. So remote resources (CDN scripts, web fonts, analytics) are blocked. Open: whether the user gets an explicit
  "Allow the network for this page" action, and whether that needs a change to the privacy restriction and the CSP.
- **Two modes**: the rendered page and its source (the [editor](./editor.md)'s highlighting, read-only), switched by
  a key.
- Links that lead out of the folder, or to a remote address, are not followed inside the viewer. Open: whether
  they are offered to the system browser on the user's click.
- Open: whether scripts run by default or behind a switch; how forms, `alert` and downloads behave (all stopped);
  MHTML and `.webarchive` files.
