# More languages

**Since:** 2026-12-04

## Problem

The interface is English only for now; the user wants other languages later, and the architecture ready for them from
the start (the user, 2026-12-04).

## Direction

- Plan [002](../plans/002-base-architecture/00-design.md), "Localization", lays the dictionaries: the core sends texts
  by key, every crate owns its locale files, plural forms and formats follow the locale.
- A new language is then one file per crate; the interface follows the system's language, English when a key is
  missing.
- Open: which language comes first; how a missing key is caught before a release.
