# 006/01/01 — The question, its answers and the delete question

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, docs

The question as data of the core: its id, the keys an answer may have and which of them write over an item, an
offered answer with its label, letter and tone, what the question is about (`QuestionBody`), the `Question` the engine
will keep with the invariants `Question::new` checks — Cancel always offered, the default offered and never
destructive, "for all" only on a conflict or a protected item — and the `QuestionView` the UI will draw. The first
builder, `delete_question`, asks before a delete to the Trash (default: move to the Trash) and before a permanent
delete (default: Cancel, the danger said in words). `DeleteMode` gains its serde. Nothing asks yet and nothing crosses
the IPC. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The question", "Dictionary keys", the
`question.rs` tests); agent's calls 8 and 18 of the design; agent's calls 1–4 of [the plan](./readme.md); the global
constraint "The default answer is never destructive".

## Consumes

Plan 002/003/008: `session_id!` (`crates/core/src/ids.rs`), `Text`, `TextArg::{Count, Size, Text}`, `TextKey`,
`ByteSize`, `Tone::{Normal, Danger}` (`view.rs`), `DeleteMode` (`operation.rs`), the `catalog!` of
`crates/core/src/texts.rs` and `core_text`, `core_dictionary`, `Dictionary::{get, fill_from}`, `shipped_locales`,
`Locale::english`.

## Files

- `crates/core/src/ids.rs` — `session_id!(QuestionId)`.
- `crates/core/src/answer.rs` (new) — `AnswerKey`, `Answer`, `ForAll`, the crate's answer makers (below).
- `crates/core/src/question.rs` (new) — `QuestionBody`, `Transfer`, `FIRST_NAMES`, `QuestionParts`, `Question`,
  `QuestionError`, `QuestionView`, `delete_question`; `#[cfg(test)] mod tests;`.
- `crates/core/src/question/tests.rs` (new) — the tests below (the layout of `crates/operations/src/guarded/tests.rs`).
- `crates/core/src/operation.rs` — `DeleteMode` derives `Serialize, TS`, `#[serde(rename_all = "kebab-case")]`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the keys below.
- `crates/core/src/lib.rs` — `mod answer; mod question;`, the exports: `QuestionId`, `AnswerKey`, `Answer`, `ForAll`,
  `QuestionBody`, `Transfer`, `FIRST_NAMES`, `QuestionParts`, `Question`, `QuestionError`, `QuestionView`,
  `delete_question`.
- `docs/restrictions/deletion-safety.md` — below.

## Produces

