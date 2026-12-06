# HTML files rendered on F3

**Since:** 2026-12-06

## Problem

F3 on an HTML file should show it rendered, as a page with its styles and pictures, rather than as source text (the
user, 2026-12-06). This is one kind of file the [viewer](./viewer.md) handles.

## Direction

- **No JavaScript, ever** (the user's decision, 2026-12-06): the page is shown with its HTML, CSS and images; its
  scripts never run, local or remote. A page built by scripts shows only what its HTML holds.
- **The page is drawn in an isolated frame** inside the viewer: its own origin, no access to the app's page, its IPC
  or its storage. It sees only the files of its own folder, read-only, through the viewer's channel, so relative
  links to CSS, images and the site's other pages work.
- **Remote images on request** (the user's decision, 2026-12-06), as in the [Markdown viewer](./markdown-viewer.md):
  nothing remote is loaded when the page opens ([privacy restriction](../restrictions/privacy.md)); **Load images**
  loads its remote images only — no scripts, no styles, no fonts. The core fetches them, so the web view's CSP stays
  closed to every remote origin.
- **Two modes**: the rendered page and its source (the [editor](./editor.md)'s highlighting, read-only), switched by
  a key.
- Links inside the folder open in the viewer, with Back to return; links that lead out of the folder or to a remote
  address are offered to the system browser only on the user's click.
- Open: remote style sheets (a page without them may look broken; they are not images); forms stopped; MHTML and
  `.webarchive` files.
