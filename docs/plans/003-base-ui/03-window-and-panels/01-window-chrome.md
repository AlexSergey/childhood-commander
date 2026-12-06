# 003/03/01 — The window's chrome

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** app, ui, docs

The system's title bar gives way to an overlay one: the traffic lights inset over the kit's own top strip, which is
the window's drag region, the app's title centred in it. The capability grants one permission of Tauri's own, the one
the drag region needs, and the config test allows exactly that one. The frame becomes a grid of named areas. The
design: [`../00-design.md`](../00-design.md), "The window", "Implementation" ("The app"); agent's call 11.

## Consumes

Step 02/01: `--size-titlebar`, `--surface-window`, `--border-subtle`, `--text-tertiary`, `--font-size-2`.
Plan 002: `Frame`, `tests/config.rs`.

## Files

- `app/tauri/tauri.conf.json`, `app/tauri/tauri.dev.conf.json` — the `main` window gains `"titleBarStyle":
  "Overlay"`, `"hiddenTitle": true`, `"trafficLightPosition": { "x": 16, "y": 18 }`; 1200 × 760, minimum 900 × 600
  kept; no `transparent`, no `macOSPrivateApi`. The dev config repeats the window (a merge replaces arrays whole).
- `app/tauri/capabilities/default.json` — `"core:window:allow-start-dragging"` after the app's commands; the
  description: the app's commands and the one permission the drag region needs.
- `app/tauri/tests/config.rs` — `the_capability_grants_no_core_or_plugin_permission` becomes
  `the_capability_grants_only_the_drag_permission`; a new test reads both window configs.
- `app/ui/src/themes/modern/frame.tsx` — `<header className="mk-titlebar" data-tauri-drag-region>` holding the
  `<h1>` title (also a drag region: Tauri starts a drag only on the element that carries the attribute); the
  controls plan 04 adds to the strip carry no attribute.
- `app/ui/src/themes/modern/modern.css` — `.mk-frame` a grid with the areas `titlebar`, `panels`, `notice`,
  `operation`, `actions` (rows `var(--size-titlebar) 1fr auto auto auto`, `height: 100vh`); `.mk-titlebar` with the
  start padding the traffic lights need (`--size-titlebar-inset`, 80 px, a new token of `semantic.css`),
  `user-select: none`, `-webkit-user-select: none`; the title quiet (`--text-tertiary`), centred.
- `app/ui/src/themes/modern/tokens/semantic.css` — `--size-titlebar-inset: 80px`.
- `app/ui/src/themes/modern/modern.test.tsx` — the frame's tests.

## Produces

`Frame` lays out its slots in the grid areas above; step 05 puts the divider in the `panels` area, plan 04 the
settings button at the strip's end.

## Tests

- `app/tauri/tests/config.rs` — Negative: `the_capability_grants_only_the_drag_permission` (the permissions not
  starting with `allow-` or holding `:` are exactly `["core:window:allow-start-dragging"]`),
  `both_window_configs_use_the_overlay_title_bar` (each of `tauri.conf.json` and `tauri.dev.conf.json` holds
  `"titleBarStyle": "Overlay"`, `"hiddenTitle": true` and `"trafficLightPosition"`, and no `"transparent"` and no
  `"macOSPrivateApi"`). Positive: `every_command_is_in_the_handler_the_manifest_the_capability_and_the_ui` (17
  commands, kept).
- `modern.test.tsx` — Negative: `nothing outside the title strip is a drag region` (exactly two elements carry
  `data-tauri-drag-region`: the strip and its title; the button of plan 04 is checked by step 04/02). Positive: `the title strip is a drag
  region and holds the title` (`getByRole('heading', { name })` inside `[data-tauri-drag-region]`).

## Checks

- `cargo nextest run -p commander-app`, `cargo clippy --workspace --all-targets -- -D warnings`
- `npx vitest run src/themes` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npm run test:e2e:ui` (the heading is still found); screenshots rewritten and looked at
- By hand: `npm run dev`; the window drags by its strip, the traffic lights sit in it

## Docs

`docs/restrictions/privacy.md` and `docs/architecture/README.md` (the capability): the app's commands and one
permission of Tauri's own, `core:window:allow-start-dragging`, for the drag region.

## Commit

`feat(app): the overlay title bar and its drag strip`

## Notes from the implementation

- The config test reads the window configs through a small `config` helper beside `read` in the test's support module.
- The e2e screenshots were rewritten (the title strip replaces the old heading bar).
