# 006/01 — The questions in the core

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, operations, testing, ui,
docs

Every question the app will ask, as data of the core, with nothing asked yet: the question with its answers, its
default and its invariants (`Question::new` refuses a destructive default), the delete and transfer questions; the
form with its typed fields, the secret that is never shown, the names a new item may take and the free name for "keep
both"; the conflict, error and protected-item questions with the policies that apply an answer for one item or for
all, and the port an asker waits on (`Questions`), scripted for tests by `ScriptedQuestions`; the resume check that
compares two files' first bytes; the confirmations a setting may skip, the ones it never may, and the settings section
"Confirmations" with its four switches. Nothing crosses the IPC in this plan: the engine queues, shows and answers in
plan 02. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The question", "The form",
"Conflicts, errors and protected items", "The port", "The confirmations", "Dictionary keys", the core's and the
operations' tests); agent's calls 1–4, 7–10, 13, 14, 16 and 18 of the design; review focus 5, 7 and 8 of
[the global plan](../readme.md).

**Depends on:** nothing of this global plan (`main` at `b52e218`). Plan 02 queues, shows and answers what it builds;
plan 03 draws it.

## Steps

| #   | Step                                                                                         | Status      | Consumes    |
| --- | -------------------------------------------------------------------------------------------- | ----------- | ----------- |
| 01  | [The question, its answers and the delete question](./01-the-question.md)                    | ✔️ done     | plan 008    |
| 02  | [The form, the secret and the names](./02-the-form-and-the-secret.md)                        | ✔️ done     | 01/01       |
| 03  | [Conflicts, errors, protected items and the port](./03-conflicts-errors-and-the-port.md)     | ✔️ done     | 01/01–01/02 |
| 04  | [The resume check and the confirmations](./04-resume-check-and-confirmations.md)             | ✔️ done     | 01/01–01/03 |

The steps run in the order of the table: each adds to `question.rs`, `texts.rs`, `en.json` and `lib.rs` of
`commander-core`. Only step 04 touches the UI, and only its fixtures and the settings screenshots (no type of the IPC
changes in this plan: the bindings are regenerated in plan 02).

## Agent's calls (to check)

1. **The fields come with step 02, not 01**: step 01's `QuestionParts` and `QuestionView` have no `fields` and no
   `problems`, and `transfer_question` (which takes the destination as a field) moves to step 02 with
   `Question::check`, `with_problems` and `form_question`; the design's "refuses a field twice", "a choice selecting
   no option" and the `check_*` tests land there too. So no step holds a parameter it cannot fill.
2. **"And 32 more" and the size are the core's texts, never the UI's arithmetic**: `QuestionBody::Delete` and
   `Transfer` gain `more: Option<Text>` (`core.question.more-names`, argument `count` = `count` − the names listed;
   `None` when every name is listed), and the builders set `message` to `core.question.size` (argument `size`) when the
   size is known. The design's body had only `count` and `names`, which would leave the UI to subtract (01/01).
3. **The "for all" check box carries its letter**: `QuestionParts.for_all` and `QuestionView.for_all` are
   `Option<ForAll>`, `ForAll { label: Text, letter: Text }` (`core.question.for-all.label`, `.key`), instead of the
   label alone, so the UI never names a core key to find the letter (01/01, filled by 01/03).
4. **The builders cannot fail and never unwrap**: a builder makes its `QuestionParts` and calls the private
   `Question::built`, which checks the invariants in a debug build only (`debug_assert!`, as `TextKey::derived` does);
   the test `every_builder_makes_a_valid_question` runs the same check on every builder over a table of inputs, so a
   builder that broke an invariant fails there (01/01).
5. **`Question::own_texts`** lists the texts the asker wrote (the title, the message, the danger, every field's label,
   hint, placeholder and option label, the labels of the answers but Cancel's): plan 02's engine checks a module's form
   with it, as `foreign_texts` checks an outcome (01/02).
6. **`Secret::new`** builds a secret from a string for the tests, `ScriptedQuestions` and the runner of plan 04; the
   design gave `Secret` only `Deserialize` (01/02).
7. **`free_name` takes the item's kind**: `free_name(name, kind, taken)`, since `extension_of` needs it (a folder
   `my.photos` becomes `my.photos 2`, never `my 2.photos`) (01/02).
8. **`check_new_name`'s error is `NameProblem { Empty, Slash, DotName, TooLong, Taken }`** with `text(self, name)`;
   `TextRule::Required` refuses an empty or blank text with `core.field.problem.empty` ("This cannot be empty."), so no
   key is added beyond the design's five (01/02).
