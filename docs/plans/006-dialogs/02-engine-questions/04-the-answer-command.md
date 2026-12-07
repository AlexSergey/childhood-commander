# 006/02/04 — The answer command and the argument names

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** app, ui, docs

The eighteenth command, `answer_question`, one line into `Engine::answer_question`: in the handler, the manifest, the
capability and the UI's `COMMANDS`, and `answerQuestion` in the UI's typed IPC module with its first two-word
argument, `forAll`. The deferred test ties every command's arguments to the UI: it reads each command's parameters in
`commands.rs` and each `call` of `ipc/index.ts`, and fails on any name the two sides do not share. `FieldAnswer` and
`FieldValue` join the bindings. Nothing draws the question yet (plan 03 calls `answerQuestion`). The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The app", "The argument names", the UI's `ipc/index.ts`, the
app's tests); agent's calls 17 and 19 of the design; agent's calls 10–12 of [the plan](./readme.md); review focus 2 of
[the global plan](../readme.md).

## Consumes

02/01: `Engine::answer_question`, `CommandError::UnknownQuestion`, `Refusal.fields`. Plan 01: `QuestionId`,
`AnswerKey`, `FieldAnswer`, `FieldValue`, `FieldId`, `Secret`. Plan 002/003: `app/tauri/src/commands.rs` (the
command shape, `Refusal` at the edge, the tests' `setup`), `app/tauri/src/lib.rs` (`generate_handler!`),
`app/tauri/build.rs` (`COMMANDS`), `app/tauri/capabilities/default.json`, `app/tauri/tests/config.rs` (`read`,
`quoted`, `handler`, `ui_commands`, `differences`), `app/ui/src/ipc/{index,commands}.ts`, `mock.ts`
(`CoreAnswers`), `ipc/index.test.ts`.

## Files

- `app/tauri/src/commands.rs` — `answer_question`; the tests below.
- `app/tauri/src/lib.rs` — `commands::answer_question` in `generate_handler!`.
- `app/tauri/build.rs` — `"answer_question"` in `COMMANDS`.
- `app/tauri/capabilities/default.json` — `"allow-answer-question"`.
- `app/tauri/tests/config.rs` — `command_parameters`, `ui_arguments`, the two parsers they share with the negative
  twin, the tests below; the count 18.
- `app/tauri/tests/bindings.rs` — lists `FieldValue` and `FieldAnswer` after `FieldProblem`;
  `app/ui/src/ipc/bindings.generated.ts` regenerated.
- `app/ui/src/ipc/commands.ts` — `answerQuestion: 'answer_question'`.
- `app/ui/src/ipc/index.ts` — `answerQuestion`.
- `app/ui/src/ipc/index.test.ts` — the calls test gains `answerQuestion`.
- `docs/architecture/README.md`, `docs/deferred/ipc-argument-names-test.md` (removed), `docs/deferred/README.md` (its
  row removed) — below.

## Produces

```rust
// commands.rs — as the design spells it
#[tauri::command(async)]
pub(crate) fn answer_question(engine: State<'_, Engine>, id: QuestionId, answer: AnswerKey, for_all: bool,
                              values: Vec<FieldAnswer>) -> Result<(), Refusal> {
    engine.answer_question(id, answer, for_all, values).map_err(|error| error.refusal())
}

// tests/config.rs
/// Each `pub(crate) fn` of `src/commands.rs` (its signature joined over lines until its parentheses close) with its
/// parameters but those whose type starts with `State<`, each turned into camelCase; split at the commas outside
/// `<…>`.
pub(crate) fn command_parameters() -> BTreeMap<String, BTreeSet<String>>;
/// Each `call('<key>'` of `app/ui/src/ipc/index.ts` with the keys of its `{ … }` (a `key: value` gives `key`, a
/// shorthand `forAll` gives `forAll`; no object: none), keyed by the command's Rust name through the UI's `COMMANDS`.
pub(crate) fn ui_arguments() -> BTreeMap<String, BTreeSet<String>>;
fn parameters_of(rust: &str) -> BTreeMap<String, BTreeSet<String>>;          // the parser, on any source text
fn arguments_of(ts: &str, commands: &BTreeMap<String, String>) -> BTreeMap<String, BTreeSet<String>>;
/// `<command>: the command takes <name>, the UI does not send it` and `<command>: the UI sends <name>, the command
/// does not take it`, sorted.
fn argument_differences(rust: &BTreeMap<…>, ui: &BTreeMap<…>) -> Vec<String>;
```

```ts
// ipc/index.ts — as the design spells it
export const answerQuestion = (
  id: QuestionId,
  answer: AnswerKey,
  forAll: boolean,
  values: readonly FieldAnswer[],
): Promise<void> => call('answerQuestion', { answer, forAll, id, values });
```

The TypeScript the bindings give: `FieldAnswer = { field: FieldId, value: FieldValue }`, `FieldValue = { kind:
"text", value: string } | { kind: "choice", value: string } | { kind: "secret", value: string } | { kind: "check",
value: boolean }`.

## Tests

- `app/tauri/src/commands.rs`: negative `answering_no_question_is_refused` (`answer_question` with id 7, `Confirm`:
  `Refusal` code `unknown-question`, text `core.error.unknown-question` with `question` 7, `fields` empty); positive
  `the_arguments_the_ui_sends_deserialize` (the JSON `{"id":1,"answer":"keep-both","forAll":true,"values":[{"field":
  "name","value":{"kind":"text","value":"a"}},{"field":"password","value":{"kind":"secret","value":"x"}},{"field":
  "open","value":{"kind":"check","value":true}}]}` read into a struct of the four parameter types, camelCase, as
  Tauri reads them: each value as sent, the secret read back only through `expose`).
- `app/tauri/tests/config.rs`: negative `a_made_up_difference_is_named` (`parameters_of` over `pub(crate) fn
  answer_question(engine: State<'_, Engine>, for_all: bool) -> Result<(), Refusal> {` and `arguments_of` over
  `call('answerQuestion', { for_all })`: the differences name `answer_question`, `forAll` not sent and `for_all` not
  taken), `a_state_parameter_is_never_an_argument`; positive `every_command_takes_the_arguments_the_ui_sends` (no
  difference over the real files; `answer_question` takes `answer`, `forAll`, `id`, `values`; `subscribe` takes
  `channel`; `app_info` takes nothing), and `every_command_is_in_the_handler_the_manifest_the_capability_and_the_ui`
  counts 18.
- `app/ui/src/ipc/index.test.ts`: positive `'sends each command under its Rust name with its arguments'` gains
  `answerQuestion(1, 'keep-both', true, [])` → `answer_question` with `{ answer: 'keep-both', forAll: true, id: 1,
  values: [] }`.

## Checks

- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (nothing drawn changes)
- `npm run pre-push` (the end of the plan)

## Docs

- `docs/architecture/README.md`, "Events and commands": eighteen commands, `answer_question` among them (`id`,
  `answer`, `forAll`, `values`); `app/tauri/tests/config.rs` also fails when a command's parameters (in camelCase) and
  the arguments the UI's `ipc/index.ts` sends differ.
- `docs/deferred/ipc-argument-names-test.md` is removed and its row in `docs/deferred/README.md` with it: done by this
  step.

## Commit

`feat(app): the answer_question command and the test of every command's arguments`
