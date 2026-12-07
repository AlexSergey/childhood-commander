# 006/01/02 — The form, the secret and the names

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, docs

A question may carry typed fields — text, choice, secret, check box — and the core checks every value the UI sends:
`Question::check` refuses an answer not offered, "for all" not offered and values that do not fit the fields
(`BadValues`), then applies each text field's rule and answers a refusal per field (`Fields`); Cancel checks nothing.
A secret has no `Serialize` and no `Display`, its `Debug` hides it, its field's view has no value and no refusal
quotes it. The names: `NameSet` compares with case ignored, `check_new_name` refuses an empty, blank, `/`, NUL, `.`,
`..`, over-255-byte or taken name, `free_name` finds `photo 2.jpg` for "keep both". The builders `transfer_question`
(the destination is a field) and `form_question` (a module's form). The design: [`../00-design.md`](../00-design.md),
"Implementation" ("The question": `with_problems`, `check`, `transfer_question`, `form_question`; "The form"; the
`question.rs`, `form.rs`, `names.rs` and `secret.rs` tests); agent's calls 1, 13, 14 and 16 of the design; agent's
calls 1, 5–9 and 16 of [the plan](./readme.md); review focus 5 and 7 of [the global plan](../readme.md).

## Consumes

01/01: `Question` (`parts`, `new`, `built`, `invariants`, `view`), `QuestionParts`, `QuestionView`, `QuestionBody`,
`Transfer`, `FIRST_NAMES`, `Answer`, `AnswerKey`, `cancel_answer`, `QuestionError`, the builders' table and the
letters' test. Plan 002: `IdError`, `is_kebab_case` and the private `check_kebab` of `ids.rs`, `extension_of`,
`EntryKind`, `Text`, `TextArg::Text`.

## Files

- `crates/core/src/form.rs` (new) — `FieldId`, `Field`, `FieldKind`, `Selection`, `TextRange`, `ChoiceOption`,
  `TextRule`, `FieldView`, `FieldViewKind`, `FieldAnswer`, `FieldValue`, `FieldProblem`, `Reply`, `Values`,
  `AnswerError`, `form_question`; the per-field checks `Question::check` calls; its tests.
- `crates/core/src/secret.rs` (new) — `Secret`; its tests.
- `crates/core/src/names.rs` (new) — `NameSet`, `NameProblem`, `check_new_name`, `free_name`; its tests.
- `crates/core/src/question.rs` — `QuestionParts.fields`, `Question { parts, problems }`, `with_problems`, `check`,
  `own_texts`, `transfer_question`; `invariants` gains `FieldTwice` and `BadSelection`; `QuestionView` gains `fields`
  and `problems`.
- `crates/core/src/question/tests.rs` — the tests below.
- `crates/core/src/ids.rs` — `check_kebab` becomes `pub(crate)`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the keys below.
- `crates/core/src/lib.rs` — `mod form; mod names; mod secret;` and their exports.
- `docs/restrictions/privacy.md` — the section below.

## Produces

```rust
// form.rs — derives and serde as the design spells them
pub struct FieldId(String);                                   // transparent; Borrow<str>, so `Values` looks up by &str
impl FieldId { pub fn new(id: &str) -> Result<FieldId, IdError>; pub fn as_str(&self) -> &str; }
pub struct Field { pub id: FieldId, pub label: Text, pub hint: Option<Text>, pub kind: FieldKind }
pub enum FieldKind { Text { value: String, placeholder: Option<Text>, select: Selection, rule: TextRule },
                     Choice { options: Vec<ChoiceOption>, selected: String }, Secret, Check { on: bool } }
/// Core only (no serde): the view carries the range it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection { End, All, Stem(EntryKind) }
impl Selection {
    /// The selected part of `value` in UTF-16 code units: End → [len, len]; All → [0, len]; Stem(kind) → [0, the
    /// length of the name before `.` + `extension_of(value, kind)`], or All's range without an extension.
    pub fn range(self, value: &str) -> TextRange;
}
/// A text field's selection as the browser takes it (`setSelectionRange`), in UTF-16 code units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct TextRange { pub start: u32, pub end: u32 }
pub struct ChoiceOption { pub value: String, pub label: Text }
pub enum TextRule { Any, Required, NewName { taken: NameSet } }
pub struct FieldView { pub id: FieldId, pub label: Text, pub hint: Option<Text>, pub kind: FieldViewKind }
pub enum FieldViewKind { Text { value: String, placeholder: Option<Text>, selection: TextRange },
                         Choice { options: Vec<ChoiceOption>, selected: String }, Secret, Check { on: bool } }
pub struct FieldAnswer { pub field: FieldId, pub value: FieldValue }          // Deserialize + TS, camelCase
pub enum FieldValue { Text(String), Choice(String), Secret(Secret), Check(bool) } // tag "kind", content "value"
pub struct FieldProblem { pub field: FieldId, pub text: Text }
pub struct Reply { pub answer: AnswerKey, pub for_all: bool, pub values: Values }
pub struct Values(BTreeMap<FieldId, FieldValue>);
impl Values { pub fn text(&self, field: &str) -> Option<&str>; pub fn choice(&self, field: &str) -> Option<&str>;
              pub fn secret(&self, field: &str) -> Option<&Secret>; pub fn check(&self, field: &str) -> Option<bool>; }
pub enum AnswerError { NotOffered { answer }, ForAllNotOffered, BadValues { reason: String },
                       Fields { problems: Vec<FieldProblem> } }               // the design's messages
/// A module's form: Confirm (label `confirm`, no letter, `Normal`) and Cancel, default Confirm, body `Form`, no
/// "for all"; refused as `new` refuses (a field twice, a choice selecting no option).
pub fn form_question(title: Text, message: Option<Text>, fields: Vec<Field>, confirm: Text)
    -> Result<Question, QuestionError>;

// secret.rs
/// Typed in a secret field. Never logged, journaled, shown or sent back: no `Serialize`, no `Display`.
#[derive(Clone, PartialEq, Eq, Deserialize, TS)] #[serde(transparent)] #[ts(type = "string")]
pub struct Secret(String);
impl Secret {
    pub fn new(value: String) -> Secret;
    /// The one way to read it; the caller must not log, journal or show what it reads.
    pub fn expose(&self) -> &str;
}
impl fmt::Debug for Secret { /* writes `Secret(…)` */ }

// names.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NameSet(BTreeSet<String>);                         // each name `str::to_lowercase`d
impl NameSet {
    pub fn new(names: impl IntoIterator<Item = String>) -> NameSet;
    pub fn contains(&self, name: &str) -> bool;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem { Empty, Slash, DotName, TooLong, Taken }
impl NameProblem { pub fn text(self, name: &str) -> Text; }  // core.field.problem.<kebab>; `taken` with `name`
/// In this order: empty or blank, `/` or NUL, `.` or `..`, over 255 bytes of UTF-8, taken.
pub fn check_new_name(name: &str, taken: &NameSet) -> Result<(), NameProblem>;
/// `photo.jpg` → `photo 2.jpg`, `photo 2.jpg` → `photo 3.jpg`, `docs` (a folder) → `docs 2`, `.profile` →
/// `.profile 2`; the extension by `extension_of(name, kind)`; the first number from 2 (or the name's own + 1) whose
/// name is not taken; `None` past 9999 or when the name would be over 255 bytes.
pub fn free_name(name: &str, kind: EntryKind, taken: &NameSet) -> Option<String>;

// question.rs
pub struct QuestionParts { …, pub fields: Vec<Field> }
pub struct Question { parts: QuestionParts, problems: Vec<FieldProblem> }
impl Question {
    pub fn with_problems(self, problems: Vec<FieldProblem>) -> Question;
    /// In this order: `NotOffered`; `ForAllNotOffered` (`for_all` set and none offered); Cancel → `Reply` with no
    /// value, no field checked; `BadValues` (an unknown field, one sent twice, a value of the wrong kind, a choice not
    /// among its options); then each field's rule in field order → `Fields` with every problem. On success `values`
    /// holds every field: as sent, or as shown when not sent (the empty secret for a secret).
    pub fn check(&self, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer>) -> Result<Reply, AnswerError>;
    /// The texts its asker wrote: the title, the message, the danger, each field's label, hint, placeholder and
    /// option labels, and every answer's label but Cancel's.
    pub fn own_texts(&self) -> Vec<&Text>;
}
pub struct QuestionView { …, pub fields: Vec<FieldView>, pub problems: Vec<FieldProblem> }
pub enum QuestionError { …, FieldTwice { field: String }, BadSelection { field: String } }
/// Before a copy or a move: as `delete_question` for the names, `more` and the size; title
/// `core.question.<copy|move|drop-copy|drop-move>.title` (`count`); answers Confirm (`core.answer.copy.*` for Copy
/// and DropCopy, `core.answer.move.*` for Move and DropMove, `Normal`) and Cancel, default Confirm; `fields` as given.
pub fn transfer_question(transfer: Transfer, count: u64, size: Option<ByteSize>, names: Vec<String>,
                         fields: Vec<Field>) -> Result<Question, QuestionError>;
```

`BadValues`' `reason` names the field and what is wrong with it (unknown, sent twice, the kind expected, a choice
not offered), never a value sent, so a secret sent to the wrong field is never quoted in a refusal or a log.

