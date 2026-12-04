# 002/05/05 — The modern kit

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

The first kit, `themes/modern/`: its tokens and its first components, enough to draw the demo screen — two panels
with their zone tabs, the action bar, a module view in a dialog, a confirmation and a progress. Plan 003 gives it its
full visual language; this step lays the structure and the token check. The design:
[`../00-design.md`](../00-design.md), "Themes: the kit" ("Tokens per theme"); agent's call 3 of the design.

## Consumes

Step 04: `ThemeKit` and its props; plan 04/03: `useI18n` (the kit's own frame labels, `ui.kit.*`).

## Files

- `app/ui/src/themes/modern/tokens.css` — under `[data-theme='modern']`: primitives (the only colour values of the
  kit) and the semantic tokens the components use (`--surface-*`, `--border-*`, `--text-*`, `--accent-*`,
  `--focus-ring`, spacing on a 4 px grid, a radius scale).
- `app/ui/src/themes/modern/modern.css` — the components' styles, reading only the kit's semantic tokens.
- `app/ui/src/themes/modern/{frame,zone-tabs,panel,entry-row,status-bar,action-bar,dialog,module-view,confirm,
  progress}.tsx` — one small presentational component each.
- `app/ui/src/themes/modern/index.ts` — `export const modernKit = { name: 'modern', … } satisfies ThemeKit;` and the
  CSS imports.
- `app/ui/src/themes/modern/tokens.test.ts` — the token check (reads the CSS with `node:fs`).
- `app/ui/src/themes/modern/*.test.tsx` — the components on fixture models.
- `app/ui/src/locales/en.json` — the kit's labels (`ui.kit.close`, `ui.kit.cancel` …). No free-space key:
  `ZoneTabsProps.freeSpace` arrives as a string, resolved by the logic with `ui.panel.free-space`; an unused key fails
  step 04/04's check.

## Produces

`modernKit: ThemeKit` (imported only by the composition's lazy loader, step 06, and by tests).

- `Panel` is a plain list: a `<section aria-label>` with the zone tabs, the path, a `<ul>` of `EntryRow`s
  (`aria-selected` on the cursor row, `data-selected` on selected rows) and the `StatusBar`; the active panel carries
  `data-active`.
- `Dialog` is a `<dialog>` opened modal, labelled by its title; `Escape` calls `onClose`.
- `ActionBar` is a row of key captions and names; a click runs the action.
- `Frame` draws `notice` (when not null) in a `role="status"` line, visible above the action bar.

## Tests

- Negative: `a component style uses no raw colour` (no `#…`, `rgb(`, `hsl(` outside `tokens.css`),
  `every var() a component reads is defined by the kit`, `an empty panel shows its status and no rows`,
  `a danger confirm never makes its confirm button the default`.
- Positive: `marks the cursor row and the selected rows`, `a click points an entry and a double click opens it`,
  `the action bar shows keys and names and runs the action`, `the module view draws text, list, progress and confirm`,
  `the dialog closes on Escape`, `the zone tabs mark the current zone`, `the frame shows the notice`.

## Checks

- `npx vitest run src/themes` (in `app/ui`)
- `npm run lint:ts`, `npm run lint:code`, `npx prettier --check app/ui/src/themes`

## Docs

None (plan 07 documents the themes folder).

## Commit

`feat(ui): the modern kit, its tokens and first components`

## Notes from the implementation

- The review asked the safe button to be the default: `Confirm` marks Cancel (danger) or Confirm with `data-default`,
  and the dialog focuses it after opening and gives the focus back when it closes. Rows carry `aria-checked`, zone tabs
  `aria-current`.
- Deferred to plan 003: raw sizes in `modern.css`, the zone tabs' tab panel and roving focus.
