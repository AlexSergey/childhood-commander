# 013/01 — The frame

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, system,
macos, modules, control, testing, e2e, app, ui, scripts, docs

F3 opens the file under the cursor over the two panels and shows its info: what it is, how large, whose, since when.
First the reads of a file in parts, then what a file is by its first bytes, then the session in the engine, its keys,
and its screen. Every later mode is drawn in this frame. The design: [`../00-design.md`](../00-design.md),
"Implementation": "The core", "The engine", "The shell and the wire", "The UI", "The keys", "Plans" 1; decisions 1, 2
and 13; agent's calls 1, 6, 11, 13 and 15.

**Depends on:** nothing of 013. Plans 02 to 09 all stand on it.

## Steps

| #   | Step                                                                                                       | Status      | Consumes            |
| --- | ---------------------------------------------------------------------------------------------------------- | ----------- | ------------------- |
| 01  | [Reading a file in parts](./01-reading-a-file-in-parts.md)                                                 | ✔️ done     | —                   |
| 02  | [What a file is](./02-what-a-file-is.md)                                                                   | ✔️ done     | 01/01               |
| 03a | [The viewer in the engine, part A: a file of a disk](./03-the-viewer-in-the-engine-a.md)                   | ✔️ done     | 01/01, 01/02        |
| 03b | [The viewer in the engine, part B: folders, links, phones and changes](./03-the-viewer-in-the-engine-b.md) | ✔️ done     | 01/01, 01/03 part A |
| 04  | [A keymap for the viewer](./04-a-keymap-for-the-viewer.md)                                                 | ✔️ done     | 01/03               |
| 05  | [The viewer on screen](./05-the-viewer-on-screen.md)                                                       | ✔️ done     | 01/03, 01/04        |

Strictly in this order. 03 has two parts, each a file, a task and a commit that passes alone. After 03 nothing opens the
viewer from the window; after 04 the keys do and nothing is drawn yet; 05 draws it.

## What holds in every step

- **The viewer only reads.** No step writes, renames, removes or locks anything.
- **No lock is held over a read**, and no read runs on the thread that asked. Each read has a bound on its bytes and is
  inside `readers.enter(&zone)`; the token is looked at after entering and between two blocks.
- **No file stays open between two reads**, so the viewer never holds an eject for longer than one read.
- **No content of a file** goes to the debug journal, a log, an error or an agent. A name goes where the panels' do.
- **A mode is offered only from the step that draws it.** Until then its files open on the info.
- Tests run on fakes and temporary trees: no sleep, no wall clock, no `/Volumes`, no start of the app. What only a real
  window shows is listed at the end of the step for 09/02's `docs/test-cases/viewer.md`.

## Conclusions

Built. They are written with the user's check ([09/03](../09-cases-and-docs/03-the-check-with-the-user.md)).
