# 025 — Appearance: themes, colour schemes, file colours, view modes

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, store, macos, system,
app, ui, testing, sandbox, docs

## Goal

The look the user chooses: a section Appearance on the settings screen with the text size, the fonts, the density and
the panels' behaviour; the file list's colour schemes and a light appearance; files coloured by rules; the kit's or
the system's icons; three view modes — list, tree, tiles with thumbnails; and two more themes, in the style of the
DOS text-mode and the classic desktop two-panel managers, each a full kit. The design: [`00-design.md`](./00-design.md).

## Plans

In order; each is written after the design is approved:

1. **The Appearance section** — the section, the text size, the fonts, the density, the extensions, the panels'
   behaviour, the `Number` control.
2. **Colour schemes of the file list** — the `--list-*` layer, the shipped schemes, the light appearance.
3. **File colours by rules** — the rules in the core, their editor, the tints in every scheme.
4. **Icons and thumbnails** — `commander-macos` and its ports, the cache, the icon setting.
5. **The tree mode** — folders unfolded in place, lazily, operations across levels.
6. **The tiles mode** — the grid on the virtual list, thumbnails for the visible ones first.
7. **The text-mode theme** — a kit on a character grid with a function-key bar.
8. **The classic desktop theme** — a kit with a window, a toolbar and its own frame.
9. **End to end, mockups and docs** — every theme and mode in screenshots, the measures, the conclusions.

## Acceptance

- Every setting of the section applies at once, in every kit, and is kept by the store.
- Every colour scheme and every theme passes the contrast test for every text pair, the tints included; colour is
  never the only sign.
- Colour rules are decided by the core; the UI only maps a tint to its token.
- The kit's icons show a file's group of extensions, tinted by the scheme; a group's colour and an extension's group
  are the user's to change.
- Icons and thumbnails are made by macOS on the Mac, cached in the data folder, never sent anywhere.
- The tree and the tiles stay smooth at 100 000 entries; the cursor, the selection and the operations work in every
  mode.
- The three kits draw every component of the contract, proven by the kit-swap test.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
