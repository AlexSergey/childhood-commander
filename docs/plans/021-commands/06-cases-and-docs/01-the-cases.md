# 021/06/01 — The cases

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** sandbox, e2e, ui, docs

The keys and the user commands proved in the sandbox, as every module a person can try is (rules, 6). `hotkeys.toml`
is complete since 01/06 (four negatives, five positives): this step checks it against the design's list and adds
nothing to it. `commands.toml`, begun by 04/04 with four cases, is completed to the design's list, negatives first,
with two more fixture scripts that write only the last component of each path, so no temporary path reaches a golden.
The two checklists are read. No new step kind. The design: [`../00-design.md`](../00-design.md), "Testing",
"Implementation" ("The sandbox cases").

## Consumes

- 01/04: the steps `key { panel, key, modifiers }` and `setting { key, value }` (`crates/sandbox/src/case_file.rs`,
  `checklist.rs`, `crates/e2e/tests/sandboxes/run.rs`; the report's `key left F7 unbound`, `… ui-only`); the runner's
  tree judged without the data folder (`TreeSnapshot::without`); the UI replay's `CORE_ONLY_STEPS` and
  `coreOnly(case)` (`app/ui/e2e/sandbox-cases.ts`), a core-only case skipped by `sandboxes.spec.ts` with "a step only
  the core's runner plays"; the first `hotkeys.toml`; `hotkeys` in `TESTED`.
- 01/06: the steps `bind { chord, command }`, `unbind { chord }`, `reset-keys` with their report lines (a refusal as
  every step's, the reserved chord's `warning` line) and checklist lines; `hotkeys.toml`'s negatives 2–4 and
  positives 4–5.
- 04/02: `GuardedPrograms` on the sandbox's reach (a program outside `home` refused; a missing program refused or
  not found, as the reach answers), `SystemPrograms` running the fixture scripts for real.
- 04/03: the run of a user command (the first run's question, the trust, `ProgramFailed`, both panels listed again).
- 04/04: the steps `save-command { name, program, args, folder, output, group }` (`{sandbox}/` at the start of
  `program` or `folder` for the sandbox's root; `{cursor-path}`-style tokens; a second save of a name changes that
  command) and `run-command { panel, name }`; the program question's report line; the first `commands.toml` (its
  cases "a program that is not absolute is refused at save", "Cancel at the first run's question runs nothing", "a
  name with spaces and quotes and a text with a line break each arrive as one argument", "the second run asks
  nothing") with `bin/write-args.sh`; `commands` in `TESTED`; `save-command` and `run-command` in `CORE_ONLY_STEPS`.
- Plans 004/005: `CaseFile`, `Expected` (`absent`), the runner (`Player::play`, `End`, `step_words`), `EXPECTED.md`.

## Files

- `fixtures/sandboxes/commands.toml` — the five cases below added after 04/04's, negatives first.
- `fixtures/sandboxes/golden/commands.{txt,json}` — rewritten by `UPDATE_GOLDEN=1`.
- `fixtures/sandboxes/hotkeys.toml` — unchanged (checked against the list below).

## Produces

**`hotkeys.toml`** as 01/04 and 01/06 left it (checked, not changed): negatives 1 in the Mac preset F7 does nothing,
2 binding F5 to New folder is refused and F5 still asks to copy (answered Cancel), 3 F8 unbound then pressed trashes
nothing, 4 a reserved chord is bound with its warning and changes nothing on disk; positives 1 F7 then a name makes a
folder, 2 shift F6 renames, 3 the Mac preset: shift command N makes a folder, 4 New folder bound to control command K
makes a folder, 5 reset brings F7 back. A case of the design missing from it is a defect of 01/04 or 01/06, fixed
here and named in the plan's conclusions.

**`commands.toml`** (`feature = "commands"`), every case opening its own folder `home/<id>` in the left panel; every
`save-command` with `folder = "active-folder"` and `output = "hidden"` (the defaults); the fixture scripts are
`[[case.file]]`s with `mode = 493` (`0755`), their text a TOML string:

- `bin/write-args.sh` (04/04's, the design's): `#!/bin/sh` and `for a; do printf '%s\n--\n' "$a"; done >
  "$(dirname "$0")/args.txt"`: each argument then a `--` line.
- `bin/write-names.sh` (new): the same with `"${a##*/}"`: each argument's last component.
- `bin/read-list.sh` (new): `#!/bin/sh` and `while IFS= read -r p; do printf '%s\n' "${p##*/}"; done < "$1" >
  "$(dirname "$0")/args.txt"`: the last component of each line of the list file.

The cases, in the file's order (04/04's four kept as written; the new ones after them):

- **n1** negative, 04/04's: a program that is not absolute is refused at save.
- **n2** negative, 04/04's: Cancel at the first run's question runs nothing.
- **n3** negative, new: `a program that is gone fails and writes nothing`. Tree `n3/a.txt` and the empty folder
  `n3/bin/`. Steps: `save-command "gone"` with `program = "{sandbox}/home/n3/bin/gone.sh"`, `args = ["{cursor-name}"]`;
  `cursor left a.txt`; `run-command left "gone"`; `answer confirm` → `program-failed`. After: tree unchanged,
  `n3/bin/args.txt` absent.
