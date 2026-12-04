# 002/06/06 — The UI end to end

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, e2e

The demo flow in the built UI, in WebKit and Chromium, on a mocked core that answers like the real one: F2 on a
folder → `run_action` → the core's `module-shows` event → the list drawn by the modern kit in a dialog → Escape →
`close_view` → `view-closed`. Screenshots per theme. The design: [`../00-design.md`](../00-design.md), "Themes: the
kit" ("Proof in this plan"); [`../../../testing.md`](../../../testing.md), "Kinds of tests".

## Consumes

Step 05: the command names; plan 05: the screen, the modern kit, `e2e/core-mock.ts` with its channel; step 02: the
demo module's texts (the mock's dictionary holds the same English strings, copied from `modules/demo/locales/en.json`
and the core's `en.json` by a test helper, never typed by hand).

## Files

- `app/ui/e2e/core-mock.ts` — a scripted core: answers by command, and after a command it can push events through the
  subscribed channel (`{ runAction: { answer: null, then: [moduleShowsEvent] } }`); records the commands it got
  (`window.__coreCalls`).
- `app/ui/e2e/fixtures/demo.ts` — a snapshot of two panels (a folder `photos` under the cursor), the demo's
  `module-shows` event, the dictionary read from the two `en.json` files at test time.
- `app/ui/e2e/demo.spec.ts` — the flow.
- `app/ui/e2e/screenshots/demo.spec.ts/modern/` — `panels`, `demo-view` (`toHaveScreenshot(['modern',
  'demo-view.png'])`), one per project; looked at.

## Produces

The e2e proof of the acceptance's first point on the UI side.

## Tests

- Negative (`test.describe('negative cases')`): `F2 on a file shows the module's text, not a list` (the mock answers
  with the demo's `not-a-folder` view), `a refused run_action shows the core's refusal text`, `keys typed while a view
  is open do not move the cursor` (the dialog is modal).
- Positive: `F2 shows the folder's entries in a dialog`, `Escape closes the view through the core`, `ArrowDown and Tab
  send move_cursor and activate_panel`, `the panels look the same` and `the demo view looks the same` (screenshots).

## Checks

- `npm run test:e2e:ui`; screenshots written with `npm run test:e2e:update --workspace app/ui`, every new image looked
  at in both engines
- `npm run lint:ts`, `npm run lint:code`

## Docs

- [`../../../testing.md`](../../../testing.md): screenshots live in `e2e/screenshots/<spec>/<theme>/`; the e2e mock
  streams events.

The design says `e2e/screenshots/<theme>/…`; the existing `snapshotPathTemplate` puts the spec folder first, so the
form here is `e2e/screenshots/<spec>/<theme>/`. Kept as is (pre-flight ruling F15f); plan 06's conclusions record the
deviation. The refusal test relies on the notice of steps 05/02–05/06 (`FrameProps.notice`, `role="status"`).

## Commit

`test(e2e): the demo flow in the UI, with screenshots of the modern theme`

## Notes from the implementation

- The screenshots live in `e2e/screenshots/demo.spec.ts/modern/` (pre-flight ruling F15f). The mock's scripted answer
  field is `pushes` (a lint rule forbids `then`). The demo dictionary is read from the core's and the demo's `en.json`
  at test time.
