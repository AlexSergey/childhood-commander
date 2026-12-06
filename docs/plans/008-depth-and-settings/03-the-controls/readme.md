# 008/03 — The controls

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

The modern kit's controls in the reference look, in one new sheet, `controls.css`: buttons in four variants and an
icon button, the segmented control as a recessed track with one raised segment that slides, the switch as a pill with
the accent gradient and a glow when on, the select with its own chevron, the search field with its icon and clear
button, and the warning notice. Every control can be disabled. The existing buttons and the settings sheet's controls
take the new look at once, so nothing waits unused; the search field and the notice are drawn by plans 04 and 05 and
reached by their own tests until then. The design: [`../00-design.md`](../00-design.md), "The visual language"
("Controls as there", "The accent, used sparingly", "Motion, calm"), "Implementation" ("The UI": the modern kit's
`controls.css`, `setting-control.tsx`, `search-field.tsx`, `notice.tsx`, `icons.tsx`; "How the components use
them"); agent's calls 8, 9, 11 and 24; review focus 5 and 7.

Depends on plan 01 (the tokens: sheen, accent sheen and glows, danger fill, elevation triplets, the type scale, the
control and switch sizes, the half spaces, `--radius-pill`, the motion tokens). It assumes plan 01 left every
component reading only names that exist (it moved `--surface-danger`, `--elevation-1..3` and `--font-size-1..5` to
their new names); this plan restyles, it does not rename.

## Steps

| #   | Step                                                                           | Status      | Consumes         |
| --- | ------------------------------------------------------------------------------ | ----------- | ---------------- |
| 01  | [The buttons](./01-the-buttons.md)                                             | ✔️ done     | plan 01          |
| 02  | [The segmented control](./02-the-segmented-control.md)                         | ✔️ done     | plan 01, 03/01   |
| 03  | [The switch and the select](./03-the-switch-and-the-select.md)                 | ✔️ done     | plan 01, 03/02   |
| 04  | [The search field and the notice](./04-the-search-field-and-the-notice.md)     | ✔️ done     | plan 01, 03/01   |

The steps run in order in one worktree: each adds rules to `controls.css`, and 02 and 03 both change
`setting-control.tsx`.

## Agent's calls (to check)

1. **Buttons are classes, not a component**: `mk-button` with `data-variant` (`primary`, `secondary`, `ghost`,
   `danger`) and `data-size="small"`, and `mk-icon-button` for a square button around one icon (the gear, a dialog's
   close, the search's clear, plan 05's Back). The design names no button component and the kit has few buttons; a
   `Button` component would only pass its props through.
2. **`mk-track-segment` is the raised look only** (fill, border, shadow, radius); the segmented control's sliding
   indicator adds `mk-segment-indicator` (its place and its transition). So the zone tabs (plan 04) put the same look
   on their current tab without sliding (agent's call 24 of the design).
3. **A glow is always the only value of its `box-shadow`, on a pseudo-element faded by `opacity`**: under
   `prefers-contrast: more` a glow token is `none`, and `none` inside a list of shadows makes the whole declaration
   invalid (the edge or the sheen shadow beside it would vanish too). The same holds for `--accent-sheen-shadow`,
   the primary button's own shadow. Step 01 adds `depth.test.ts`, the only file that holds the kit to it (plan 04's
   `window.test.ts` checks the window's rules); the design's components table says so.
4. **The select draws its own chevron**, a new icon `chevron-down`: with `appearance: none` the system's arrows are
   gone, and the design's first icon list (`search`, `chevron-left`, `alert`) had none for it. The design's
   "Implementation" line of `icons.tsx` now lists it; step 03 draws it.
5. **`disabled` enters the control models in step 02** (`ChoiceControl.disabled`, `ToggleControl.disabled`), with
   `useSettings` sending `false`; plan 05 sets it from `SettingsView.readOnly` when it replaces `useSettings` and
   never adds the field again. The controls are built and tested with their disabled state here, where they are
   restyled: a disabled segmented control carries `aria-disabled="true"` on its `radiogroup` and `disabled` on its
   options, a switch and a select `disabled`; plan 05's tests accept either attribute.
6. **The search field owns its `Escape`**: a non-empty field clears itself (`onChange('')`), keeps the focus and stops
   the key there; an empty field lets it through to the settings screen, which closes (plan 05). The screen closes
   only on an `Escape` that reaches it, never on one already `defaultPrevented` or whose target is a `<select>`.
   `Enter` in the input calls `onEnter`; `Enter` on the clear button only clears. The placeholder is `label`.
7. **The notice is a `role="status"` block** with the alert icon, its title in `callout` and an optional text
   (`null` for the frame's notice line, which has a title only, plan 04): `{ title, text: string | null, tone:
   'warning' }`.
8. **`SearchField`, `Notice` and the icons `chevron-left`, `search` and `alert` are built here, before anything draws
   them**: knip reads the test files as entries (checked: an export used only by a test passes `npx knip`, an export
   used by nothing fails), so each is reached by its own test until plans 04 and 05 draw it, and nothing ships
   unused.
9. **The gear's pressed look is styled here** (`mk-icon-button[aria-pressed='true']`, step 01) and wired by plan 05
   (`settingsButton.pressed`), which runs after plan 04; both change `frame.tsx`.
10. **Lengths with no token of their own reuse the scale**: the segment's inner radius is `--radius-3` and the track's
    padding `--space-0-5` (step 02); no new token is added.

## Conclusions

Built in 4 steps, as designed.

- **Built**: the buttons as classes (`mk-button` in four variants and a small size, `mk-icon-button` with its pressed
  look); the segmented control as a recessed track with a sliding segment; the switch with its glow and the select
  with its own chevron (`chevron-down`); the search field with its clear button and its own `Escape`; the warning
  notice; the icons `search`, `chevron-left`, `chevron-down` and `alert`; `depth.test.ts`, which holds every glow to
  be the only shadow of a pseudo-element.
- **Decided**: the agent's calls above were built as written. The search field's clear button no longer stops the
  keys it gets, so an `Escape` there reaches the settings screen (step 04's review, for review focus 1); the panels'
  keymap is paused while the settings are open (plan 05).
- **Left for later**: nothing of this plan.