- **n4** negative, new: `a program outside home is refused by the sandbox`. Tree `n4/a.txt`. Steps: `save-command
  "echo"` with `program = "/bin/echo"`, `args = ["hi"]`; `run-command left "echo"`; `answer confirm` →
  `program-failed` with `outside-sandbox`. After: tree unchanged.
- **p1** positive, 04/04's: a name with spaces and quotes and a text with a line break each arrive as one argument.
- **p2** positive, 04/04's: the second run asks nothing.
- **p3** positive, new: `a changed argument asks again`. Tree `p3/a.txt`, `p3/bin/write-args.sh`. Steps:
  `save-command "args"` with `program = "{sandbox}/home/p3/bin/write-args.sh"`, `args = ["{cursor-name}"]`;
  `cursor left a.txt`; `run-command left "args"`; `answer confirm`; `save-command "args"` again with `args = ["x",
  "{cursor-name}"]`; `run-command left "args"` → the program question again; `answer confirm`. After:
  `p3/bin/args.txt` is `x\n--\na.txt\n--\n`.
- **p4** positive, new: `selected paths give one argument each`. Tree `p4/a.txt`, `p4/b.txt`, `p4/c.txt`,
  `p4/bin/write-names.sh`. Steps: `save-command "names"` with `program = "{sandbox}/home/p4/bin/write-names.sh"`,
  `args = ["{selected-paths}"]`; `select left a.txt, c.txt`; `run-command left "names"`; `answer confirm`. After:
  `p4/bin/args.txt` is `a.txt\n--\nc.txt\n--\n`.
- **p5** positive, new: `the selection list file lists the selected paths`. Tree `p5/a.txt`, `p5/b.txt`, `p5/c.txt`,
  `p5/bin/read-list.sh`. Steps: `save-command "list"` with `program = "{sandbox}/home/p5/bin/read-list.sh"`, `args =
  ["{selected-list-file}"]`; `select left a.txt, b.txt`; `run-command left "list"`; `answer confirm`. After:
  `p5/bin/args.txt` is `a.txt\nb.txt\n`.

The `.txt` golden proves each run by its events: `question-asked` with the program question (or none: p2's second
run), `program-failed` with its reason (n3: whatever the sandbox's reach answers for a missing program, a refusal or
`not-found`, as the golden records it; n4: `outside-sandbox`). The negatives change only the data folder (the list,
the trust), which the runner leaves out of the judged tree; p5's list file lives there too and is emptied after the
run.

## Tests

- `crates/e2e/tests/sandboxes.rs`: the `commands` and `hotkeys` cases hold; `every_case_file_has_its_test` and
  `every_registered_module_has_a_case_file` pass.
- `app/ui/e2e/sandboxes.spec.ts`: the `hotkeys` cases made of `open`, `cursor`, `key` and `answer` steps only
  (positives 1 and 2) are played; every other `hotkeys` case and every `commands` case is listed as skipped with its
  reason.

## Checks

- `cargo nextest run -p commander-sandbox`
- `npm run test:e2e:core` (fails only on the `commands` goldens), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the two
  goldens read (each case as above; no other golden changed), then `npm run test:e2e:core` again
- `npm run test:e2e:ui`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `taplo fmt --check`
- `npm run sandbox -- hotkeys` and `npm run sandbox -- commands` once (into the ignored `sandbox/`): each
  `EXPECTED.md` lists its cases, negatives first, with a line per step; `npm run dev:sandbox -- commands` once by hand:
  the first run's question names the script and its arguments (reported to the controller for the plan's conclusions)

## Docs

`docs/testing.md`, "Sandboxes": the `hotkeys` and `commands` case files and their fixture scripts (a program inside
the case's `home`, given as `{sandbox}/home/…`; its last components written so no temporary path reaches a golden);
the cases the UI's replay skips and why.

## Commit

`test(sandbox): the hotkeys and commands cases completed`

## Pre-flight

- `reset-keys` is 01/06's (the controller's ruling): no step kind and no checklist line is added here.
- 04/04's program encoding is kept (`{sandbox}/home/<id>/…`, explicit) instead of a bare `home/…` read as the
  sandbox's file; `bin/write-args.sh` stays "not absolute" in n1.
- 04/04's cases keep their names and folders and the new ones follow them, so nothing is renamed; the design's
  numbering of `commands.toml` was changed to this order.
- p1 keeps 04/04's split (a file name with spaces and quotes, a literal with a line break): a line break inside a
  file name is risky for the line-based reports and is proved by `invocation_of`'s and `SystemPrograms`' tests.
- The UI's replay plays no `commands` case: `save-command` and `run-command` are core-only (04/04); the flow on
  screen is `user-commands.spec.ts` (04/06).
