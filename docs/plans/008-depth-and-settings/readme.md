# 008 — The reference look and the settings screen

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui, core, engine, app, docs

## Goal

The main window in the reference project's look — the same palette with its depth: sheen, elevation, card and tile
surfaces, a sparing accent glow, fading separators, the full type scale and quiet controls — and the settings as a
full-window section after the reference project's: a search field, a sidebar of sections, pages of panels of rows
with a description each, opened by the gear and `⌘,`, closed by Back or `Escape`. The core sends every setting's
section and description and the ordered list of sections. The design: [`00-design.md`](./00-design.md); its section
"Implementation" holds every contract the steps build.

Branch: `feat/008-depth-and-settings` (worktree `../childhood-commander-008`), squash-merged into `main` once when
done ([`../../workflow.md`](../../workflow.md)).

## Plans

| #   | Plan                                                                         | Status      | Steps | Depends on | What                                                                      |
| --- | ---------------------------------------------------------------------------- | ----------- | ----- | ---------- | ------------------------------------------------------------------------- |
| 01  | [The depth tokens and their checks](./01-depth-tokens/readme.md)             | ✔️ done     | 3     | —          | contrast parser, primitives, semantic depth, scales, type, motion         |
| 02  | [Sections and descriptions in the core](./02-sections-in-the-core/readme.md) | ✔️ done     | 2     | —          | sections, descriptions, the file's notice, bindings, the UI's fixtures    |
| 03  | [The controls](./03-the-controls/readme.md)                                  | ✔️ done     | 4     | 01         | buttons, segmented control, switch, select, search field, notice, icons   |
| 04  | [The window in the new look](./04-the-window-in-the-new-look/readme.md)      | ✔️ done     | 4     | 01, 03     | title strip, divider, action bar, panels, rows, notice line, dialogs      |
| 05  | [The settings screen](./05-the-settings-screen/readme.md)                    | ✔️ done     | 4     | 02, 03, 04 | the search, the model, the kit's screen, the frame, the plain kit, app    |
| 06  | [End to end, mockups and docs](./06-end-to-end-mockups-and-docs/readme.md)   | ✔️ done     | 3     | 01–05      | e2e, contrast and motion in the browser, mockups 0.2.0, docs, conclusions |

### Order

20 steps, one commit each, in the order of the table; each step names what it consumes. Plans 01 and 02 touch
different files and may run side by side in two worktrees. Plan 03 runs after 01 (it reads the new tokens; plan 01
has moved every reader of a removed token to its nearest new one, so 03 and 04 only restyle). Plan 04 runs after 03
(the buttons, the track classes, the notice). Plan 05 runs after 02, 03 and 04: it reads the core's richer view and
the controls, and it changes `frame.tsx` and `modern.css` after plan 04 has. Plan 06 comes last; its step 03 is the
user's look and the checkpoint. Two steps never edit the same files at once; `Cargo.lock` is never merged by hand.

A step that changes a contract of the IPC (only 02/02) does the whole change in its commit: the core, the engine,
the regenerated bindings (`UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`), the UI's `ipc/`,
`state/`, `logic/`, both kits and the e2e fixtures, so every commit builds and its tests pass.

### A step file

As in plans 002 and 003: **Consumes**, **Files**, **Produces**, **Tests** (names, negative cases first), **Checks**,
**Docs**, **Commit**; after it is built, **Notes from the implementation**.

## Global constraints

Every step's requirements include these:

- Nothing is written to the user's files: no operation is wired; `NoOperations` stays.
- Tests never reach the real home, `/Volumes` or the data folder: fixture trees in temporary folders, fake probes and
  fake ports; no `thread::sleep` and no wall clock in tests; a wait is a channel with a timeout.
- A step that changes what an e2e screenshot shows rewrites it in its own commit (`npx playwright test
  --update-snapshots=all`, run in `app/ui`; the plain update leaves a diff under the tolerance unrewritten), never
  deletes a file, and looks at every rewritten image, so `npm run test:e2e:ui` passes after every commit.
- A step that changes a contract of the IPC (a Rust type the bindings carry) does the whole change in its commit: the
  core, the engine, the regenerated bindings (`UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`),
  the UI's `ipc/`, `state/`, `logic/`, both kits and the e2e fixtures, so every commit builds and its tests pass.
- No `unsafe` code; `commander-macos` is not created.
- Every text on screen comes from a dictionary: the core's `Text` or a `ui.*` key of `app/ui/src/locales/en.json`.
  No literal string in a component. What the settings list, their order, sections and descriptions come from the core.
