# 006/04 — The demo's form, the answered cases and the docs

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** modules, sandbox, e2e, ui, docs

The question is proven end to end on real files: the demo module gains `demo.ask`, a form of four fields (a new
name checked against the listed folder, a choice, a secret, a check box) that shows what was answered but never the
password; the case file's steps gain `answer`, the runner plays it through `answer_question` and writes its lines and
the UI's answers into the goldens, and the UI's sandbox spec answers the same cases by the keyboard. The plan ends
with the docs of the design's list checked and completed, the conclusions, and the user's look at the dialogs in a
sandbox. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The demo's form and the case files",
"Tests" — demo, sandbox, e2e, "Docs changed by the plan", "What plan 005 wires", "Repository"); agent's calls 15, 16
and 20 of the design; review focus 5 and 7, and "Acceptance" of [`../readme.md`](../readme.md).

Depends on plan 01 (`form_question`, `Field`, `FieldKind`, `TextRule::NewName`, `NameSet`, `Values`, `Secret`,
`Question::check`, `AnswerKey`, `ScriptedReply`), plan 02 (`ModuleContext::ask`, the harness's
`answering(Vec<ScriptedReply>)` and `HarnessRun.questions`, the app's `answer_question`,
`Engine::answer_question`, `QuestionAsked`, `QuestionClosed`, `Snapshot.question`, `Refusal.fields`) and plan 03 (the
dialog in both kits, `useQuestion`, the keys).

## Steps

| #   | Step                                                          | Status      | Consumes             |
| --- | ------------------------------------------------------------- | ----------- | -------------------- |
| 01  | [The demo's form](./01-the-demo-form.md)                      | ✔️ done     | plans 01, 02         |
| 02  | [The `answer` step, its lines and its goldens](./02-the-answer-step.md) | ✔️ done     | 04/01, plans 02, 03  |
| 03  | [Docs and conclusions](./03-docs-and-conclusions.md)           | 🔨 in progress | 04/01–04/02, plans 01–03 |

The steps run in order: 02 plays 01's form; 03 is the checkpoint and comes last.

## Agent's calls (to check)

1. **The demo's result is a list of four lines, each its own text**: `demo.ask.result.name` (`{name}`),
   `demo.ask.result.kind.folder|file`, `demo.ask.result.password.given|none`, `demo.ask.result.open.on|off`. A text
   argument holds a string, never another text, so "yes" and "no" inside one `demo.ask.result` would be English in
   every locale (04/01).
2. **`demo.ask` lives in `modules/demo/src/ask.rs`** with its tests; `lib.rs` keeps the descriptor and dispatches by
   the action's name, so neither file grows past one concern (04/01).
3. **Adding the action rewrites the two `.json` goldens** (`demo.json`, `panels.json`): each case's `actions` gains
   `demo.ask`. No `.txt` golden changes in 04/01 (04/01).
4. **The case file's key is `for-all`**, kebab-case as every key of the case file (`#[serde(rename = "for-all")]`);
   as the design now says (04/02).
5. **The cases avoid a second `Photos`**: the case file's tree is one sandbox for every case and the disk ignores
   case, so `home/photos` (the peek's case) is the taken folder: "a taken name is refused, case ignored" types
   `Photos`, and the valid form types `albums`, as the design now says (04/02).
6. **An `answer` step's values follow the shown question's fields**: the report line and the UI's JSON write them in
   the fields' order and every secret as `<secret>` (the case file's own canary password never reaches a golden);
   the JSON's `answer` step carries no `panel` (04/02).
7. **The step's end**: a `run` step also ends on `question-asked`; an `answer` step ends on `question-closed` for
   Cancel, and on the next `question-asked`, `module-shows`, `action-failed` or `operation-finished` otherwise; a
   refused answer ends at once (04/02).
8. **The checklist (`EXPECTED.md`) words an answer**: "Answer `confirm`, with name = Photos, kind = folder, …", the
   values in name order; the person types them, the fixture's password included (04/02).
9. **The checkpoint may run without the user**, as plans 003, 004 and 008 did when the user asked for it (04/03).
10. **The app's `answer_question_reaches_the_engine` is written here** (ruling R4): it needs an asker in the app's
    composition, and `demo.ask` is the first (04/01).

## Conclusions

Built in 3 steps, 4 commits with this record (step 01 with its review's fix), on `feat/006-dialogs` (`6269421`,
`a20ead6`, `c54ff07`, and this step's docs).

- **Built**: `demo.ask` (`modules/demo/src/ask.rs`), a form of four fields whose result lists four lines and never
  the password nor its length; the app's `answer_question_reaches_the_engine`; the case file's `answer` step
  (`Step::Answer`, `for-all`, values by field id, checked when the file is read), the runner playing it through
  `Engine::answer_question` with the `question-asked`, `question-closed` and refusal lines, every secret written
  `<secret>` and a guard that fails a case whose golden or report holds a secret; five demo cases (four negative, then
  the valid form) and their goldens; `sandboxes.spec.ts` answering by the keyboard; `EXPECTED.md` wording each
  answer; the docs of the design's list checked and completed (this step), the hand-over to plan 005 brought to the
  code, the conclusions.
- **Decided**: `EXPECTED.md` lists the case's canary password as written: it is what the tester types, a test value,
  and `sandbox/` is never committed; the refusal line is built in the runner's `run.rs`, as the shared `lines`
  module would leave it unused in other test binaries; the UI's question fixtures read the demo's words from
  `modules/demo/locales/en.json` instead of copying them.
- **Parked** (review minors, none a breach): `the_result_does_not_show_the_passwords_length` does not assert both runs
  succeeded; a comment of 156 characters in `sandbox-cases.ts`; the secret check written twice in the runner's
  `answer.rs` and an answer name parsed in two places; no test refusing a misspelled key inside an `answer` step; the
  UI spec does not check the dialog closed when an answer brings a module's view; the e2e side of 04/02 had no
  separate red run.
- **The user's look**: pending. The user runs `npm run dev:sandbox -- demo`, runs `demo.ask` from the action bar and
  follows `sandbox/demo/EXPECTED.md`, negatives first, by the keyboard alone; until then this plan and step 03 stay
  🔨 in progress.