```rust
// ids.rs
session_id!(
    /// A question the engine shows; never reused within a session.
    QuestionId
);

// answer.rs — every derive and serde attribute as the design spells it
pub enum AnswerKey { Confirm, Cancel, Replace, Skip, KeepBoth, RenameExisting, ReplaceIfOlder, ReplaceIfSizeDiffers,
                     Resume, Compare, Retry, SkipAll }            // Serialize + Deserialize, kebab-case
impl AnswerKey {
    /// Replace, ReplaceIfOlder, ReplaceIfSizeDiffers and Resume write over an existing item.
    pub fn writes_over(self) -> bool;
}
pub struct Answer { pub key: AnswerKey, pub label: Text, pub letter: Option<Text>, pub tone: Tone }  // camelCase
/// The "for all" check box: its label and the letter that toggles it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct ForAll { pub label: Text, pub letter: Text }
/// Cancel: `core.answer.cancel.label`, no letter (Escape), `Normal`.
pub(crate) fn cancel_answer() -> Answer;

// question.rs
pub enum QuestionBody {                                           // tag "kind", kebab-case
    Delete { mode: DeleteMode, #[ts(type = "number")] count: u64, size: Option<ByteSize>, names: Vec<String>,
             /// "and {count} more" when names were left out; `None` when every name is listed.
             more: Option<Text> },
    Transfer { transfer: Transfer, #[ts(type = "number")] count: u64, size: Option<ByteSize>, names: Vec<String>,
               more: Option<Text> },
    Conflict { existing: ItemFacts, incoming: ItemFacts, newer: Option<Newer> },   // the variant comes with 01/03
    Error { item: String, reason: Text },
    Protected { item: String, why: Why },                                           // the variant comes with 01/03
    Form,
}
pub const FIRST_NAMES: usize = 10;
pub enum Transfer { Copy, Move, DropCopy, DropMove }              // Serialize + TS, kebab-case

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestionParts { pub body: QuestionBody, pub title: Text, pub message: Option<Text>,
    pub danger: Option<Text>, pub answers: Vec<Answer>, pub default: AnswerKey, pub for_all: Option<ForAll> }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question { parts: QuestionParts }
impl Question {
    /// Checks, in this order: answers not empty (`NoAnswers`), each key once (`AnswerTwice`), Cancel among them
    /// (`NoCancel`), the default offered (`DefaultNotOffered`), the default neither `writes_over()` nor the Confirm of
    /// a `Delete { mode: Permanent }` (`DestructiveDefault`), `for_all` only on `Conflict` or `Protected`
    /// (`ForAllHere`).
    pub fn new(parts: QuestionParts) -> Result<Question, QuestionError>;
    /// A builder's question: the same checks in a debug build only (`debug_assert!`); never fails.
    pub(crate) fn built(parts: QuestionParts) -> Question;
    pub fn body(&self) -> &QuestionBody;
    pub fn answers(&self) -> &[Answer];
    pub fn default(&self) -> AnswerKey;
    pub fn view(&self, id: QuestionId) -> QuestionView;
}
/// The checks of `new`, shared with `built` and the builders' test.
fn invariants(parts: &QuestionParts) -> Result<(), QuestionError>;

pub enum QuestionError { NoAnswers, AnswerTwice { key }, NoCancel, DefaultNotOffered { key },
                         DestructiveDefault { key }, ForAllHere }  // the design's messages; FieldTwice and
                                                                    // BadSelection come with 01/02
pub struct QuestionView { pub id: QuestionId, pub body: QuestionBody, pub title: Text, pub message: Option<Text>,
    pub danger: Option<Text>, pub answers: Vec<Answer>, pub default: AnswerKey, pub for_all: Option<ForAll> }
    // Serialize + TS, camelCase; `fields` and `problems` come with 01/02

/// Before a delete. `names` are cut to the first `FIRST_NAMES`; `more` is `core.question.more-names` with
/// `count` − the names kept when some were cut; `message` is `core.question.size` (argument `size`) when `size` is
/// known. Trash: title `core.question.trash.title` (`count`), answers Confirm (`core.answer.trash.label`, letter
/// `core.answer.trash.key`, `Normal`) and Cancel, default Confirm, no danger. Permanent: title
/// `core.question.delete.title` (`count`), danger `core.question.delete.danger`, answers Confirm
/// (`core.answer.delete.label`, letter `core.answer.delete.key`, `Danger`) and Cancel, default Cancel.
pub fn delete_question(mode: DeleteMode, count: u64, size: Option<ByteSize>, names: Vec<String>) -> Question;
```

`QuestionBody::Conflict` and `Protected` need `ItemFacts`, `Newer` and `Why`, which come with 01/03: this step's enum
holds `Delete`, `Transfer`, `Error` and `Form`, and 01/03 adds the two variants with their types.

The catalog (`texts.rs`) and `crates/core/locales/en.json`:

