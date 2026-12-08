# 005/01/04 — The questions added and several keys per action

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** core, engine, modules, testing,
e2e, app, ui

Every question the executor of plan 03 asks exists before it: the name question of a new folder, a new file, a rename
and a copy under a new name; the transfer dialog's three fields (the destination, "Only files matching", "Verify"),
worded by the core; the no-Trash question, whose only destructive answer is the permanent delete and whose default is
Cancel; the answered destination parsed without IO; the pattern rule of a text field. The transfer question shows the
names the destination refuses and its notes (the conflicts, the space), which both kits draw. A protected answer given
"for all" holds only for its own reason. An action declares several default keys, so the Trash can sit on F8 and the
forward Delete key. Two IPC contracts change here (`QuestionBody::Transfer`, `ActionView`), each through the whole
stack; the invented e2e label `e2e.destination.label` is replaced by the core's fields.

The design: [`../00-design.md`](../00-design.md), "Implementation" ("The questions this plan adds", the
`default_keys` line of "The module `file-operations`", "Dictionary keys", the questions' and `destination.rs` tests,
"The app and the UI" for `question-copy|move`), "What plan 006 hands this plan" (the destination's label); agent's
calls 9, 10, 15, 17 and 18; [this plan's](./readme.md) calls 12 and 13; review focus 3 (a locked item answered Replace,
then a read-only one) and 6 (a new folder named `.` or `a/b`).

## Consumes

01/01: `NamePattern`, `PatternProblem`, `Destination`. 01/03: the bindings and the UI fixtures as they stand. Plan
006: `Question`, `QuestionParts`, `Question::built`, `first_names`, `FIRST_NAMES`, `Field`, `FieldKind`, `Selection`,
`TextRule`, `NameSet`, `check_new_name`, `RunPolicies`, `Why`, `protected_question`, `delete_question`,
`transfer_question`. Plan 002: `ActionDescriptor`, `ActionView`, `Registry`.

## Files

- `crates/core/src/name_question.rs` (new) — `name_question`, `NamePurpose`.
- `crates/core/src/question.rs` (+ `question/tests.rs`) — `QuestionBody::Transfer` grown, `RefusedView`,
  `TransferFacts`, `transfer_question` with its facts, `transfer_fields`, `no_trash_question`, `conflicts_note`,
  `space_note`.
- `crates/core/src/destination.rs` — `destination_answer`, `DestinationAnswer`, `DestinationProblem`.
- `crates/core/src/form.rs` — `TextRule::Pattern` and its refusal.
- `crates/core/src/run_policies.rs` (+ `run_policies/tests.rs`) — the protected decisions per `Why`.
- `crates/core/src/module.rs`, `crates/core/src/module_texts.rs` — `ActionDescriptor.default_keys`.
- `crates/core/src/command.rs` — `ActionView.keys`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json`, `crates/core/src/lib.rs` — the keys and the exports.
- `crates/engine/src/registry.rs` — one binding per default key; a key bound twice refused; `ActionView.keys`.
- `crates/engine/src/settings.rs`, `crates/engine/tests/questions.rs` — compile (`default_keys: Vec::new()`, the
  facts argument).
- `modules/demo/src/lib.rs` — `default_keys: vec![F2]` and `Vec::new()`.
- `crates/testing/src/harness.rs`, `crates/testing/src/scripted_questions.rs` — compile with the new shapes.
- `fixtures/sandboxes/golden/demo.json`, `fixtures/sandboxes/golden/panels.json` — rewritten (`"key"` → `"keys"`).
- `app/tauri/tests/bindings.rs` — lists `RefusedView`; `app/ui/src/ipc/bindings.generated.ts` regenerated.
- `app/ui/src/logic/models.ts`, `app/ui/src/logic/use-action-bar.ts` (+ test), `app/ui/src/logic/question-model.ts`
  (+ test) — the action's first key; the transfer body's `refused`, `moreRefused`, `notes` resolved.
- `app/ui/src/themes/modern/question-body.tsx`, `app/ui/src/themes/modern/dialogs.css`,
  `app/ui/src/themes/modern/question.test.tsx`, `app/ui/src/test/plain-kit/index.tsx` — the refused reasons and the
  notes drawn.
- `app/ui/src/test/questions.ts`, `app/ui/src/test/question-models.ts`, `app/ui/src/test/fixtures.ts`,
  `app/ui/src/app/kit-swap.test.tsx`, `app/ui/e2e/fixtures/questions.ts`, `app/ui/e2e/fixtures/demo.ts` — the grown
  body, the three fields with the core's keys, `keys` on every action; `DESTINATION` and `askingDictionary`'s extra
  word removed; `src/test/questions.ts` gains the builder `copyRefusedQuestion` (a copy question with two refused
  names and both notes, as the core's builder makes it), which the kits' tests draw (plan 04 adds the no-Trash and
  name questions' builders).
- `app/ui/e2e/screenshots/` — `question-copy` and `question-move` rewritten (both browsers).

## Produces

```rust
// commander-core, name_question.rs — as the design spells them
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum NamePurpose { NewFolder, NewFile, Rename, CopyAs }
pub fn name_question(purpose: NamePurpose, value: &str, kind: EntryKind, taken: NameSet) -> Question;

// question.rs
QuestionBody::Transfer { transfer, count, size, names, more,
                         refused: Vec<RefusedView>, more_refused: Option<Text>, notes: Vec<Text> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct RefusedView { pub name: String, pub reason: Text }
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TransferFacts { pub refused: Vec<RefusedView>, pub notes: Vec<Text> }
pub fn transfer_question(transfer: Transfer, count: u64, size: Option<ByteSize>, names: Vec<String>,
                         fields: Vec<Field>, facts: TransferFacts) -> Result<Question, QuestionError>;
pub fn transfer_fields(destination: &str) -> Vec<Field>;
pub fn no_trash_question(count: u64, size: Option<ByteSize>, names: Vec<String>, detail: &str) -> Question;
/// `core.question.transfer.conflicts`, `count`.
pub fn conflicts_note(count: u64) -> Text;
/// `core.question.transfer.space`, `needed` and `free` as sizes.
pub fn space_note(needed: ByteSize, free: ByteSize) -> Text;

// destination.rs — pure
pub fn destination_answer(value: &str, shown: &str, source_folder: &Path)
    -> Result<DestinationAnswer, DestinationProblem>;
#[derive(Clone, Debug, PartialEq, Eq)] pub enum DestinationAnswer { Proposed, Path(PathBuf) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum DestinationProblem { Empty, NotAFolder, Missing }
impl DestinationProblem { pub fn text(self) -> Text; }   // core.field.problem.destination.<kebab>

// form.rs
pub enum TextRule { Any, Required, NewName { taken: NameSet }, Pattern }

// module.rs, command.rs
pub struct ActionDescriptor { pub id: ActionId, pub applies: Applies, pub default_keys: Vec<KeyChord> }
pub struct ActionView { pub id, pub applies, pub keys: Vec<KeyChord>, pub name, pub description }
```

- **`name_question`**: body `Form`; title `core.question.name.<new-folder|new-file|rename|copy-as>.title`; one text
  field `name` (label `core.field.name.label`, value `value`, `Selection::All` for a new item, `Selection::Stem(kind)`
  for a rename or a copy, `TextRule::NewName { taken }`); answers Confirm (`core.answer.create.label|key` for a new
  item, `core.answer.rename.label|key` for a rename, `core.answer.copy.label|key` for a copy, tone `Normal`) and
  Cancel; default Confirm; `confirmation()` is `None`, so no setting skips it.
- **`transfer_fields`**: `destination` (text, label `core.field.destination.label`, value `destination`,
  `Selection::End`, `TextRule::Required`), `only` (text, label `core.field.only.label`, hint `core.field.only.hint`,
  value `*`, `Selection::All`, `TextRule::Pattern`), `verify` (check box, label `core.field.verify.label`, off).
- **`transfer_question`**: the facts' `refused` cut to `FIRST_NAMES`, the rest said by `more_refused`
  (`core.question.transfer.more-refused`, `count`); `notes` as given.
- **`no_trash_question`**: body `Delete { mode: Permanent, .. }` (the names cut as for a delete), title
  `core.question.no-trash.title` (`count`), message `core.question.no-trash.message` (`detail` as `TextArg::Text`),
  danger `core.question.no-trash.danger`, answers the permanent delete's Confirm (`core.answer.delete.label|key`, tone
  `Danger`) and Cancel, default Cancel; `confirmation()` is `PermanentDelete` (always asked).
- **`destination_answer`**: `value` trimmed; equal to `shown` → `Proposed` (the exact proposal kept, call 17); empty →
  `Empty`; absolute → `Path(value)`; relative → `Path(source_folder.join(value))`, `..` kept as typed for the reach.
  `NotAFolder` and `Missing` are found on disk by the executor (plan 03) and said under the field with
  `with_problems`.
- **`TextRule::Pattern`**: refused when `NamePattern::parse` refuses, with `PatternProblem::text`.
- **`RunPolicies::protected`**: a decision given "for all" is stored for its `Why` only (`locked`, `read_only`); a
  stored decision of the other reason never answers.
- **The registry**: `keymap()` adds one `RunAction` binding per default key, in order; `register` refuses with
  `KeyTaken` a key taken by the default keymap, an earlier module or an earlier key of the same module (the same action
  included). `ActionView.keys` is the action's `default_keys`. The UI's `ActionModel.key` is the first key's label or
  `null`.
- **The kits**: under the names, the refused reasons as a list (`mk-question-refused`, spacing and colour from the
  tokens) with `more_refused` after them, then each note as a line; nothing when both are empty.
- **Dictionary** (`en.json`, the catalog): `core.field.destination.label` "To", `core.field.only.label` "Only files
  matching", `core.field.only.hint` "Masks such as *.txt; separate them with “;”, exclude with “|”.",
  `core.field.verify.label` "Verify each file after copying", `core.field.name.label` "Name";
  `core.field.problem.destination.empty` "Type where to copy.", `.not-a-folder` "This is not a folder.", `.missing`
  "There is no such folder."; `core.question.name.new-folder.title` "New folder", `.new-file.title` "New file",
  `.rename.title` "Rename", `.copy-as.title` "Copy under a new name"; `core.answer.create.label` "Create",
  `core.answer.create.key` "C", `core.answer.rename.label` "Rename", `core.answer.rename.key` "R";
  `core.question.no-trash.title` "The Trash cannot take {count} items" (plural), `core.question.no-trash.message`
  "{detail}", `core.question.no-trash.danger` "Deleting them permanently cannot be undone.";
  `core.question.transfer.conflicts` "{count} items already exist there; you will be asked about each" (plural),
  `core.question.transfer.space` "{needed} needed, {free} free", `core.question.transfer.more-refused` "and {count}
  more that cannot be written there".

## Tests

- core `question/tests.rs`, negative: `the_name_question_is_never_skipped` (`confirmation()` `None` for the four
  purposes), `the_no_trash_question_defaults_to_cancel` (default Cancel, `confirmation()` `PermanentDelete`, the Confirm
  answer `Danger`), `every_new_builder_defaults_to_an_answer_that_destroys_nothing` (the name question's default creates
  or renames, the no-Trash question's is Cancel, the transfer question's copies), `a_bad_pattern_is_refused_under_only`
  (`"*|a|b"` answered in `only` → `AnswerError::Fields` naming `only` with `core.field.problem.pattern.two-bars`),
  `a_new_folder_named_dot_is_refused` (`.`, `a/b` and a taken name under `name`); positive:
  `transfer_fields_are_worded_by_the_core` (three ids, the three labels, `*`, off), `refused_names_stop_at_ten` (12
  refused → 10 and "and 2 more"), `a_rename_selects_the_stem` (`notes.txt` → 0..5), `the_notes_are_given_in_order`,
  `every_builder_makes_a_valid_question` (grown with the three new builders).
- core `destination.rs`, negative: `an_empty_destination_is_refused`,
  `a_relative_path_climbing_out_is_kept_as_typed_for_the_reach` (`../x` → `source/../x`); positive:
  `an_unchanged_value_is_the_proposed_destination` (surrounding blanks ignored),
  `a_relative_path_joins_the_source_folder`, `an_absolute_path_is_taken_as_typed`.
- core `run_policies/tests.rs`, negative: `a_protected_for_all_is_kept_per_why` (Replace "for all" on a locked item;
  the next read-only item is asked, the next locked one is not); positive:
  `a_read_only_for_all_answers_later_read_only_items`.
- core `module.rs`, positive: `an_action_may_declare_several_keys`.
- engine `registry.rs`, negative: `a_key_bound_twice_by_one_action_is_refused`,
  `a_second_key_taken_by_the_keymap_is_refused`; positive: `every_default_key_is_a_binding`,
  `the_action_view_lists_its_keys`.
- UI `logic/use-action-bar.test.tsx`, negative cases: `shows no key for an action without keys`; positive cases:
  `shows the first of several keys`. `logic/question-model.test.ts`, negative cases: `a transfer without refusals has
  none`; positive cases: `resolves the refused reasons, the rest and the notes`. `themes/modern/question.test.tsx`,
  negative cases: `draws no refused list when nothing is refused`; positive cases: `draws the refused reasons and the
  notes`; `app/kit-swap.test.tsx` covers the plain kit's list.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-testing -p commander-module-demo`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read (only `key` → `keys`), then `cargo nextest run -p
  commander-e2e`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/logic src/themes src/test src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`
- `npx playwright test --update-snapshots=all` (in `app/ui`), `question-copy` and `question-move` looked at in both
  browsers, then `npm run test:e2e:ui`

## Docs

`docs/architecture/modules.md`: `default_keys` (several keys per action, each refused when taken).
`docs/architecture/README.md`, "Modules and operations": the executor asks every question, the name question included
(call 9, which overrides plan 006's call 15: the design records it, 006's files are not edited). The design already
has `destination_answer` without a `single` parameter (it has no role in a pure parse: the executor decides on disk)
and names `conflicts_note` and `space_note`.

## Commit

`feat(core): the name, transfer and no-Trash questions, and several keys per action`
