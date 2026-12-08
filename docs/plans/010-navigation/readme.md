# 010 — Navigation: favourites, history, go to folder, quick filter

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, store, system, app, ui,
testing, sandbox, docs

## Goal

Getting to a folder fast and seeing only what matters in it: back and forward, recent folders, favourite folders, the
places of the Mac, a typed path, the root, the other panel to this folder, panels that walk together; a quick filter
and a filter by mask over the current folder, and hidden files shown or not. The core owns all of it; the UI draws
it. The design: [`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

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
- The `navigation` case file passes in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
