# 003/03/04 — The path, the tabs, the status

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

The rest of a panel and the bar under both: the path as a row of clickable folders whose middle collapses when it
does not fit, the zone tabs with their icons, a roving focus moved by the arrows and the free space at their right,
the status line, and the action bar as a quiet row of key captions and names. The design:
[`../00-design.md`](../00-design.md), "The window" ("Each panel, top to bottom"); decisions 2 and 4; agent's call 8;
review focus 4.

## Consumes

Step 01/03: `PathSegmentModel` (`name`, `open`; the zone first). Plan 002: `ZoneTabModel`, `ZoneTabsProps`,
`StatusBar`, `ActionBar`. Step 02/04: `Icon`, `iconForZone`. Step 03/03: the panel's layout.

## Files

- `app/ui/src/themes/modern/collapse-path.ts` (new) — `collapsePath`.
- `app/ui/src/themes/modern/path-bar.tsx` (new) — `<nav aria-label={t('ui.kit.path')}>` with an `<ol>`: every
  segment but the last a button calling `open`; the last the current folder, `aria-current="location"`, not a
  button; the parts given by `collapsePath` from widths measured in a hidden copy of the row (a `ResizeObserver` on
  the bar, when present); the `…` (`ui.kit.path-more`) carries the full path, joined by `/`, in its `title`.
- `app/ui/src/themes/modern/panel.tsx` — draws `PathBar` instead of the plain `<ol>`.
- `app/ui/src/themes/modern/zone-tabs.tsx` — roving focus: only the current tab has `tabIndex` 0; `ArrowLeft`,
  `ArrowRight` (wrapping), `Home`, `End` move the focus; a handled key stops its propagation, so the core's keymap on
  `window` never sees it; `Enter` and `Space` open the tab (the button's own behaviour); the free space at the end.
- `app/ui/src/themes/modern/status-bar.tsx` — the core's text in `--text-secondary`, tabular figures.
- `app/ui/src/themes/modern/action-bar.tsx` — a quiet row: flat buttons, the key caption in `--text-tertiary`
  (`--font-mono`), the name in `--text-secondary`, `--surface-hover` on hover; one line, no wrap.
- `app/ui/src/themes/modern/modern.css` — the path, tabs, status and action bar rules; path segments
  `white-space: nowrap`, the last one with an ellipsis.
- `app/ui/src/locales/en.json` — `ui.kit.path-more` "…".
- `app/ui/src/themes/modern/{collapse-path,path-bar,zone-tabs}.test.ts(x)` (new), `modern.test.tsx`.

## Produces

```ts
export type PathPart = { readonly kind: 'segment'; readonly index: number } | { readonly kind: 'more' };
/**
 * The parts of a path that fit `available` pixels: all of them when they fit; else the first, a `more` mark and
 * as many last segments as fit, the last one always kept (it takes the ellipsis when even that does not fit).
 * A width includes its segment's separator; a path of two segments never collapses.
 */
export const collapsePath: (widths: readonly number[], available: number, moreWidth: number) => readonly PathPart[];
```

## Tests

- `collapse-path.test.ts` — Negative: `no segment gives no parts`, `no room still keeps the first, the mark and the
  last` (widths `[50, 60, 70]`, available 10, more 20 → first, more, last), `a path of 30 folders keeps the first and
  the last` (30 × 40 px, available 300, more 20 → first, more, the last 6). Positive: `everything fits: nothing
  collapses` (widths `[50, 60, 70]`, available 180), `keeps as many last folders as fit` (widths `[40, 100, 100, 50,
  50]`, available 170, more 20 → `[segment 0, more, segment 3, segment 4]`).
- `path-bar.test.tsx` — Negative: `the current folder is not a button`, `the mark is not a button and names the full
  path`. Positive: `a click on a folder opens it` (`open` of that segment called once), `the zone comes first`.
- `zone-tabs.test.tsx` — Negative: `only the current tab is in the tab order`, `Home in the tabs does not move the
  panel's cursor` (no `move_cursor` recorded by the mock core), `an arrow at the last tab wraps, it does not leave the
  tabs`. Positive: `ArrowRight and ArrowLeft move the focus`, `Home and End focus the first and the last tab`,
  `each tab has its kind's icon`, `the free space is drawn after the tabs`.
- `modern.test.tsx` — Positive: `the status line shows the core's text`, `the action bar shows each key caption and
  name and runs the action` (kept).

## Checks

- `npx vitest run src/themes` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npm run test:e2e:ui`; screenshots rewritten and looked at

## Docs

None (plan 05 describes the window).

## Commit

`feat(ui): the path, the zone tabs, the status and the action bar`

## Notes from the implementation

- The path measures a hidden copy of the row (an `aria-hidden` list of plain spans, so it adds no tab stops), the
  last item of which is the `…` mark; `clientWidth` of the `<nav>` is the room, so the bar's side padding is a margin.
  Before the first measure the whole path is drawn.
- `collapsePath` also keeps a path of two segments whole; a test for it was added to the listed ones.
- The tabs' keys stop at the React root, below the core's keymap on `window`; a key the tabs do not handle goes on.
  The tab list has no tab stop of its own: the current tab is the one (the first when none is current).
- The panel's old "each path segment is a button" test now says the current folder is not one.
- The six e2e screenshots were rewritten (the path with its slashes, the quiet action bar).
