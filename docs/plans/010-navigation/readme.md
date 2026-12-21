# 010 — Navigation: favourites, history, go to folder, quick filter

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, store, system, macos,
operations, modules, control, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-18 — the design read again against the code after plans 021, 026, 009, 022, 023 and 029, its
"Implementation" written and split into the plans below; the user answered its open questions and confirmed the
volume's UUID (decisions 13 to 15 of the design): approved. The same day the plans were split into their 24 steps.

## Goal

Getting to a folder fast and seeing only what matters in it: back and forward, recent folders, favourite folders, the
places of the Mac, a typed path, the root, the other panel to this folder, panels that walk together; a quick filter
and a filter by mask over the current folder, and hidden files shown or not. The core owns all of it; the UI draws
it. The design: [`00-design.md`](./00-design.md).

## Plans

Argued in the design's "Implementation" ([`00-design.md`](./00-design.md)), approved by the user on 2026-12-18.
Twenty-four steps, one commit each, built one after the other in the order below; the last,
[08/03](./08-cases-and-docs/03-the-check-with-the-user.md), is the controller's with the user at the Mac.

| # | Plan | Status | Steps | Depends on | What |
| --- | --- | --- | --- | --- | --- |
| 01 | [`01-what-the-panel-lists`](./01-what-the-panel-lists/readme.md) | ✅ approved | 4 | — | the shown rows and hidden files, the filters, quick search, the agent and the first cases |
| 02 | [`02-history-and-places`](./02-history-and-places/readme.md) | ✅ approved | 3 | 01 | back and forward, the root and the Mac's folders, recent folders |
| 03 | [`03-both-panels`](./03-both-panels/readme.md) | ✅ approved | 2 | 02 | swap, mirror, open in the other panel; linked navigation |
| 04 | [`04-go-to-folder`](./04-go-to-folder/readme.md) | ✅ approved | 2 | 02 | the path and the dialog, completion |
| 05 | [`05-pickers`](./05-pickers/readme.md) | ✅ approved | 3 | 02, 04/01 | the picker in the core, on screen, picked by an agent |
| 06 | [`06-kept-between-launches`](./06-kept-between-launches/readme.md) | ✅ approved | 2 | 05 | the port and the session file, the panels open where they were left |
| 07 | [`07-favourites`](./07-favourites/readme.md) | ✅ approved | 5 | 06 | the volume's identity, the list and its file, the tabs, the picker, following the folder |
| 08 | [`08-cases-and-docs`](./08-cases-and-docs/readme.md) | ✅ approved | 3 | all | the cases, the docs, the check with the user |

1. [**What the panel lists**](./01-what-the-panel-lists/readme.md)
   1. [The shown rows](./01-what-the-panel-lists/01-the-shown-rows.md)
   2. [The filters](./01-what-the-panel-lists/02-the-filters.md)
   3. [Quick search](./01-what-the-panel-lists/03-quick-search.md)
   4. [Seen by the agent](./01-what-the-panel-lists/04-seen-by-the-agent.md)
2. [**History and places**](./02-history-and-places/readme.md)
   1. [Back and forward](./02-history-and-places/01-back-and-forward.md)
   2. [The root and the Mac's folders](./02-history-and-places/02-the-root-and-the-macs-folders.md)
   3. [Recent folders](./02-history-and-places/03-recent-folders.md)
3. [**Both panels**](./03-both-panels/readme.md)
   1. [Swap, mirror, open in the other](./03-both-panels/01-swap-mirror-open-in-the-other.md)
   2. [Linked navigation](./03-both-panels/02-linked-navigation.md)
4. [**Go to folder**](./04-go-to-folder/readme.md)
   1. [The path and the dialog](./04-go-to-folder/01-the-path-and-the-dialog.md)
   2. [Completion](./04-go-to-folder/02-completion.md)
5. [**Pickers**](./05-pickers/readme.md)
   1. [The picker in the core](./05-pickers/01-the-picker-in-the-core.md)
   2. [The picker on screen](./05-pickers/02-the-picker-on-screen.md)
   3. [Picked by an agent](./05-pickers/03-picked-by-an-agent.md)
6. [**Kept between launches**](./06-kept-between-launches/readme.md)
   1. [The port and the session file](./06-kept-between-launches/01-the-port-and-the-session-file.md)
   2. [Where they were left](./06-kept-between-launches/02-where-they-were-left.md)
7. [**Favourites**](./07-favourites/readme.md)
   1. [A volume's identity](./07-favourites/01-a-volumes-identity.md)
   2. [The list and its file](./07-favourites/02-the-list-and-its-file.md)
   3. [The tabs](./07-favourites/03-the-tabs.md)
   4. [The favourites picker](./07-favourites/04-the-favourites-picker.md)
   5. [A favourite follows its folder](./07-favourites/05-a-favourite-follows-its-folder.md)
8. [**Cases and docs**](./08-cases-and-docs/readme.md)
   1. [The cases](./08-cases-and-docs/01-the-cases.md)
   2. [The docs](./08-cases-and-docs/02-the-docs.md)
   3. [The check with the user](./08-cases-and-docs/03-the-check-with-the-user.md) — the controller's, with the user

## Acceptance

- Back, forward, the panel's history, recent folders, favourites (with groups, letters and both panels at once), the
  places, Go to folder with completion and `~`, the root, swap and mirror the panels, and linked navigation work from
  the keys and the mouse, inside the zones only.
- A folder that no longer exists is shown as such in every list and is skipped by back and forward.
- `+` beside the zone tabs adds the folder as a named favourite tab, kept between launches; a click opens it; a
  favourite whose folder is deleted is removed, one on a volume not mounted stays greyed.
- The quick filter, the mask filter and "Show hidden files" are applied by the core: counts, selection and operations
  never see an entry that is not shown.
- Favourites, history and the panels' last folders are kept by the store between launches, only on the Mac; history
  can be cleared and turned off.
- An agent connected to the window reads the pickers and the filters, picks and filters, and plays the navigation
  commands; it cannot edit favourites, turn hidden files over or clear history.
- The `navigation` case file passes in the sandbox, negatives first, also played by an agent.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

The steps 01/01 to 08/02 are built; what each plan decided, fixed and left is in the conclusions of its own `readme.md`.
The global plan's are written by 08/03, after the check with the user.
