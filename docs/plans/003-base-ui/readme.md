# 003 — The modern theme and the two-panel window

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-06 · **Modules:** ui, app, core, engine, system, docs

## Goal

The first full theme kit in the reference project's visual language and a beautiful two-panel window over real folders,
read only, with a settings button and screen; no operations yet. The design: [`00-design.md`](./00-design.md); its
section "Implementation" holds every contract the steps build.

Branch: `feat/003-base-ui` (worktree `../childhood-commander-003`), squash-merged into `main` once when done
([`../../workflow.md`](../../workflow.md)).

## Plans

| #   | Plan                                                          | Status      | Steps | Depends on | What                                                       |
| --- | ------------------------------------------------------------- | ----------- | ----- | ---------- | ---------------------------------------------------------- |
| 01  | [What a panel shows](./01-what-a-panel-shows/readme.md)       | ✔️ done     | 7     | —          | entry data, the row window, going up, volumes, the divider |
| 02  | [The modern visual language](./02-visual-language/readme.md)  | ✔️ done     | 4     | —          | tokens in layers, contrast, the CSS guard, icons           |
| 03  | [The window and the panels](./03-window-and-panels/readme.md) | ✔️ done     | 5     | 01, 02     | title bar, virtual list, columns, path, tabs, divider      |
| 04  | [The settings screen](./04-settings-screen/readme.md)         | ✔️ done     | 2     | 01, 03     | settings in the state, the sheet, `⌘,`                     |
| 05  | [End to end and docs](./05-end-to-end-and-docs/readme.md)     | ✔️ done     | 3     | 01–04      | UI and core e2e, screenshots, measures, docs, conclusions  |

### Order

21 steps, one commit each, in the order of the table; each step names what it consumes. Plan 02 touches only the
modern kit's styles and new files, so steps 02/02–02/03 may run beside plan 01 in a second worktree (02/02 after
02/01, whose tokens it reads); 02/01 rewrites `modern.css` and runs after step 01/02, which changes the panel's rows;
02/04 needs `EntryKind::Parent` and runs after step 01/03. Two steps never edit the same files at once;
`Cargo.lock` is never merged by hand (on a conflict take either side and run `cargo metadata --format-version 1 >
/dev/null`).

A step that changes a contract of the IPC (a Rust type the bindings carry, a command) does the whole change in its
commit: the core, the engine, the app, the regenerated bindings (`UPDATE_BINDINGS=1 cargo nextest run -p
commander-app --test bindings`), the UI's `ipc/`, `state/`, `logic/`, both kits and the e2e fixtures, so every commit
builds and its tests pass.

### A step file

As in plan 002: **Consumes**, **Files**, **Produces**, **Tests** (names, negative cases first), **Checks**, **Docs**,
**Commit**; after it is built, **Notes from the implementation**.

## Global constraints

Every step's requirements include these:

- Nothing is written to the user's files: no operation is wired; `NoOperations` stays.
- Tests never reach the real home, `/Volumes` or the data folder: fixture trees in temporary folders, fake probes and
  fake ports; no `thread::sleep` and no wall clock in tests; a wait is a channel with a timeout.
- An event that must not come is checked with a barrier, not a timeout: after the command under test, the test sends
  a harmless command (`activate_panel` of the panel already active, or a `move_cursor`) and asserts that no unwanted
  event arrives before the barrier's own event.
- A step that changes what an e2e screenshot shows rewrites it in its own commit (`npm run test:e2e:update
  --workspace app/ui`) and looks at every changed image, so `npm run test:e2e:ui` passes after every commit.
- No `unsafe` code; `#![forbid(unsafe_code)]` stays in `commander-system`. `commander-macos` is not created.
- Every text on screen comes from a dictionary: the core's `Text` or a `ui.*` key of `app/ui/src/locales/en.json`.
  No literal string in a component (the names `..` and the path separator excepted).
- Components never call `invoke`; everything goes through `app/ui/src/ipc/`. No business logic in the UI: what is
  listed, its order, the parent row, the extension and the window come from the core.
- Colours only in `themes/modern/tokens/primitive.css`; components read semantic tokens only.
- The CSS baseline is Safari 16 (macOS 13); the content security policy stays `style-src 'self'`.
- Coverage stays at 90 % or more (Rust lines; UI lines, branches, functions, statements); every commit passes the
  hooks; `npm run pre-push` passes at the end of each plan.
