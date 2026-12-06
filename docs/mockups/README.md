# Mockups

The approved mockups of the app's screens, one folder per release they are drawn for: `docs/mockups/<version>/`. A
plan that changes a screen links the mockup it builds from; a mockup changes only with the user's approval, and the
plan that approved it is named below.

## Format

One section per release, `## <version>`, with the date and the plan that approved its mockups, then a table:

```markdown
## <version>

Approved on YYYY-MM-DD for plan <NNN>.

| File                           | Screen                    |
| ------------------------------ | ------------------------- |
| [`<name>`](./<version>/<name>) | what the mockup shows     |
```

The data in a mockup is made up: names, paths and sizes are examples.

## Releases

## 0.2.0

Approved on 2026-12-06 for plan 008. The WebKit screenshots of the UI end to end
([`../plans/008-depth-and-settings/06-end-to-end-mockups-and-docs/readme.md`](../plans/008-depth-and-settings/06-end-to-end-mockups-and-docs/readme.md)),
from `app/ui/e2e/screenshots/` (`screens.spec.ts`, `settings.spec.ts`, and `demo.spec.ts`'s `demo-view` as
`module-view.png`), 1200 × 760 (the narrow window 900 × 600), in the time zone UTC and the locale `en-US`. Copied
while the user was away, by their decision to run the plan to its end; their own look is still pending
([`../plans/008-depth-and-settings/readme.md`](../plans/008-depth-and-settings/readme.md), "Conclusions"). The
settings screens show a "Demo" section that only the tests' settings carry: the real app lists no module section
until a module declares a shown setting.

| File                                                                     | Screen                                                                               |
| ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------ |
| [`main-window.png`](./0.2.0/main-window.png)                             | the two panels in the new look: the sheen, raised panels, zone tiles, the cursor     |
| [`main-window-contrast-more.png`](./0.2.0/main-window-contrast-more.png) | the same under increased contrast: stronger borders, no glow on the cursor           |
| [`main-window-selection.png`](./0.2.0/main-window-selection.png)         | two selected rows with their accent bar, the inactive panel's cursor                 |
| [`main-window-notice.png`](./0.2.0/main-window-notice.png)               | the frame's notice line: a refusal in the warning look                               |
| [`settings.png`](./0.2.0/settings.png)                                   | the settings screen: Back, the search, the sidebar of sections, General's rows       |
| [`settings-search.png`](./0.2.0/settings-search.png)                     | a search: the matching section with its count, the found text marked                 |
| [`settings-module.png`](./0.2.0/settings-module.png)                     | a module's section; its setting shows a problem on purpose, to show how one is drawn |
| [`settings-read-only.png`](./0.2.0/settings-read-only.png)               | a settings file of a newer version: the notice, every control disabled               |
| [`empty-folder.png`](./0.2.0/empty-folder.png)                           | an empty folder: the parent row and "This folder is empty"                           |
| [`failed-folder.png`](./0.2.0/failed-folder.png)                         | a first listing that failed: the reason in the list and the status line              |
| [`loading.png`](./0.2.0/loading.png)                                     | a panel while its folder is read: the loading bar under the columns                  |
| [`huge-folder-middle.png`](./0.2.0/huge-folder-middle.png)               | 100 000 entries scrolled to the middle, the cursor on the last drawn row             |
| [`long-names.png`](./0.2.0/long-names.png)                               | names that do not fit, emoji, right-to-left text, a path of 30 folders               |
| [`narrow-window.png`](./0.2.0/narrow-window.png)                         | the narrowest window, 900 × 600: the Extension column hidden                         |
| [`confirm.png`](./0.2.0/confirm.png)                                     | a confirmation over the panels, its action the default                               |
| [`confirm-danger.png`](./0.2.0/confirm-danger.png)                       | a dangerous confirmation: the danger button, Cancel the default                      |
| [`progress.png`](./0.2.0/progress.png)                                   | a running operation under the panels: the progress bar, its count and Cancel         |
| [`module-view.png`](./0.2.0/module-view.png)                             | a module's view over the panels (the demo's peek) and the action bar's key           |

## 0.1.0

Approved on 2026-12-06 for plan 003. The WebKit screenshots of the UI end to end
([`../plans/003-base-ui/05-end-to-end-and-docs/01-ui-end-to-end.md`](../plans/003-base-ui/05-end-to-end-and-docs/01-ui-end-to-end.md)),
1200 × 760 (the narrow window 900 × 600), in the time zone UTC and the locale `en-US`. Copied while the user was away,
by their decision to run the plan to its end; their own look is still pending
([`../plans/003-base-ui/readme.md`](../plans/003-base-ui/readme.md), "Conclusions").

| File                                                       | Screen                                                                    |
| ---------------------------------------------------------- | ------------------------------------------------------------------------- |
| [`main-window.png`](./0.1.0/main-window.png)               | the two panels on a home folder: zone tabs, path, columns, parent row     |
| [`settings.png`](./0.1.0/settings.png)                     | the settings sheet over the panels: theme, language, a setting's problem  |
| [`empty-folder.png`](./0.1.0/empty-folder.png)             | an empty folder: the parent row and "This folder is empty"                |
| [`failed-folder.png`](./0.1.0/failed-folder.png)           | a first listing that failed: the reason in the list and the status line   |
| [`huge-folder-middle.png`](./0.1.0/huge-folder-middle.png) | 100 000 entries scrolled to the middle, the cursor on the last drawn row  |
| [`long-names.png`](./0.1.0/long-names.png)                 | names that do not fit, emoji, right-to-left text, a path of 30 folders    |
| [`loading.png`](./0.1.0/loading.png)                       | a panel while its folder is read: the loading bar under the columns       |
| [`narrow-window.png`](./0.1.0/narrow-window.png)           | the narrowest window, 900 × 600: the Extension column hidden              |
