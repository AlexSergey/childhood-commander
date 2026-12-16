# 029/05 — The debug journal

**Status:** 🔨 in progress, waiting for the user's look · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** core,
store, testing, operations, engine, control, e2e, app, ui, scripts, docs

Every operation can write its steps to a journal: for each item the calls of the disk and what they answered, the way
chosen and why, each identity look and its answer, the syncs; a counter, never the wall clock. Off by default in every
build, turned on by the user for one launch from the Help menu, read by the agent (`read_trace`) and by the user in any
text editor. The design: [`../00-design.md`](../00-design.md), "The debug journal of operations", "Implementation",
"The debug journal", "Limits", "Dictionary keys", "Tests by plan" 5; decisions 2 and 10; agent's calls 30 to 33.

**Depends on:** 01/02 (`Ports.journal` with `NullTrace`, the `Journal` half of `trace.rs`, `State.agent.journal`),
02/02 (the reads of the control crate) and 03/02 (the Help menu's group of the agent's switch). 01 and 02 of this plan
touch nothing of 02 and 03 and may run beside them in a worktree of their own; 03 and 04 come after 03/02.

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The port and the file](./01-the-port-and-the-file.md) | ✔️ done | 01/02 |
| 02 | [The disk's steps](./02-the-disks-steps.md) | ✔️ done | 05/01 |
| 03 | [The zones' steps](./03-the-zones-steps.md) | ✔️ done | 05/01, 05/02 |
| 04 | [The switch and the read](./04-the-switch-and-the-read.md) | ✔️ done | 05/01, 01/02, 02/02, 03/02 |

Strictly in this order; one commit each.

## What holds in every step

- **Nothing is written while the journal is off**, and while off nothing of a step is even built: a step is a closure
  that `RunTrace::step` calls only when the run's journal is on (agent's call 32).
- **Never written**: a file's contents, a name or a size that is not one of the run's own paths (`Admitted`), a secret,
  the wall clock, a message of an error (only its errno or its kind in kebab case).
- **The operations' code has no branch of its own** for the journal: it calls `RunTrace::step` where it acts, and a
  `RunTrace::off()` where no run holds the call (the Trash of a sandbox, the writing probe).
- **Only the journal's rotation removes a file outside `deletion.rs`**, and only a `NNNNNN.jsonl` of the journal's
  folder: one row of `DELETION_POINT_ALLOWLIST` (agent's call 31).
- **No golden of the sandboxes changes** in 01, 02 and 03; 04 changes the menus' goldens by its one new item alone.
- No test reads or writes the real data folder: every `FileJournal` of a test is on a `FixtureTree`.

## Conclusions

Built in four commits (`abfd2c2d`, `01bcb006`, `90424219`, `16dceccd`) and one fix round (`57f9759d`).

- **The file**: one `NNNNNN.jsonl` a run in `<data folder>/journal/`, at most 20 of 4 MiB, a counter and no clock;
  the rotation is one row of the deletion point's allowlist. A run whose file cannot be made writes nothing (agent's
  call 76).
- **The steps**: every call of the deletion point, the ways and the looks of both executors, the syncs and each
  request on a phone, with the run's own paths only: a path the system gives back outside the run's places is
  `elsewhere` (agent's call 68; since the final fix wave the places are resolved, so a run under `/tmp` keeps its
  paths). A run whose items failed ends `done`; only the run's error ends it otherwise (agent's call 70).
- **The switch** is the Help menu's for one launch, never stored; the agent reads by `read_trace` and no tool turns it
  on (`no_tool_turns_the_journal_on`).

- **The journal's cost while off** (05/02, `measures_a_copy_of_1000_files_with_the_journal_off`, in release: 1 000 files
  of 4 KiB copied within one temporary APFS folder, three rounds a run). On 05/01's commit, the test file alone added:
  372.8 to 400.7 ms a round over three runs. Then both test binaries, 05/01's and 05/02's, run one after the other 14
  times while other work held the Mac at a load average of 23 to 31: 42 rounds each, the best 438.4 ms before and 427.7
  ms after (−2.4 %), the median 494.9 ms and 503.0 ms (+1.6 %). Within the 5 % the step allows. A run on a quiet Mac is
  deferred ([`journal-cost-on-a-quiet-mac.md`](../../../deferred/journal-cost-on-a-quiet-mac.md)).