The rules: `Any` accepts every text; `Required` refuses an empty or blank text (`core.field.problem.empty`); `NewName`
is `check_new_name` with its `NameProblem`'s text. A refusal's text never holds a secret (a secret field has no rule).
`view` turns `FieldKind` into `FieldViewKind`: the rule is dropped, `select` becomes `selection: select.range(&value)`
(so the extension's rule lives only in `extension_of` and the UI computes no range, ruling R2), a secret has no value,
and `problems` are the preset ones.

The catalog and `en.json`:

| Constant                        | Key                                  | English                                           |
| ------------------------------- | ------------------------------------ | ------------------------------------------------- |
| `ANSWER_COPY_LABEL`, `_KEY`     | `core.answer.copy.label`, `.key`     | Copy · C                                          |
| `ANSWER_MOVE_LABEL`, `_KEY`     | `core.answer.move.label`, `.key`     | Move · M                                          |
| `QUESTION_COPY_TITLE`           | `core.question.copy.title`           | `.one` Copy {count} item? · `.other` Copy {count} items? |
| `QUESTION_MOVE_TITLE`           | `core.question.move.title`           | `.one` Move {count} item? · `.other` Move {count} items? |
| `QUESTION_DROP_COPY_TITLE`      | `core.question.drop-copy.title`      | `.one` Copy {count} dropped item? · `.other` Copy {count} dropped items? |
| `QUESTION_DROP_MOVE_TITLE`      | `core.question.drop-move.title`      | `.one` Move {count} dropped item? · `.other` Move {count} dropped items? |
| `FIELD_PROBLEM_EMPTY`           | `core.field.problem.empty`           | This cannot be empty.                             |
| `FIELD_PROBLEM_SLASH`           | `core.field.problem.slash`           | A name cannot hold “/”.                           |
| `FIELD_PROBLEM_DOT_NAME`        | `core.field.problem.dot-name`        | A name cannot be “.” or “..”.                     |
| `FIELD_PROBLEM_TOO_LONG`        | `core.field.problem.too-long`        | The name is too long.                             |
| `FIELD_PROBLEM_TAKEN`           | `core.field.problem.taken`           | “{name}” is already taken here.                   |

## Tests

- `question/tests.rs`: negative `refuses_a_field_twice`, `refuses_a_choice_selecting_no_option`,
  `check_refuses_an_answer_not_offered` (Replace on a form), `check_refuses_for_all_not_offered`,
  `check_refuses_an_unknown_field`, `check_refuses_a_field_sent_twice`, `check_refuses_a_value_of_the_wrong_kind` (a
  `Check` for a text field, a `Text` for a secret), `check_refuses_a_choice_not_offered` (each `BadValues`, never
  `Fields`), `check_lists_every_refused_field_in_order` (two refused text fields: `Fields` with both, in field order);
  positive `cancel_checks_no_field` (an empty required field and Cancel: `Reply { Cancel, values: empty }`),
  `a_field_not_sent_keeps_its_shown_value`, `a_view_holds_no_rule_and_no_taken_name` (a `NewName` over `Photos`: the
  serialized view contains no `Photos` and no `rule`), `with_problems_shows_them_in_the_view`,
  `own_texts_leave_out_the_cores_cancel`; the builders' table gains `transfer_question` (each `Transfer`, with a
  destination field) and `form_question`; `the_letters_of_every_question_differ_in_every_locale` covers them;
  `views_serialize_tagged_and_camel_case` grows: a text field's `kind` `"text"`, `selection` `{"start":0,"end":6}`
  for `All` over `albums` and no `select` key, a secret field
  with no `value` key, a `FieldValue` read from `{"kind":"secret","value":"x"}` and `{"kind":"check","value":true}`.
