# 013 — The viewer on F3 and quick view

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, markdown, html,
engine, system, macos, modules, control, testing, sandbox, e2e, app, ui, scripts, docs

**Updated:** 2026-12-22 — approved by the user, with the recommended decisions; the design read again against the code
and its "Implementation" written, with the plans below.

**Updated:** 2026-12-24 — merged into `main` before the check with the user, by the user's decision; the check
([09/03](./09-cases-and-docs/03-the-check-with-the-user.md)) waits in line with those of the other open plans, and the
plan stays in progress until then. What the check finds is fixed on `main`.

## Goal

F3 shows the file under the cursor: text in any common encoding, any file as hex, images browsed through the folder, CSV
as a table, JSON and XML as trees, Markdown and HTML rendered with no script and nothing remote, and the file's facts.
The same viewer lives in the other panel as a quick view that follows the cursor, and macOS's Quick Look shows what we
do not draw. The design: [`00-design.md`](./00-design.md).

## Plans

Argued in the design's "Implementation". Twenty-seven steps, eight of them in two parts (`a` and `b`, a file each):
thirty-five tasks, one commit each, built in the order below; the last, 09/03, is the controller's with the user at the
Mac.

| #   | Plan                                                                       | Status         | Tasks | Depends on     | What                                                                                                   |
| --- | -------------------------------------------------------------------------- | -------------- | ----- | -------------- | ------------------------------------------------------------------------------------------------------ |
| 01  | [`01-the-frame`](./01-the-frame/readme.md)                                 | 🔨 in progress | 6     | —              | reading in parts, what a file is, the session, the viewer's keymap, the viewer on screen with the info |
| 02  | [`02-pictures`](./02-pictures/readme.md)                                   | 🔨 in progress | 5     | 01             | the read-only channel to the web view, a picture on screen, pictures macOS decodes, through the folder |
| 03  | [`03-text`](./03-text/readme.md)                                           | 🔨 in progress | 7     | 01, 02         | encodings, rows and the index, text on screen, find and go to, select and copy, highlighting           |
| 04  | [`04-hex`](./04-hex/readme.md)                                             | 🔨 in progress | 1     | 03             | hex with its search, its offsets and its copy                                                          |
| 05  | [`05-structured-data`](./05-structured-data/readme.md)                     | 🔨 in progress | 3     | 03             | CSV as a table, JSON and XML as trees                                                                  |
| 06  | [`06-markdown`](./06-markdown/readme.md)                                   | 🔨 in progress | 3     | 02, 03, 05     | Markdown to a document, the document on screen, links                                                  |
| 07  | [`07-html`](./07-html/readme.md)                                           | 🔨 in progress | 3     | 02, 05, 06     | a page made safe, the page in its frame                                                                |
| 08  | [`08-quick-view-and-quick-look`](./08-quick-view-and-quick-look/readme.md) | 🔨 in progress | 4     | 02, 03, 05, 07 | the quick view, Quick Look                                                                             |
| 09  | [`09-cases-and-docs`](./09-cases-and-docs/readme.md)                       | 🔨 in progress | 3     | all            | the cases and the agent, the docs, the check with the user                                             |

1. [**The frame**](./01-the-frame/readme.md)
   1. [Reading a file in parts](./01-the-frame/01-reading-a-file-in-parts.md)
   2. [What a file is](./01-the-frame/02-what-a-file-is.md)
   3. [The viewer in the engine, part A: a file of a disk](./01-the-frame/03-the-viewer-in-the-engine-a.md)
   4. [The viewer in the engine, part B: folders, links, phones and
      changes](./01-the-frame/03-the-viewer-in-the-engine-b.md)
   5. [A keymap for the viewer](./01-the-frame/04-a-keymap-for-the-viewer.md)
   6. [The viewer on screen](./01-the-frame/05-the-viewer-on-screen.md)