- A new dependency updates `docs/dependencies.md` (and `deny.toml` when its licence needs it) in the same commit.
- Commit messages are Conventional Commits with no AI attribution.

## Review focus

The cases no step's own feature asks for and a person meets first. Each has its test in the step named.

1. **A volume ejected while a panel shows it** — the tab goes, the panel moves to the startup disk's home with the
   core's text, the other panel is untouched (01/06, engine and system tests).
2. **A folder macOS does not let the app read** (another user's folder, a protected one under the home) — the panel
   stays in its folder, the notice says why, the keys still work (01/04; 05/02 with a folder of mode `000`).
3. **Key repeat over 100 000 entries** — holding `↓` or `PageDown` keeps the cursor's row on screen and the event
   stays under 256 rows; the end of the list and the start stop the cursor without an error (01/02, 03/03).
4. **Names that do not fit** — a 255-character name, a name with emoji or right-to-left text, a path of 30 folders:
   the name is cut with an ellipsis and its extension stays visible; the path collapses its middle (03/03, 03/04).
5. **The narrowest window** (900 × 600) and a divider dragged to its limit — no column overlaps, the Extension
   column goes first, the divider stops at 20 % and 80 % (03/03, 03/05).

## Acceptance

- Both panels list real folders, move through them from the keys and the mouse, and look as the approved screenshots
  show.
- The settings button opens the settings screen with the theme and the language.
- Contrast, token use and the CSS baseline are checked by tests; 100 000 entries scroll smoothly.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built on 2026-12-04 to 2026-12-06 in 21 steps (34 commits, with the split into steps, the pre-flight rulings and the review fixes) on
`feat/003-base-ui`. The last step ran without the user: on 2026-12-06 they asked for the plan to be run to its end
autonomously, with the recommended decisions taken, and merged into `main` when done. Their look at the app, the
checkpoint of step [05/03](./05-end-to-end-and-docs/03-measures-docs-and-conclusions.md), was done on 2026-12-09 (below).

### Built

- **The core and the engine** (plan [01](./01-what-a-panel-shows/readme.md)): entries with their extension, date and
  hidden flag; a panel event that carries a window of at most 256 rows, not the listing; the parent row, `Backspace`,
  `⌘↑` and the path's folders to go up, the cursor landing on the folder that was left; an open that fails leaves the
  panel where it was (`OpenFailed`); the mounted volumes with their free space, learned from the file events on
  `/Volumes` (`notify`, FSEvents) and an eject that moves its panels home; the divider's place as a hidden number
  setting; the settings with their resolved texts in the UI state from the start.
- **The modern kit** (plans [02](./02-visual-language/readme.md)–[04](./04-settings-screen/readme.md)): the tokens in
  layers with the contrast, token-use and CSS-baseline tests; the kit's own icons; the overlay title bar with its drag
  strip; the virtual list with its columns hiding by the panel's width; the path collapsing its middle; the zone tabs
  with their space; the status line and a quiet action bar; the divider kept by the store; the settings button, `⌘,`
  and the settings sheet.
- **The proof** (plan [05](./05-end-to-end-and-docs/readme.md)): 84 Playwright tests (42 in each of WebKit and
  Chromium) with the screenshots of every screen, now the release's mockups ([`../../mockups/`](../../mockups/README.md),
  0.1.0); the core browsing real folders end to end against four golden files.
- **At the end**: 603 Rust tests, line coverage 96.8 %; 375 UI unit tests, 99.3 % lines, 95.0 % branches; 75 tests of
  the scripts. `npm run pre-push` and `npm run test:e2e` pass.

### Measures

Taken on 2026-12-06 on a MacBook Pro (Mac15,7, Apple M3 Pro), macOS 27.2.1, three runs each, the median given.

| Measure | Result | How |
| ------- | ------ | --- |
| One `PanelChanged`, 64 rows of a folder of 1 001 | 8 605 bytes of JSON | printed by `the_panel_event_carries_the_window_not_the_listing` (`cargo nextest run -p commander-e2e --test browse --no-capture`) |
| One `PanelChanged`, 64 rows of a folder of 100 000 files (100 001 rows with the parent row) | 8 735 bytes of JSON | the same test with a fixture of 100 000 files `file-000000.txt` …, a change never committed; the 130 bytes more are the longer names and the total's digits: the event does not grow with the folder |
| Listing 100 000 files: the open to the ready `PanelChanged` | 306 ms (301, 306, 312) | the same changed test, the engine on the real local folder source and the real `LocalZones` over a temporary folder of 100 000 empty files, timed around `open_entry` to the ready event |
| Scrolling 100 000 entries in the real app (trackpad, holding `↓` and `PageDown`) | not measured | needs a person at the Mac with Web Inspector's Timelines; left for the user's look (below). `NO_COMMIT/make-huge-folder.ts` makes the folder |
| `Enter` on `huge` to the panel ready, in the real app | not measured | the same; the core's own time is the 306 ms above |

