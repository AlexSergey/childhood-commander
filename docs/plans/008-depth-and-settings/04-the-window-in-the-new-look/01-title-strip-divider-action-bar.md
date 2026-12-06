# 008/04/01 — The title strip, the divider and the action bar

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

The window's chrome around the panels. The title strip (40 px, as today) on the sidebar gradient, a rule under it
fading at both ends, the app's name and version as a caption in tertiary text, the gear a ghost icon button. The
divider's line a vertical rule fading at both ends; on hover, while dragged and while focused it turns to the accent
text colour with the accent glow faded in, and it shows the focus ring when focused. The action bar a row of quiet
ghost buttons, each key in a small key cap on the tile surface, its name in secondary text, a centred fading rule
above the bar. The design: [`../00-design.md`](../00-design.md), "The window" (the title strip, the divider, the
action bar), "How the components use them" (title strip); agent's calls 15 and 18; review focus 5 and 6.

## Consumes

Plan 01 (every reader of a removed token already moved to its new name; this step only restyles): `--surface-sidebar`,
`--surface-tile`, `--separator-line-centred`, `--separator-line-vertical`, `--accent-text`, `--glow-accent`,
`--border-subtle`, `--text-tertiary`, `--text-secondary`, `--text-primary`, `--surface-hover`, `--type-caption-*`,
`--type-body-*`, `--font-mono`, `--size-titlebar`, `--size-control`, `--space-0-5`, `--space-1`, `--space-1-5`,
`--space-2`, `--space-3`, `--radius-2`, `--radius-4`, `--duration-2`, `--ease-standard`. Step 03/01: `mk-button`
`data-variant="ghost"`, `mk-icon-button`.

## Files

- `app/ui/src/themes/modern/modern.css` — the rules below in place of today's `.mk-titlebar` border and title, the
  divider's background rules and `.mk-actions`, `.mk-action`, `.mk-action-key`.
- `app/ui/src/themes/modern/action-bar.tsx` — each action `className="mk-button mk-action" data-variant="ghost"
  data-size="small"`; the key `<kbd className="mk-action-key">` as today.
- `app/ui/src/themes/modern/window.test.ts` (new), `modern.test.tsx` — tests.

## Produces

```css
.mk-titlebar          /* background --surface-sidebar; no border; ::after: position absolute, inset-inline 0,
                         bottom 0, height 1px, background --separator-line-centred */
.mk-titlebar-title    /* caption type (size, line, weight, tracking); --text-tertiary */
.mk-divider           /* position relative; background --separator-line-vertical centre / 1px 100% no-repeat;
                         ::after: the same 1px line in --accent-text (a linear-gradient of the token twice) with
                         box-shadow --glow-accent alone, opacity 0, opacity transition --duration-2;
                         :hover, :active, :focus-visible -> ::after opacity 1; :focus-visible keeps --focus-ring */
.mk-actions           /* position relative; gap --space-0-5; padding --space-1 --space-2; no border;
                         ::before: position absolute, inset-inline 0, top 0, height 1px, --separator-line-centred */
.mk-button.mk-action  /* gap --space-1-5; --text-secondary (the ghost variant); its name in body type (size, line,
                         weight): the compound selector outranks the small button's footnote type */
.mk-action-key        /* padding 0 --space-1; 1px --border-subtle; radius --radius-2; background --surface-tile;
                         --text-secondary; --font-mono; caption type */
```

- The title strip keeps its height, its `data-tauri-drag-region` and its 80 px start inset (the traffic lights); the
  gear keeps its place at the strip's end.

## Tests

`window.test.ts` (reads `modern.css`):

- Negative: `the title strip draws no border` (no `border-bottom` in `.mk-titlebar`), `the divider's glow is faded,
  never animated` (its `::after` reads `--glow-accent` alone and transitions `opacity` only).
- Positive: `the title strip is the sidebar surface with a centred fading rule`, `the action bar has a centred
  fading rule above it`, `a key cap is the tile surface`.

`modern.test.tsx`:

- Negative: `an action without a key draws no key caption` (kept).
- Positive: `an action is a small ghost button` (`data-variant="ghost"`, `data-size="small"`), and the frame's cases
  (the drag region, the title, the gear) pass unchanged.

`divider.test.tsx` passes unchanged (the divider's behaviour does not change).

## Checks

- `npx vitest run src/themes` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui`; every screenshot of the main window rewritten with `npx playwright test
  --update-snapshots=all` (in `app/ui`), never deleting a file, each changed image looked at (the narrow window too:
  the action bar still fits or clips as before, review focus 6)

## Docs

None (plan 06 describes the window).

## Commit

`feat(ui): the title strip, the divider and the action bar in the new look`
