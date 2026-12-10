# 021/03 — The context menu

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** engine, app, ui, e2e, docs

A right-click (or ⌃-click, or the keymap's context-menu key: ⇧F10 in the classic preset, ⌃Enter in the Mac preset) on
an entry, on the selection or on a panel's background opens our own native popup menu. It is built by the core from the
actions' and the core commands' `context` places, with the same `MenuItem` data as the menu bar, so its items show
the keymap's chords and are greyed when they cannot run. The right-click moves the cursor to the row first and never
changes the selection, so the menu acts on what is shown. Finder's services for the items wait for plan 019
([deferred](../../../deferred/context-menu-services.md)); a column header (plan 007) and a zone tab (plan 022) add
their places with their plans. The design: [`../00-design.md`](../00-design.md), "The context menu" and
"Implementation" ("The core: menus and the palette", "The engine": the context menu, "The UI"); agent's calls 4, 5
and 15.

**Depends on:** plan 02 (`MenuItem`, `ContextPlace`, `Availability`, `Described`, the pure `context_menu`,
`ActionDescriptor.context`, the places of `file-operations` and of the core's commands, `MenuChanged`, the native
popup `popup_menu` and the UI's popup path) and plan 01 (the merged keymap in `State.keys`, `KeyCommand::ContextMenu`
and its chords in both presets).

## Steps

| #   | Step                                                                         | Status      | Consumes          |
| --- | ---------------------------------------------------------------------------- | ----------- | ----------------- |
| 01  | [The context menu's command](./01-the-context-menus-command.md)              | ✅ approved | 01/03, 02/01–02/03 |
| 02  | [The right-click and ⇧F10](./02-the-right-click-and-shift-f10.md)            | ✅ approved | 03/01, 02/03, 02/04 |

The steps run in the order of the table: 01 is the core side and the IPC command (`Engine::context_menu`,
`context_menu`, the UI's `ipc/` function); 02 is the UI that calls it on a right-click and on the keymap's key and pops
the answer up through plan 02's popup.

## Conclusions

Built in two steps. `Engine::context_menu` answers the menu of a place (`Selection` whenever something is selected,
else the entry, else the background), and the UI pops it up on a right-click, a ⌃-click and the keymap's key (⇧F10
classic, ⌃Enter Mac); a right-click on the inactive panel makes it active first. Finder's services in the context menu
are deferred to plan 019. Hand check pending: 03/02, right-click, ⌃-click, ⇧F10.
