# 013/03 — Text

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, macos,
modules, control, testing, app, ui, docs

Any text file is read in parts and shown at once, whatever its size: its encoding detected and changeable, its lines
wrapped or not, searched, gone to by a line, a part or an offset, selected and copied, and highlighted when it is small.
The design: [`../00-design.md`](../00-design.md), "`commander-content`", "The engine", "The UI", "The keys", "Limits";
decisions 12 and 13; agent's calls 3, 4 and 13.

**Depends on:** 01. The settings' section `Viewer` comes from 02/04, which is built before.

## Steps

| #   | Step                                                                                            | Status      | Consumes                              |
| --- | ----------------------------------------------------------------------------------------------- | ----------- | ------------------------------------- |
| 01  | [Encodings, rows and the index](./01-encodings-rows-and-the-index.md)                           | ✔️ done     | 01/02                                 |
| 02a | [Text on screen, part A: the rows](./02-text-on-screen-a.md)                                    | ✔️ done     | 01/03 to 01/05, 02/02 to 02/04, 03/01 |
| 02b | [Text on screen, part B: the line numbers, the encoding and the wrap](./02-text-on-screen-b.md) | ✔️ done     | 02/04, 03/01, 03/02 part A            |
| 03a | [Find and go to, part A: find](./03-find-and-go-to-a.md)                                        | ✔️ done     | 03/01, 03/02                          |
| 03b | [Find and go to, part B: go to](./03-find-and-go-to-b.md)                                       | ✔️ done     | 03/02, 03/03 part A                   |
| 04  | [Select and copy](./04-select-and-copy.md)                                                      | ✔️ done     | 03/02, 03/03                          |
| 05  | [Highlighting](./05-highlighting.md)                                                            | ✔️ done     | 03/02 to 03/04                        |

Strictly in this order. 02 and 03 have two parts each: every part is a file, a task and a commit that passes alone.

## What holds in every step

- **A place in a text is a byte offset of the file**, and a row's start is told by the bytes near it alone: at most
  `ROW_BYTES` before it, plus `SYNC_BYTES` in an encoding of two-byte characters. So every way to a row (from the start,
  from the end, from the middle) gives the same rows.
- **No read is as large as the file.** Every read is at most `INDEX_BLOCK`; what is kept is a window (`VIEWER_ROWS`,
  `WINDOW_BYTES`), the counts of the index (8 bytes for each MiB) and, for a text of at most `WHOLE_TEXT`, the text.
- **No read under the engine's lock**, each inside `readers.enter(&zone)`; the token is looked at between two reads.
- **An answer is published only while its session and its request are the current ones**: a newer request of its kind
  takes its place in the mailbox, and an answer found late is dropped, not shown.
- **At most three threads for a session**: `commander-viewer`, `commander-viewer-index`, `commander-viewer-find`. A new
  index or a new search is taken up by its thread when the old one has seen its token; no second thread is started
  beside one that a disk holds.
- **Nothing of the file's content** is in a log, an error, the debug journal or the answer to an agent; `Debug` of what
  holds rows, a query or a copied text prints their number or length alone.
- **Tests**: `Bytes` in memory that records its reads; no sleep, no wall clock; negatives first.

## Conclusions

Built. Written with the user's check ([09/03](../09-cases-and-docs/03-the-check-with-the-user.md)), but for what step 05
measures: the parsers are in no first chunk. Before it the first chunk
(`index`) was 327.43 kB (104.97 kB gzipped) and the theme's (`modern`) 84.61 kB (21.79 kB); after it 328.84 kB
(105.56 kB) and 85.00 kB (21.92 kB). What highlights is a chunk of about 284 kB, the script of a worker that is
started, and loads the chunk of one language, when a text of a language is shown.
