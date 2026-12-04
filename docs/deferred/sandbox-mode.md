# Sandbox mode for safe development of destructive operations

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** before the first plan that deletes, moves or overwrites files · **Taken by:** plan
[004](../plans/004-sandbox/readme.md) (draft, 2026-12-04)

## What is postponed

A way to run a development build of the app against a generated folder instead of the developer's real disk, so that
delete, move, rename and overwrite can be tried by hand without risk: a sandbox folder laid out from a description file,
marked as a sandbox, with its own home and its own Trash; and a rule that a development build outside a sandbox never
changes a file (a dry run).

## Why

For a file manager this matters more than for most apps: its main work is destructive. A development build runs
half-finished code; without a sandbox, the first bug in a selection, a path join or an overwrite decision lands on the
developer's own files. Today nothing can delete at all (`clippy.toml` forbids every removal,
[`../restrictions/deletion-safety.md`](../restrictions/deletion-safety.md)), so nothing is at risk yet.

## What doing it needs

1. A description format of a sandbox tree (folders, files with sizes, links, permissions, hidden files) and a
   generator, reusing the fixture trees of `commander-testing`.
2. A marker file that makes a folder a sandbox; the file operations in a development build act only strictly inside a
   folder that holds a valid marker, never through a link, never on the marker itself.
3. A development build started with the sandbox's path gets the sandbox's roots and its Trash; any other development
   build gets the dry run: every check runs, nothing changes. Only a release build reaches the real disk, and the token
   that allows it can be made only without `debug_assertions`.
4. A banner in the window that says the app runs in a sandbox or a dry run.
5. Tests: a release build ignores the sandbox variable; an operation outside the sandbox is refused.

How the reference project solved it, in general terms: generated sandboxes with a marker, a development build that may
change files only inside one, a dry run everywhere else, and the reach to the real disk given only to a release build.
