# 004 — Sandbox mode: design

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** testing, sandbox, operations, core,
app, ui, scripts, e2e, docs

## Intent

The user's task (translated): "Draft plan 004, sandbox mode — look at the reference project — so that we do not break
our file system. In dev mode we pass a folder inside the repository, ignored by git, with given fixtures (every module
extends the fixtures if it needs to), and work in it. The same approach can serve the e2e tests; the reference project
has all of this."

It is the deferred item [Sandbox mode](../../deferred/sandbox-mode.md), due before the first plan that deletes, moves
or overwrites files: plan [005](../005-first-operations/readme.md).

## Goals

1. **One description of a feature's cases** — a case file — serves the folder the developer opens the app on, the
   autotests and the checklist of a run by hand.
2. **A development build lives inside the sandbox**: its home, both panels' start folders, its data folder and its
   Trash are the sandbox's; `commander-operations` acts only inside it.
3. **Every case checked automatically**, through the app's own composition, with fakes only where the world outside
   the disk comes in (the clock).
4. **The real disk is safe by construction**: a development build outside a sandbox cannot write at all.

## Non-goals

- Anything of this in a release build.
- The world outside the disk (running apps, volumes) simulated per case: later, when a feature needs it.

## Design

As the reference project's sandbox, re-designed for a file manager.

### The case file

`fixtures/sandboxes/<feature>.toml`, one per feature (a module's id, or a core feature such as `panels`):

```toml
feature = "operations-copy"

[[case]]                                   # negative cases first
name = "a copy onto an existing file never replaces it without asking"
kind = "negative"
[[case.file]]
path = "home/left/report.txt"
text = "new"
[[case.file]]
path = "home/right/report.txt"
text = "old"
[case.expect]
after = [{ path = "home/right/report.txt", text = "old" }]

[[case]]
name = "a folder is copied with its contents"
kind = "positive"
[[case.dir]]
path = "home/left/photos"
[[case.file]]
path = "home/left/photos/a.jpg"
size = 2048
[case.expect]
after = [{ path = "home/right/photos/a.jpg", size = 2048 }]
```

- The files use the fixture tree's vocabulary (`commander-testing`), extended: text content, sizes as sparse files,
  ages relative to the sandbox's "now", links. Checked when read: names unique, negatives first, every path relative
  and inside the sandbox, no two cases writing one path.
- A case states the steps a test runs (the action, the answers to the dialogs of plan 006) and the tree after.
- **Every plan that adds or changes a module ships its case file**, negatives first, with its golden report: a rule
  added to [`../../rules.md`](../../rules.md) and checked by a test (a registered module without a case file fails).

### The sandbox folder

```
sandbox/<feature>/                 at the repository's root; `sandbox/` is ignored by git
  .commander-sandbox               the marker: a signature, then the case files it was made from
  home/                            the fake home: both panels start here
    .Trash/                        the sandbox's Trash
  .commander-data/                 the app's data folder in sandbox mode
  EXPECTED.md                      the checklist of a run by hand, negatives first
```

### The generator

`npm run sandbox -- <feature|all>` (a dev-only crate `commander-sandbox` and its binary): writes the sandbox, tops up a
folder it made before, refuses a folder that is not empty and holds no marker, never removes anything.

### Sandbox mode of the app

`npm run dev:sandbox -- <feature|path>` runs the development build with `COMMANDER_SANDBOX=<path>`, read once in the
app's setup in a debug build only:

| Port / input       | Development build outside a sandbox     | Sandbox mode                         |
| ------------------ | --------------------------------------- | ------------------------------------ |
| Home, start folder | the real home                           | `<sandbox>/home`                     |
| Data folder        | the development build's own             | `<sandbox>/.commander-data`          |
| Trash              | a Trash that refuses every call         | a fake Trash into `home/.Trash`      |
| Operations' reach  | **dry run: checked, logged, not done**  | only inside the sandbox folder       |

- **Reach** is a token of `commander-operations`: `Sandbox(<folder>)` admits a path only strictly inside a folder that
  still holds a valid marker, checked right before each act; `DryRun` checks everything, acts on nothing and writes
  each would-be act to the run's log; the real disk's token is made only in a release build's composition.
- **A banner** in every development build: "Sandbox · <path>", or "Development build · nothing is written outside a
  sandbox".
- A separate identity for development builds (already `tauri.dev.conf.json` since plan 001); a debug build with the
  release identifier refuses to start.

### Autotests and e2e

- `app/tauri/tests/sandboxes.rs`: for each case file, generate it into a temporary folder, run its steps through the
  app's sandbox composition, compare the tree after with the expectation and the golden report; negatives byte for
  byte unchanged; nothing outside the sandbox changed.
- The UI e2e stay on the mocked core; the same case files can feed the mock's answers, so a screen and its Rust side
  are tested on one set of cases (open question 2).

### Repository

The commit scope `sandbox` is added to `.commitlintrc.cjs` and `docs/quality.md`.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-04 (the recommended ones, and one addition on plan 004):

1. **A development build outside a sandbox works on the real disk, read only, and logs its actions**, as the reference
   project does: every operation is planned and checked on the real disk, never executed (a dry run), and each would-be
   act — the operation, its items, what would have happened and why it stopped — is written to the development run's
   log (`NO_COMMIT/dev-runs/<run>.jsonl`, ignored by git), and the report in the window ends "a dry run". This takes
   the logging part of the deferred [development run record](../../deferred/dev-run-record.md).
2. **The UI e2e mocks are built from the case files too**, so the UI and the core test the same cases.

## Agent's calls (to check)

1. The sandboxes live in `sandbox/` at the repository's root (git-ignored), not in `NO_COMMIT/`.
2. The marker file `.commander-sandbox`, the variable `COMMANDER_SANDBOX`.
3. The real Trash in a sandbox only with an explicit flag (`--real-trash`), for checking Finder's Put Back by hand.
