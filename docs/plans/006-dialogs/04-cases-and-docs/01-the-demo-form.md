# 006/04/01 — The demo's form

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** modules, app, e2e, docs

The demo module gains its second action, `demo.ask`: it lists the panel's folder, asks a form of four fields through
`cx.ask` — a new name checked by the core against the listed names, a choice of folder or file, a password, a check
box — and shows what was answered, never the password. It is the form's first user and drives the sandbox cases of
04/02; plan 005's new-folder name is the first real one. The design: [`../00-design.md`](../00-design.md),
"Implementation" ("The demo's form and the case files": `demo.ask`; "Tests": demo); agent's calls 15 and 16 of the
design; agent's calls 1–3 of [the plan](./readme.md); review focus 5 and 7.

## Consumes

Plan 01: `form_question(title, message, fields, confirm) -> Result<Question, QuestionError>`, `Field { id, label,
hint, kind }`, `FieldId::new`, `FieldKind::{Text, Choice, Secret, Check}`, `Selection::All`, `ChoiceOption`,
`TextRule::NewName { taken }`, `NameSet::new`, `Reply { answer, for_all, values }`, `Values::{text, choice, secret,
check}`, `Secret::expose`, `Secret::new`, `Question::{check, view, body}`, `QuestionId::new`, `FieldAnswer`,
`FieldValue`, `AnswerKey`, `AnswerError::Fields`, `FieldProblem`, `ScriptedReply` (`commander-testing`, 01/03).
Plan 02: `ModuleContext::ask(&self, Question) -> Result<Reply, ModuleError>`, `ModuleHarness::answering(replies:
Vec<ScriptedReply>)` (each answer checked by `Question::check`, a missing reply `Cancelled`), `HarnessRun.questions:
Vec<Question>` (02/01); `Engine::answer_question`, `Event::{QuestionAsked, QuestionClosed}` (02/01) and the app's
`answer_question` command and its tests' `setup` (02/04). Existing: `DemoModule`,
`ActionDescriptor`, `Applies::Anywhere`, `cx.folders.list`, `sort_for_panel`, `check_module`,
`check_outcome_texts`, `FakeFolderSource`, `Node`.

## Files

- `modules/demo/src/lib.rs` — the descriptor declares `demo.ask` (applies `Anywhere`, no default key) after
  `demo.peek`; `TEXTS` gains the form's keys; `run` dispatches by `action.name()` (`peek`, `ask`; another is
  `Failed` with `ERROR_INTERNAL`); `the_peek_is_declared_on_f2_for_an_entry` finds the peek by its id instead of
  assuming one action.
- `modules/demo/src/ask.rs` (new) — `pub(crate) fn ask(target: &Target, cx: &ModuleContext<'_>, out: &mut dyn
  Outcomes) -> Result<(), ModuleError>` and its tests.
- `modules/demo/locales/en.json` — the keys below.
- `fixtures/sandboxes/golden/demo.json`, `fixtures/sandboxes/golden/panels.json` — each case's `actions` gains
  `demo.ask`, rewritten by `UPDATE_GOLDEN=1 npm run test:e2e:core` and read before the commit (no `.txt` golden
  changes).
- `app/tauri/src/commands.rs` — the positive test `answer_question_reaches_the_engine` (below), which 02/04 could
  not write: the app's composition had no asker before `demo.ask`.
- `docs/architecture/modules.md` — below.

## Produces

```rust
// lib.rs
const ASK: &str = "ask";
// DemoModule::new: actions = [peek (Entry, F2), ask (Anywhere, None)]

// ask.rs
/// Lists the panel's folder, asks the form, shows what was answered; Cancel ends the action with nothing shown.
pub(crate) fn ask(target: &Target, cx: &ModuleContext<'_>, out: &mut dyn Outcomes) -> Result<(), ModuleError>;
```

The form (`form_question(text("demo.ask.title"), None, fields, text("demo.ask.confirm"))`):

| Field      | Label key                | Kind                                                                                         |
| ---------- | ------------------------ | -------------------------------------------------------------------------------------------- |
| `name`     | `demo.ask.name.label`    | `Text { value: "", placeholder: None, select: All, rule: NewName { taken } }`, `taken` the listed names |
| `kind`     | `demo.ask.kind.label`    | `Choice { options: [folder (`demo.ask.kind.folder`), file (`demo.ask.kind.file`)], selected: "folder" }` |
| `password` | `demo.ask.password.label`| `Secret`                                                                                     |
| `open`     | `demo.ask.open.label`    | `Check { on: false }`                                                                        |

