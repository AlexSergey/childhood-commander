# Build flags

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when needed

## What is postponed

A file of build flags (what a build ships with: a feature shown or hidden, a behaviour offered or withheld), read by
`app/tauri/build.rs` before the build and never at runtime, with a value for release and for development builds, an
override on the build's command line, and a check (`npm run check:flags`) of its shape and that every flag is read.

## Why

There is no feature to hold back yet. Flags are worth their cost only once a release needs to ship without a finished
part.

## What doing it needs

1. A TOML file, one table per flag: what it is about, its values, the release and development values.
2. `build.rs` turning it into constants, failing the build on a malformed value; the user never sets a flag through a
   file or a setting they can write.
3. A script and its tests; `check:flags` in the pre-push hook and CI.

How the reference project solved it, in general terms: one flags file read at build time into typed values of the core,
with a check that no flag is left unread.
