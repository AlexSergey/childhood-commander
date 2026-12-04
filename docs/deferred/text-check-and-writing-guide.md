# Text check and writing guide

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when needed

## What is postponed

A writing guide (`docs/writing.md`) for every text the app shows — one voice, plain English, the shapes of buttons,
titles, confirmations and errors — and a script (`npm run check:texts`) that holds the rules a script can hold: the
texts' dictionaries well formed, no unused or missing key, banned words and punctuation refused.

## Why

The app shows almost no text yet. The guide is best written with the first screens and their confirmations, which for a
file manager carry most of the weight (what will be deleted, replaced or moved).

## What doing it needs

1. The texts of the core and the UI kept in dictionaries, never typed into the code.
2. `docs/writing.md`, its rules marked where a script checks them.
3. A script and its tests; `check:texts` in the pre-push hook and CI.

How the reference project solved it, in general terms: one writing guide for all user-facing texts, and one script that
checks the dictionaries against the guide's checkable rules.
