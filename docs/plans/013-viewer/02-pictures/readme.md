# 013/02 — Pictures

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, macos,
system, modules, control, testing, e2e, app, ui, docs

A picture is drawn in the viewer, and the arrows go through those of its folder. The bytes reach the web view by a
channel of its own, which serves the shown file and nothing else; the pictures WebKit may not draw are decoded by macOS.
The design: [`../00-design.md`](../00-design.md), "The view channel", "Pictures", "The two ports", "The UI", "Settings";
decision 8; agent's calls 2, 5, 9 and 16.

**Depends on:** plan 01 whole. Plans 06, 07 and 08 use the channel, 08 the port `Previews`.

**02/01 is the riskiest step of 013**: it opens a way from the web view to the disk. It is built and reviewed alone,
before anything uses it.

## Steps

| #   | Step                                                               | Status      | Consumes            |
| --- | ------------------------------------------------------------------ | ----------- | ------------------- |
| 01a | [The view channel, part A: the engine](./01-the-view-channel-a.md) | ✔️ done     | 01/01, 01/02, 01/03 |
| 01b | [The view channel, part B: the shell](./01-the-view-channel-b.md)  | ✔️ done     | 02/01 part A        |
| 02  | [A picture on screen](./02-a-picture-on-screen.md)                 | ✔️ done     | 01/04, 01/05, 02/01 |
| 03  | [Pictures macOS decodes](./03-pictures-macos-decodes.md)           | ✔️ done     | 02/01, 02/02        |
| 04  | [Through the folder](./04-through-the-folder.md)                   | ✔️ done     | 02/02, 02/03        |

Strictly in this order. 01 has two parts, each a file, a task and a commit that passes alone.

## What holds in every step

- **The token protects nothing** (agent's call 16): the root, the refusals and the policy do. No test and no comment
  leans on it being unknown.
- **A refusal says nothing**: 404, an empty body, the same headers, whatever the reason. No reason is logged.
- **The engine decides what may be served; the shell only carries it.** No path is built in the shell or the UI.
- **No read on the main thread, none under the engine's lock**, each inside `readers.enter(&zone)` and with a limit.
- A picture is untrusted: its size is looked at before it is decoded, here or by the web view.
- No test sleeps, reads the wall clock, needs a real web view, starts the app or touches `/Volumes`.

## Conclusions

Built. They are written with the user's check ([09/03](../09-cases-and-docs/03-the-check-with-the-user.md)).