9. **A field the UI did not send keeps its shown value**; a secret not sent is the empty secret (01/02).
10. **Kinds in a conflict**: two items of one kind other than a folder (two files, two links) offer the base answers;
    `ReplaceIfOlder` and `ReplaceIfSizeDiffers` need both dates or both sizes; `Resume` needs two files. Two folders
    and two items of different kinds offer Keep both, Rename the existing and Skip (plan 005 merges two folders without
    asking). A stored `Compare` decides `Skip(None)`: it is never offered, so never answered. `SkipReason` gains
    `SizeUnknown` (`core.report.skipped.size-unknown`) for a stored "replace if the size differs" meeting an item of
    unknown size, which the design's five reasons did not cover (01/03).
11. **`ConflictPolicy::new(answer)`** makes the stored policy (its field is private) (01/03).
12. **The core's own tests use a local fake of `Questions`** (`commander-testing` depends on the core, so the core
    cannot use `ScriptedQuestions`); every other crate's tests use `ScriptedQuestions` (01/03).
13. **`ScriptedQuestions` checks each scripted answer with `Question::check`**: a refused answer is recorded and the
    next scripted reply is tried on the same question, as the user answering again; a scripted Cancel is
    `Err(Cancelled)`, as the engine's queue answers it; a missing reply is `Cancelled` (01/03).
14. **The protected question's reason is its `message`** (`core.question.protected.why.<why>`), so the UI shows a
    text and never maps `Why` to a key (01/03).
15. **The settings fixture of the UI gains the "Confirmations" section and its four switches** in step 04, which
    is what makes the `settings` screenshots change; the core's settings reach the UI's tests only through that fixture.
16. **The core sends a text field's selection as a range** (the controller's ruling R2): `Selection { End, All,
    Stem(EntryKind) }` stays in the core, and `FieldViewKind::Text` carries `selection: TextRange { start, end }` in
    UTF-16 code units, computed by `Selection::range` with `extension_of`, so the extension's rule never lives in the
    UI too (01/02).

## Conclusions

Built in 4 steps, 5 commits (step 02 with its review's fix), on `feat/006-dialogs` (`84b623b`, `ddc31da`, `2306978`,
`ec5b1d3`, `c057777`).

- **Built**: `QuestionId`, `AnswerKey`, `Answer`, `ForAll`, `Question` (`new` refusing a destructive default,
  `built`, `check`, `with_problems`, `own_texts`, `view`), `QuestionView` and the builders `delete_question`,
  `transfer_question` and `form_question` (`question.rs`, `answer.rs`); the form with its typed fields, `Selection`
  sent as a `TextRange`, `Values`, `Secret`, `TextRule`, `NameSet`, `check_new_name` and `free_name` (`form.rs`,
  `secret.rs`, `names.rs`); the conflict with its offers per pair, `ConflictPolicy`, `SkipReason`, the error and
  protected questions and `RunPolicies` (`conflict.rs`, `run_policies.rs`); the port `Questions` with `Unanswered`
  and `ScriptedQuestions` in `commander-testing`; `is_prefix_of` in `commander-operations` (it only reads, 1 MiB
  blocks, the cancel checked before each); `Confirmation`, `ALWAYS_ASKED` and the section "Confirmations" with its four
  switches (the `settings` screenshots rewritten).
- **Decided**: the agent's calls above stand as written. The reviews added one rule in one place: the last-dot split
  of a name lives in `split_extension` (`entry.rs`), which `extension_of`, `Selection::range` and `free_name` use, and
  `FieldId` is checked kebab-case when it is read (`try_from = "String"`), as `ActionId` is. `Question::new` refuses
  "for all" outside a conflict and a protected item (an error has Skip all instead).
- **Parked** (review minors, none a breach): `trash.rs` of `commander-operations` still splits a stem itself rather
  than through `split_extension`; `is_prefix_of` allocates its whole buffer for a short length; a damaged settings
  descriptor dropped silently by an `.ok()` in the core's settings closure; a builder's input pushed three times in the
  builders' table and no test refusing "for all" on an error; a few doc comments over 120 columns and a negative
  reading test in a positive block; a tautological key assert and a needless clone in `Question::view`.
- **Left for later**: plan 005 calls the builders, the policies, the names and `is_prefix_of` on real files (its
  design's "What plan 006 hands this plan").