2. [**Pictures**](./02-pictures/readme.md)
   1. [The view channel, part A: the engine](./02-pictures/01-the-view-channel-a.md)
   2. [The view channel, part B: the shell](./02-pictures/01-the-view-channel-b.md)
   3. [A picture on screen](./02-pictures/02-a-picture-on-screen.md)
   4. [Pictures macOS decodes](./02-pictures/03-pictures-macos-decodes.md)
   5. [Through the folder](./02-pictures/04-through-the-folder.md)
3. [**Text**](./03-text/readme.md)
   1. [Encodings, rows and the index](./03-text/01-encodings-rows-and-the-index.md)
   2. [Text on screen, part A: the rows](./03-text/02-text-on-screen-a.md)
   3. [Text on screen, part B: the line numbers, the encoding and the wrap](./03-text/02-text-on-screen-b.md)
   4. [Find and go to, part A: find](./03-text/03-find-and-go-to-a.md)
   5. [Find and go to, part B: go to](./03-text/03-find-and-go-to-b.md)
   6. [Select and copy](./03-text/04-select-and-copy.md)
   7. [Highlighting](./03-text/05-highlighting.md)
4. [**Hex**](./04-hex/readme.md)
   1. [Hex](./04-hex/01-hex.md)
5. [**Structured data**](./05-structured-data/readme.md)
   1. [CSV as a table](./05-structured-data/01-csv-as-a-table.md)
   2. [JSON and XML as trees, part A: JSON](./05-structured-data/02-json-and-xml-as-trees-a.md)
   3. [JSON and XML as trees, part B: XML](./05-structured-data/02-json-and-xml-as-trees-b.md)
6. [**Markdown**](./06-markdown/readme.md)
   1. [Markdown to a document](./06-markdown/01-markdown-to-a-document.md)
   2. [The document on screen](./06-markdown/02-the-document-on-screen.md)
   3. [Links](./06-markdown/03-links.md)
7. [**HTML**](./07-html/readme.md)
   1. [A page made safe](./07-html/01-a-page-made-safe.md)
   2. [The page on screen, part A: the page and its barriers](./07-html/02-the-page-on-screen-a.md)
   3. [The page on screen, part B: the clicks](./07-html/02-the-page-on-screen-b.md)
8. [**The quick view and Quick Look**](./08-quick-view-and-quick-look/readme.md)
   1. [The quick view, part A: the engine](./08-quick-view-and-quick-look/01-the-quick-view-a.md)
   2. [The quick view, part B: the command and the screen](./08-quick-view-and-quick-look/01-the-quick-view-b.md)
   3. [Quick Look, part A: the thumbnail and the app](./08-quick-view-and-quick-look/02-quick-look-a.md)
   4. [Quick Look, part B: the panel](./08-quick-view-and-quick-look/02-quick-look-b.md)
9. [**Cases and docs**](./09-cases-and-docs/readme.md)
   1. [The cases](./09-cases-and-docs/01-the-cases.md)
   2. [The docs](./09-cases-and-docs/02-the-docs.md)
   3. [The check with the user](./09-cases-and-docs/03-the-check-with-the-user.md)

Remote images on request are not built here: they wait for the network guard of plan [028](../028-servers/readme.md).

## Acceptance

- Every mode's cases pass in the sandbox, negatives first, also played by an agent; the viewer writes nothing, anywhere.
- A CSV opens as a table and a JSON or XML file as a folding tree; an invalid one falls back to text, saying why.
- A 2 GB text file opens at once and shows its end without being read whole.
- An HTML page with scripts runs none of them, and no request leaves the Mac; remote images are counted, not loaded.
- The view channel serves nothing outside the shown file's folder: `..`, a link and a dead token are refused.
- A disk that does not answer never holds the window: the viewer closes at once, an eject is not blocked for good.
- Every command of the viewer has its keys in both presets and is in the key editor.
- No content of a file is in the debug journal, a log, an error, or what an agent reads.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built, thirty-four of the thirty-five tasks. They are written with the user's check
([09/03](./09-cases-and-docs/03-the-check-with-the-user.md)), without which the plan is not done.
