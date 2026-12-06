# Markdown rendered on F3

**Since:** 2026-12-06

## Problem

F3 on a Markdown file should show it rendered, as a finished document, not as source text (the user, 2026-12-06).
This is one kind of file the [viewer](./viewer.md) handles.

## Direction

- **The full common dialect**: headings, lists, emphasis, links, quotes, tables, task lists, strikethrough,
  footnotes, code blocks highlighted per language (the same highlighting as the [editor](./editor.md)'s).
- **Drawn by the theme**: the rendered document uses the kit's type scale and colours, so it fits every theme (unlike
  an [HTML page](./html-viewer.md), which keeps its own look).
- **Two modes**: rendered and source, switched by a key; an outline of the headings to jump through a long file.
- **Relative images** come from the file's folder through the viewer's read-only channel; a link to another Markdown
  file of the folder opens it in the viewer, with Back to return.
- **Safe**: HTML inside the Markdown is sanitised, scripts never run; remote links are offered to the system browser
  only on the user's click.
- **Remote images on request** (the user's decision, 2026-12-06): not loaded when the file opens, by the
  [privacy restriction](../restrictions/privacy.md); the viewer says how many there are and offers **Load images**.
  Only images are loaded — no scripts, no styles, no other content. The core fetches them and hands them to the web
  view as data, so the web view's CSP stays closed to every remote origin; the privacy restriction gets this exception
  (an explicit action of the user, for the file shown) when it is built. A loaded image tells its server the user's
  address, which the action's hint says.
- Open: whether **Load images** is remembered per file or per folder, or asked each time; front matter shown as a
  table or hidden; diagrams in code blocks and math formulas rendered or left as code; rendering by a dependency under
  a permissive licence or by our own parser; huge files rendered lazily.
