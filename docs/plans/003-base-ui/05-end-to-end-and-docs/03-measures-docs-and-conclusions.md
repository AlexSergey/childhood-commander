# 003/05/03 — Measures, docs and conclusions

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** docs

The plan's numbers measured once by hand in the real app, the user's look at the app and the screenshots, the approved
screenshots kept as the release's mockups, every doc brought up to what was built, the conclusions written. A
checkpoint: the global plan is not done before the user has looked (the plans README, "Design"). The design:
[`../00-design.md`](../00-design.md), "Testing", "Acceptance" of [`../readme.md`](../readme.md); rule 3 of
[`../../../rules.md`](../../../rules.md) (a measured number goes into its plan).

## Consumes

Steps 01–02: the screenshots, the golden files, the size of a `PanelChanged` printed by
`the_panel_event_carries_the_window_not_the_listing`; plans 01–04: what they built and their notes.

## Files

- `NO_COMMIT/make-huge-folder.ts` — never committed: makes `NO_COMMIT/huge/` with 100 000 empty files
  (`file-000000.txt` …) and 20 folders; run with `node NO_COMMIT/make-huge-folder.ts`.
- `docs/mockups/0.1.0/{main-window,settings,empty-folder,failed-folder,huge-folder-middle,long-names,loading,
  narrow-window}.png` — the WebKit screenshots of step 01, copied once the user approves them.
- `docs/mockups/README.md` — `## 0.1.0`, "Approved on <date> for plan 003.", a row per file.
- `docs/architecture/README.md` — "Crates" (`commander-system`: `LocalZones`, `VolumeProbe`, `SystemProbe`, the
  `notify` watcher), "Zones" (volumes, their space, live mounts and ejects), "The panels" (the parent row, the row
  window and `MAX_WINDOW`, the cursor after going up, an open that fails keeps the panel), "Events and commands"
  (seventeen commands, `OpenFailed`, `OpenSettings` kept by the UI), "The app's data folder and settings" (hidden
  settings, `core.ui.divider`, a setting's view carrying its resolved texts, the settings read once at the start),
  "UI" (the settings screen, `SettingsSheet` and the settings button in the kit contract, the virtual list, the
  tokens in two layers, the overlay title bar).
- `docs/testing.md` — the counts of tests, the contrast, token-use and CSS-guard tests, the new e2e specs and
  golden files, the screenshots' time zone and locale.
- `docs/dependencies.md` — checked: `rustix`, `notify` and their versions and licences as plan 01 added them.
- `docs/known-issues/system-free-space-purgeable.md` and its row in `docs/known-issues/README.md` — checked: written by step
  01/05 (the free space is what `statfs` gives an ordinary user, less than the "available" space macOS shows, which
  counts purgeable space; agent's call 6 of the design), brought up to what was measured.
- `docs/hacks/` — a file and a row per shortcut the plans' notes name; none if none was taken.
- `docs/deferred/README.md` — rows the plan touched updated; none is expected to be due.
- `docs/plans/003-base-ui/0{1..5}-*/readme.md` — every sub-plan's "Conclusions" (built, decided, left for later) and
  its steps' status ✔️; `docs/plans/003-base-ui/readme.md` — "Conclusions" with the measures; statuses ✔️ done.
- `docs/plans/README.md` — 003 → ✔️ done, only after the user's look.

## Produces

The measures, in the global readme's conclusions, each with how it was taken (the built app, `npm run tauri build`
or `npm run dev`, the Mac's model, three runs, the median):

- scrolling `NO_COMMIT/huge/` (100 000 entries) from the top to the end by the trackpad and by holding `↓` and
  `PageDown`: frame time and dropped frames from Web Inspector's Timelines;
- the size of one `PanelChanged` in bytes (the JSON of the window of step 02, printed by
  `cargo nextest run -p commander-e2e --test browse --no-capture`, and by hand for 100 000 entries);
- listing time: from `Enter` on `huge` to the panel ready.

A number worse than smooth scrolling (dropped frames while holding a key) is reported to the user before the plan is
called done. So is the page size: `PageDown` moves by the window the kit asks for, the visible rows and 8 rows of
overscan each side, so a page is about 16 rows longer than the screen (the design's row window and agent's call 3 of
plan 03); the user judges it at the checkpoint.

## Tests

None new. The checkpoint: the user looks at the app on real folders and at every screenshot; a change they ask for is
made in the step it belongs to (a fix commit) before the mockups are copied.

## Checks

- `npm run pre-push`, `npm run test:e2e`
- `git status` shows nothing under `NO_COMMIT/`; `npx prettier --check docs`

## Docs

This step is the docs.

## Commit

`docs(docs): plan 003 — measures, mockups, docs and conclusions`

## Notes from the implementation

- Run without the user, by their decision of 2026-12-06: the screenshots were looked at by the agent and copied as the
  mockups; the user's look, the scrolling in the real app (Web Inspector) and `Enter` on `huge` in the real app are
  pending and listed in the global plan's conclusions.
- The `PanelChanged` size and the listing time of 100 000 files were taken with a change to
  `the_panel_event_carries_the_window_not_the_listing` (a fixture of 100 000 files, a timer) that was not committed.
- `docs/plans/README.md` marks 003 done before the user's look, as the user asked for the plan to be finished and
  merged; the look is recorded as pending.
- Three shortcuts went to `docs/hacks/`, two known issues to `docs/known-issues/`; `docs/dependencies.md` already
  listed `rustix` 1.1.6 and `notify` 8.2.2 as built; no deferred row changed.
