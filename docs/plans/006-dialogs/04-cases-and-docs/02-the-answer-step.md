# 006/04/02 — The `answer` step, its lines and its goldens

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** sandbox, e2e, ui, docs

A case file's step may now answer the shown question: `do = "answer"` with the answer's key, "for all" and the
values by field. The runner sends it through `Engine::answer_question` with each value typed by the shown field's
kind, waits for the question's end, and writes the question's events and a refused answer's field problems as lines;
a secret is never written, in the report or in the UI's JSON. The demo's case file gains the form's cases, negatives
first, and the UI's sandbox spec answers them by the keyboard on the mocked core. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The demo's form and the case files": `Step::Answer`, the
event lines, `demo.toml`, "The UI's answers"; "Tests": sandbox, e2e); agent's calls 4–8 of [the plan](./readme.md);
review focus 1, 5 and 7.

## Consumes

Step 04/01: `demo.ask` and its texts. Plan 01: `AnswerKey` (`Deserialize`, kebab-case), `FieldAnswer`, `FieldValue`,
`FieldId::new`, `Secret::new`, `FieldViewKind`, `QuestionView`, `QuestionBody`. Plan 02: `Engine::answer_question(id,
answer, for_all, values) -> Result<(), CommandError>`, `Event::{QuestionAsked, QuestionClosed}`,
`Snapshot.question`, `Refusal.fields`, `CommandError::InvalidFields`. Plan 03: the dialog in the modern kit (labels,
`aria-invalid`, `data-default`), `useQuestion`'s keys. Plan 004: `Step`, `CaseFileError`, `case_checks::check`,
`checklist::step_line`, the runner (`run.rs`: `step_words`, `step_side`, `End`, `Player::{play, finish}`, `UiStep`),
`lines/mod.rs` (`event_line`, `text_line`), `sandbox-cases.ts` (`SandboxStep`, `caseAnswers`), `sandboxes.spec.ts`
(`play`).

## Files

- `crates/sandbox/src/case_file.rs` — `Step::Answer`, `CaseValue`, `CaseFileError::BadAnswer`; tests.
- `crates/sandbox/src/case_checks.rs` — `check_answers`: each `answer` is an `AnswerKey`'s kebab name, read with
  `AnswerKey::deserialize(StrDeserializer::<serde::de::value::Error>::new(&answer))`; called from `check`.
- `crates/sandbox/src/checklist.rs` — `step_line` of an answer (agent's call 8 of the plan); its test
  `every_step_and_expectation_has_its_sentence` gains it.
- `crates/sandbox/src/lib.rs` — exports `CaseValue`.
- `crates/e2e/tests/sandboxes/run.rs` — the answer played, its end, its words, its JSON (below).
- `crates/e2e/tests/lines/mod.rs` — `question-asked` and `question-closed` lines.
- `crates/e2e/tests/sandboxes.rs` — the lines' and the masking's tests.
- `fixtures/sandboxes/demo.toml` — the five cases below, after the peek's negative and before its positive one.
- `fixtures/sandboxes/golden/demo.txt`, `fixtures/sandboxes/golden/demo.json` — rewritten by `UPDATE_GOLDEN=1 npm
  run test:e2e:core`, read before the commit (no password, no temporary path).
- `app/ui/e2e/sandbox-cases.ts` — the answer step's type and its answers.
- `app/ui/e2e/sandboxes.spec.ts` — the answer played by the keyboard.
- `docs/testing.md` — "Sandboxes" (below).

## Produces

```rust
// case_file.rs
/// Answer the shown question.
Answer {
    /// An `AnswerKey`'s kebab name: `confirm`, `cancel`, `replace`, …; checked when the file is read.
    answer: String,
    /// The "for all" check box.
    #[serde(default, rename = "for-all")]
    for_all: bool,
    /// The values by field id; a string for a text, a choice or a secret, a bool for a check box.
    #[serde(default)]
    values: BTreeMap<String, CaseValue>,
},
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum CaseValue { Text(String), Check(bool) }
// CaseFileError
#[error("`{case}`: `{answer}` is not an answer")]
BadAnswer { case: String, answer: String },
```

```toml
[[case.step]]
do = "answer"
answer = "confirm"
values = { name = "albums", kind = "file", password = "canary-1f3e", open = true }
```

The runner (`run.rs`):

- `step_side(step) -> Option<Side>`: `None` for an answer; its `UiStep.folder` is the active panel's.
- `Player::play(Step::Answer)`: the snapshot's `question` (none is a failure: "no question is shown"); each value
  becomes a `FieldAnswer` by the shown field's kind — a string to `Text`, `Choice` or `Secret(Secret::new(…))`, a
  bool to `Check`; a value of another shape or an unknown field is a failure; `engine.answer_question(id, answer,
  for_all, values)`, then `finish` with `End::Answered { cancel }`.
- `End::ActionDone` is also reached by `QuestionAsked`; `End::Answered { cancel: true }` by `QuestionClosed`;
  `End::Answered { cancel: false }` by `QuestionAsked`, `ModuleShows`, `ActionFailed` or `OperationFinished` (after
  the `QuestionClosed`).
- A refused command's line is `refused <code>`, followed for `invalid-fields` by ` <field>=<text key>` per problem.
- `answer_words(answer, for_all, values, question: &QuestionView) -> String`: `answer confirm name=albums kind=file
  password=<secret> open=true` (` for-all` after the key when set), the values in the fields' order, each secret
  `<secret>`. The JSON's step is the same `Step` with every secret value replaced by `"<secret>"` (`masked(step,
  question)`). A golden holding the case's password fails the case, as one holding a path does.

The lines (`lines/mod.rs`):

```text
question-asked id=1 kind=form title=demo.ask.title() fields=[name:text kind:choice password:secret open:check] answers=[confirm* cancel]
question-closed id=1
refused invalid-fields name=core.field.problem.taken(name=Photos)
```

The cases (`fixtures/sandboxes/demo.toml`), each `step` a `run left demo.ask` then the answer, the tree unchanged:

- Negative: "an empty name is refused under its field and nothing is shown" (`name = ""`), "a taken name is
  refused, case ignored" (`Photos` against the peek's `home/photos`), "a name with a slash is refused" (`a/b`),
  "Cancel ends the form with nothing shown" (`answer = "cancel"`).
- Positive: "a valid form shows its values but never the password" (`albums`, `file`, a password, `open = true`).

The UI (`sandbox-cases.ts`, `sandboxes.spec.ts`):

```ts
// SandboxStep: StepCore loses `panel`; each panel step carries `{ readonly panel: PanelId }`, and
| { readonly answer: AnswerKey; readonly do: 'answer'; readonly 'for-all': boolean;
    readonly values: Readonly<Record<string, boolean | string>> }
