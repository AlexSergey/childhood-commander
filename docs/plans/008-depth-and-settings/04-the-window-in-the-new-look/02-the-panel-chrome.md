# 008/04/02 — The panel's chrome

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

Each panel a level-1 surface with the sheen, radius 10; the active one rises to level 2 with the strong border and
takes no accent. Inside, top to bottom: the zone tabs as a recessed track with the panel's zone as the raised tile
segment and the free space in caption, tertiary, tabular; the path's folders as ghost buttons in secondary text with
a `/` in tertiary between them, the current folder in body-strong primary text, a rule fading to the right under it;
the column header in the caps label style, tertiary, a divider hairline under it; the status line in footnote,
secondary, tabular, a rule fading to the right above it. The design: [`../00-design.md`](../00-design.md), "The
window" (the panels: zone tabs, path, column header, status line), "Implementation" (`zone-tabs.tsx`), "How the
components use them" (panel inactive and active, zone tabs); agent's calls 16 and 24; review focus 5 and 6.

## Consumes

Plan 01: `--surface-raised-sheen`, `--list-surface`, `--list-surface-inactive`, `--elevation-1-border`,
`--elevation-1-shadow`, `--elevation-2-border`, `--elevation-2-shadow`, `--surface-tile`, `--surface-hover`,
`--separator-line`, `--border-divider`, `--list-header-text`, `--text-primary`, `--text-secondary`,
`--text-tertiary`, `--type-label-*`, `--type-caption-*`, `--type-footnote-*`, `--type-body-*`,
`--type-body-strong-*`, `--size-control`, `--space-1`, `--space-2`, `--space-3`, `--radius-3`, `--radius-5`.
Step 03/02: `mk-track`, `mk-track-segment`. A tab's text is secondary, the current one primary (no tertiary
text on a raised or pressed fill, plan 01's call 6).

## Files

- `app/ui/src/themes/modern/zone-tabs.tsx` — the `tablist` keeps `className="mk-zones"`, its keys and its label; the
  tabs move into `<div className="mk-track">` inside it (the free space stays after the track, inside the
  `tablist`); the current tab `className="mk-zone mk-track-segment"`, the others `mk-zone`. No sliding segment.
- `app/ui/src/themes/modern/path-bar.tsx` — the measuring copy's last folder carries `mk-path-current` too, so it is
  measured in the weight it is drawn in.
- `app/ui/src/themes/modern/modern.css` — the rules below in place of today's `.mk-panel`, `.mk-zones`, `.mk-zone`,
  `.mk-zones-space`, `.mk-path-bar`, `.mk-path li::before`, `.mk-path-name`, `.mk-path-current`, `.mk-columns` and
  `.mk-status` looks (their layout rules, the `@container` widths and the class names the e2e reads stay).
- `app/ui/src/themes/modern/window.test.ts`, `zone-tabs.test.tsx`, `path-bar.test.tsx` — tests.

## Produces

```css
.mk-panel             /* background --surface-raised-sheen, --list-surface-inactive; 1px --elevation-1-border;
                         box-shadow --elevation-1-shadow; radius --radius-5; overflow hidden */
.mk-panel[data-active]           /* background --surface-raised-sheen, --list-surface; border --elevation-2-border;
                                    box-shadow --elevation-2-shadow */
.mk-zones             /* flex; align-items center; gap --space-2; padding --space-2 --space-2 --space-1 */
.mk-zones .mk-track   /* height --size-control (the track of step 03/02) */
.mk-zones .mk-track-segment      /* background --surface-tile, the shorthand: the token is a gradient, which
                                    background-color cannot take (agent's call 3) */
.mk-zone              /* inline-flex; gap --space-2; padding 0 --space-3; 1px transparent border; radius --radius-3;
                         transparent; --text-secondary; body type; hover --text-primary; [aria-selected='true']
                         --text-primary */
.mk-zones-space       /* margin-inline-start auto; caption type; --text-tertiary; tabular figures */
.mk-path-bar          /* position relative; ::after: 1px high, inset-inline 0, bottom 0, --separator-line */
.mk-path li::before   /* '/' in --text-tertiary */
button.mk-path-name   /* ghost: radius --radius-3, --text-secondary; hover --surface-hover, --text-primary */
.mk-path-current      /* body-strong type; --text-primary */
.mk-columns           /* label type (size, line, weight, tracking); text-transform uppercase;
                         --list-header-text; border-bottom 1px --border-divider */
.mk-status            /* position relative; no border; footnote type; --text-secondary; tabular figures;
                         ::before: 1px high, inset-inline 0, top 0, --separator-line */
```

## Tests

`zone-tabs.test.tsx`:

- Negative: `only the current tab is raised` (one `.mk-track-segment`, on the `aria-selected` tab), and the existing
  cases (one tab in the tab order, `Home`, wrapping, a key going on) pass unchanged.
- Positive: `the tabs sit in a track` (every tab inside `.mk-track`), `the free space is drawn after the tabs` (kept:
  the `tablist`'s text order).

`path-bar.test.tsx`: positive `the copy measures the current folder in its own weight` (the copy's last folder has
`mk-path-current`).

`window.test.ts` (reads `modern.css`):

- Negative: `the active panel takes no accent` (no `--accent-*` read in a `.mk-panel` rule), `the column header has
  no raw letter spacing` (it reads `--type-label-tracking`).
- Positive: `a panel is level 1 with the sheen and the active one level 2`, `the path and the status line have a rule
  fading to the right`, `the zone tabs' segment is the tile`.

## Checks

- `npx vitest run src/themes src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (the column checks of `screens.spec.ts` still find `.mk-columns > span`, Extension still hides
  first in the narrow window); every main-window screenshot rewritten with `npx playwright test
  --update-snapshots=all` (in `app/ui`), never deleting a file, each changed image looked at

## Docs

None (plan 06 describes the window).

## Commit

`feat(ui): the panels as raised surfaces with their tabs, path, header and status`
