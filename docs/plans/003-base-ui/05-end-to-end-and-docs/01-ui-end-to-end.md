# 003/05/01 — The UI end to end and the screenshots

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, e2e

The built UI, under the app's production content security policy, in WebKit and Chromium, on a mocked core that
answers the new commands as the real one does: navigation by keys and by the mouse, the settings sheet, the notice of
a folder that could not be opened, and a screenshot of every screen of the design. The design:
[`../00-design.md`](../00-design.md), "Screens", "Testing"; review focus 2–5 of [`../readme.md`](../readme.md).

## Consumes

Plan 01: `PanelView` with `total`, `rows`, `cursor`; `EntryView`; `Event::OpenFailed`; the commands `open_parent`,
`open_ancestor`, `show_rows`; the parent row, opened by `open_entry` with its id (step 01/03); the settings read at
the start (step 01/07). Plan 03: the window, the virtual list, the path, the zone tabs, the status line. Plan 04: the
settings button, the sheet, `⌘,`. Plan 002: `e2e/core-mock.ts` (`answering`, `refusing`,
`coreCalls`, `pushEvent`).

## Files

- `app/ui/e2e/core-mock.ts` — a third kind of answer, `windowed(folder)`: in the page, `show_rows` is answered by a
  `panel-changed` whose rows are built from `first` and `count` (clamped to `total` and to 256, as the engine does).
- `app/ui/e2e/fixtures/browse.ts` (new) — two panels over a small home below the zone's root (`..`,
  `Documents`, `Photos`, `notes.txt` …), the scripted events of each step (cursor moved, a folder entered, gone up with
  the cursor on the folder left), an `open-failed` with `core.source.permission-denied`; the dictionary read from the
  `en.json` files as `fixtures/demo.ts` does.
- `app/ui/e2e/fixtures/huge-folder.ts` (new) — `HugeFolder = { panel: PanelId; total: number }` and the row it makes
  for an index (`file-000000.txt`, size `index × 1 024`, a fixed date); 100 000 rows.
- `app/ui/e2e/fixtures/screens.ts` (new) — the states: an empty folder, a folder `Failed` with its text, loading, long
  names (255 characters, emoji, right-to-left text) and a path of 30 folders.
- `app/ui/e2e/navigation.spec.ts`, `mouse.spec.ts`, `settings.spec.ts`, `screens.spec.ts` (new).
- `app/ui/playwright.config.ts` — `timezoneId: 'UTC'`, `locale: 'en-US'` in `use`.
- `app/ui/e2e/screenshots/screens.spec.ts/modern/`, `settings.spec.ts/modern/` — written; `smoke.spec.ts/` and
  `demo.spec.ts/modern/` — rewritten (plans 02–04 changed the look). Every image looked at, in both engines.

## Produces

The screenshots the user approves in step 03, named `main-window`, `settings`, `empty-folder`, `failed-folder`,
`huge-folder-middle`, `long-names`, `loading`, `narrow-window` (`<name>-<project>.png`).

## Tests

- `navigation.spec.ts` — Negative: `an open that fails keeps the panel and shows the core's text` (the `role="status"`
  line reads "You may not open that folder.", the rows unchanged, `ArrowDown` still sends `move_cursor`),
  `Backspace at the zone's root changes nothing and shows no notice` (the mock answers `open_parent` with no event).
  Positive: `ArrowUp, ArrowDown, PageUp, PageDown, Home and End send move_cursor with their move`, `Enter on a folder
  sends open_entry`, `Enter on .. sends open_entry with the parent row's id and goes up with the cursor on the folder
  left` (the engine turns it into going up), `Backspace and ⌘↑ send open_parent`, `Tab makes the other panel
  active`.
- `mouse.spec.ts` — Negative: `a click on a placeholder row sends nothing`. Positive: `a click points the cursor`,
  `a double click on a folder opens it`, `a double click on .. sends open_entry with the parent row's id`, `a path
  segment sends open_ancestor with its depth`, `a zone tab sends open_zone`, `scrolling the huge folder asks
  show_rows for the rows in view` (every `count` ≤ 256).
- `settings.spec.ts` — Negative: `keys typed while the sheet is open send nothing`. Positive: `the button opens the
  sheet`, `⌘, opens it` (`Meta+Comma`), `Escape closes it and the focus is back on the button`, `choosing a language
  sends update_setting core.ui.locale`, `the settings look the same` (screenshot `settings`).
- `screens.spec.ts` — Positive, one screenshot each: the main window, the empty folder, the failed folder, the huge
  folder scrolled to row 50 000 (the cursor's index and the status counted from `total`), long names (the extension
  still visible, the path collapsed in the middle), loading, and the main window at 900 × 600 (no column overlaps:
  the bounding boxes of the header cells are asserted disjoint before the screenshot).
- Every spec waits for the drawn result (`toBeVisible`, `toHaveText`), never a fixed delay.

## Checks

- `npm run test:e2e:update --workspace app/ui`, then `npm run test:e2e:ui` passes twice in a row
- `npm run lint:ts`, `npm run lint:code`

## Docs

None (step 03 writes `docs/testing.md`).

## Commit

`test(e2e): browsing, settings and every screen in the UI, with screenshots`

## Notes from the implementation

- Added `e2e/open-browse.ts` (open the app on the mock, `commandNames`, `argsOf`) so the four specs share one setup. The huge
  folder's `HugeFolder` value is `HUGE` in `fixtures/huge-folder.ts`; `windowed(panel, view)` answers `show_rows` for that panel
  only. The row rule is written twice (`hugeRow`, and in the page, which cannot import it).
- The smoke screenshot showed the raw key `core.files.count`: a defect of the shared fixture (`src/test/fixtures.ts`), whose
  status text had no `count` argument, so the plural key could not be chosen. The fixture now carries the argument; the
  screenshot reads "4 files". The raw-key fallback itself stays tested in `i18n/translate.test.ts`.
- Found in the screenshots and fixed here: the extension after a right-to-left name read "txt." (the extension is now an
  isolated left-to-right run), and a loading panel said "This folder is empty" (it no longer does).
- `Escape ... focus back on the button` opens the sheet from the keyboard: Safari does not focus a button on a click, so the
  sheet has no element to give the focus back to after a mouse open. Left as is (see the report).
- Backspace is not in the "keys while the sheet is open" test: the WebKit of the test runner turns it into history back.
