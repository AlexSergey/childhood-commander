# Colour schemes for the file list

**Since:** 2026-12-04

## Problem

Beyond the themes of the whole window, the user wants the area of the file system — the panels' lists — to take colour
schemes like those of the popular code editors: a calm dark one with soft "islands" of surfaces, a well-known dark
scheme of purples and pinks, and others (the user, 2026-12-04).

## Direction

- **A second layer of theming**, under the kit (idea [Themes](./themes.md)): a colour scheme sets only the tokens of
  the file area — the list's background, the text, the cursor, the selection, and colours by kind of entry (folders,
  hidden files, executables, archives, pictures, code…). The user picks the window's theme and the file list's scheme
  apart, or a theme brings its default scheme.
- **Designed by us or taken with their licence**: a scheme published under a permissive licence may be adopted as it
  is, with its licence and credit recorded ([`../restrictions/dependencies.md`](../restrictions/dependencies.md));
  otherwise a scheme is our own, in the spirit of the editors' ones, never a copy of a product's
  ([`../restrictions/repository.md`](../restrictions/repository.md), "Clean room").
- **Checked like the themes**: every scheme passes the contrast test for its text pairs; colour is never the only
  sign (a selected entry is marked by more than a colour).
- Later: colours by rules of the user's own (by extension, by age), and the editor's schemes shared with the
  [editor](./editor.md) so code and files look alike.
