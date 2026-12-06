# 003/05 — End to end and docs

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** e2e, ui, docs

The proof that the plan's acceptance holds and the record of what was built: the UI's flows and every screen of the
design in WebKit and Chromium on a mocked core, the browsing of real folders by the core end to end, the scrolling of
100 000 entries measured by hand in the real app, the approved screenshots kept as the release's mockups, the docs
brought up to date and the conclusions written. The design: [`../00-design.md`](../00-design.md), "Screens",
"Testing", "Acceptance" of [`../readme.md`](../readme.md) and its review focus.

Depends on plans 01–04: every contract they built is driven here; nothing new is built but tests, fixtures and docs.

## Steps

| #   | Step                                                                    | Status      | Consumes    |
| --- | ----------------------------------------------------------------------- | ----------- | ----------- |
| 01  | [The UI end to end and the screenshots](./01-ui-end-to-end.md)          | ✔️ done     | 01–04       |
| 02  | [Browsing end to end in the core](./02-core-end-to-end.md)              | ✔️ done     | 01/01–01/05 |
| 03  | [Measures, docs and conclusions](./03-measures-docs-and-conclusions.md) | ✔️ done     | 05/01–05/02 |

Step 02 touches only `crates/e2e/` and `fixtures/golden/`, so it may run beside step 01 in a second worktree.

## Agent's calls (to check)

1. **The 100 000-entry folder is generated in the page**: the mock answers `show_rows` by building the asked window
   from its index (names `file-000000.txt` …), so no fixture of 100 000 rows is written to the repository.
2. **The screenshots run in the time zone `UTC` and the locale `en-US`** (Playwright's `timezoneId`, `locale`), so the
   date column is the same on every Mac.
3. **The release's mockups are the WebKit screenshots** (the reference engine), copied to `docs/mockups/0.1.0/` after
   the user approves them.
4. **The size of a `PanelChanged` event is checked by a test** in the core end to end (it carries the window, not the
   listing) and measured by hand for 100 000 entries; the two numbers go into the conclusions.
5. **The folder of mode `000` test passes with a note when run as root**, as root reads any folder; the mode is put
   back before the fixture tree is dropped, so the temporary folder is always removed.

## Conclusions

Built in 3 steps. The checkpoint of step 03 ran without the user, by their decision of 2026-12-06; their look is
pending ([the global plan](../readme.md), "Conclusions").

- **Built**: four new Playwright specs (`navigation`, `mouse`, `settings`, `screens`) with `e2e/open-browse.ts`, 84
  tests in all over WebKit and Chromium, the screenshots of every screen in UTC and `en-US`; `crates/e2e/tests/browse.rs`
  on the real local source and `LocalZones` against four golden files (`browse-*.txt`); the release's mockups
  ([`../../../mockups/README.md`](../../../mockups/README.md), 0.1.0), copied from the WebKit screenshots.
- **Found and fixed by the screenshots**: the extension after a right-to-left name, a loading panel that said it was
  empty, the raw count key of the shared fixture (step 01's notes).
- **Measured**: the `PanelChanged` size and the listing time of 100 000 files in the core ([the global
  plan](../readme.md), "Measures"); the scrolling in the real app is left for the user.
