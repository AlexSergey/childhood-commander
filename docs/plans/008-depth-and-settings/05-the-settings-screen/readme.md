# 008/05 — The settings screen

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

The settings as a full-window section in place of the panels: a Back button, a search field, a sidebar of the core's
sections and a page of the current section's rows, each with its label, description and control; the settings
file's notice; the search that keeps only the matching sections and marks what it found (decision 5). The gear and
`⌘,` open it, Back, the gear and `Escape` close it, and the panels come back as they were. The order of the
sections, their texts, every row's texts and the notice come from the core (plan 02); the controls are plan 03's;
the UI only filters by the user's query and draws. The design: [`../00-design.md`](../00-design.md), "The settings
screen", "Implementation" ("The UI": `logic/models.ts`, `logic/settings-search.ts`, `logic/use-settings.ts`,
`kit/contract.ts`, `app/`, the new `ui.*` texts, the modern kit's settings files, the plain kit; "Tests": the `ui`
rows of the search, the model, the screen, the row, the frame, `app/screen.test.tsx` and `app/kit-swap.test.tsx`);
decisions 2 and 5; agent's calls 12, 13, 14, 15, 19, 21, 22 and 23 of the design; review focus 1, 3, 4, 6 and 7 of
[`../readme.md`](../readme.md) (the unit tests; their end-to-end tests are plan 06's).

Depends on plan 02 (`SettingView.section` and `.description`, `SettingsView.readOnly`, `.notice` and `.sections`,
the regenerated bindings, the fixture `settingsView` of `src/test/fixtures.ts` with its sections) and plan 03
(`SearchField`, `Notice`, the icons `search`, `chevron-left` and `alert`, `SettingControl` with `disabled`, the
classes of `controls.css`). The `disabled` field of the control models is plan 03's (step 03/02); this plan only sets
it from `readOnly`. It runs after plan 04: both change `themes/modern/frame.tsx` (the design, "Plans
(proposed)").

## Steps

| #   | Step                                                        | Status      | Consumes                |
| --- | ----------------------------------------------------------- | ----------- | ----------------------- |
| 01  | [The settings search](./01-the-search.md)                   | ✔️ done     | —                       |
| 02  | [The settings screen's model](./02-the-screen-model.md)     | ✔️ done     | 05/01, plan 02, plan 03 |
| 03  | [The settings screen in the kit](./03-the-kit-screen.md)    | ✔️ done     | 05/02, plan 03          |
| 04  | [The screen in the window](./04-the-screen-in-the-frame.md) | ✔️ done     | 05/02, 05/03, 02/02, plan 04 |

Every step keeps the app building and its tests passing: step 02 keeps `useSettings` (now returning the new row
model) for the old sheet, step 03 builds the screen's components beside it, and step 04 swaps the sheet for the
screen and removes both.

## Agent's calls (to check)

1. **The current section is kept, not only derived**: while a query is active, the section shown as current is the
   stored one when it is listed, else the first listed one; `search.change` stores that one, so clearing the query
   keeps the section the user was looking at current (the design: "the current one staying current").
2. **`Enter` in the search field focuses the first row's control of the page**, also with an empty query (every row
   then matches); with no page (nothing matches) it does nothing. The control is the first focusable element of the
   first `[data-setting]` of the page: the checked radio of a segmented control, the select, the switch.
3. **`Escape` is owned by one `keydown` listener on `window`**, mounted with the screen, that skips an event already
   `defaultPrevented` (a module view or a dialog over the screen, an open select) and an event whose target is a
   `<select>` (WebKit keeps an open native list's `Escape` to itself; a closed select's `Escape` is left to the
   select too, so `Escape` on a select never closes the screen). Any other `Escape`, wherever the focus is, clears a
   non-empty query and focuses the search field, or closes the screen when the query is empty: one `Escape` does one
   thing. The search field has no `Escape` of its own (the final review moved it here: with the focus on a row's
   control, after `Enter`, the first `Escape` closed the screen and lost the query).
4. **The focus goes back in the screen's own unmount**: `SettingsScreen` remembers `document.activeElement` when it
   mounts and focuses it in a `useEffect` cleanup, which runs after the frame has dropped `inert` from the panels,
   as plan 003's sheet did (the panel's list after `⌘,`, the gear after a click; agent's call 23 of the design).
5. **With the settings refused at the start, the gear opens nothing**: `useSettingsModel` is `null` until the
   settings are loaded (the design), so the screen draws the slot only while the model is there and pauses the keys
   only then; the gear is not shown pressed and the panels keep the keys. Plan 003 drew an empty sheet instead; the
   full-window screen would otherwise hide the panels behind nothing. Since the final review the gear and `⌘,` do
   nothing at all while the settings are not loaded (`useSettingsScreen(loaded)`), so no press is kept for later.
6. **A row that has no control of this plan stays left out** (a shown `Number` setting), as plan 003's call 3; a
   section whose rows are all left out shows its title, its description and an empty panel.
7. **A section's count is `matches` (`null` without a query, `0` for a section listed by its title alone) and the kit
   draws no count for `0`**; the count's accessible name is `ui.settings.search.matches` with `count`, a plural pair.
8. **The UI's plural keys**: `UiKey` gains the base of every `.one`/`.other` pair of `en.json`, and the key test
   reads a used base key as using its forms, so `t('ui.settings.search.matches', { count })` is typed and counted.
9. **The frame covers the panels by CSS**: `.mk-frame-settings` takes the `panels` grid area, laid over the panels,
   and `[data-covered]` is `visibility: hidden` (laid out, so the lists keep their scroll), beside `inert`, on the
   panels and the action bar. The action bar keeps its row, hidden: the frame's rows never change size while the
   settings are open, so no panel asks for rows and the notice and operation lines stay visible (05/04; pre-flight).
10. **The read-only fixture lands with its first use**: `readOnlySettingsView` of `src/test/fixtures.ts` in step 02
    (with the two English texts of its notice); the e2e fixtures of plan 06 come with plan 06 (knip refuses an
    unused export).
11. **The disabled look is plan 03's**: a disabled segmented control carries `aria-disabled="true"`, a switch and a
    select `disabled`; the tests of this plan accept either attribute.

## Conclusions

Built in 4 steps, as designed.

- **Built**: the pure search `logic/settings-search.ts` (case ignored, a text whose lower case changes its length
  marked right); the model `useSettingsModel`, built from the core's `SettingsView`, holding only the query and the
  current section, the controls disabled for a read-only file; the kit's `SettingsScreen` (Back, the search, the
  sidebar of sections with their counts, the pages of panels of rows, the notice); the screen in the frame's
  `settings` slot in place of the panels, which stay mounted, `inert` and hidden with the action bar, and the gear a
  toggle shown pressed; the plain test kit's screen; the old sheet and `useSettings` removed.
- **Decided**: the agent's calls above were built as written, but: clearing a query that matched nothing keeps the
  section the user was on (step 02's review); the panels' keymap is paused while the screen is open.
- **Fixed by the final review**: the gear or `⌘,` pressed while the settings are loading or refused was kept, and the
  screen appeared by itself once they loaded; now the press does nothing (call 5). `Escape` with a query closed the
  screen unless the focus was in the search field; now it clears the query wherever the focus is (call 3).
