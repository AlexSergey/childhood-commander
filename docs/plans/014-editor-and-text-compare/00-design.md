# 014 — The editor on F4 and comparing texts: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, content, operations,
system, macos, app, ui, testing, sandbox, e2e, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up the idea of editing files (formerly `docs/ideas/editor.md`): the user wants to edit files in the app —
code in the popular languages (JavaScript, TypeScript, PHP, Python, HTML, CSS, Ruby and others), plain text and the
rest — with search, hotkeys, fast moving around the file and syntax highlighting (the user, 2026-12-04).

## Goals

1. **F4 edits** the file under the cursor: highlighting by the file's language (detected by its name and content),
   search and replace with regular expressions, go to a line, multiple cursors, folding, bracket matching, auto
   indent, an undo history, several files as tabs.
2. **Encodings and line endings kept** as they were; changeable on purpose; Unicode throughout; a large file opened
   without freezing the window.
3. **The user's own editor as a choice**: F4 may open the built-in editor, the file's default app or an app the user
   picks.
4. **A new text file** in the current folder (Shift+F4), then edited.
5. **Comparing two text files**: side by side, differences highlighted by lines and inside lines, next and previous
   difference; both sides editable, with search and replace, and a change carried to the other side by one action.
6. **Saving is a write to the user's files**, so it goes through `commander-operations`, atomically: a crash never
   leaves half a file; a file changed on disk since it was opened is never overwritten without asking.

## Non-goals

- Language features beyond highlighting (completion, errors, formatting): the app is not an IDE.
- Comparing binary files and folders: plan [017](../017-compare-sync-and-file-tools/readme.md). Viewing: plan
  [013](../013-viewer/00-design.md), which shares the highlighter.
- Editing files of a phone or a server: with plans [023](../023-android-devices/readme.md) and
  [028](../028-servers/readme.md), once their zones write; the session reads and saves through the zone unchanged.
- Writing to protected folders with administrator rights: idea [`administrator-rights.md`](../../ideas/administrator-rights.md). Final keys: plan
  [021](../021-commands/readme.md); the colours of code: plan [025](../025-appearance/readme.md)'s file list schemes.

## Design

### Where the code lives

- **`commander-content`** (plan 013 creates it): decode and encode in every encoding of plan 013 (`encoding_rs`; its
  UTF-16 encoder is ours, it has none), the BOM kept, the line endings detected (`Lf`, `CrLf`, `Cr`, mixed); the
  language named by the name, then the first line (`#!`, `<?php`, `<!DOCTYPE`); the differences of two texts with
  `similar` (Apache-2.0), by lines, then by characters inside a changed line.
- **`commander-engine`**: `EditorSession { file: Location, fingerprint, encoding, bom, line_ending, read_only }` and
  `CompareSession { left, right, options }`. The actions are core actions with core texts (`core.editor.*`).
- **`commander-operations`**: two new operations, executed only there:
  `WriteText { file: Location, expected: Fingerprint, text, encoding, bom, line_ending }` and
  `MakeFile { parent: Location, name }`. `Fingerprint` is the size, the modification time and the file id.
- **`commander-macos`**: the `Launcher` port (open a file with its default app or a chosen one, by Launch Services);
  plan [019](../019-clipboard-and-macos-integration/readme.md) shares it, whichever is built first adds it.
  **`commander-system`**: a watcher on the open files (FSEvents), to say that one changed on disk. It brings its own
  dependency: plan 022 removed the crate of the folder watch, and nothing in the app watches a folder now.
- **`app/ui`**: the editor component, CodeMirror 6 (MIT) with its language packages (MIT), inside the kit; every
  theme styles it through the kit's tokens.

### The editor

- **The core reads and writes, the web view edits**: `open_editor { panel, entry }` → `EditorOpened { session, text,
  language, encoding, line_ending, read_only, notice }`; `save_editor { session, text }` returns at once, the result is
  an `OperationFinished`; `close_editor { session }`. The text travels through these commands for that one session;
  the web view never names a path.
- **Languages highlighted**: JavaScript, TypeScript and JSX, PHP, Python, HTML, CSS, SCSS and Less, Ruby, JSON, YAML,
  TOML, XML, Markdown, SQL, Shell, Rust, Go, Java, Kotlin, Swift, C, C++, C#; plain text for the rest.
- **Search and replace**: case, whole word, regular expression; replace one, all, all in the selection; the count.
- **Keys and moves**: the Mac's text keys (⌥ by word, ⌘ by line and file), go to a line (⌘L), the matching bracket,
  page moves, multiple cursors (⌥ click, ⌘D next match), fold and unfold, toggle comment, indent and outdent, undo and
  redo. The default map is CodeMirror's for the Mac; plan 021 makes it a keymap.
- **Tabs**: several files open as tabs in the editor, which covers the two panels inside the main window; Esc or ⌘W
  closes a tab. A tab with unsaved changes asks save, discard or cancel (plan [006](../006-dialogs/readme.md)).
