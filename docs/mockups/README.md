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
