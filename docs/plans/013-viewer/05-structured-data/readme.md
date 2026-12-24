# 013/05 — Structured data

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, testing,
app, ui, docs

CSV and TSV are shown as a table that sorts by a click, JSON and XML as a tree whose branches fold, both with search.
The core parses, the UI draws. A file that is too big, too deep or not valid is shown as text, with a line that says
why. The design: [`../00-design.md`](../00-design.md), goal 9, "Behaviour", "The view", "`commander-content`", "Limits";
decision 11; agent's call 7.

**Depends on:** plan 03 whole (the decoded text, `Finder` and its thread, `Copy`, the find bar) and 01/03 to 01/05.

## Steps

| #   | Step                                                                   | Status      | Consumes                       |
| --- | ---------------------------------------------------------------------- | ----------- | ------------------------------ |
| 01  | [CSV as a table](./01-csv-as-a-table.md)                               | ✔️ done     | 01/02 to 01/05, 03/01 to 03/05 |
| 02a | [JSON and XML as trees, part A: JSON](./02-json-and-xml-as-trees-a.md) | ✔️ done     | 03/03 to 03/05, 05/01          |
| 02b | [JSON and XML as trees, part B: XML](./02-json-and-xml-as-trees-b.md)  | ✔️ done     | 05/02 part A                   |

In this order; the two parts of 02 are a file, a task and a commit each. 02 uses the whole text, the fall back to text,
the search by rows and the row window that 01 makes.

## What holds in every step

- **The file is untrusted.** A parser is a loop over an arena, never a recursion; it counts what it keeps and stops at
  its limit; it looks at the cancel token at least once every 4 096 records or nodes. No input makes it panic.
- **A refusal is never an error on screen**: the mode is taken out of `modes`, the text is shown, and one note says why.
- **What is parsed lives in the session's worker** and dies with it. The window sent is at most `VIEWER_ROWS` rows and
  `WINDOW_BYTES` of text.
- No cell, name or value goes to the debug journal, a log, an error or an agent.

## Conclusions

Built. They are written with the user's check ([09/03](../09-cases-and-docs/03-the-check-with-the-user.md)).
