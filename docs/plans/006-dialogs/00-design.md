# 006 — Dialogs: confirmations and conflicts: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, ui, testing, docs

## Intent

The user's task (translated): "Draft plan 006: pop-ups, for example when a file already exists, or when we ask on
delete whether we really want to delete."

## Goals

1. **One dialog system** from the core: the core asks a typed question, the theme draws it, the user's answer goes
   back as a command. Every theme draws every dialog (plan [002](../002-base-architecture/00-design.md): a dialog is a
   view of the closed set, `ModuleView::Confirm` and its kin).
2. **The dialogs the operations need** (plan [005](../005-first-operations/readme.md)):
   - **Confirm a delete**: what is deleted (the name, or the count and the first names), the total size, to the Trash
     or permanently — the permanent one says plainly it cannot be undone and its button is the danger style.
   - **A conflict on copy or move**: the existing item and the incoming one side by side (name, size, date, which is
     newer), and the answers: replace, skip, keep both (a new name), compare; "for all the remaining conflicts".
   - **Confirm a copy or a move**: the destination, editable; the counts; the options of plan 005.
   - **A new folder's name**, validated by the core (empty, a slash, an existing name).
   - **An error during an operation**: what failed and why, with skip, retry, cancel.
3. **Keyboard first**: every dialog fully usable from the keys (Enter for the default, Esc to cancel, letters for the
   answers); the default answer is never the destructive one.

## Non-goals

- Dialogs of later features (search, settings of a module): they use the same system when they come.

## Design

- **The question is data**: `Question { id, kind, texts, answers: Vec<Answer>, default }` from the core; the UI never
  decides what to ask or what an answer means. `answer_question { id, answer, for_all }` goes back.
- **Modal per window**, one at a time, queued by the engine; an operation waits on its question; cancelling the dialog
  cancels the operation (its done part reported).
- **Accessible**: `<dialog>` with focus trapped, the title and the description read by VoiceOver, the danger stated
  in words, not only colour.
- **In the modern theme**: an overlay surface at the top elevation, a calm entrance, the default button the accent,
  the destructive one the danger style and never the default.

### Testing

The engine's questions on fixture cases; the sandbox cases of plan 004 answer the questions in their steps; e2e: every
dialog in every state, keyboard only; screenshots.

## Open questions

1. **Ask before a delete to the Trash too, or only before a permanent one?** Recommended: ask before both — the
   classic layout always asks — with a setting to skip the question for the Trash only, never for a permanent delete.
2. **A sheet attached to the window or a centred dialog?** Recommended: a centred dialog drawn by the theme (a
   text-mode theme cannot draw a native sheet).

## Decisions

None yet: the draft waits for the user's answers.

## Agent's calls (to check)

1. "Keep both" names the new item `name 2.ext`, as Finder does.
2. "Compare" shows sizes and dates only in this plan; comparing contents is the viewer's later work.