- The listing is `cx.folders.list(&target.folder.path, cx.cancel, …)`, its failure passed through as `peek` does
  (`SourceError::Cancelled` → `ModuleError::Cancelled`, else `ModuleError::Source`). A `QuestionError` is an internal
  failure (`ERROR_INTERNAL`): the form is the module's constant.
- `cx.ask(question)?`: `Cancelled` ends the action with nothing shown. Then one view, `title` `demo.ask.title`,
  `body` `ViewBody::List` of four items: `demo.ask.result.name` with `name`, `demo.ask.result.kind.folder` or
  `.file`, `demo.ask.result.password.given` when the secret is not empty else `.none`, `demo.ask.result.open.on` or
  `.off`. Neither the password's value nor its length is in any text.

Keys (`modules/demo/locales/en.json`): `demo.action.ask.name` ("Ask"), `demo.action.ask.description` ("Asks for a
name, a kind, a password and a choice, and shows the answers."), `demo.ask.title` ("Make something"),
`demo.ask.confirm` ("Show"), `demo.ask.name.label` ("Name"), `demo.ask.kind.label` ("Kind"), `demo.ask.kind.folder`
("Folder"), `demo.ask.kind.file` ("File"), `demo.ask.password.label` ("Password"), `demo.ask.open.label` ("Open it
after"), `demo.ask.result.name` ("Name: {name}"), `demo.ask.result.kind.folder` ("Kind: folder"),
`demo.ask.result.kind.file` ("Kind: file"), `demo.ask.result.password.given` ("A password was given"),
`demo.ask.result.password.none` ("No password"), `demo.ask.result.open.on` ("Open it after: yes"),
`demo.ask.result.open.off` ("Open it after: no").

## Tests

`modules/demo/src/ask.rs`, through `ModuleHarness` over `FakeFolderSource` (`home` holding `Photos/`, `notes.txt`).
A negative case checks the values on the recorded question: a first run without a reply records it
(`run.questions[0]`, the run `Cancelled`), and `question.check(AnswerKey::Confirm, false, values)` is the core's
verdict. A positive case runs `answering(vec![ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false,
values }])`, which `ScriptedQuestions` checks as the engine does. The canary secret is `"canary-1f3e"`.

- Negative: `an_empty_name_is_refused_by_the_core` (`check` with `name = ""` is `AnswerError::Fields` with
  `core.field.problem.empty` under `name`), `a_taken_name_is_refused_case_ignored` (`photos` against `Photos`:
  `core.field.problem.taken`), `cancel_shows_nothing` (no reply: `Err(ModuleError::Cancelled)`, no outcome),
  `the_result_never_holds_the_password` (the canary is in no outcome's `Debug`, nor in `run.report()`, nor in the
  recorded question's `Debug`), `an_unreadable_folder_asks_nothing` (`listing_fails(SourceError::Gone)`: the source
  failure, no question).
- Positive: `the_form_has_four_fields` (the view's fields `name:text`, `kind:choice`, `password:secret`,
  `open:check`, the answers Confirm then Cancel, Confirm the default), `a_taken_name_comes_from_the_listing`
  (`Docs` is free, `notes.txt` is taken), `a_valid_answer_shows_the_values` (`albums`, `file`, the canary, `true` →
  the four lines `name(name=albums)`, `kind.file`, `password.given`, `open.on`), `an_empty_password_says_none`.

`app/tauri/src/commands.rs`: positive `answer_question_reaches_the_engine` (`run_action` of `demo.ask` on the
left panel, the `question-asked` event awaited, `answer_question` with its id, `Confirm` and the four values: `Ok`,
then `question-closed` and a `module-shows` with the four result lines).

`modules/demo/src/lib.rs`: positive `the_module_keeps_its_contract` (kept: both actions),
`the_ask_is_declared_anywhere_without_a_key`, `every_shown_text_is_its_own` (the ask's result too, by
`check_outcome_texts`).

## Checks

- `cargo nextest run -p commander-module-demo -p commander-app`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, then `npm run test:e2e:core`; the diff of the two `.json` goldens is only
  the new action
- `npx playwright test e2e/sandboxes.spec.ts` (in `app/ui`): the cases still play with the new action in the bar
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run check:crate-deps`
  (the demo depends on `commander-core` alone)

## Docs

- `docs/architecture/modules.md`, "The contract in short": a module may **ask** a form with `cx.ask(form_question(…))`
  — its own texts, the core's Cancel, the fields checked by the core before the module sees the values, a secret
  read only by `expose` and never shown; the template's `run` notes that a module asks only a form.

## Commit

`feat(modules): the demo asks a form of four fields`