- `names.rs`: negative `an_empty_name_is_refused`, `a_blank_name_is_refused` (`"   "`), `a_slash_is_refused`,
  `a_nul_is_refused`, `dot_and_dot_dot_are_refused`, `a_name_over_255_bytes_is_refused` (128 × `é`, 256 bytes,
  refused; 127 × `é` and `a`, 255 bytes, passes), `a_taken_name_is_refused_case_ignored` (`Photos` taken, `photos`
  typed),
  `free_name_gives_up_past_9999` (`photo 9999.jpg` → `None`; `photo.jpg` with 2–9999 taken → `None`); positive
  `a_free_name_is_accepted`, `the_folders_own_name_is_not_taken` (inside `docs`, `docs` is free unless listed),
  `free_name_numbers_a_file_before_its_extension`, `free_name_continues_a_number` (`photo 2.jpg` → `photo 3.jpg`,
  `photo 3.jpg` taken → `photo 4.jpg`), `free_name_numbers_a_folder_and_a_dot_file` (`docs` → `docs 2`, `my.photos`
  as a folder → `my.photos 2`, `.profile` → `.profile 2`).
- `secret.rs`: negative `debug_never_shows_a_secret` (`format!("{:?}", Secret::new("canary-7f3a"))` is `Secret(…)`),
  `values_debug_never_shows_a_secret` (a `Reply`'s `Debug` holds no canary), `a_refusal_under_a_secret_never_quotes_it`
  (a form with a secret and a required text left empty: the `Fields` error's `Debug` and each problem serialized hold no
  canary), `a_view_of_a_secret_field_has_no_value`, `a_bad_values_reason_never_quotes_a_secret` (the canary sent as a
  `Secret` for a text field and as a `Text` for a secret: neither `BadValues` reason nor its `Debug` holds it); positive
  `expose_reads_it`.
- `form.rs`: negative `a_field_id_must_be_kebab_case` (`Name`, `a_b`, empty refused), `a_folders_stem_keeps_its_dot`
  (`my.photos` with `Stem(Folder)`: [0, 9]), `a_dot_file_has_no_extension_to_leave_out` (`.profile` with
  `Stem(File)`: [0, 8]); positive `a_form_has_confirm_then_cancel` (default Confirm, the confirm's letter `None`),
  `each_selection_gives_its_range` (`photo.jpg`: End [9, 9], All [0, 9], `Stem(File)` [0, 5]; `docs` with
  `Stem(Folder)` [0, 4]), `a_range_counts_utf16_code_units` (`é😀.txt` with `Stem(File)`: [0, 3]).

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/restrictions/privacy.md` gains the section **"Secrets typed in a dialog"**: **Rule:** a value typed in a secret
field (a password) is never logged, journaled, put in an event, a view, a refusal, a golden file or a panic message,
and the app keeps it only while the asker uses it; **Why:** a password on disk or in a log outlives the moment it was
typed for; **Enforced by:** `Secret` (`crates/core/src/secret.rs`: no `Serialize`, no `Display`, a `Debug` that hides
it, `expose` the one reader), a secret field's view with no value, and the canary tests of `secret.rs` (plan 02 adds
the engine's, plan 04 the golden files'). It is not zeroed in memory when dropped (no new dependency, design call 14).

## Commit

`feat(core): the form's fields, the secret and the names a new item may take`
