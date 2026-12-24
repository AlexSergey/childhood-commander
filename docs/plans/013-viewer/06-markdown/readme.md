# 013/06 — Markdown

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, markdown, engine,
macos, modules, control, testing, app, ui, scripts, docs

A Markdown file is shown as a finished document in the theme's look, with the pictures of its folder; its links open
files of the folder in the viewer, with a way back, and web addresses in the browser after a question. The design:
[`../00-design.md`](../00-design.md), goal 5, "Behaviour" ("Links"), "The document of Markdown", "An address in a file",
"`commander-markdown` and `commander-html`"; decisions 5 and 6; agent's call 12.

**Depends on:** plan 02's channel (02/01), plan 03 (the decoded text, `Desktop`, the highlighter).

## Steps

| #   | Step                                                     | Status      | Consumes                            |
| --- | -------------------------------------------------------- | ----------- | ----------------------------------- |
| 01  | [Markdown to a document](./01-markdown-to-a-document.md) | ✔️ done     | 01/02                               |
| 02  | [The document on screen](./02-the-document-on-screen.md) | ✔️ done     | 06/01, 02/01, 03/01 to 03/05, 05/01 |
| 03  | [Links](./03-links.md)                                   | ✔️ done     | 06/01, 06/02, 01/04, 03/04          |

In this order. 07/02 needs 03.

## What holds in every step

- **The file is untrusted.** No HTML of it reaches the page: the core gives typed nodes, the UI makes elements of them,
  and nothing is ever set as markup. Depth, blocks and inlines have limits, each with its test.
- **An address of the file stays in the engine**: the UI gets a link's number, and a picture's address of our own
  channel.
- **Nothing is fetched and nothing is opened unasked.** The browser is started only by the user's Open on a question
  that shows the whole address; an agent can never give that answer.
- No text, heading or address of the file goes to the debug journal, a log, an error or an agent.

## Conclusions

**Step 01.** The parser alone and `read_markdown` over files of 8 MiB (`MARKDOWN_LIMIT`), `pulldown-cmark` 0.13.6, in
release, on a busy Mac (`crates/markdown/tests/it/measured.rs`):

| Kind of file                                          | Parser alone          | `read_markdown` |
| ----------------------------------------------------- | --------------------- | --------------- |
| paragraphs of marks (`*a_ `)                          | 0.16 s                | 0.21 s          |
| `[`                                                   | 0.13 s                | 0.18 s, 531 MB  |
| `<`                                                   | under 0.4 s           | 0.18 s          |
| back quotes, apart                                    | 0.11 s                | 0.10 s          |
| nested quotes                                         | 0.22 s                | 0.26 s, 524 MB  |
| `[a](`                                                | 0.38 s                | 0.46 s          |
| nested links, images; references; definitions         | under 0.4 s           | 0.11 to 0.24 s  |
| a table of many columns, of many rows                 | under 0.4 s           | 0.02, 0.09 s    |
| footnotes, `_a `, `<a:b>`, `&amp;`                    | under 0.4 s           | 0.09 to 0.20 s  |
| no end of a tag, of a comment; `<sub>`, `<details>`   | under 0.4 s           | 0.06 to 0.14 s  |
| code, HTML or text under open lists, a line each      | over 20 s for 512 KiB | 0.2 to 0.3 s    |
| lines under open quotes                               | over 20 s for 512 KiB | 0.15 s          |
| fences on lines that end with a lone `\r`             | 25 s                  | 0.03 s          |
| `> ---`, with the parser's own front matter           | 0.3 s for 60 KB       | 0.06 s          |

- **`MARKDOWN_LIMIT` stays 8 MiB.** The slow kinds grow with the square of the size, so no limit in MiB would hold them:
  `MARKDOWN_NESTING`, front matter read by our own code and plain line ends do.
- A search over 1.2 million random files of repeated marks (60 KB, 1 MiB and 8 MiB), half through the parser alone,
  found these kinds; with `MARKDOWN_NESTING` two to four times as high as it is now, no file took `read_markdown` over
  1.1 s while four ran at once, and none made it panic. The bound was then halved: a busy machine takes up to three
  times as long for the same walk.
- The square of the marks, which an older version of the parser took, is gone in 0.13.6: 8 MiB of them in one paragraph
  take 0.2 s. A limit on the marks of a paragraph cut ordinary documents, a table of
  1 300 rows with two bold cells among them, so there is none; the measure is run again when the parser is updated.
