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
- **Safe**: HTML inside the Markdown is sanitised, scripts never run; remote images are not loaded, by the
  [privacy restriction](../restrictions/privacy.md) (the same open question as the HTML viewer: an explicit "load
  remote images" action or not); remote links are offered to the system browser only on the user's click.
- Open: front matter shown as a table or hidden; diagrams in code blocks and math formulas rendered or left as code;
  rendering by a dependency under a permissive licence or by our own parser; huge files rendered lazily.
