# 004/02 — The reach, the dry run and the guard

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** operations, core, engine, testing,
app, ui, docs

How far the file operations may reach, built before any of them exists: the crate `commander-operations` with the
sandbox's root opened once and its marker read again before each act, the reach that admits a path only strictly inside
a sandbox's `home` (or, in a release build only, on the real disk) and never through a link, the dry run that checks
every would-be act and writes it to the run's log without doing it, the `Trash` port with the sandbox's Trash and the
Trash that refuses, and `GuardedOperations`, the operations port of every composition, with the core's
`OperationError::Refused` and `OperationReport.dryRun`. Nothing is composed yet: plan 03 wires the guard into the app.
The design: [`../00-design.md`](../00-design.md), "Sandbox mode of the app", "Implementation" ("The crates", "The
reach", "The dry run and its log", "The Trash", "The guard", the operations' and the core's tests); agent's calls 9–13,
18 and 19 of the design; review focus 1, 2 (the reach's half), 3 and 7 of [the global plan](../readme.md).

**Depends on:** plan 01 (step 01's `SandboxMarker`, `SANDBOX_MARKER`, `SANDBOX_MARKER_LIMIT`). Plan 03 composes its
reach and guard; plan 005 adds the executor and the real Trash behind the same types.

## Steps

| #   | Step                                                             | Status      | Consumes    |
| --- | ---------------------------------------------------------------- | ----------- | ----------- |
| 01  | [The sandbox root and the reach](./01-sandbox-root-and-reach.md) | ✔️ done     | 01/01       |
| 02  | [The dry run and its log](./02-dry-run-and-its-log.md)           | ✔️ done     | 02/01       |
| 03  | [The Trash port](./03-the-trash-port.md)                         | ✔️ done     | 02/01       |
| 04  | [The guard and the refused outcome](./04-the-guard.md)           | ✔️ done     | 02/01–02/03 |

Steps 02 and 03 touch different files but both add exports to `crates/operations/src/lib.rs`; they run one after the
other in the order of the table. Only step 04 changes an IPC type (`OperationReport.dryRun`) and does the whole
change in its commit: the core, the engine, `commander-testing`, the regenerated bindings and the UI's fixtures.

## Agent's calls (to check)

1. **`Reach::DryRun`, `ReachError::DryRun` and `core.operation.dry-run` come with step 02**, with the `DryRun` type
   they carry; step 01's `Reach` has `Sandbox` and, in a release build, `RealDisk`. The two dry-run tests of
   `reach.rs` land in step 02.
2. **The text of `ReachError::DryRun` is `core.operation.dry-run`**: the design's rule "`core.operation.refused.<code>`"
   would name a key the dictionary does not have (`core.operation.refused.dry-run`); the dry run's own sentence says
   it better.
3. **The order of the checks of `admit` in a sandbox**: plain → the marker read again → strictly inside → not the
   sandbox's own (only a path strictly inside `<root>/home` and not `home/.Trash` itself passes: ruling R4) → no link
   on the way (from the root) → there. A look-alike path (`/var/…` for `/private/var/…`, a
   prefix sibling) is refused as outside before any of its components is read, and a lost marker stops every act
   whatever the path. `check` alone: plain → no link on the way (from the root for a path strictly inside it, from
   `/` otherwise) → there.
4. **A path is plain when it is absolute and equal to its own components joined again, none of them `..`**: so
   `a/./b`, `a//b` and a trailing `/` are refused too (`Path::components` would hide them).
5. **The `operations` tests write their sandbox's marker themselves** (`SandboxMarker::render`, the core's): the
   crate may not depend on `commander-sandbox` (the crate guard's table: core, macos), not even as a
   dev-dependency.
6. **`DryRun::next_seq`** hands out the sequence (1, 2, … shared by clones): the design's `record` takes a finished
   record, so the guard takes the number first. The crate-private `operation_kind` comes with the guard (step 04),
   its only caller, so no step leaves dead code.
7. **`JsonlRunLog::append`** writes one record; `JsonlRunLog::create` makes the missing folders one by one with
   `fs::create_dir`, each existing component read with `symlink_metadata` (a link is refused), never
   `create_dir_all`.
8. **A log that fails is handed back, never printed here** (ruling R2): `DryRun::new(log, log_stopped)` takes the
   composition's `fn(&RunLogError)`, called once with the error of the append that stopped the log; plan 03's
   composition tells it on stderr through its one output function. The crate has no print function.
9. **An item of a copy or a move without a name of its own (`/`) has no `to`**; the guard refuses it as `NotPlain`
   on the item.
10. **The deferred "Showing an operation's outcome in the UI" gains its dry-run line in step 04**, with the field
    it is about, not with plan 04's docs.

## Conclusions

Built in 4 steps, 7 commits (steps 01, 02 and 04 with their review's fixes), on `feat/004-sandbox`.

- **Built**: the crate `commander-operations` with `SandboxRoot` (opened once, its marker read again before each act),
  `Reach` (`Sandbox`, `DryRun`, and `RealDisk` in a release build only) with `Admitted` and `ReachError`; the dry run
  with its JSON-lines log (`DryRun`, `JsonlRunLog`, `RunId`, `RunLogError` handed back to the composition); the
  `Trash` port with `SandboxTrash` and `RefusingTrash`; `GuardedOperations`, which puts every path of an operation
  through the reach before the executor; the core's `OperationError::Refused` with the refusal texts and
  `OperationReport.dryRun`, through the bindings and the UI's fixtures.
- **Decided**:
  - the sandbox's own names (its Trash, its marker, its data folder) are compared ignoring case: APFS folds case, and
    the identity of the Trash is checked too, as Unicode case folding was seen on APFS (the cost if wrong: none,
    stricter);
  - the marker is read through the file it opened, compared by device and inode with the `lstat` taken before, so a
    link swapped in between is caught without a new dependency;
  - the walk over the links of a path fails closed on any input it does not expect;
  - the dry run's log refuses a link in any folder above it, stricter than the design; so the app passes a canonical
    log folder (plan 03 does);
  - a lost marker refuses every later operation, and an item with no name of its own (`/`) is refused `NotPlain`,
    each with its test (the guard's review).
- **Parked**: a FIFO swapped in for the marker makes its open block (a hang, not a breach; it needs write access in
  the developer's own sandbox); the root is not checked again after it is opened; a new path under a case-folded
  Trash name while the Trash is absent would create it (the generator always makes the Trash); `SandboxTrash` checks
  a free name, then renames, so a file appearing in between could be replaced — accepted for a development-only fake,
  while the real Trash of plan 005 needs an exclusive rename (`renamex_np` with `RENAME_EXCL`, through a dependency);
  `SandboxTrash` makes a lossy name of a non-UTF-8 name and counts a FIFO as a folder, with no test for a missing
  item or a Trash that is a file; one line of the dry run's tests is 146 characters (rustfmt accepts it).
- **Left for later**: the executor, the real Trash and the single deletion point (plan 005). The deferred
  "Showing an operation's outcome in the UI" gained the dry run's and the refusal's line.
