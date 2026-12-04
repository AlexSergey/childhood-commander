# Licence notices shipped with the app

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when the first release is prepared

## What is postponed

The notices of the third-party code that ships in the app (the Rust crates and the production npm dependencies of
`app/ui`), generated and shown inside the app, and a check (`npm run check:notices`) that keeps them up to date and
holds the npm production dependencies to the same licence allowlist as `deny.toml`.

## Why

Nothing is distributed yet, so no notice is owed yet. Until then `cargo deny check` holds the Rust tree to the allowlist
and the npm production dependencies are checked by review
([`../restrictions/dependencies.md`](../restrictions/dependencies.md)).

## What doing it needs

1. `cargo-about` with an `about.toml` that mirrors the `deny.toml` allowlist and its MPL-2.0 exceptions, for the Rust
   crates.
2. A script that reads the npm production dependencies' licences, refuses one outside the allowlist, and writes one
   generated file of notices (`*.generated.json`, never edited by hand,
   [`../restrictions/repository.md`](../restrictions/repository.md)).
3. A screen or a section in the app that shows them, naming each MPL-2.0 crate with the address of its source.
4. `check:notices` in the pre-push hook and CI; the generated file kept current by `notices:generate`.

How the reference project solved it, in general terms: one generated notices file built from both trees, shown under
the app's About section, with a check that fails when it is stale.
