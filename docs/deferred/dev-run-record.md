# Development run record

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when needed · **Partly taken by:** plan [004](../plans/004-sandbox/readme.md): the dry run's
log (2026-12-07)

## What is postponed

A record of each run of a development build — the commands the UI sent, the core's answers and events, with real paths
but never file contents — written to a git-ignored folder of the repository, so that a run by hand can be read back
after it and a bug report can carry what happened; and a script that reads a run back.

Plan 004 built the part about operations: a development build in a dry run writes one JSON line per operation it was
asked for to `NO_COMMIT/dev-runs/<run>.jsonl`, debug builds only, never a file's contents
([`../architecture/README.md`](../architecture/README.md), "Development builds and sandboxes";
[`../restrictions/privacy.md`](../restrictions/privacy.md), "The dry run's log"). The commands, the answers and the
events of a run are not recorded yet, and nothing reads a run back.

## Why

The app does too little yet for a run to need a record. It becomes useful once manual testing of file operations
starts.

## What doing it needs

1. The commands, answers and events of a run written beside the dry run's log, by debug builds only
   (`#[cfg(debug_assertions)]`), with a test that a release build writes none.
2. A new file per run, never overwritten: an append-only event file and a snapshot written atomically.
3. No file contents ever, and the privacy rules of [`../restrictions/privacy.md`](../restrictions/privacy.md) kept;
   the folder stays under the git-ignored `NO_COMMIT/`.
4. A check script that reads a record back and reports its shape.

How the reference project solved it, in general terms: a debug-only writer in the app's shell, a script that starts the
development build with its folder set, and a git-ignored folder of records.
