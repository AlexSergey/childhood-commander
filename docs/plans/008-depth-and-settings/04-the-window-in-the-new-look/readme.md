# 008/04 — The window in the new look

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

The main window in the reference project's depth, in the same palette: the title strip on the sidebar gradient with
a rule fading at both ends, the divider as a fading vertical rule that lights up with the accent, the action bar's
key caps on the tile surface; the panels as raised surfaces with the sheen, the active one a level higher; the zone
tabs as a recessed track, the path with its fading rule, the column header in caps, the status line in footnote; the
rows inset as pills with the soft hover, the active panel's cursor with its accent edge and glow; the notice line as
the warning notice; the dialogs at level 3 with the title in title-3. What the window shows does not change; only
its look. The design: [`../00-design.md`](../00-design.md), "The visual language", "The window", "Implementation"
("The UI": `frame.tsx`, `zone-tabs.tsx`, `modern.css`, `dialogs.css`, "every component's class use of the type scale
and the elevation triplets"; "How the components use them"); agent's calls 15, 16, 18 and 24; review focus 5 and 6.

Depends on plan 01 (the tokens) and plan 03 (the buttons and icon button, `mk-track` and `mk-track-segment`, the
notice). Plan 01 has already moved every reader of a removed token (`--surface-danger`, `--elevation-1..3`,
`--font-size-1..5`) to its nearest new name; this plan only restyles. Plan 05 changes `frame.tsx` after this plan (the
settings slot and the pressed gear), so the two run one after the other, this one first.

## Steps

| #   | Step                                                                                 | Status      | Consumes          |
| --- | ------------------------------------------------------------------------------------ | ----------- | ----------------- |
| 01  | [The title strip, the divider and the action bar](./01-title-strip-divider-action-bar.md) | ✔️ done     | plan 01, 03/01    |
| 02  | [The panel's chrome](./02-the-panel-chrome.md)                                       | ✔️ done     | plan 01, 03/02    |
| 03  | [The rows and the cursor](./03-the-rows-and-the-cursor.md)                           | ✔️ done     | plan 01, 04/02    |
| 04  | [The notice line and the dialogs](./04-notice-line-and-dialogs.md)                   | ✔️ done     | plan 01, 03/01, 03/04 |

Every step changes what the e2e screenshots show and rewrites them in its own commit; the main window under
increased contrast and the mockups of 0.2.0 are plan 06's.

## Agent's calls (to check)

1. **A fading rule is a 1 px pseudo-element**, not a border: a border cannot take a gradient. The title strip's and
   the action bar's are `::after` / `::before` with `--separator-line-centred`; the path's and the status line's
   `--separator-line`; the divider's line is its own background, `--separator-line-vertical`.
2. **Every glow is the only value of a pseudo-element's `box-shadow`** (plan 03's call 3): the active cursor's glow
   (`--list-cursor-glow`) sits on the row's `::after`, beside the 1 px accent edge on the row itself, and the
   divider's `--glow-accent` on its `::after`, faded in by `opacity`. Written as one shadow list (as the design's
   table reads), the edge would vanish under increased contrast, where the glow is `none`.
3. **The zone tabs' raised segment is the tile**: `.mk-zones .mk-track-segment` overrides the segment's fill with
   `--surface-tile` (the design's table), while the segmented control keeps `--surface-pressed`. One look, two fills.
4. **The rows are inset by moving the list, not the rows**: `.mk-entries` and `.mk-columns` sit `--space-1` in from
   the panel's sides, so the scroller keeps its full width (its scrollbar stays at the edge) and the virtual list's
   arithmetic (24 px rows) is unchanged. The selected entry's bar becomes `--size-accent-edge` (2 px), and the
   header's transparent start border follows it, so the columns stay aligned.
5. **The inactive panel takes the sheen over `--list-surface-inactive`** (the window's graphite): the contrast test
   reads the sheen over `--surface-raised`; the sheen over the darker window surface leaves every light text with
   more contrast, not less, so no pair is added.
6. **The progress bar stays a native `<progress>`**, drawn with `appearance: none` and its `-webkit-` pseudo-elements
   (WebKit and Chromium both read them): a recessed track `--surface-window` with `--border-subtle`, the value
   `--accent-fill`, `--space-1-5` high. Its role and value stay the browser's.
7. **The gear only takes the ghost look here** (from step 03/01); it shows pressed while the settings are open once
   plan 05 gives the frame `settingsButton.pressed`.
8. **The key cap's padding is `--space-1`** and its type the caption step: no key-cap size token is added (04/01).
9. **No tertiary text on a pressed fill** (plan 01's call 6): the zone tabs' raised segment is the tile, and a tab's
   text is secondary, the current one primary (04/02).

## Conclusions

Built in 4 steps, as designed.

- **Built**: the title strip, the divider with its glow and the action bar in the new look, their rules fading; the
  panels as raised surfaces with the zone tiles, the path, the header and the status line; the rows as inset pills,
  the active cursor with its edge and glow, the inactive cursor's edge; the notice line in the warning look, the
  dialogs on the elevation and the native progress bar restyled. Every screenshot was rewritten and looked at in each
  step.
- **Decided**: the agent's calls above were built as written. Two fixes came later from the screenshots of step
  06/02: a selected row's accent bar is the row's `::before`, since a coloured start border on a rounded row left
  specks in WebKit ([`../../../hacks/README.md`](../../../hacks/README.md)); the frame's progress has the notice
  line's padding and Cancel sits at the end.
- **Left for later**: nothing of this plan.
