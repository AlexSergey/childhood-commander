# 008/06/01 — The settings end to end

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** e2e, ui

The settings screen in the built UI, under the app's production content security policy, in WebKit and Chromium, on
the mocked core: opening and closing by the gear, `⌘,`, Back and `Escape` with the focus going back, the keys that
never reach the core while it is open, the search with its marks and `Enter`, the read-only file, a refused update,
the panels coming back as they were, the narrowest window; and the four screenshots of the screen. The design:
[`../00-design.md`](../00-design.md), "The settings screen", "Implementation" ("End to end"); review focus 1, 2, 3,
4, 6 and 7 of [`../readme.md`](../readme.md); agent's call 1 of [`readme.md`](./readme.md).

## Consumes

Plan 05: the settings screen (`region` "Settings", the Back button "Back to the panels", the search field "Search
settings" with its clear button "Clear the search", the `<nav>` "Settings sections", rows with `data-setting`, the
gear "Settings" with `aria-pressed`). Plan 02: `SettingsView.readOnly`, `.notice`, `.sections`, the core's English
texts in `crates/core/locales/en.json`. Plan 003: `e2e/open-browse.ts` (`openBrowse`, `commandNames`, `argsOf`),
`e2e/core-mock.ts` (`refusing`, `windowed`, `pushEvent`), `e2e/fixtures/huge-folder.ts`, `e2e/fixtures/screens.ts`
(`hugeView`, `hugeFolder`).

## Files

- `app/ui/e2e/fixtures/browse.ts` — `readOnlySettings(file: 'newer-version' | 'unreadable')` and `brokenSettings()`
  built from `settingsWithDivider(500)`: `file`, `readOnly`, and `notice` with the core's keys
  (`core.setting.file.<state>.title`, `core.setting.file.read-only.text` or `core.setting.file.broken.text`);
  `localeRefused: Refusal` (`core.error.settings-read-only`, as the core refuses an update it cannot write).
- `app/ui/e2e/open-browse.ts` — `Options.settings?: SettingsView` (the settings answered by `get_settings`, the
  divider's by default).
- `app/ui/e2e/settings.spec.ts` — rewritten with the tests below.
- `app/ui/e2e/screenshots/settings.spec.ts/modern/` — `settings`, `settings-search`, `settings-module`,
  `settings-read-only`, each `-webkit` and `-chromium`; written, every image looked at in both engines.

## Produces

The screenshots the user looks at in step 03: `settings`, `settings-search`, `settings-module`, `settings-read-only`
(`<name>-<project>.png`).

## Tests

`e2e/settings.spec.ts`, a helper `openSettings(page)` (a click on the gear, the region visible, the search field
focused).

- Negative:
  - `keys typed while the settings are open send nothing` (`ArrowDown`, `Tab`, `PageDown`, `End`, `F2` and a letter
    typed into the search: `commandNames` unchanged);
  - `a search that matches nothing hides every section, says so, and Enter does nothing` (`xyz`: the `<nav>` has no
    button, the heading "Nothing matches “xyz”", the hint "Esc clears the search.", `Enter` keeps the focus in the
    field and sends nothing);
  - `Escape in a non-empty search clears it and the settings stay open` (the field empty and focused, every section
    back, the region visible);
  - `a read-only settings file disables every control, says why and sends no update_setting` (`newer-version`: the
    notice "The settings were saved by a newer version of the app" with its text, every radio disabled and, on the Demo
    page, the switch; a click on "English" with `{ force: true }` sends no `update_setting` — a plain `click()`
    waits for the button to be enabled and times out);
  - `a refused update_setting shows the core's text under the settings` (`updateSetting: refusing(localeRefused)`:
    the notice line `role="status"` shows the core's text while the screen stays open).
- Positive:
  - `the gear opens the settings with the search focused` (the gear `aria-pressed="true"`);
  - `⌘, opens them` (`Meta+Comma`);
  - `opened by ⌘,, Escape with an empty search closes them and the focus is back on the panel` (the active panel's
    list focused; `ArrowDown` then sends `move_cursor`);
  - `opened by the gear, Escape closes them and the focus is back on the gear` (with the gear focused, `Enter` and
    `Space` press the gear, so `use-keymap` ignores them; `ArrowDown` still sends `move_cursor`);
  - `the Back button closes them`; `the gear pressed again closes them`;
  - `the panels come back as they were` (the huge folder at row 50 000, `windowed` `show_rows`: the drawn rows' first
    and last names and the cursor's `aria-posinset` "50001" read before opening equal those after closing, no
    `[data-placeholder]`, no `show_rows` sent while open, `ArrowDown` sends `move_cursor` at once);
  - `an event that arrives while the settings are open shows when they close` (`pushEvent` a `panel-changed` of the
    right panel moved home, as an eject does; after `Escape` the right panel's path is the home's);
  - `a broken settings file says the defaults are in use and stays editable` (`brokenSettings()`: the notice, a
    click on "English" sends `update_setting`);
  - `ArrowDown in the sections opens the module section` (the focus on the current section, `ArrowDown`: "Demo"
    `aria-current="page"`, the page's `<h1>` "Demo", the row "Demo flag");
  - `typing "LANG" keeps only General with the language row, "Lang" marked, and Enter focuses its control` (the
    `<nav>` has one button "General", the page one row, `<mark>` "Lang"; `Enter`: the checked radio of the language
    focused; `ArrowRight` then sends `update_setting` with the next option);
  - `clearing the search brings every section back` (the clear button: General and Demo listed, General current);
  - `choosing a language sends update_setting core.ui.locale`;
  - `the module's switch sends update_setting demo.flag` (on the Demo page, the switch: `{ key: 'demo.flag', value:
false }`);
  - `at 900 × 600 the sidebar and the page fit and a long description wraps beside its control` (the region's box
    inside the viewport; for each row, the description's box ends left of the control's box and the two boxes do not
    overlap).
- Screenshots, one each: `the settings look the same` (`settings`), `the settings while searching look the same`
  (`settings-search`, the query "lang"), `a module's section looks the same` (`settings-module`), `a read-only
settings file looks the same` (`settings-read-only`, `newer-version`). Each waits for its drawn result, never a
  fixed delay; the focus ring is part of the image.

## Checks

- `npx playwright test e2e/settings.spec.ts --update-snapshots=all` (in `app/ui`), every image looked at; then `npm
run test:e2e:ui` passes twice in a row
- `npm run lint:ts`, `npm run lint:code`, `npx knip`

## Docs

None (step 03).

## Commit

`test(e2e): the settings screen's keys, search, notice and screenshots`
