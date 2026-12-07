# 004/04/04 — Docs and conclusions

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** docs

Every doc of the design's list brought up to what was built, the deferred items the plan takes closed or trimmed, the
conclusions of the four plans and of the global plan written, and the user's look at the app in a sandbox and in the
dry run. A checkpoint: the global plan is not done before the user has looked (the plans README, "Design"). The
design: [`../00-design.md`](../00-design.md), "Implementation" ("Docs changed by the plan", "Repository");
"Acceptance" of [`../readme.md`](../readme.md); agent's call 10 of [the plan](./readme.md).

## Consumes

Plans 01–03 and steps 04/01–04/03: what they built, their notes and the docs each already wrote as its owner
(ruling R6): 01/01's crate row, dependency row and scopes; 01/03's "Sandboxes" section of `docs/testing.md`,
`README.md`'s and `CLAUDE.md`'s lines; 02/01's `commander-operations` row; 02/04's hack **Why** and deferred dry-run
line; 03/01's architecture section, restriction rule, privacy note and hack **What**/**Where**; 04/01–04/03's
additions to "Sandboxes", 04/02's rule and module template.

## Files

Each doc below is read whole; what an earlier step already wrote is checked against the code and completed, never
written twice and never given a second section.

- `docs/architecture/README.md` — checked: the crate table (`commander-operations`: the reach, the dry run, the
  `Trash` port, the guard; `commander-sandbox`: development only, a dev-dependency of `commander-e2e` alone), the
  layer drawing's operations box and the bullets of 03/01, "Development builds and sandboxes" (the modes, the
  variable, the identity check, the banner, the log, `dev:sandbox`), `AppInfo.build` under "Events and commands",
  `FrameProps.banner` under "UI".
- `docs/restrictions/deletion-safety.md` — checked: "A development build writes only inside a sandbox" (03/01), "Tests
  never touch the real home folder" naming the runner (04/01).
- `docs/restrictions/privacy.md` — checked: the dry run's log (03/01).
- `docs/testing.md` — checked: "Sandboxes" (01/03, grown by 03/04 and 04/01–04/03), the row "Sandbox cases", the
  commands, "Not set up yet"; completed: the counts of tests.
- `docs/quality.md` — checked: the scopes `sandbox` and `operations`, the crate guard's `sandbox` row (01/01).
- `docs/rules.md`, `docs/architecture/modules.md` — checked: as 04/02 and 04/03 wrote them.
- `docs/hacks/README.md` — checked: "No file operations until plan 005" (**Why** 02/04, **What** and **Where** 03/01).
- `docs/dependencies.md` — checked: `toml` 1.2.3 (01/01) and the "Used by" of `serde`, `serde_json`, `thiserror`.
- `README.md`, `CLAUDE.md` — checked: the two commands (01/03, 03/04) and the `sandbox/` row (01/03).
- `docs/deferred/sandbox-mode.md` — removed with `git rm`, and its row in `docs/deferred/README.md`.
- `docs/deferred/dev-run-record.md` and its row — trimmed to what is left (the commands, answers and events of a
  run, and the script that reads a run back); "Partly taken by plan 004: the dry run's log" kept.
- `docs/deferred/operation-outcome-in-ui.md` — checked: 02/04 added the dry run's line (ruling R3); not added
  again.
- `docs/hacks/`, `docs/known-issues/`, `docs/deferred/` — a file and a row for each shortcut, defect or postponed item
  the plans' notes name; none if none.
- `docs/plans/004-sandbox/0{1..4}-*/readme.md` — each plan's "Conclusions" (built, decided, left for later) and its
  steps' status ✔️; `docs/plans/004-sandbox/readme.md` — "Plans" (each plan's status ✔️) and "Conclusions";
  `00-design.md` — any contract a step changed, as the steps' notes say.
- `docs/plans/README.md` — 004 → ✔️ done, only after the user's look (or with the look listed as pending, by the
  user's decision).

## Produces

The plan's record. Nothing is measured.

## Tests

None new. The checkpoint: the user runs `npm run dev:sandbox -- demo` and `npm run dev:sandbox -- panels` (the banner,
both panels in the sandbox's `home`, the cases of `EXPECTED.md` by hand, negatives first), `npm run dev` (the dry
run's banner) and reads `sandbox/<feature>/EXPECTED.md`; a change they ask for is made in the plan and step it
belongs to (a fix commit) before this step's commit. "Acceptance" of the global plan is checked line by line and
each line's proof named in its conclusions.

## Checks

- `npm run pre-push`, `npm run test:e2e`
- `git status` shows nothing under `NO_COMMIT/` or `sandbox/`
- No product or project but the app's own dependencies and macOS is named in any changed doc (the clean room); the
  reference project is "the reference project"
- Every link of a changed doc resolves (`docs/deferred/sandbox-mode.md` is linked from nowhere)

## Docs

This step is the docs.

## Commit

`docs(docs): plan 004 — docs and conclusions`
