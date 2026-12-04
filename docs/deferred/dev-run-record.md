# Development run record

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when needed · **Partly taken by:** plan
[004](../plans/004-sandbox/readme.md): the log of a development build's would-be operations (2026-12-04)

## What is postponed

A record of each run of a development build — the commands the UI sent, the core's answers and events, with real paths
but never file contents — written to a git-ignored folder of the repository, so that a run by hand can be read back
after it and a bug report can carry what happened.

## Why

The app does too little yet for a run to need a record. It becomes useful once manual testing of file operations
starts.

## What doing it needs

1. A started-by-script development run (`npm run dev`) that sets the record's folder; a release build has no such code
   (`#[cfg(debug_assertions)]`) and a test proves it ignores the variable.
2. A new file per run, never overwritten: an append-only event file and a snapshot written atomically.
3. The folder in `.gitignore`; no file contents ever, and the privacy rules of
   [`../restrictions/privacy.md`](../restrictions/privacy.md) kept.
4. A check script that reads a record back and reports its shape.

How the reference project solved it, in general terms: a debug-only writer in the app's shell, a script that starts the
development build with its folder set, and a git-ignored folder of records.
