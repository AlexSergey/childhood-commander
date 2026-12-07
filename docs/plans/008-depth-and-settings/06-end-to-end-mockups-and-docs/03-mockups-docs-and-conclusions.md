# 008/06/03 — Mockups, docs and conclusions

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** docs

The user's look at the app and at every screenshot, the approved WebKit screenshots kept as the mockups of 0.2.0,
every doc brought up to what was built, the conclusions written. A checkpoint: the global plan is not done before
the user has looked (the plans README, "Design"). The design: [`../00-design.md`](../00-design.md), "Screens",
"Implementation" ("Mockups", "Docs changed by the plan"); "Acceptance" of [`../readme.md`](../readme.md); agent's
calls 3 and 4 of [`readme.md`](./readme.md).

## Consumes

Steps 06/01–06/02: the screenshots and the tests; plans 01–05: what they built and their notes; plan 003's mockups
(`docs/mockups/0.1.0/`), kept.

## Files

- `docs/mockups/0.2.0/{main-window,main-window-contrast-more,settings,settings-search,settings-module,
settings-read-only,empty-folder,failed-folder,loading,huge-folder-middle,long-names,narrow-window,module-view}.png`
  — the WebKit screenshots, copied once the user approves them: from `app/ui/e2e/screenshots/screens.spec.ts/modern/`
  (`main-window`, `main-window-contrast-more`, `empty-folder`, `failed-folder`, `loading`, `huge-folder-middle`,
  `long-names`, `narrow-window`), `settings.spec.ts/modern/` (the four `settings*`) and `demo.spec.ts/modern/`
  (`demo-view-webkit.png` as `module-view.png`).
- `docs/mockups/README.md` — `## 0.2.0` above `## 0.1.0`: "Approved on <date> for plan 008.", the source of the
  images (1200 × 760, the narrow window 900 × 600, UTC, `en-US`), a row per file; the 0.1.0 row of `settings.png`
  unchanged (it is that release's record).
- `docs/architecture/README.md` — "UI": the kit contract's `SettingsScreen` (replacing `SettingsSheet`), the
  frame's `settings` slot drawn in place of the panels (kept mounted, `inert`, hidden) and the gear as a toggle,
  `useSettingsModel` and the pure search of `logic/settings-search.ts`, the tokens' depth (sheen, elevation triplets,
  sidebar and tile surfaces, fading separators, the type scale); "The app's data folder and settings": the core's
  sections (`CoreSection`, `SettingSection`, `SettingsSchema::sections`, an empty section not listed), every
  setting's description, `SettingsView.readOnly` and `.notice`, a module's settings in its own section.
- `docs/testing.md` — the `settings` spec (the screen, the search, the read-only file), the contrast and motion
  checks in `screens`, the contrast test reading angled, radial and layered gradients, the spacing test with half
  steps, the counts of tests.
- `docs/ideas/themes.md`, `docs/ideas/file-list-colour-schemes.md` — the depth tokens a theme or a scheme sets (the
  sheen, the elevation triplets, the `--list-*` group with `--list-row-hover` and `--list-cursor-glow`);
  `docs/plans/021-commands/00-design.md` — its settings get a section of the settings screen.
- `docs/hacks/`, `docs/known-issues/`, `docs/deferred/` — a file and a row for each shortcut, defect or postponed
  item the plans' notes name; none if none.
- `docs/plans/008-depth-and-settings/0{1..6}-*/readme.md` — each plan's "Conclusions" (built, decided, left for
  later) and its steps' status ✔️; `docs/plans/008-depth-and-settings/readme.md` — "Conclusions"; statuses ✔️ done.
- `docs/plans/README.md` — 008 → ✔️ done, only after the user's look.

## Produces

The release's mockups and the plan's record. Nothing is measured by hand in this plan: no number of the design waits
for one.

## Tests

None new. The checkpoint: the user runs the app (`npm run dev`) on real folders, opens the settings by the gear and
`⌘,`, searches, closes them by Back and `Escape`, and looks at every screenshot of steps 01–02 and plans 04–05; a
change they ask for is made in the plan and step it belongs to (a fix commit, its screenshots rewritten) before the
mockups are copied.

## Checks

- `npm run pre-push`, `npm run test:e2e`
- `git status` shows nothing under `NO_COMMIT/`; `npx prettier --check docs`
- No product or project but the app's own dependencies and macOS is named in any changed doc (the clean room)

## Docs

This step is the docs.

## Commit

`docs(docs): plan 008 — mockups 0.2.0, docs and conclusions`

## Notes from the implementation

- Run without the user, by their decision of 2026-12-06: the screenshots were looked at by the agent and copied as the
  mockups; the user's look at the app and the screenshots is pending and listed in the global plan's conclusions.
- Besides the 13 files above, the WebKit images of `main-window-selection`, `main-window-notice`, `confirm`,
  `confirm-danger` and `progress` (added by step 02) are mockups too, each with its row.
- `docs/plans/README.md` marks 008 done before the user's look, as the user asked for the plan to be finished and
  merged; the look is recorded as pending.
- Three known issues went to `docs/known-issues/`, two shortcuts to `docs/hacks/`; no deferred row changed; no
  dependency changed.
