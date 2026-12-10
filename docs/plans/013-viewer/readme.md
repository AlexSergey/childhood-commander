# 013 — The viewer on F3 and quick view

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, content, system, macos,
app, ui, testing, e2e, docs

## Goal

F3 shows the file under the cursor: text in any common encoding, any file as hex, images browsed through the folder,
CSV as a table, JSON and XML as trees, Markdown and HTML rendered with no script and nothing remote, and the file's facts. The same viewer lives in the other
panel as a quick view that follows the cursor, and macOS's Quick Look shows what we do not draw. The design:
[`00-design.md`](./00-design.md).

## Plans

1. **The frame**: the content port, the crate `commander-content`, the viewer's session in the engine, the read-only
   view channel, F3 and Esc, switching modes, the file's info.
2. **Text**: encodings, the line index of a huge file, wrap, search, go to line or position, select and copy.
3. **Hex**: rows of bytes with their offsets and characters, search by bytes, go to an offset.
4. **Images**: fit, 1:1, zoom and pan, rotate the view, browse the folder, decoded by the web view or by macOS.
5. **Markdown**: rendered by the theme from a typed document, the outline, relative images and links.
6. **HTML**: rendered in an isolated frame, no script, nothing remote; the source with highlighting.
7. **Quick view** in the other panel, following the cursor.
8. **Quick Look** as the fallback for formats we do not draw.
9. **Remote images on request** for Markdown and HTML, after the network guard of plan
   [022](../022-connections/readme.md).

## Acceptance

- Every mode's cases pass in the sandbox, negatives first; the viewer writes nothing, anywhere.
- A CSV opens as a table and a JSON or XML file as a folding tree; an invalid one falls back to text, saying why.
- A 2 GB text file opens at once and scrolls to its end without reading it whole.
- An HTML page with scripts runs none of them, and no request leaves the Mac until the user asks for images.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
