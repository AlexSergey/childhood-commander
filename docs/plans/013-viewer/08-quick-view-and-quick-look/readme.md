# 013/08 — The quick view and Quick Look

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, macos, modules,
control, testing, e2e, app, ui, docs

The viewer in the other panel, following the active panel's cursor, and macOS's own preview for the formats we do not
draw. The design: [`../00-design.md`](../00-design.md), "Behaviour" (the quick view), "The two ports", "The engine",
"The UI", "The keys", "The agent", "Limits", "Plans" 8, "Risks"; decisions 2, 3 and 9; agent's calls 1, 2, 11 and 14.

**Depends on:** plans 01 to 03 whole, 02/03 (`Previews`, `p/<n>`), 03/04 (`Desktop`). It is built after 04 to 07, so the
quick view shows every mode; it needs nothing of theirs but what a rule below says of a tree, a table and a page.

## Steps

| #   | Step                                                                           | Status      | Consumes                              |
| --- | ------------------------------------------------------------------------------ | ----------- | ------------------------------------- |
| 01a | [The quick view, part A: the engine](./01-the-quick-view-a.md)                 | ✔️ done     | 01/01, 01/03, 02/01, 03/02, 05, 07/02 |
| 01b | [The quick view, part B: the command and the screen](./01-the-quick-view-b.md) | ✔️ done     | 08/01 part A, 01/04, 01/05            |
| 02a | [Quick Look, part A: the thumbnail and the app](./02-quick-look-a.md)          | ✔️ done     | 08/01, 02/01, 02/03, 03/04            |
| 02b | [Quick Look, part B: the panel](./02-quick-look-b.md)                          | ✔️ done     | 08/02 part A, 03/04                   |

In this order. Each part is a file, a task and a commit that passes alone.

## What holds in every step

- **The quick view changes nothing of either panel**: no folder, cursor, selection, window, sort or filter. What gives
  the covered panel back is that nothing took it away.
- **It reads what the cursor rests on, and no more**: no link followed, nothing downloaded from the cloud, no large file
  of a phone.
- **No lock is held over a read, a wait or a call to macOS.**
- **No content of a file** goes to the debug journal, a log, an error or an agent.
- No test sleeps or reads the wall clock, starts the app, opens a Quick Look panel or touches `/Volumes`. What only a
  real window shows is a line for 09/02's `docs/test-cases/viewer.md`, listed at the end of each step.

## Conclusions

Built. They are written with the user's check ([09/03](../09-cases-and-docs/03-the-check-with-the-user.md)).