- Components never call `invoke`; everything goes through `app/ui/src/ipc/`. A kit imports `logic/` only as types.
- Colours only in `themes/modern/tokens/primitive.css`; components read semantic tokens only; no raw length in a
  component but the hairline (every length of the reference project's CSS becomes a token).
- The CSS baseline is Safari 16 (macOS 13): no `color-mix()`, `@property`, `linear()`, `@starting-style`, nesting or
  `transition: all`; shadows are never animated (a glow is a pseudo-element faded by `opacity`); the content security
  policy stays `style-src 'self'` (per-frame values through React's `style` prop).
- Reduced motion keeps every duration at 0 ms; increased contrast drops every glow and the focus ring's halo.
- The reference project's code is adapted, never pasted as is, and never named in the repository (decision 1).
- Coverage stays at 90 % or more (Rust lines; UI lines, branches, functions, statements); every commit passes the
  hooks; `npm run pre-push` passes at the end of each plan.
- No new dependency; a step that finds it needs one stops and asks.
- Commit messages are Conventional Commits with no AI attribution.

## Review focus

The cases no step's own feature asks for and a person meets first. Each gets its test in the step that builds it.

1. **`Escape` in the right order**: with a query, `Escape` clears it, every section comes back and the screen stays;
   a second one closes it and the focus goes back to what had it (the panel after `⌘,`, the gear after a click);
   `Escape` that closes an open select's list does not close the screen.
2. **The panels come back as they were**: the huge folder scrolled to row 50 000 with its cursor shows the same rows
   and cursor after the settings close, and the keys work again at once; a volume ejected while the settings are open
   has moved its panel home when they close.
3. **A settings file the app cannot write** (written by a newer version, or unreadable): the notice says why, every
   control is disabled and nothing is sent; a broken file says the defaults are in use and stays editable.
4. **Odd searches**: spaces only, a query that matches nothing (the section list empty, "Nothing matches"), mixed
   case, a match in a description only, a section matched by its title alone, the current section losing its match
   as the query grows, a text whose lower case changes its length — no wrong mark, no error, `Enter` does nothing when
   nothing matches.
5. **Increased contrast and reduced motion**: no glow, a focus ring still visible without its halo, every text pair at
   AA; nothing moves.
6. **The narrowest window** (900 × 600): the settings sidebar and the page fit, a long description wraps and never
   runs under the control; the panels' columns still hide in their order.
7. **Keyboard only**: `⌘,`, type, `Enter`, change the value with the arrows, `Escape` twice — and the panels take
   the keys again.

## Acceptance

- The main window and its dialogs look as the approved 0.2.0 mockups show, in the same palette with the reference
  project's depth.
- The gear and `⌘,` open the settings screen: sections from the core, every row with its description, the search that
  keeps only the matching sections and marks what it found (decision 5), the file's notice; Back and `Escape` close it
  and the panels are as they were.
- The contrast test reads every new surface and fill; the token-use test and the CSS guard pass unchanged in rule.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built on 2026-12-06 in 20 steps (30 commits, with the review fixes and this record) on
`feat/008-depth-and-settings`. The last step ran without the user: on 2026-12-06 they asked for the plan to be run
to its end autonomously with subagents, with the recommended decisions taken, the screenshots put into
`docs/mockups` and the branch merged into `main` as before. Their look at the app, the checkpoint of step
[06/03](./06-end-to-end-mockups-and-docs/03-mockups-docs-and-conclusions.md), was done on 2026-12-09 (below).

### Built

- **The depth** (plan [01](./01-depth-tokens/readme.md)): the reference palette's depth in the modern kit's tokens
  (the sheen, the elevation triplets, the sidebar and tile surfaces, the glows, the fading separators, the half-step
  spaces, the type scale, the calmer motion), every glow `none` under increased contrast and every duration 0 ms under
  reduced motion; the contrast test reads angled, radial and layered gradients.
- **The core** (plan [02](./02-sections-in-the-core/readme.md)): every setting's section and description, a module's
  settings in its own section, the ordered sections that hold a shown setting, `readOnly` and the file's notice in
  the core's words.
- **The kit** (plans [03](./03-the-controls/readme.md) and [04](./04-the-window-in-the-new-look/readme.md)): the
  buttons, the segmented control, the switch, the select, the search field, the notice and their icons; the title
  strip, the divider, the action bar, the panels, the rows and the cursor, the notice line and the dialogs in the new
  look.
- **The settings screen** (plan [05](./05-the-settings-screen/readme.md)): a full-window section in place of the
  panels, opened by the gear and `⌘,`, closed by Back and `Escape`; the search that keeps the matching sections and
  marks what it found; the file's notice and the disabled controls of a read-only file.
- **The proof** (plan [06](./06-end-to-end-mockups-and-docs/readme.md)): 140 Playwright tests (70 in each of WebKit
  and Chromium), the screenshots of every screen in the new look, now the release's mockups
  ([`../../mockups/README.md`](../../mockups/README.md), 0.2.0).
- **At the end**: 625 Rust tests, line coverage 96.9 %; 494 UI unit tests, 99.4 % lines, 95.1 % branches; 75 tests of
  the scripts. `npm run pre-push` and `npm run test:e2e` pass.

### The user's look

Done on 2026-12-09: the user glanced over the points below and accepted them, the ones carried from plan 003 included
(the user, 2026-12-09). What was to be judged, as written before:

The user should run the app (`npm run dev`) on real folders, open the settings by the gear and by `⌘,`, search,
close them by Back and by `Escape`, look at every mockup of [`../../mockups/README.md`](../../mockups/README.md),
0.2.0, and judge in particular:

1. **The action bar's strip stays empty while the settings are open** (pre-flight finding 16, taken as recommended):
   the frame's rows keep their size so no panel asks for rows; the screen could take the strip instead.
2. **After `⌘,` and `Escape` the focus goes to the body**, not the panel's list as review focus 1 asks: the panels
   hold no focusable list and the keymap listens on the window, so the keys work at once
   ([`../../known-issues/ui-focus-after-settings-goes-to-body.md`](../../known-issues/ui-focus-after-settings-goes-to-body.md)).
   Opened by the gear, the focus goes back to the gear.
3. **The contrast of agent's call 6 of plan 01**, accepted on 2026-12-06 by the user's decision to take the
   recommended calls: no tertiary text on `--surface-pressed`, and the white text of a primary button checked on
   `--accent-fill`, not on the sheen's far corner.
4. **The settings screenshots carry a "Demo" section** that only the tests' settings have; `settings-module` shows the
   demo setting's problem on purpose, to show how a problem is drawn.
5. **Carried from plan [003](../003-base-ui/readme.md)**, still to be looked at: `PageDown` moves by the window with
   its overscan, a page about 16 rows longer than the screen; the window's chrome by hand (dragging by the title
   strip, the traffic lights' place, double-click to zoom, the 900 × 600 minimum); the `…` of a long path is not a
   button; the scrolling of 100 000 entries by the trackpad and by holding `↓` and `PageDown`, with Web Inspector's
   Timelines; a click on an action bar button still gives it no focus in WebKit, so its dialog gives the focus back to
   the body
   ([`../../known-issues/ui-action-bar-click-gives-no-focus.md`](../../known-issues/ui-action-bar-click-gives-no-focus.md)).

A change the user asks for is made as a fix in the plan it belongs to; the mockups are then taken again.

### Decided

- The user's decisions of the design stand ([`00-design.md`](./00-design.md), "Decisions"); the agent's calls of the
  design and of each plan were taken as written, with the changes each plan's conclusions name, and wait for the
  user's confirm. The pre-flight rulings are in commit `docs(docs): plan 008 pre-flight rulings`.
- The language's description quotes the option's name: “Same as the system” (step 02/01's review).
- A selected row's accent bar is drawn by the row's `::before`: a coloured start border on a rounded row left specks
  in WebKit ([`../../hacks/README.md`](../../hacks/README.md)).
- The frame's progress has the notice line's padding, on the progress so that an idle row takes no height, and its
  Cancel sits at the end ([`../../hacks/README.md`](../../hacks/README.md)).
- The release's mockups are the WebKit screenshots, in UTC and `en-US`; the 0.1.0 mockups stay as plan 003's record.
- The final review's fixes: `Escape` with a query clears it and focuses the search field wherever the focus is on the
  screen, and only an `Escape` with an empty query closes it (decision 2, review focus 7); the gear and `⌘,` do
  nothing while the settings are loading or refused, so the screen never appears by itself later (the known issue
  written by step 05/04 is gone).

### Left for later

- Known issues written by this plan:
  [the focus after `⌘,` and `Escape`](../../known-issues/ui-focus-after-settings-goes-to-body.md),
  [the action bar's click without focus](../../known-issues/ui-action-bar-click-gives-no-focus.md).
- Shortcuts recorded in [`../../hacks/README.md`](../../hacks/README.md): the selected row's accent bar as a
  pseudo-element, the operation's padding on the progress.
- Not drawn yet: a module view's progress dialog has no screenshot of its own; the `Panels` section, listed once it
  holds a shown setting; a control for a shown `Number` setting.
- Deferred work: no row of [`../../deferred/README.md`](../../deferred/README.md) was touched or became due; the next
  due is the sandbox mode (plan 004).