/** The question shown before `step`: the last `question-asked` of the case's earlier steps. */
export const questionBefore = (sandboxCase: SandboxCase, step: SandboxStep): QuestionView;
// caseAnswers: `answerQuestion` a sequence of the answer steps, each `refusing(refusal)` or `answering(null, events)`.
```

`play` of an `answer`: per value, the field found by its label (the English of `questionBefore`'s field label): a
text or a secret focused, its text selected and the value typed (`pressSequentially`); a choice's option focused and
`Space`; a check box focused and `Space` when the value differs; then `Escape` for `cancel`, else the default answer's
button focused and `Enter` (a form's confirm has no letter); then, with a refusal, each problem's field has
`aria-invalid="true"` and the problem's English under it and the dialog stays; with a `module-shows`, the view's
lines; with `question-closed` alone, no dialog. A `run` whose events hold `question-asked` expects the dialog titled
by the question's title.

## Tests

`crates/sandbox/src/case_file.rs`: negative `rejects_an_unknown_answer` (`answer = "maybe"`: `BadAnswer`),
`rejects_a_value_that_is_neither_a_string_nor_a_bool` (`values = { n = 3 }`: `Parse`); positive
`reads_an_answer_with_values` (a string, a bool, `for-all`), `reads_every_step` (gains the answer).
`crates/sandbox/src/checklist.rs`: `every_step_and_expectation_has_its_sentence`.

`crates/e2e/tests/sandboxes.rs`:

- Negative: `a_secret_is_never_written_in_an_answer_line`, `a_masked_step_holds_no_secret`,
  `an_answer_without_a_question_fails_the_case` (a made-up case: `answer` first).
- Positive: `the_question_lines_name_the_fields_and_mark_the_default`, `a_refused_answer_names_its_fields`,
  `the_demo_cases_hold` (the five new cases in the golden, with `every_case_file_has_its_test` unchanged).

`app/ui/e2e/sandboxes.spec.ts`: the five cases as `demo: <name>` under `negative cases` and `positive cases`, in
WebKit and Chromium.

## Checks

- `cargo nextest run -p commander-sandbox`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, then `npm run test:e2e:core`; `rg canary-1f3e fixtures/sandboxes/golden`
  finds nothing; the `panels` goldens unchanged
- `npx playwright test e2e/sandboxes.spec.ts` (in `app/ui`), then `npm run test:e2e:ui` (no screenshot changes)
- `npm run sandbox -- demo` on a fresh `sandbox/demo`: `EXPECTED.md` words the answers
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`

## Docs

- `docs/testing.md`, "Sandboxes": the `answer` step (its keys, its values by the field's kind), the step's end, the
  lines `question-asked`, `question-closed` and a refused answer's fields, a secret written `<secret>` in the report
  and the JSON, the UI playing the answer by the keyboard.
- `docs/architecture/modules.md`, the case-file section: a module that asks has cases that answer.

## Commit

`test(sandbox): the case files answer the questions`
