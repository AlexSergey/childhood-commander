# README generator and its check

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when needed

## What is postponed

A script that writes the generated parts of the root `README.md` from the docs (such as a table of what the app does)
and a check (`npm run check:readme`) that the README's generated parts are current and that the links of the README and
of `.github/*.md` resolve.

## Why

The README is short today and has nothing to generate. A link check without a README worth checking adds a step that
protects nothing.

## What doing it needs

1. A decision on what part of the README, if any, is generated, and from which doc.
2. A script with a `generate` and a `check` mode and its tests (`node:test`, like the other repository scripts).
3. `check:readme` in the pre-push hook and CI.

How the reference project solved it, in general terms: markers in the README around a generated table, filled from a
catalogue in `docs/`, and one check for the table and the links.
