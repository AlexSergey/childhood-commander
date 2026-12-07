# 014 — The editor on F4 and comparing texts

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, content, operations,
system, macos, app, ui, testing, sandbox, e2e, docs

## Goal

F4 edits the file under the cursor in a built-in editor with highlighting for the popular languages, search and
replace, the keys and the moves of a code editor, its encoding and line endings kept; or in the user's own editor, by
choice. Two text files compare side by side with their differences highlighted, editable, with changes carried between
the sides. Every save goes through `commander-operations`, atomically. The design: [`00-design.md`](./00-design.md).

## Plans

1. **Saving**: the `WriteText` and `MakeFile` operations, atomic, refused on a file changed on disk; the editor's
   session in the engine; encodings and line endings round-tripped by `commander-content`.
2. **The editor**: the editor component, highlighting, search and replace, keys and navigation, tabs, unsaved changes.
3. **New file and the external editor**: Shift+F4, and F4 opening the user's own editor as a choice.
4. **Comparing texts**: the differences from the core, drawn side by side, navigation and options.
5. **Editing in the compare view**: both sides editable, changes carried between them, each side saved.

## Acceptance

- Every case of saving passes in the sandbox, negatives first: a file changed on disk, a character the encoding
  cannot hold, a cancelled save; none leaves half a file or touches another.
- A file opened and saved unchanged is byte for byte the same, in every supported encoding and line ending.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
