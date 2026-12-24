# 013/07 — HTML

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, html, engine, app, ui,
scripts, docs

An HTML file is shown as its page, with the styles and pictures of its folder, no script and nothing remote. The design:
[`../00-design.md`](../00-design.md), goal 5, "Safety and privacy", "`commander-markdown` and `commander-html`", "The
view channel", "Risks" (WebKit on macOS 13); decision 7; agent's calls 8, 10 and 16.

**Depends on:** 02/01 (the channel, its policies, the navigation hook), 03/05 (`whole_text`), 05/01 (`fall_back`), 06/03
(links).

## Steps

| #   | Step                                                                                  | Status      | Consumes                                 |
| --- | ------------------------------------------------------------------------------------- | ----------- | ---------------------------------------- |
| 01  | [A page made safe](./01-a-page-made-safe.md)                                          | ✔️ done     | 01/02, 06/01                             |
| 02a | [The page on screen, part A: the page and its barriers](./02-the-page-on-screen-a.md) | ✔️ done     | 07/01, 02/01, 03/05, 05/01, 05/02, 06/02 |
| 02b | [The page on screen, part B: the clicks](./02-the-page-on-screen-b.md)                | ✔️ done     | 07/02 part A, 06/01, 06/03               |

In this order; the two parts of 02 are a file, a task and a commit each. No page is served before 02, and 02 serves only
what 01 made.

## The three barriers, and what each promises alone

|                                                            | `make_safe` (01) | the frame's `sandbox` | the policy of the answer                       |
| ---------------------------------------------------------- | ---------------- | --------------------- | ---------------------------------------------- |
| no script runs                                             | yes              | yes                   | yes                                            |
| no request made by the markup leaves                       | yes              | no                    | yes                                            |
| no request made by CSS leaves (`url()`, `@import`, a font) | **no**           | no                    | **yes, alone**                                 |
| no form is sent, no window or download is opened           | yes              | yes                   | forms alone, and the rest by its own `sandbox` |
| the page does not move itself (`meta refresh`)             | yes              | yes                   | by its own `sandbox`                           |
| a click on a link to the web asks nothing of the web       | yes: `l/<n>`     | no                    | no                                             |

- **A click has a wall of its own, the app's `frame-src view:`**, which stands before the navigation hook: WebKit stops
  a frame that goes to `https:` there and never asks the app, nor does it for `mailto:` (measured on 2026-12-22). It is
  not widened.
  So that a click can still be answered, `make_safe` writes each link to the web as `view://localhost/<token>/l/<n>` and
  gives the list of their addresses; the session keeps it; the hook refuses the navigation and hands it to the engine,
  which asks the question of 06/03 with the n-th address (part B). The channel serves nothing under `l/`.
- **Each is tested with the other two taken out**, on the same hostile files; a "no" of this table is asserted too, so
  nobody reads more into a barrier than it holds.
- **CSS has one barrier against the network, the policy.** A style sheet of the folder is served as it is, so cleaning
  only the page's own styles would promise what it does not keep. The policy's test therefore runs with the frame and
  `make_safe` taken out.
- What only a real window shows goes to `docs/test-cases/viewer.md`; nothing is faked in its place.

## Conclusions

Built. They are written with the user's check ([09/03](../09-cases-and-docs/03-the-check-with-the-user.md)).
