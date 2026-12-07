# 006/04/03 — Docs and conclusions

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** docs

Every doc of the design's list brought up to what was built, the deferred item the plan takes closed, plan 005's
hand-over line checked, the conclusions of the four plans and of the global plan written, and the user's look at the
dialogs in a sandbox. A checkpoint: the global plan is not done before the user has looked (the plans README,
"Design"). The design: [`../00-design.md`](../00-design.md), "Implementation" ("Docs changed by the plan",
"Repository", "What plan 005 wires"); "Acceptance" of [`../readme.md`](../readme.md); agent's call 9 of
[the plan](./readme.md).

## Consumes

Plans 01–03 and steps 04/01–04/02: what they built, their notes, and the docs each wrote as the step whose change
made it true: 01/01's "Only on an explicit action" (`deletion-safety.md`); 01/02's "Secrets typed in a dialog"
(`privacy.md`); 01/03's "Overwrite is asked, never assumed", "No administrator rights" and "Modules and operations";
02/01's "Modules and operations" (`cx.ask`), "Events and commands" and privacy's enforcement
(`no_event_carries_a_secret`); 02/02's "Operations" bullet; 02/03's always-asked
questions and the settings' "Confirmations"; 02/04's eighteen commands, the argument-name test and the removed
deferred item; 03/01's "UI"; 03/03's views without "confirm"; 03/04's screenshot list; 04/01's and 04/02's
`modules.md` and "Sandboxes".

## Files

Each doc below is read whole; what an earlier step already wrote is checked against the code and completed, never
written twice and never given a second section.

- `docs/architecture/README.md` — checked: "Modules and operations" (the question, the port `Questions`, `cx.ask`,
  `RunPolicies`, the views text, list and progress), "Events and commands" (eighteen commands, `answer_question`,
  `QuestionAsked`, `QuestionClosed`, `Snapshot.question`, `Refusal.fields`, the argument-name test), "UI"
  (`ThemeKit.Question`, `FrameProps.question`, `useQuestion`, the keys, the focus trap), the settings'
  "Confirmations" and the always-asked rows.
- `docs/architecture/modules.md` — checked: "The contract in short" (`cx.ask`, a form only), the template, the
  case-file section (an `answer` step).
- `docs/restrictions/deletion-safety.md` — checked: "Only on an explicit action" (the delete's question, its default
  never destructive), "Overwrite is asked, never assumed" (the offers, `RunPolicies`, an item of another kind never
  replaced), "No administrator rights" (`NotOwner` skipped, never asked to replace), the always-asked questions no
  setting can skip.
- `docs/restrictions/privacy.md` — checked: "Secrets typed in a dialog" (never logged, journaled, in an event, a
  view, a refusal or a golden file; `Secret` and the canary tests, the runner's `<secret>`).
- `docs/testing.md` — checked: "Sandboxes" (the `answer` step, its lines, the masking), "Where things live"
  (`questions.spec.ts`, `fixtures/questions.ts`, the `question-*` screenshots); completed: the counts of tests.
- `docs/deferred/ipc-argument-names-test.md` — checked: removed with its row by 02/04, linked from nowhere.
- `docs/plans/005-first-operations/00-design.md` — checked: "What plan 006 hands this plan" names what was built
  (`RunPolicies`, `is_prefix_of`, `free_name`, `check_new_name`, the builders, `with_problems`), each name matching
  the code; a name a step changed is corrected there.
- `docs/mockups/README.md` — unchanged: the released `0.2.0` mockups keep their `confirm*.png`; the `question-*`
  screenshots are offered to the user as the next mockups, added only with their approval.
- `docs/hacks/`, `docs/known-issues/`, `docs/deferred/` — a file and a row for each shortcut, defect or postponed item
  the plans' notes name; none if none.
- `docs/plans/006-dialogs/0{1..4}-*/readme.md` — each plan's "Conclusions" (built, decided, parked, left for later)
  and its steps' status ✔️; `docs/plans/006-dialogs/readme.md` — "Plans" (each plan with its status ✔️) and
  "Conclusions" with "Acceptance" checked line by line, each line's proof named; `00-design.md` — any contract a step
  changed, as the steps' notes say.
- `docs/plans/README.md` — 006 → ✔️ done, only after the user's look (or with the look listed as pending, by the
  user's decision).

## Produces

The plan's record. Nothing is measured.

## Tests

None new. The checkpoint: the user runs `npm run dev:sandbox -- demo`, runs `demo.ask` from the action bar and
follows `sandbox/demo/EXPECTED.md`, negatives first (an empty name, `Photos`, `a/b`, Cancel, then a valid form);
every answer by the keyboard alone (Enter, Escape, Tab, Space, the letters); the result never shows the password. A
change they ask for is made in the plan and step it belongs to (a fix commit) before this step's commit.

## Checks

- `npm run pre-push`, `npm run test:e2e`
- `git status` shows nothing under `NO_COMMIT/` or `sandbox/`
- `rg -i "confirmview|ViewBody::Confirm" crates modules app docs/architecture` finds nothing
- No product or project but the app's own dependencies and macOS is named in any changed doc (the clean room); the
  reference project is "the reference project"
- Every link of a changed doc resolves (`docs/deferred/ipc-argument-names-test.md` is linked from nowhere)

## Docs

This step is the docs.

## Commit

`docs(docs): plan 006 — docs and conclusions`