What stands in for the scrolling until it is measured by hand: the UI end to end draws the huge folder's middle from
the mock's window (the screenshot `huge-folder-middle.png`); the engine's tests hold that a cursor move or a page
keeps the window under 256 rows and stops at the ends without an error (review focus 3); the event's size above does
not depend on the folder's size.

### The user's look

Done on 2026-12-09: the user checked the window's chrome by hand (dragging, the traffic lights, the zoom on a
double-click, the minimum size) and found it right; the page size of `PageDown` looks adequate and may be tuned later;
the other points below were glanced over and accepted (the user, 2026-12-09). What was to be judged, as written before:

The user should run the app (`npm run dev`) on real folders and look at every mockup of
[`../../mockups/README.md`](../../mockups/README.md), 0.1.0, and judge in particular:

1. **The page size**: `PageDown` moves by the window the kit asks for, the visible rows and 8 rows of overscan each
   side, so a page is about 16 rows longer than the screen (kept as designed by a pre-flight ruling; agent's call 3 of
   plan 03). Shorter pages need the kit to send its visible count apart from the overscan.
2. **The window's chrome by hand**: dragging the window by the title strip; the traffic lights' vertical place
   (`trafficLightPosition` y = 18 against a 40 px strip may sit about 4 px low); double-click on the strip to zoom; the
   900 × 600 minimum.
3. **The collapsed middle of a long path** is a `…` that is not a button, as specified: a folder in the middle is
   reached only by going up level by level. Making the `…` open a menu of the hidden folders is a possible idea for
   later.
4. **The scrolling of `NO_COMMIT/huge/`** (100 000 entries) by the trackpad and by holding `↓` and `PageDown`, with
   the frame time and dropped frames of Web Inspector's Timelines; a dropped frame while a key is held is reported
   before 0.1.0.
5. Seen in the screenshots and fixed after the final review: a size under 1 kB read "120 byte" (English short unit
   names are not plural; bytes now use the long name, "120 bytes"); the failed folder's message sat one row down
   because the screen fixtures drew a parent row the core never sends to a failed or first-loading panel (a fixture
   defect, not the app's); after a mouse click on the settings button, Safari gave no focus to the button, so closing
   the sheet could not give it back (the button now takes the focus on click).
6. The free space under the startup disk's tab against the "available" space the system's windows show
   ([`../../known-issues/system-free-space-purgeable.md`](../../known-issues/fixed/system-free-space-purgeable.md)).

A change the user asks for is made as a fix in the plan it belongs to; the mockups are then taken again.

### Decided

- The user's decisions of the design stand ([`00-design.md`](./00-design.md), "Decisions"); the agent's calls of the
  design and of each plan were taken as written and wait for the user's confirm. The pre-flight rulings are in
  commit `docs(docs): plan 003 pre-flight rulings`.
- The release's mockups are the WebKit screenshots, in UTC and `en-US`.

### Left for later

- Known issues written by this plan: [the free space without the purgeable space](../../known-issues/fixed/system-free-space-purgeable.md),
  [a slow volume delaying every listing](../../known-issues/fixed/engine-zones-list-delays-listings.md),
  [the volumes watcher holding the engine](../../known-issues/fixed/system-watcher-holds-the-engine.md).
- Shortcuts recorded in [`../../hacks/README.md`](../../hacks/README.md): the stderr line of a watcher that does not
  start, the divider's per-mille grid tracks, the huge folder's row rule written twice in the UI e2e.
- Deferred work: no row of [`../../deferred/README.md`](../../deferred/README.md) was touched or became due; the
  next due are the sandbox mode (plan 004) and, before plan 005's operations, the exact non-UTF-8 names and an
  operation's outcome in the UI.
- Not drawn yet: the settings file's state (`broken`, `newer-version`) on the sheet; a `Number` setting shown on it.