- **Limits**: up to 16 MB edited; bigger, or a binary file (NUL bytes), is refused with an offer of the viewer (plan
  013) or the external editor. Bytes invalid in the detected encoding open read only with a notice, so a save never
  changes bytes the user did not touch; choosing another encoding reopens it.
- **Unwritable**: a file the user may not write opens read only and says why.

### Saving

1. ⌘S builds `WriteText` with the fingerprint taken when the file was opened (or last saved).
2. The text is encoded first; a character the encoding cannot hold refuses the save, naming its line and column, and
   offers "Save with encoding…" (UTF-8 suggested).
3. `commander-operations` checks the fingerprint against the file now; a difference asks plan 006's question:
   overwrite, save as, reload (the edits are lost), compare (the compare view of this plan, the disk's version
   against the edits).
4. It writes a temporary file in the same folder, flushes it (`F_FULLFSYNC`), gives it the original's permissions,
   owner where it may, extended attributes (Finder tags and the rest) and ACL, then renames it over the original. A
   failure or a cancel removes the temporary file through the single deletion point; the original is untouched.
5. A symbolic link opened with F4 is the user asking for its target: the target is saved, the link stays a link. A
   file with several hard links is written in place after the temporary copy is verified, so the links stay one file.
- The file changed on disk while open: a quiet banner offers reload; nothing is reloaded on its own.
- "Save as…" asks a name in the shown folder and refuses an existing one unless the user answers replace.

### New file and the external editor

- **Shift+F4** asks a name (`New file.txt` proposed, checked by the core as plan 005's new folder) and runs
  `MakeFile`, which creates an empty file and never replaces one; the editor opens on it.
- **The setting "F4 opens"**: `BuiltIn` (default), `DefaultApp`, or `App { bundle_id }` picked from the apps that
  can open text; ⌥F4 always opens the other choice than the setting. The external app is started by the `Launcher`
  port, never by a shell command.

### Comparing texts

- **Opened** on two selected files of a panel, or the cursor's file in each panel (an action, ⌥⌘C proposed), and by
  the conflict question's **Compare** of plan 006 when both are text.
- `compare_texts { left, right }` → `CompareOpened { session, left, right, hunks }`; a `Hunk` is
  `{ left: Range, right: Range, kind: Changed | Added | Removed, inner: Vec<Span> }`. The core computes; the UI draws
  two CodeMirror editors scrolled together, with aligning filler lines, the changed lines tinted and the inner spans
  marked, a map of the differences in the gutter.
- **Options**: ignore whitespace, case, line endings; the count of differences; next and previous (F7 and Shift+F7
  proposed).
- **Editing**: each side is an editor with search and replace; an edit sends the side's text again (debounced, 150
  ms) and the core answers with the new hunks. A hunk's arrows (and ⌥→, ⌥←) carry it to the other side as one
  undoable edit. Each side is saved by `WriteText` as in the editor, its own fingerprint checked.

### Safety

- Only `commander-operations` writes; the engine hands it the operation after the user's ⌘S or the answer to a
  question; nothing saves on its own (no autosave).
- In a development build saving works only inside a sandbox (plan [004](../004-sandbox/readme.md)).

### Testing

Negatives first: a fingerprint that changed, a file gone, a folder without write permission, an unencodable
character, invalid bytes opened read only, a cancelled save (no temporary file left, the original byte-identical),
`MakeFile` on an existing name, a binary file refused. Then: round-trips of every encoding with and without a BOM and
every line ending, metadata kept after a save (tags, permissions), hunks on fixture pairs (golden), carrying a hunk.
The case file `fixtures/sandboxes/editor.toml` with its golden report; e2e: edit, search and replace, save, the
conflict question, compare and carry, keyboard only.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **No language features beyond highlighting**: no completion, errors or formatting.
2. **Opening in the user's own editor is a choice**: the setting "F4 opens", the built-in editor by default.
3. **The editor covers the two panels** inside the main window, with tabs; editing inside one panel is not planned.
4. **CodeMirror 6** (MIT) is the editor component, for the editor and the compare view alike.
5. **Editing files of a phone or a server** comes with their plans, through the same session.
6. **The differences are the core's** (`similar`), recomputed on edits; the UI only draws them.
7. **No autosave**: a file is written only on the user's save.

## Agent's calls (to check)

1. 16 MB as the largest file edited; 150 ms debounce for the compare view's recomputation.
2. ⌥F4 opens the other choice than the setting; ⌥⌘C compares; F7 and Shift+F7 move between differences; the final
   keys are plan 021's.
3. A save keeps permissions, owner, extended attributes and ACL; a file with hard links is written in place.
4. A link opened with F4 saves its target, the link left as it is.
5. The compare view does not use CodeMirror's own merge view, which computes the differences in the web view.
