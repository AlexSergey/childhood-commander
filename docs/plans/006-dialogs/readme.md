# 006 — Dialogs: confirmations and conflicts

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, operations,
modules, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-07 — additions from the feature catalogue; the plans, built, and their conclusions.

## Goal

One dialog system where the core asks a typed question and every theme draws it: confirming a delete, a copy or a move,
an existing item at the destination, a new folder's name, an error. The design: [`00-design.md`](./00-design.md).

## Plans

| #   | Plan                                                                      | Status         | Steps | Depends on | What                                                                     |
| --- | ------------------------------------------------------------------------- | -------------- | ----- | ---------- | ------------------------------------------------------------------------ |
| 01  | [The questions in the core](./01-questions-in-core/readme.md)             | ✔️ done        | 4     | —          | the question, the form and the secret, the policies, the resume check    |
| 02  | [The engine asks](./02-engine-questions/readme.md)                        | ✔️ done        | 4     | 01         | the queue, the port wired, the confirmations, `answer_question`          |
| 03  | [The dialogs in the UI](./03-dialogs-in-ui/readme.md)                     | ✔️ done        | 4     | 01, 02     | the model and the keys, every kit's dialog, the old confirm removed      |
| 04  | [The demo's form, the answered cases and the docs](./04-cases-and-docs/readme.md) | ✔️ done        | 3     | 01–03      | `demo.ask`, the `answer` step and its goldens, the docs, the user's look |

15 steps, one commit each (with the review fixes, 22 commits and this record), in the order of the table; each step
names what it consumes. Every doc is written by the step whose change makes it true; 04/03 checks and completes.

## Global constraints

Every step's requirements include these:

- Nothing is executed and nothing is removed: `NoOperations` stays behind `GuardedOperations` in every composition,
  the `clippy.toml` ban stays whole, and the only new code that touches a file, `is_prefix_of`, reads. The single
  deletion point is plan 005's.
- The default answer is never destructive, enforced by `Question::new` (a default that writes over an item, or the
  permanent delete's confirm, is refused) and tested for every builder; Escape is always Cancel.
- The UI decides nothing: which answers, their order, the default, the letters, the labels, the danger and every
  refusal under a field come from the core; the UI keeps only the typed values and whether an answer is in flight.
  Components never call `invoke`; every text on screen is the core's `Text` or a `ui.*` key.
- A secret is never logged, journaled, serialized into an event, a view, a refusal, a golden file or a panic message:
  `Secret` has no `Serialize` and no `Display`, and its `Debug` hides it; the tests that prove it use a canary value.
- No thread waits forever: every asker wakes on an answer, Cancel, its run's cancel, its zone gone or shutdown, and
  `shutdown` still ends within its limit with a question shown.
- A step that changes a contract of the IPC (`Event`, `Snapshot`, `Refusal`, `SettingsView`, `ViewBody`, a command)
  does the whole change in its commit: the core, the engine, the regenerated bindings
  (`UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`), the UI's `ipc/`, `state/`, `logic/`, both
  kits and the e2e fixtures, so every commit builds and its tests pass.
- Tests are deterministic: no `thread::sleep`, no wall clock (a wait is a channel with a timeout; the clock is
  `FakeClock`), no real home; every file a test reads is in a temporary fixture tree.
- A golden file is rewritten only by its variable (`UPDATE_GOLDEN=1 npm run test:e2e:core`) and its diff read before
  the commit; a screenshot only by `npx playwright test --update-snapshots=all` in `app/ui`, every new image looked at.
- No `unsafe`, no new crate, no new dependency; typed errors with `thiserror`; no `unwrap`, `expect`, `panic!` or
  printing outside tests. A step that finds it needs a dependency stops and asks.
- The reference project is studied for its ideas only and never named in the repository.
- Coverage stays at 90 % or more (Rust lines; UI lines, branches, functions, statements); every commit passes the
  hooks; `npm run pre-push` passes at the end of each plan. Commit messages are Conventional Commits (the existing
  scopes) with no AI attribution.

## Review focus

The cases no step's own feature asks for and a person meets first. Each gets its test in the step that builds it.

1. **Two questions at once**: a module's form asked while an operation's conflict is shown waits, is shown next,
   and each answer reaches its own asker; an answer to the waiting one is `unknown-question`.
2. **An answer that comes too late or twice**: a double Enter, a click after Escape, an answer after
   `cancel_operation` — the second is refused `unknown-question` and nothing is done twice.
3. **The run ends under its question**: the operation cancelled from its progress, its zone unplugged, the app quit —
   the dialog closes, the run ends `Cancelled` (or `Failed` for the zone) with its done part, no thread is left
   waiting.
4. **Enter and letters in the wrong place**: Enter on a permanent delete cancels; a letter typed into a name field
   types; ⌘ or Option with a letter answers nothing; a key while the dialog is shown never moves a panel.
5. **A secret under pressure**: typed, the answer refused for another field, typed again — it never shows in an
   event, a refusal, the golden report, a `Debug` print or the dry run's log.
6. **Settings that try to skip a question**: the Trash's switch off skips only the Trash; a settings file holding
   `core.confirm.permanent-delete = false` or a damaged `core.confirm.trash` changes nothing that is always asked; a
   read-only settings file disables the switches and still lists the always-asked rows.
7. **Names at the edge**: empty, blank, `.`, `..`, `a/b`, 256 bytes, `Photos` against `photos`, a name equal to the
   folder's own name, `photo 9999.jpg` for "keep both".
8. **A rule "for all" that does not fit**: "replace if older" meeting a newer item, Resume meeting a file that is
   not a prefix, Replace meeting a folder — each item is skipped with its reason, never written, never asked again.

## Acceptance

- Every dialog is usable from the keyboard alone; the default answer is never destructive.
- The sandbox cases answer the questions in their steps.
- Screenshots of every dialog in every state.
- Every conflict answer works for one item and for all; resume is offered only on a checked prefix.
- A locked or read-only item is never written without its own answer.
- The "Confirmations" section lists every question; the permanent delete's, the conflict's and the locked item's
  cannot be turned off.
- A `Form` with text, choice, secret and check box fields is validated by the core field by field; a secret never
  appears in a log or a view.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Built on 2026-12-07 in 15 steps (22 commits, with the review fixes, and this record) on `feat/006-dialogs`, each step
implemented and reviewed by subagents. Done on 2026-12-09, after the user's look (below).

### Built

- **The questions in the core** (plan [01](./01-questions-in-core/readme.md)): the question with its answers, its
  letters and its default, never destructive (`Question::new`); the delete, transfer, conflict, error, protected and
  form questions; the form's typed fields checked field by field, the `Secret` that is never shown, the names a new
  item may take and the free name for "keep both"; `RunPolicies` applying an answer for one item or for all;
  the port `Questions` and `ScriptedQuestions`; `is_prefix_of` for Resume; the confirmations a setting may skip and
  the three it never may.
- **The engine asks** (plan [02](./02-engine-questions/readme.md)): one queue per window, the port handed to a
  module's action (`cx.ask`) and an operation's run, `QuestionAsked`, `QuestionClosed`, `Snapshot.question`,
  `Refusal.fields`, the eighteenth command `answer_question`, every asker woken (answer, Cancel, `cancel_operation`,
  a gone zone, shutdown), a confirmation skipped by its setting in the engine, the always-asked rows of the settings,
  and the test of every command's argument names.
- **The dialogs in the UI** (plan [03](./03-dialogs-in-ui/readme.md)): the question's model, its keys and the focus
  trap, every body and field in the modern kit and the plain test kit, inside each kit's one `Dialog`; the old
  confirm removed from the whole stack; 18 `question-*` screenshots per browser and the keyboard's e2e.
- **The demo's form and the answered cases** (plan [04](./04-cases-and-docs/readme.md)): `demo.ask`, the case file's
  `answer` step played by the runner and by the UI's sandbox spec, secrets masked in every golden, and the docs.
- **At the end**: 1035 Rust tests (34 in `commander-e2e`), line coverage 97.1 %; 609 UI unit tests, 99.2 % lines,
  94.6 % branches; 238 Playwright tests (119 in each of WebKit and Chromium); 85 tests of the scripts.
  `npm run pre-push` and `npm run test:e2e` pass.

### Acceptance

- **Every dialog is usable from the keyboard alone; the default answer is never destructive**:
  `app/ui/e2e/questions.spec.ts` (Enter, Escape, Tab kept inside, each letter, "for all", a refused field; Enter on a
  permanent delete cancels, a letter in a field types, ⌘ with a letter answers nothing, a second Enter sends nothing,
  no panel key reaches the core); `logic/question-keys.test.ts`; `refuses_a_destructive_default`,
  `refuses_the_permanent_delete_as_default` and `every_builder_makes_a_valid_question`
  (`crates/core/src/question/tests.rs`).
- **The sandbox cases answer the questions in their steps**: the five `demo.ask` cases of
  `fixtures/sandboxes/demo.toml` (an empty name, `Photos`, `a/b`, Cancel, then the valid form), run by
  `the_demo_cases_hold` (`crates/e2e/tests/sandboxes.rs`) against their goldens and played by the keyboard in
  `app/ui/e2e/sandboxes.spec.ts`.
- **Screenshots of every dialog in every state**: `app/ui/e2e/screenshots/screens.spec.ts/modern/question-*` (the
  Trash, many names, the permanent delete, copy, move, the conflict with every answer, "for all" on, a date unknown,
  kinds that differ, the error and Skip all, locked and read-only, the form and its refusal, in flight, increased
  contrast), in WebKit and Chromium; `settings-confirmations-*` for the section.
- **Every conflict answer works for one item and for all; resume is offered only on a checked prefix**:
  `crates/core/src/conflict/tests.rs` (the offers per pair, `a_checked_prefix_offers_resume`,
  `resume_is_not_offered_unchecked`, `resume_is_not_offered_when_not_a_prefix`) and
  `crates/core/src/run_policies/tests.rs` (`a_policy_for_all_decides_without_asking`,
  `a_stored_rule_that_does_not_fit_skips_with_its_reason`); `an_answer_for_all_reaches_the_run`
  (`crates/engine/tests/questions.rs`); `is_prefix_of`'s tests (`crates/operations/src/prefix.rs`). On real files
  this is plan 005's (design call 20).
- **A locked or read-only item is never written without its own answer**:
  `the_protected_question_never_defaults_to_replace`, `a_conflict_policy_never_decides_a_protected_item` and
  `not_owner_is_skipped_without_asking` (`crates/core/src/run_policies/tests.rs`); on real files, plan 005's sandbox
  cases.
- **The "Confirmations" section lists every question; the permanent delete's, the conflict's and the locked item's
  cannot be turned off**: `the_always_asked_have_no_setting` and `no_setting_names_an_always_asked_question`
  (`crates/core/src/confirmations.rs`); `the_always_asked_questions_are_shown_with_every_setting_off` and
  `a_damaged_trash_setting_still_asks` (`crates/engine/tests/questions.rs`); "the Confirmations section lists the
  always-asked questions" (`app/ui/e2e/settings.spec.ts`).
- **A `Form` with text, choice, secret and check box fields is validated by the core field by field; a secret never
  appears in a log or a view**: `check_lists_every_refused_field_in_order` and the form's tests (core);
  `no_event_carries_a_secret` (engine); `a_secret_that_reaches_a_golden_fails_the_case` and
  `a_secret_is_never_written_in_an_answer_line` (`crates/e2e/tests/sandboxes.rs`);
  `the_result_does_not_show_the_passwords_length` (`modules/demo/src/ask.rs`); the UI's "a closed or replaced
  question keeps no typed secret" (`logic/use-question.test.tsx`).
- **`npm run pre-push` passes; the docs describe what was built**: `npm run pre-push` and `npm run test:e2e` passed on
  2026-12-07 at the last commit before this record; the docs were written by each step that made them true and checked
  by step [04/03](./04-cases-and-docs/03-docs-and-conclusions.md).

### The user's look

Done on 2026-12-09: the user ran `npm run dev:sandbox -- demo`, `demo.ask` from the action bar and
`sandbox/demo/EXPECTED.md`, and Settings → Confirmations: "works perfectly" (the user, 2026-12-09). While checking
plan 005's cases the user asked two changes to these dialogs, made on `main`: an operation that did nothing and has
a reason ends in a dialog with OK instead of the strip; a locked or read-only item asks "Replace it anyway?" with
"Yes, replace" and "No" (docs/plans/005-first-operations, docs/plans/006-dialogs/00-design.md).

### Decided

- The design's decisions stand ([`00-design.md`](./00-design.md), "Decisions"); the pre-flight rulings were folded
  into the step files before the first step; the agent's calls of the design and of each plan were taken as written,
  with the changes each plan's conclusions name, and wait for the user's confirm.
- The deviations ruled during the build, each in its plan's conclusions and, where a contract changed, in
  `00-design.md`: `QuestionAsked` boxes its view; `QuestionQueue::answer` returns `Answered` so a run is cancelled
  before its asker wakes; `FieldValue::Secret` is a `string` in TypeScript; an `invalid-fields` refusal stays in the
  dialog, not on the notice line; the focus returns to what had it before the dialog (the panels hold no focusable
  list); the test that a module's form waits behind an operation's question moved to the tests of
  `crates/engine/src/operations.rs`, where the queue's state is visible, so it is deterministic; the WebKit "for all"
  check box, drawn unstyled, and the answer letters, unreadable on the accent and danger buttons, were fixed in step
  03/04 though found in 03/01–03/02; `serde_json` and `serde` became test-only dependencies of the engine and the app
  (workspace crates already locked); `EXPECTED.md` names the case's canary password, a test value for the tester to
  type.
- The final review's fixes: a secret input is set as the element's property only, so no DOM attribute holds what was
  typed; an accepted answer keeps its question in flight until its `QuestionClosed`, so a second Enter in between
  sends nothing (only a refusal makes the dialog usable again); the rule that a module asks only a form in its own
  texts is one core function, `module_may_ask`, which the engine and the module harness both call (the harness
  reports `ContractProblem::AsksForbidden`).
- The deferred test of the command arguments is done (`app/tauri/tests/config.rs`), its file and row removed.

### What plan 005 takes over

Its design's "What plan 006 hands this plan", checked against the code by 04/03: the port in `Operations::run`, the
builders, the policies, the names and `is_prefix_of`, and what stays its own (the flags and permissions read in the
plan step, Replace, Keep both, Rename the existing and Resume applied on disk, the locked flag cleared only after its
answer, every skip in the report, the sandbox cases on real files). New there: the transfer's destination field has no
core text yet, so plan 005 adds its key to `crates/core/locales/en.json` and replaces the UI e2e's invented
`e2e.destination.label` (`app/ui/e2e/fixtures/questions.ts`) with it.

### Left for later

- The `question-*` screenshots are offered to the user as the next mockups; `docs/mockups/0.2.0/confirm*.png` stay
  until the user approves; on 2026-12-09 the user looked at the mockups and kept them as they are for now.
- Open items: the agent's calls of the design and the plans wait for the user's confirm; the review minors parked in
  each plan's conclusions, none a breach. No hack, known issue or deferred item was added; the next due deferred rows
  are plan 005's (exact names for non-UTF-8 entries, the operation's outcome in the UI).