| Constant                     | Key                               | English                                                    |
| ---------------------------- | --------------------------------- | ---------------------------------------------------------- |
| `ANSWER_CANCEL_LABEL`        | `core.answer.cancel.label`        | Cancel                                                     |
| `ANSWER_TRASH_LABEL`         | `core.answer.trash.label`         | Move to the Trash                                          |
| `ANSWER_TRASH_KEY`           | `core.answer.trash.key`           | T                                                          |
| `ANSWER_DELETE_LABEL`        | `core.answer.delete.label`        | Delete                                                     |
| `ANSWER_DELETE_KEY`          | `core.answer.delete.key`          | D                                                          |
| `QUESTION_TRASH_TITLE`       | `core.question.trash.title`       | `.one` Move {count} item to the Trash? · `.other` Move {count} items to the Trash? |
| `QUESTION_DELETE_TITLE`      | `core.question.delete.title`      | `.one` Delete {count} item permanently? · `.other` Delete {count} items permanently? |
| `QUESTION_DELETE_DANGER`     | `core.question.delete.danger`     | This cannot be undone.                                     |
| `QUESTION_SIZE`              | `core.question.size`              | {size} in all                                              |
| `QUESTION_MORE_NAMES`        | `core.question.more-names`        | and {count} more                                           |

## Tests

In `crates/core/src/question/tests.rs`; `parts()` is a valid Trash question's parts that each negative test spoils in
one place.

- negative `refuses_a_question_without_answers` (`NoAnswers`), `refuses_an_answer_twice` (Skip twice:
  `AnswerTwice { key: Skip }`), `refuses_a_question_without_cancel`, `refuses_a_default_not_offered` (default Retry),
  `refuses_a_destructive_default` (each of Replace, ReplaceIfOlder, ReplaceIfSizeDiffers, Resume offered and default:
  `DestructiveDefault`), `refuses_the_permanent_delete_as_default` (a `Delete { mode: Permanent }` with default
  Confirm), `refuses_for_all_on_a_form` (body `Form`, `for_all` set: `ForAllHere`; the same for a `Delete`),
  `the_permanent_delete_never_defaults_to_delete` (`delete_question(Permanent, …).default()` is Cancel and its
  Confirm's tone is `Danger`), `a_long_delete_lists_only_the_first_names` (42 names: 10 kept, `more` is
  `core.question.more-names` with `count` 32).
- positive `writes_over_is_the_four_replacing_answers` (exactly Replace, ReplaceIfOlder, ReplaceIfSizeDiffers, Resume),
  `every_builder_makes_a_valid_question` (`invariants` holds for `delete_question` in both modes with 0, 1, 10 and 42
  names, with and without a size; 01/02 and 01/03 add their builders to the table),
  `the_letters_of_every_question_differ_in_every_locale` (for every `shipped_locales()` dictionary filled from English
  and every question of the table above: each offered letter and the "for all" letter, when offered, is one
  character, and no two are equal with case ignored; 01/02 and 01/03 add theirs),
  `the_permanent_delete_says_its_danger_in_words` (`danger` is `core.question.delete.danger`; the Trash's is `None`),
  `a_known_size_is_said_in_the_message` (`message` is `core.question.size` with `Size(…)`; `None` without a size),
  `views_serialize_tagged_and_camel_case` (a permanent delete's view: `body.kind` `"delete"`, `body.mode`
  `"permanent"`, `forAll` null, `answers[0].key` `"confirm"`, `answers[0].tone` `"danger"`, `default` `"cancel"`,
  `id` a number; `AnswerKey::KeepBoth` serializes `"keep-both"` and reads back).
- `crates/core/src/texts.rs`: the existing checks (`every_key_the_core_emits_is_in_english`,
  `english_has_no_key_the_core_never_emits`, `no_catalog_or_setting_key_is_malformed_or_repeated`) pass with the new
  keys.
- `crates/core/src/operation.rs`: positive `a_delete_mode_serializes_kebab_case` (`"trash"`, `"permanent"`).

## Checks

- `cargo nextest run -p commander-core`
- `cargo nextest run --workspace` (nothing else changes behaviour; `DeleteMode`'s new derives compile everywhere)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/restrictions/deletion-safety.md`, "Only on an explicit action, on exactly the shown selection", **Enforced by
(now)**: the core's `delete_question` names the items (the first ten and "and N more") and their size, and
`Question::new` refuses any question whose default writes over an item or is a permanent delete's confirm; **Not
covered yet** now says the question is built but not yet asked (plan 006's engine asks it, plan 005 wires it).

## Commit

`feat(core): the question, its answers and the delete question`
