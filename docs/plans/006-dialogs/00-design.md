# 006 — Dialogs: confirmations and conflicts: design

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, operations,
modules, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-07 — additions from the feature catalogue; the section "Implementation"; the contract gaps the
steps found, as ruled (the size line and "and N more" from the core, the stem's range sent by the core, `ForAll`,
plan 02 cut so its queue is never dead code); the contracts the build changed, as its reviews ruled (04/03).

**Updated:** 2026-12-09 — the protected question's new form (the user, 2026-12-09): "Replace it anyway?" with
"Yes, replace" and "No", its Cancel offered but drawn as no button (`CancelShown`), a lock before a locked item's
title; see "Decisions", 9.

## Intent

The user's task (translated): "Draft plan 006: pop-ups, for example when a file already exists, or when we ask on
delete whether we really want to delete."

## Goals

1. **One dialog system** from the core: the core asks a typed question, the theme draws it, the user's answer goes
   back as a command. Every theme draws every dialog (plan [002](../002-base-architecture/00-design.md): a dialog is a
   view of the closed set, `ModuleView::Confirm` and its kin).
2. **The dialogs the operations need** (plan [005](../005-first-operations/readme.md)):
   - **Confirm a delete**: what is deleted (the name, or the count and the first names), the total size, to the Trash
     or permanently — the permanent one says plainly it cannot be undone and its button is the danger style.
   - **A conflict on copy or move**: the existing item and the incoming one side by side (name, size, date, which is
     newer), and the answers: replace, skip, keep both (a new name), compare; "for all the remaining conflicts".
   - **Confirm a copy or a move**: the destination, editable; the counts; the options of plan 005.
   - **A new folder's name**, validated by the core (empty, a slash, an existing name).
   - **An error during an operation**: what failed and why, with skip, retry, cancel.
3. **Keyboard first**: every dialog fully usable from the keys (Enter for the default, Esc to cancel, letters for the
   answers); the default answer is never the destructive one.

Added on 2026-12-07 from the feature catalogue:

4. **More answers to a conflict**, each also "for all the remaining conflicts": replace if the existing item is
   older; replace if the sizes differ; rename the existing item (it takes `name 2.ext`, the incoming item takes the
   name); resume an interrupted copy (append the rest), offered only when the existing file is shorter than the
   incoming one and its bytes are the incoming file's first bytes.
5. **"Skip all" for errors**: the error dialog's skip for this item and every later failing item of the same
   operation, each still listed in the report.
6. **A question before writing into a locked or read-only item**: replacing (or moving to the Trash) an item with the
   locked flag or without write permission asks first, naming the item and why; the answers replace, skip, and both
   for all. The app never elevates to do it
   ([`../../restrictions/deletion-safety.md`](../../restrictions/deletion-safety.md), "No administrator rights").
7. **A settings section "Confirmations"** listing every question the app asks, each with a switch where it may be
   turned off: before a delete to the Trash, before a copy, before a move, before a drag and drop (plan
   [019](../019-clipboard-and-macos-integration/00-design.md)). The permanent delete's question, the conflict
   question and the locked item's question are listed as always asked, with the reason, and have no switch.
8. **Questions carry typed fields**: a `Form` view of fields — text, choice, secret, check box — validated by the core
   and answered back as data, so later dialogs (the search of plan [012](../012-search/00-design.md), the
   multi-rename of plan [015](../015-multi-rename/00-design.md), the compress dialog and the password prompt of plan
   [016](../016-archives/00-design.md), the mask dialog of plan
   [009](../009-selection-and-folder-sizes/00-design.md)) are drawn by every theme without new kinds.

## Non-goals

- Dialogs of later features (search, settings of a module): they use the same system when they come.

## Design

- **The question is data**: `Question { id, kind, texts, answers: Vec<Answer>, default }` from the core; the UI never
  decides what to ask or what an answer means. `answer_question { id, answer, for_all }` goes back.
- **Modal per window**, one at a time, queued by the engine; an operation waits on its question; cancelling the dialog
  cancels the operation (its done part reported).
- **Accessible**: `<dialog>` with focus trapped, the title and the description read by VoiceOver, the danger stated
  in words, not only colour.
- **In the modern theme**: an overlay surface at the top elevation, a calm entrance, the default button the accent,
  the destructive one the danger style and never the default.

### The additions of 2026-12-07

- **`ConflictAnswer`** (core) is `Replace | Skip | KeepBoth | RenameExisting | ReplaceIfOlder | ReplaceIfSizeDiffers |
  Resume | Compare`; the question offers only the answers that make sense for the pair (no `Resume` for folders or
  when the existing file is not a prefix; no "older" answer when a date is unknown). An answer "for all" is stored on
  the running operation as its `ConflictPolicy` and applied to each later conflict, still checked per item; a rule
  that does not apply to an item (`ReplaceIfOlder` on a newer existing item) skips it, and the report says so.
- **Resume** is checked by the core's plan, not guessed: the executor of plan 005 compares the existing file with the
  same number of first bytes of the incoming one before it appends; a mismatch turns the item back into a conflict.
  The append writes to a temporary copy of the existing file and renames it into place, as every write does.
- **Rename the existing item** is a move within its folder through `commander-operations`, asked before the copy
  starts writing, and listed in the report.
- **`Form`**: a `Question` may hold `fields: Vec<Field>`, `Field { id, label, kind }` with `FieldKind = Text { value,
  placeholder } | Choice { options, selected } | Secret | Check { on }`. The UI sends `answer_question { id, answer,
  for_all, values: Vec<(FieldId, FieldValue)> }`; the core validates every value and answers a refusal per field
  (its text shown under the field), so the UI never validates. A secret is never logged, never journaled and never
  sent back in a view; the new folder's name is the first `Form` with one text field.
- **`ErrorAnswer`** is `Retry | Skip | SkipAll | Cancel`; `SkipAll` is the operation's `ErrorPolicy` for the rest of
  the run.
- **Locked and read-only**: the plan step of plan 005 reads the item's flags and permissions; a `Question` of kind
  `Protected { item, why: Locked | ReadOnly | NotOwner }` comes before the first write. Replacing it clears the
  locked flag only on that item and only after the answer; an item the user may not change is reported, never
  forced.
- **The "Confirmations" section** is a `CoreSection::Confirmations` of plan 008's settings screen, with the settings
  `core.confirm.trash`, `core.confirm.copy`, `core.confirm.move` and `core.confirm.drop` (booleans, on by default).
  The questions that may never be skipped are not settings at all: the section lists them from a constant of the
  core, so no stored value can turn them off.

### Testing

The engine's questions on fixture cases; the sandbox cases of plan 004 answer the questions in their steps; e2e: every
dialog in every state, keyboard only; screenshots. The new answers each have a sandbox case, negatives first: resume
refused on a file that is not a prefix, "replace if older" skipping a newer item, a locked item never replaced
without its answer.

## Implementation

Written on 2026-12-07, from what plans 002, 003, 004 and 008 built (`main` at `b52e218`). Every contract below is
exact: a step that needs a change to it changes it here first, in the same commit, and names it in its plan's
conclusions.

### What exists and this plan changes

- A module shows a `ModuleView` whose body may be `ViewBody::Confirm(ConfirmView { question, items, confirm, tone })`
  (`crates/core/src/view.rs`); the UI draws it with the kit's `Confirm` (`kit/contract.ts`,
  `themes/modern/confirm.tsx`, the plain test kit), and both buttons only close the view
  (`logic/use-module-views.ts`: "until plan 006"). Nothing answers back.
- A module runs on the action thread with `ModuleContext { clock, folders, settings, cancel }`
  (`crates/core/src/module.rs`); an operation runs on the operation thread through
  `Operations::run(&Operation, &CancelToken, &mut dyn ProgressSink)` (`crates/core/src/operation.rs`), behind
  `GuardedOperations` in front of `NoOperations` (`app/tauri/src/adapters.rs`). Neither can ask the user anything.
- Seventeen commands, every parameter one word (`app/tauri/src/commands.rs`); `app/tauri/tests/config.rs` checks the
  command names across the handler, the manifest, the capability and the UI's `COMMANDS`, not their arguments.
- The settings screen lists `CoreSection::General` and `CoreSection::Panels` (`crates/core/src/settings/`).
- The case file's `Step` has no answer (`crates/sandbox/src/case_file.rs`: "plan 006 adds `Answer`").

This plan adds the question to the core, the queue to the engine, one command and two events to the IPC, the dialog
to every kit and the "Confirmations" section, and replaces `ViewBody::Confirm` by the question. It executes no
operation: plan 005's executor is the first to ask a delete, a transfer, a conflict, an error or a protected item's
question; this plan builds, checks and draws every one of them, and proves the asking end to end with the demo
module's form and a scripted operation of the engine's tests (below, "What plan 005 wires").

### Where the code lives

| Crate / folder         | Files added or changed                                                                                |
| ---------------------- | ----------------------------------------------------------------------------------------------------- |
| `commander-core`       | `question.rs`, `answer.rs`, `form.rs`, `secret.rs`, `names.rs`, `conflict.rs`, `run_policies.rs`, `questions.rs` (the port), `confirmations.rs`; `view.rs`, `module.rs`, `operation.rs`, `event.rs`, `command.rs`, `error.rs`, `ids.rs`, `texts.rs`, `settings/`, `locales/en.json` changed |
| `commander-engine`     | `questions.rs` (the queue and the engine's asker); `engine.rs`, `actions.rs`, `operations.rs`, `state.rs`, `settings.rs` changed |
| `commander-operations` | `prefix.rs` (the resume check); `guarded.rs` passes the port on (the dry run never asks)              |
| `commander-testing`    | `scripted_questions.rs` (`ScriptedQuestions`, `ScriptedReply`); `recording_operations.rs` and `harness.rs` gain the asking |
| `commander-module-demo`| the action `demo.ask` (a form), its texts and its cases                                               |
| `commander-sandbox`    | `Step::Answer`                                                                                        |
| `commander-e2e`        | the runner answers; the goldens of `demo`                                                             |
| `commander-app`        | `answer_question`; `NoOperations` takes the port; the bindings; the argument-name test               |
| `app/ui`               | `ipc/`, `state/`, `logic/use-question.ts`, `logic/question-model.ts`, `logic/question-keys.ts`, `kit/focus-trap.ts`, the contract, both kits, the settings rows, `en.json`, the e2e |

No crate is created and no dependency is added; `docs/dependencies.md` does not change.

### The question (`commander-core`, `question.rs`, `answer.rs`)

```rust
session_id!(
    /// A question the engine shows; never reused within a session.
    QuestionId
);

/// What an answer means; the UI sends one of the question's offered keys, never a label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum AnswerKey {
    Confirm, Cancel,                                                   // every confirmation and form
    Replace, Skip, KeepBoth, RenameExisting, ReplaceIfOlder, ReplaceIfSizeDiffers, Resume, Compare, // a conflict
    Retry, SkipAll,                                                    // an error
}
impl AnswerKey {
    /// Replace, ReplaceIfOlder, ReplaceIfSizeDiffers and Resume write over an existing item.
    pub fn writes_over(self) -> bool;
}

/// One offered answer: its key, its label and its letter as the core's texts, and how it is drawn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub key: AnswerKey,
    pub label: Text,
    /// The letter that chooses it, a one-character text of the dictionary; `None` for Cancel (Escape) and a form's
    /// confirm (Enter).
    pub letter: Option<Text>,
    pub tone: Tone,
}

/// The "for all" check box: its label and the letter that toggles it (`core.question.for-all.label|key`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ForAll { pub label: Text, pub letter: Text }

/// What the question is about, drawn by every kit; the facts are data, the wording is the core's texts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum QuestionBody {
    /// Before a delete: the count, the total size when known, the first names (at most `FIRST_NAMES`), and
    /// `more` ("and {count} more", `core.question.more-names`) when names were left out, so the UI never subtracts.
    Delete { mode: DeleteMode, #[ts(type = "number")] count: u64, size: Option<ByteSize>, names: Vec<String>,
             more: Option<Text> },
    /// Before a copy or a move (a drop is one of them): the same facts; the destination is a field.
    Transfer { transfer: Transfer, #[ts(type = "number")] count: u64, size: Option<ByteSize>, names: Vec<String>,
               more: Option<Text> },
    /// An existing item at the destination and the incoming one, side by side.
    Conflict { existing: ItemFacts, incoming: ItemFacts, newer: Option<Newer> },
    /// A failure on one item: its path and the reason in the core's words.
    Error { item: String, reason: Text },
    /// A locked or read-only item about to be written: its path and why.
    Protected { item: String, why: Why },
    /// Only the fields.
    Form,
}
pub const FIRST_NAMES: usize = 10;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "kebab-case")]
pub enum Transfer { Copy, Move, DropCopy, DropMove }
// `DeleteMode` gains `Serialize, TS` (kebab-case: "trash", "permanent").

/// A question as the engine keeps it: the view's data and the fields' rules, which never cross the IPC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question { /* private */ }
impl Question {
    /// Checks the invariants: answers not empty, each key once, `Cancel` among them; the default is offered and is
    /// never an answer that `writes_over()` nor the confirm of a permanent delete; `for_all` only on a conflict or a
    /// protected item; field ids unique; a choice's selection among its options.
    pub fn new(parts: QuestionParts) -> Result<Question, QuestionError>;
    /// A builder's question: the same checks under `debug_assert!` only (as `TextKey::derived`); never fails.
    pub(crate) fn built(parts: QuestionParts) -> Question;
    /// The texts its asker wrote (title, message, danger, the fields' texts, every answer's label but Cancel's);
    /// the engine checks a module's form with them as `foreign_texts` checks an outcome.
    pub fn own_texts(&self) -> Vec<&Text>;
    /// The same question with refusals preset under its fields (a check that needs IO, made by the asker).
    pub fn with_problems(self, problems: Vec<FieldProblem>) -> Question;
    pub fn body(&self) -> &QuestionBody;
    pub fn answers(&self) -> &[Answer];
    pub fn default(&self) -> AnswerKey;
    /// What the UI draws: no rule, no taken names, no secret.
    pub fn view(&self, id: QuestionId) -> QuestionView;
    /// The answer the UI sent, checked: `Cancel` checks no field; any other answer checks every field.
    pub fn check(&self, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer>) -> Result<Reply, AnswerError>;
    /// The setting that may skip it, `None` when it is always asked or is no confirmation.
    pub fn confirmation(&self) -> Option<Confirmation>;
}
pub struct QuestionParts {
    pub body: QuestionBody, pub title: Text, pub message: Option<Text>,
    /// The danger said in words (a permanent delete: "This cannot be undone."); `None` for no danger.
    pub danger: Option<Text>,
    pub answers: Vec<Answer>,
    /// How Cancel, always among the answers, is shown: `Button`, or `CloseOnly` (no button; Escape and the dialog's
    /// close button answer it). Added on 2026-12-09.
    pub cancel: CancelShown,
    pub default: AnswerKey,
    /// The "for all" check box with its letter, when offered.
    pub for_all: Option<ForAll>,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum QuestionError {
    #[error("a question offers no answer")]                          NoAnswers,
    #[error("`{key:?}` is offered twice")]                           AnswerTwice { key: AnswerKey },
    #[error("a question must offer Cancel")]                         NoCancel,
    #[error("the default `{key:?}` is not offered")]                 DefaultNotOffered { key: AnswerKey },
    #[error("the default `{key:?}` is destructive")]                 DestructiveDefault { key: AnswerKey },
    #[error("\"for all\" is offered on a question that is not a conflict or a protected item")] ForAllHere,
    #[error("the field `{field}` is declared twice")]               FieldTwice { field: String },
    #[error("the choice `{field}` selects an option it does not have")] BadSelection { field: String },
}

/// The view of the question the UI draws (the IPC's).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct QuestionView {
    pub id: QuestionId, pub body: QuestionBody, pub title: Text, pub message: Option<Text>, pub danger: Option<Text>,
    pub answers: Vec<Answer>, pub cancel: CancelShown, pub default: AnswerKey, pub for_all: Option<ForAll>,
    pub fields: Vec<FieldView>, pub problems: Vec<FieldProblem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "kebab-case")]
pub enum CancelShown { Button, CloseOnly }
```

`ItemFacts`, `Newer` and `Why` are in `conflict.rs` and `run_policies.rs` (below). The core's builders make every
question the operations ask, so their wording lives in one place, each tested for its invariants. A builder makes
its parts and calls `Question::built`, so it never fails and never unwraps; `every_builder_makes_a_valid_question`
runs `new`'s checks on every builder. The delete's and the transfer's `message` is `core.question.size` (argument
`size`) when the size is known, their `more` the names left out; the protected question's title and `message` are
`core.question.protected.<why>.title|message` (until 2026-12-09 one title and `core.question.protected.why.<why>`),
so the UI shows texts and never maps a fact to a key:

```rust
pub fn delete_question(mode: DeleteMode, count: u64, size: Option<ByteSize>, names: Vec<String>) -> Question;
pub fn transfer_question(transfer: Transfer, count: u64, size: Option<ByteSize>, names: Vec<String>,
                         fields: Vec<Field>) -> Result<Question, QuestionError>;  // 005 passes the destination, …
pub fn conflict_question(pair: &ConflictPair, for_all: bool) -> Question;
pub fn error_question(item: &Path, reason: Text, for_all: bool) -> Question;   // for_all: SkipAll is offered
pub fn protected_question(item: &Path, why: Why, for_all: bool) -> Question;
/// A module's form: its title, its fields and the label of its confirm (all its own texts); Cancel is the core's.
pub fn form_question(title: Text, message: Option<Text>, fields: Vec<Field>, confirm: Text)
    -> Result<Question, QuestionError>;
```

| Question               | Answers in order (letter)                                                                       | Default   | Tone of the danger                        |
| ---------------------- | ------------------------------------------------------------------------------------------------ | --------- | ----------------------------------------- |
| Delete to the Trash    | Move to the Trash (T), Cancel                                                                    | Confirm   | normal                                    |
| Delete permanently     | Delete (D), Cancel                                                                               | Cancel    | danger, the text "This cannot be undone." |
| Copy / Move / Drop     | Copy (C) or Move (M), Cancel                                                                     | Confirm   | normal                                    |
| Conflict               | the offered of Replace (R), Keep both (K), Rename the existing (E), Replace if older (O), Replace if the size differs (Z), Resume (U), Skip (S); Cancel | Skip | Replace and its kin danger |
| Error                  | Retry (R), Skip (S), Skip all (A) when `for_all`, Cancel                                          | Retry     | normal                                    |
| Protected              | locked or read-only: Yes, replace (Y), No (N), Cancel close-only; `NotOwner`: Skip (S), Cancel     | Skip      | Yes, replace danger                       |
| Form                   | the module's confirm (Enter), Cancel                                                             | Confirm   | normal                                    |

Escape is always Cancel, and so is the dialog's close button; a question whose `cancel` is `CloseOnly` (the locked or
read-only item, since 2026-12-09) draws no Cancel button, every other one does. "For all" is a check box under the answers, its letter `A` (`core.question.for-all.key`,
sent as `ForAll.letter`);
on an error the same reach is the answer Skip all. A test checks, for every builder and every shipped locale, that
the letters of one question differ and that each is one character.

### The form (`commander-core`, `form.rs`, `secret.rs`, `names.rs`)

```rust
/// A field's id: kebab-case, unique within its question.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(transparent)]
pub struct FieldId(String);
impl FieldId { pub fn new(id: &str) -> Result<FieldId, IdError>; pub fn as_str(&self) -> &str; }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field { pub id: FieldId, pub label: Text, pub hint: Option<Text>, pub kind: FieldKind }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Text { value: String, placeholder: Option<Text>, select: Selection, rule: TextRule },
    Choice { options: Vec<ChoiceOption>, selected: String },
    Secret,
    Check { on: bool },
}
/// What of a text field's value is selected when the dialog opens; never sent: the view carries the range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection { End, All, Stem(EntryKind) }   // Stem: the name without its extension (`extension_of(value, kind)`)
impl Selection { pub fn range(self, value: &str) -> TextRange; }
/// The selected part of a text field's value, in UTF-16 code units (the browser's `setSelectionRange`), computed by
/// the core from `Selection`, so the rule of the extension lives only in `extension_of`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct TextRange { pub start: u32, pub end: u32 }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct ChoiceOption { pub value: String, pub label: Text }
/// How the core checks a text; never sent to the UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextRule { Any, Required, NewName { taken: NameSet } }

/// The field as the UI draws it: a secret has no value, a rule is not sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct FieldView { pub id: FieldId, pub label: Text, pub hint: Option<Text>, pub kind: FieldViewKind }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(tag = "kind", rename_all = "kebab-case")]
pub enum FieldViewKind {
    Text { value: String, placeholder: Option<Text>, selection: TextRange },
    Choice { options: Vec<ChoiceOption>, selected: String },
    Secret,
    Check { on: bool },
}

/// One value the UI sends back.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)] #[serde(rename_all = "camelCase")]
pub struct FieldAnswer { pub field: FieldId, pub value: FieldValue }
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", content = "value", rename_all = "kebab-case")]
pub enum FieldValue { Text(String), Choice(String), Secret(#[ts(type = "string")] Secret), Check(bool) }

/// A refusal under one field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct FieldProblem { pub field: FieldId, pub text: Text }

/// The checked answer handed to the asker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply { pub answer: AnswerKey, pub for_all: bool, pub values: Values }
/// The checked values by field; a field the question has but the UI did not send keeps its value as shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Values(BTreeMap<FieldId, FieldValue>);
impl Values {
    pub fn text(&self, field: &str) -> Option<&str>;
    pub fn choice(&self, field: &str) -> Option<&str>;
    pub fn secret(&self, field: &str) -> Option<&Secret>;
    pub fn check(&self, field: &str) -> Option<bool>;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AnswerError {
    #[error("`{answer:?}` is not offered")]                     NotOffered { answer: AnswerKey },
    #[error("\"for all\" is not offered")]                      ForAllNotOffered,
    #[error("the values do not fit the fields: {reason}")]      BadValues { reason: String },  // unknown id, wrong kind, twice;
                                                                                               // names the field, never a value
    #[error("{} fields are refused", problems.len())]          Fields { problems: Vec<FieldProblem> },
}
```

- **`Secret`** (`secret.rs`): `pub struct Secret(String)`, `Deserialize` and `TS` (`string`) only — no `Serialize`,
  no `Display`; `Debug` writes `Secret(…)`; `PartialEq` compares; `pub fn new(value: String) -> Secret` builds one
  (the tests, `ScriptedQuestions`, the sandbox runner); `pub fn expose(&self) -> &str` is the one way to
  read it, and its doc says the caller must not log, journal or show it. A secret field has no value in its view,
  a refusal under it never quotes it, and `Values`' `Debug` prints a secret as `Secret(…)`.
- **The rules, in order**: `Required` refuses an empty or blank text (`core.field.problem.empty`, "This cannot be
  empty."); `NewName { taken }` refuses, in this order, an
  empty or blank name (`core.field.problem.empty`), a name holding `/` or NUL (`.slash`), `.` or `..` (`.dot-name`),
  a name over 255 bytes of UTF-8 (`.too-long`), and a taken name (`.taken`, argument `name`). A `Choice` value not
  among its options and a value of the wrong kind are `BadValues` (the UI cannot make them), never a field problem.
- **`NameSet`** (`names.rs`): `NameSet::new(names: impl IntoIterator<Item = String>)`, `contains(&self, name: &str)`:
  names compared with case ignored, as the startup disk does, by `str::to_lowercase`; no Unicode normalization (no
  dependency; call 13), so `é` typed composed against a decomposed `é` on disk is not seen as taken here, and plan
  005's exclusive create still refuses it.
- **`check_new_name(name: &str, taken: &NameSet) -> Result<(), NameProblem>`** is public, `NameProblem { Empty,
  Slash, DotName, TooLong, Taken }` with `text(self, name) -> Text`: plan 005 checks a new file's name and a rename
  with it. **`free_name(name: &str, kind: EntryKind, taken: &NameSet) -> Option<String>`** gives "keep both" and
  "rename the existing" their name: `photo.jpg` → `photo 2.jpg`, `photo 2.jpg` → `photo 3.jpg`, `docs` → `docs 2`,
  `.profile` → `.profile 2`, a folder `my.photos` → `my.photos 2`, the extension by `extension_of(name, kind)`; `None`
  past `photo 9999.jpg` or over 255 bytes.
- **A field the UI did not send keeps its shown value** (a secret not sent is the empty secret); a text field's view
  carries `selection`, the `TextRange` its `Selection` gives over its value, so the UI only applies it.

### Conflicts, errors and protected items (`commander-core`, `conflict.rs`, `run_policies.rs`)

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "camelCase")]
pub struct ItemFacts { pub name: String, pub kind: EntryKind, pub size: Option<ByteSize>, pub modified: Option<Timestamp> }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "kebab-case")]
pub enum Newer { Existing, Incoming, Same }
/// Whether the existing file's bytes are the incoming file's first bytes; checked by the executor before it asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prefix { NotChecked, Matches, Differs }
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictPair { pub existing: ItemFacts, pub incoming: ItemFacts, pub prefix: Prefix }
impl ConflictPair {
    /// `None` when a date is unknown.
    pub fn newer(&self) -> Option<Newer>;
    /// The answers that make sense for the pair, in the dialog's order.
    pub fn offered(&self) -> Vec<ConflictAnswer>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictAnswer { Replace, Skip, KeepBoth, RenameExisting, ReplaceIfOlder, ReplaceIfSizeDiffers, Resume, Compare }
impl From<ConflictAnswer> for AnswerKey { … }
impl TryFrom<AnswerKey> for ConflictAnswer { … }
/// The answer given "for all", kept on the running operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct ConflictPolicy(ConflictAnswer);
impl ConflictPolicy {
    pub fn new(answer: ConflictAnswer) -> ConflictPolicy;
    /// What the stored answer does to this pair, checked per item.
    pub fn decide(self, pair: &ConflictPair) -> ConflictDecision;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictDecision { Replace, Skip(Option<SkipReason>), KeepBoth, RenameExisting, Resume }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason { NotOlder, DateUnknown, SameSize, SizeUnknown, NotResumable, KindDiffers }
impl SkipReason { pub fn text(self, name: &str) -> Text; }   // core.report.skipped.<kebab>, argument `name`
```

- **Offered**: two files: Replace, Keep both, Rename the existing, Skip always; Replace if older when both dates are
  known; Replace if the size differs when both sizes are known; Resume when the existing file is shorter and
  `prefix == Matches`. Two items of one kind other than a folder (two links) offer what two files offer but Resume.
  A file against a folder (either way), or two items of different kinds: Keep both, Rename the existing, Skip — never
  Replace, so an item of another kind is never replaced. Two folders offer the same three, though plan 005 merges
  them and asks per item inside, so they make no question. `Compare` is never offered in this plan (call 7).
- **Decide** (the same for a single answer and for a stored one): Replace, Skip, Keep both and Rename the existing as
  they are, unless not offered for the pair (`Skip(KindDiffers)`); Replace if older → `Replace` when the existing item
  is older, `Skip(NotOlder)` when it is newer or the same, `Skip(DateUnknown)` without a date; Replace if the size
  differs → `Replace`, `Skip(SameSize)`, or `Skip(SizeUnknown)` without both sizes; Resume → `Resume` only when
  offered, else `Skip(NotResumable)`; a stored `Compare` (never offered, so never answered) → `Skip(None)`.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum ErrorAnswer { Retry, Skip, SkipAll, Cancel }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum ErrorDecision { Retry, Skip }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)] #[serde(rename_all = "kebab-case")]
pub enum Why { Locked, ReadOnly, NotOwner }
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub enum ProtectedDecision { Replace, Skip }

/// The answers given "for all" during one run, and the asking of the three run questions.
#[derive(Clone, Debug, Default)]
pub struct RunPolicies { /* conflict: Option<ConflictPolicy>, skip_errors: bool, protected: Option<ProtectedDecision> */ }
impl RunPolicies {
    /// With a stored policy: decides without asking. Else asks `conflict_question`; an answer with `for_all` is stored.
    pub fn conflict(&mut self, pair: &ConflictPair, more: bool, questions: &dyn Questions)
        -> Result<ConflictDecision, Unanswered>;
    /// After `SkipAll`: `Skip` without asking. Retry is never stored.
    pub fn error(&mut self, item: &Path, reason: Text, more: bool, questions: &dyn Questions)
        -> Result<ErrorDecision, Unanswered>;
    /// `NotOwner` is `Skip` without asking (the app never elevates); else asked, a stored answer reused.
    pub fn protected(&mut self, item: &Path, why: Why, more: bool, questions: &dyn Questions)
        -> Result<ProtectedDecision, Unanswered>;
}
```

`more` says whether items remain, so "for all" is offered only when there is something left for it. A conflict
answer "for all" never decides a protected item: the protected question is asked on its own, before the first
write to that item, whatever the conflict policy is.

**The resume check** (`commander-operations`, `prefix.rs`), the one place that reads two files' bytes for it:

```rust
/// Whether the first `len` bytes of `longer` equal `shorter` as a whole; reads both in blocks of 1 MiB and stops at
/// the first difference or when `cancel` is cancelled.
pub fn is_prefix_of(shorter: impl Read, longer: impl Read, len: u64, cancel: &CancelToken) -> Result<Prefix, PrefixError>;
#[derive(Debug, thiserror::Error)]
pub enum PrefixError {
    #[error("the bytes could not be read: {0}")] Read(#[from] std::io::Error),
    #[error("the check was cancelled")]          Cancelled,
}
```

It reads, never writes; tested on byte slices and on fixture files. Plan 005's executor calls it before it asks and
again right before it appends.

### The port (`commander-core`, `questions.rs`)

```rust
/// Asks the user and waits for the answer; implemented by the engine, scripted in tests.
pub trait Questions: Send + Sync {
    fn ask(&self, question: Question) -> Result<Reply, Unanswered>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unanswered {
    #[error("the question was cancelled")]   Cancelled,   // Cancel, Escape, the run cancelled, its zone gone
    #[error("the app is shutting down")]     ShutDown,
    #[error("the question was refused")]     Refused,     // a module's question that breaks the module contract
}
```

- `Operations::run` gains the port: `fn run(&self, operation: &Operation, cancel: &CancelToken, progress: &mut dyn
  ProgressSink, questions: &dyn Questions) -> Result<OperationReport, OperationError>`. `GuardedOperations` passes it
  on, the dry run never asks, `NoOperations` ignores it, `RecordingOperations` asks what its test gives it.
- `ModuleContext` gains `pub questions: &'a dyn Questions` (and `new` its parameter) and
  `pub fn ask(&self, question: Question) -> Result<Reply, ModuleError>`: `Cancelled` and `ShutDown` become
  `ModuleError::Cancelled`, `Refused` becomes `ModuleError::Failed { reason: core_text(MODULE_FAILED) }`.

### The confirmations (`commander-core`, `confirmations.rs`, `settings/`)

```rust
/// A question the "Confirmations" section lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confirmation { Trash, Copy, Move, Drop, PermanentDelete, Conflict, Protected }
impl Confirmation {
    /// `core.confirm.trash|copy|move|drop`; `None` for the three that are always asked.
    pub fn setting(self) -> Option<&'static str>;
}
/// The questions no setting may skip, in the order the section lists them.
pub const ALWAYS_ASKED: [Confirmation; 3] = [Confirmation::PermanentDelete, Confirmation::Conflict, Confirmation::Protected];
```

- `CoreSection::Confirmations` (id `confirmations`, after `Panels`), with `core.confirm.trash`, `core.confirm.copy`,
  `core.confirm.move` and `core.confirm.drop`: toggles, `true` by default, in `core_settings()`.
- `Question::confirmation()`: Delete Trash → `Trash`, Delete Permanent → `PermanentDelete`, Transfer → `Copy`,
  `Move`, `Drop` (both drops), Conflict → `Conflict`, Protected → `Protected`; Error and Form → `None`.
- **`SettingsView` gains `always_asked: Vec<AlwaysAskedView>`**, built from `ALWAYS_ASKED`, never from the store:
  `AlwaysAskedView { id: String /* permanent-delete, conflict, protected */, section: String /* confirmations */,
  label: Text, reason: Text }`. No stored value names them: a `core.confirm.permanent-delete` in the file is an
  unknown key, as any other.

### The engine (`commander-engine`, `questions.rs`)

```rust
/// Who waits on a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Asker { Operation(OperationId), Action(ActionId) }
struct Pending { id: QuestionId, asker: Asker, question: Question, reply: mpsc::SyncSender<Result<Reply, Unanswered>> }
/// One window's questions: one shown, the rest waiting in the order asked.
#[derive(Debug, Default)]
pub(crate) struct QuestionQueue { shown: Option<Pending>, waiting: VecDeque<Pending> }
impl QuestionQueue {
    /// Queues; `QuestionAsked` when it is shown at once.
    pub(crate) fn push(&mut self, pending: Pending) -> Option<Event>;
    /// `UnknownQuestion` unless `id` is the shown one; checks with `Question::check`; on success returns the asker
    /// not yet woken (`Answered`: `asker()`, `wake()`, `#[must_use]`, Cancel wakes it with `Cancelled`), and
    /// `QuestionClosed` and the next one's `QuestionAsked`. The engine cancels the run on Cancel before `wake()`.
    pub(crate) fn answer(&mut self, id: QuestionId, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer>)
        -> Result<(Answered, Vec<Event>), CommandError>;
    /// Wakes every question of `asker` with `Cancelled`; the events for the shown one.
    pub(crate) fn purge(&mut self, asker: &Asker) -> Vec<Event>;
    /// Wakes every question with `ShutDown`; no event.
    pub(crate) fn shut_down(&mut self);
    pub(crate) fn view(&self) -> Option<QuestionView>;
}
/// The port the engine hands an operation's or an action's run.
pub(crate) struct EngineQuestions { inner: Weak<Inner>, asker: Asker, cancel: CancelToken }
```

`State` gains `questions: QuestionQueue` and `question_ids: IdCounter`. A question's life:

1. **Asked**: `EngineQuestions::ask` takes the lock. After shutdown → `ShutDown`; with its run's token cancelled →
   `Cancelled`. An action's question must be a `Form` whose `own_texts()` are the module's own (checked like its
   outcomes, with `is_own_text`; the core's Cancel is not among them); otherwise `Refused`. Then a question whose
   `confirmation()` has a setting that is off is answered `question.check(Confirm, false, vec![])` at once and never
   shown, its fields at their shown values (a refused field shows it after all; the always-asked ones have no
   setting, so no stored value can skip them). Else a new id (an exhausted counter → `Refused`), `push`, the lock
   released, the events sent, and the run's thread waits on its channel. A dropped sender (the engine gone) is
   `ShutDown`.
2. **Shown**: the head of the queue; `QuestionAsked { question: QuestionView }` was sent, `Snapshot.question` holds it.
3. **Ended** by one of: an accepted answer (`QuestionClosed`, the asker gets its `Reply`); Cancel (`QuestionClosed`,
   the asker gets `Cancelled`, and `Engine::answer_question` cancels its run: the operation's token when its id is
   the asker's, or the action's); `cancel_operation`
   or a zone gone under the operation (`purge`, then the run ends `Cancelled` or `Failed` with its report as today);
   `shutdown` (`shut_down`, every thread wakes). When the shown one ends, the next waiting one is shown.

A refused answer leaves the question shown and sends no event. One operation and one action run at a time, so at
most two questions wait. The queue is the window's: the app has one window, and a second window would take its own
(plan 011's tabs do not change it).

**The commands and events**:

- `Engine::answer_question(&self, id: QuestionId, answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer>) ->
  Result<(), CommandError>`.
- `CommandError` gains `UnknownQuestion { question }` (`unknown-question`: not the shown one, or already answered),
  `BadAnswer` (`bad-answer`: `NotOffered`, `ForAllNotOffered`, `BadValues`) and `InvalidFields { problems }`
  (`invalid-fields`, text `core.error.invalid-fields`); `Refusal` gains `fields: Vec<FieldProblem>`, empty but for
  `invalid-fields`.
- `Event` gains `QuestionAsked { question: Box<QuestionView> }` (boxed for the enum's size; the TypeScript is the
  view itself) and `QuestionClosed { question: QuestionId }`; `Snapshot` gains `question: Option<QuestionView>`.
- `ViewBody::Confirm`, `ConfirmView` and the kit's `Confirm` are removed: a module that asks uses `cx.ask`. `Tone`
  stays, now the answers' tone.

### The app (`commander-app`)

```rust
#[tauri::command(async)]
pub(crate) fn answer_question(engine: State<'_, Engine>, id: QuestionId, answer: AnswerKey, for_all: bool,
                              values: Vec<FieldAnswer>) -> Result<(), Refusal>;
```

In the handler, `app/tauri/build.rs`' `COMMANDS`, the capability and the UI's `COMMANDS` (eighteen); the bindings
list `QuestionId`, `AnswerKey`, `Answer`, `ForAll`, `QuestionBody`, `Transfer`, `DeleteMode`, `ItemFacts`, `Newer`,
`Why`, `QuestionView`, `FieldId`, `FieldView`, `FieldViewKind`, `TextRange`, `ChoiceOption`, `FieldProblem` (02/01),
`AlwaysAskedView` (02/03), `FieldAnswer`, `FieldValue` (02/04), and drop `ConfirmView` (03/03).

**The argument names** (a deferred test, done by this plan in 02/04, its file removed): `app/tauri/tests/config.rs`
gains `command_parameters()`, which reads each `pub(crate) fn` of `src/commands.rs` and its parameters but `State<…>`,
turns each into camelCase, and `ui_arguments()`, which reads each `call('<key>', { … })` of `app/ui/src/ipc/index.ts`
and its keys (a shorthand `{ forAll }` included); the test `every_command_takes_the_arguments_the_ui_sends` fails on
any difference, `answer_question`'s `forAll` among them. Its negative twin feeds both parsers a made-up pair (a Rust
`for_all: bool` against a UI sending `{ for_all }`) and expects the difference named (`forAll` not sent, `for_all`
not taken). The deferred file and its row are removed.

### The UI

```ts
// ipc/index.ts
export const answerQuestion = (id: QuestionId, answer: AnswerKey, forAll: boolean,
  values: readonly FieldAnswer[]): Promise<void> => call('answerQuestion', { answer, forAll, id, values });
// ipc/refusal.ts: CommandRefused carries `fields: readonly FieldProblem[]`.

// state/: `CoreState.question: null | QuestionView`, from the snapshot, `question-asked` and `question-closed`.

// logic/models.ts
export type AnswerModel = {
  readonly choose: () => void; readonly default: boolean; readonly key: AnswerKey;
  readonly label: string; readonly letter: null | string; readonly tone: Tone;
};
type FieldCore = { readonly hint: null | string; readonly id: string; readonly label: string;
                   readonly problem: null | string };
export type FieldModel = FieldCore & (
  | { readonly kind: 'text'; readonly placeholder: null | string; readonly value: string;
      /** `[start, end]` from the core's `selection`, applied on open; the UI computes no range. */
      readonly selection: readonly [number, number]; readonly change: (value: string) => void }
  | { readonly kind: 'choice'; readonly options: readonly { readonly label: string; readonly value: string }[];
      readonly selected: string; readonly choose: (value: string) => void }
  | { readonly kind: 'secret'; readonly value: string; readonly change: (value: string) => void }
  | { readonly kind: 'check'; readonly on: boolean; readonly toggle: () => void });
export type QuestionBodyModel =   // the size is in the question's `message`; `more` is the core's text resolved
  | { readonly kind: 'delete'; readonly mode: DeleteMode; readonly names: readonly string[]; readonly more: null | string }
  | { readonly kind: 'transfer'; readonly names: readonly string[]; readonly more: null | string }
  | { readonly kind: 'conflict'; readonly existing: ItemModel; readonly incoming: ItemModel }
  | { readonly kind: 'error'; readonly item: string; readonly reason: string }
  | { readonly kind: 'protected'; readonly item: string; readonly why: Why }  // the reason: the question's `message`;
                                                                  // `why` picks a locked item's lock (2026-12-09)
  | { readonly kind: 'form' };
export type ItemModel = { readonly kind: EntryKind; readonly name: string; readonly size: string;
                          readonly modified: string; readonly newer: boolean };
export type QuestionModel = {
  readonly id: number; readonly title: string; readonly message: null | string; readonly danger: null | string;
  readonly body: QuestionBodyModel; readonly answers: readonly AnswerModel[]; readonly fields: readonly FieldModel[];
  /** The core's `forAll` (label and letter resolved), `null` when not offered. */
  readonly forAll: null | { readonly label: string; readonly letter: string; readonly on: boolean; readonly toggle: () => void };
  /** Escape and the close button: the Cancel answer. */
  readonly cancel: () => void;
  /** Answers each key the question takes; the kit attaches it to the dialog. */
  readonly onKeyDown: (event: KeyboardEvent) => void;
  /** An answer was sent and not yet settled: the answers and fields are disabled. */
  readonly pending: boolean;
};

// logic/use-question.ts
/** The shown question with its texts resolved; the values typed so far and the core's refusals under the fields. */
export function useQuestion(): null | QuestionModel;
// logic/question-keys.ts (pure)
export type FocusKind = 'button' | 'check' | 'other' | 'text';
export type KeyPress = { readonly alt: boolean; readonly composing: boolean; readonly ctrl: boolean;
                         readonly focus: FocusKind; readonly key: string; readonly meta: boolean };
export type QuestionKeys = { readonly answers: readonly { readonly key: AnswerKey; readonly letter: null | string }[];
                             readonly default: AnswerKey; readonly forAll: null | string };
export type KeyOutcome = { readonly kind: 'answer'; readonly key: AnswerKey } | { readonly kind: 'toggle-focused' }
  | { readonly kind: 'toggle-for-all' } | null;
export function keyOutcome(key: KeyPress, question: QuestionKeys): KeyOutcome;
/** `input[type=checkbox]` and `role=switch|checkbox` → 'check'; another input, a textarea, a select, an editable
 *  text → 'text'; a press during an input method's composition (`isComposing`, key code 229) answers nothing. */
export function keyPressOf(event: KeyboardEvent): KeyPress;
// logic/question-model.ts (pure): `questionModel(view, local, actions, i18n)` and `fieldAnswers(view, local, answer)`.

// kit/contract.ts
export type QuestionProps = { readonly question: QuestionModel };
// DialogProps gain the optional `busy` (`aria-busy`), `describedBy`, `onKeyDown` (before the dialog's own Escape; a
// handled key is prevented) and `role` (`'alertdialog' | 'dialog'`).
// ThemeKit: `Question: ComponentType<QuestionProps>` replaces `Confirm`; FrameProps gains
/** The shown question, drawn over everything; `null` when none. */
readonly question: ReactNode;
// kit/focus-trap.ts (pure, shared by kits as virtual-range.ts is)
export function nextFocus(count: number, current: number, back: boolean): number;
```

- **No business logic in the UI**: which answers, their order, the default, the letters, every label, the danger,
  the size line, "and N more" and a text field's selection come from the core; the UI keeps only what is typed and
  whether an answer is in flight. The values sent are every field's current value (Cancel sends none); a field the
  core refused (the store's refusal `invalid-fields`, its `fields`) shows its text under it until the next answer;
  that refusal is not put on the page's notice line, which the dialog would hide.
- **The keys** (`keyOutcome`): Enter chooses the default unless the focus is on a button (the button's own) or on a
  check box (`toggle-focused`: toggles it); Escape chooses Cancel; a letter without a modifier, compared
  case-insensitively with the answers' resolved letters, chooses its answer, unless the focus is in a text or secret
  field (it types); the "for all" letter toggles the check box; Tab and Shift+Tab cycle inside the dialog (`nextFocus`).
  While a question is shown the keymap is paused (`useKeymap({ paused })`), so no panel key reaches the core.
- **Focus**: on open the first field when the question has fields (a form, a transfer's destination), its value selected
  by the core's `selection`, else the default answer; on close it goes back to what had it. **Accessibility**:
  `<dialog>` opened with `showModal()`, `role="alertdialog"` when `danger` is set, `aria-labelledby` the title,
  `aria-describedby` the message and the danger; each answer's button carries `aria-keyshortcuts` with its letter; a
  field's problem is its `aria-describedby` and sets `aria-invalid`; the danger is said in words and drawn in the danger
  style, never by colour alone.
- **The modern kit** (`themes/modern/dialog.tsx`, `question.tsx`, `question-body.tsx`, `question-fields.tsx`,
  `dialogs.css`): the
  overlay surface at the top elevation and the calm entrance (motion tokens, at rest under reduced motion); the
  answers in one row, the default the accent, a `writes-over` answer the danger style and never the default; the
  letter shown as a `<kbd>` beside the label; the conflict as two columns, "Existing" and "Incoming", the newer one
  marked in words; the form's fields stacked, each with its label, hint and problem. Only tokens, no new colour.
- **One dialog element** (ruling R6): each kit draws `Question` inside its existing `Dialog`, whose `DialogProps` gain
  the optional `busy`, `describedBy`, `onKeyDown` and `role` (`alertdialog`); `Dialog` keeps the one `showModal()`,
  the focus of the first `[data-default]` (a question's first field, else its default answer), the focus back on
  close and the close button; Escape and the close button call the question's `cancel`.
- **The plain test kit** draws the same with plain markup; `kit-swap.test.tsx` answers every kind of question in
  both kits and compares the commands they send.
- **The settings rows**: `SettingRowModel.control` gains `{ readonly kind: 'always'; readonly text: string }`
  (`ui.settings.always-asked`), its description the core's reason; the rows of `alwaysAsked` come after the section's
  toggles, are searched like the others and have no control to change.

### Dictionary keys

- **Core** (`crates/core/locales/en.json`, the catalog): `core.answer.<key>.label` and `.key` for `replace`, `skip`,
  `keep-both`, `rename-existing`, `replace-if-older`, `replace-if-size-differs`, `resume`, `compare`, `retry`,
  `skip-all`, and `core.answer.cancel.label`; the confirms `core.answer.trash.label|key` ("Move to the Trash", "T"),
  `core.answer.delete.label|key` ("Delete", "D"), `core.answer.copy.label|key`, `core.answer.move.label|key`;
  `core.question.for-all.label` ("Do the same for the remaining items"), `.key` ("A"); `core.question.trash.title`
  ("Move {count} items to the Trash?", plural), `core.question.delete.title` ("Delete {count} items permanently?"),
  `core.question.delete.danger` ("This cannot be undone."), `core.question.copy.title`, `core.question.move.title`,
  `core.question.drop-copy.title`, `core.question.drop-move.title` (each with `count`), `core.question.size` ("{size} in
  all"), `core.question.more-names` ("and {count} more"); `core.question.conflict.title` ("“{name}” already exists"),
  `core.question.error.title` ("“{name}” could not be done"), `core.question.protected.title`, and
  `core.question.protected.why.locked|read-only|not-owner` (since 2026-12-09
  `core.question.protected.locked|read-only|not-owner.title|message` and `core.question.protected.yes|no.label|key`); `core.field.problem.empty|slash|dot-name|too-long|taken`;
  `core.report.skipped.not-older|date-unknown|same-size|size-unknown|not-resumable|kind-differs`;
  `core.error.unknown-question`, `core.error.bad-answer`, `core.error.invalid-fields`;
  `core.setting.section.confirmations.title|description`;
  `core.confirm.always.permanent-delete|conflict|protected.label|reason`. The four settings' label and description keys
  come from `core_keys()` as every setting's do.
- **UI** (`app/ui/src/locales/en.json`): `ui.question.existing` ("Existing"), `ui.question.incoming` ("Incoming"),
  `ui.question.newer` ("Newer"), `ui.question.size-unknown` ("Size unknown"), `ui.question.date-unknown`
  ("Date unknown"), `ui.question.press` ("Press {key}"), `ui.settings.always-asked` ("Always asked").

### The demo's form and the case files

- **`demo.ask`** (`modules/demo`, applies `Anywhere`, no default key): lists the target's folder through
  `cx.folders`, asks `form_question` with four fields — `name` (text, `NewName` over the listed names, `select:
  All`), `kind` (choice of `folder` and `file`), `password` (secret), `open` (check box, off) — and shows a text view
  of four lines, each its own text (a text argument holds no nested text, so "yes" and "no" are texts of their own):
  `demo.ask.result.name` (`name`), `demo.ask.result.kind.folder|file`, `demo.ask.result.password.given|none` (never
  the password's length or value) and `demo.ask.result.open.on|off`. Cancel ends the action with nothing shown.
- **`Step::Answer`** (`crates/sandbox/src/case_file.rs`), `do = "answer"`:
  `Answer { answer: String, #[serde(default, rename = "for-all")] for_all: bool, #[serde(default)] values:
  BTreeMap<String, CaseValue> }` (the file's key is `for-all`, kebab-case as every key)
  with `#[serde(untagged)] enum CaseValue { Text(String), Check(bool) }`; the answer is an `AnswerKey`'s kebab name,
  checked when the file is read (`CaseFileError::BadAnswer { case, answer }`). The runner sends each value by the kind
  of the field the shown question has (a string to a text, a choice or a secret; a bool to a check box); a `run` step
  also ends on `QuestionAsked`, an answer step on `QuestionClosed` for Cancel and otherwise on the next
  `QuestionAsked`, `ModuleShows`, `ActionFailed` or `OperationFinished` (a refused answer at once). Its golden line,
  the values in the fields' order, is `answer confirm name=albums kind=file password=<secret> open=true`: a secret is
  never written, in the report or in the JSON (the step masked). The checklist (`EXPECTED.md`) words the answer.
- **Event lines** (`crates/e2e/tests/lines`): `question-asked id=1 kind=form title=demo.ask.title() fields=[name:text
  kind:choice password:secret open:check] answers=[confirm* cancel]` (`*` the default) and `question-closed id=1`;
  a refused answer `refused invalid-fields name=core.field.problem.taken(name=Photos)`.
- **`fixtures/sandboxes/demo.toml`** gains, negatives first: "an empty name is refused under its field and nothing
  is shown", "a taken name is refused, case ignored" (`home/photos` exists, the peek's folder, and `Photos` is typed:
  the case file is one tree on a disk that ignores case), "a name with a slash is refused", "Cancel ends the form
  with nothing shown"; positive: "a valid form shows its values but never the password" (`albums`). Each case's tree
  is unchanged (the demo writes nothing).
- **The UI's answers**: the `.json` golden carries the question events; `sandbox-cases.ts` answers `answerQuestion`
  with the recorded events or refusal; `sandboxes.spec.ts` plays `answer` by the keyboard: types each value into its
  field, toggles the check box with Space, presses Enter for the default or the answer's letter, Escape for Cancel,
  and checks the refusal's text under its field or the result view.

### Screenshots and e2e (modern kit, WebKit and Chromium)

`app/ui/e2e/fixtures/questions.ts` builds every question from the core's builders' shapes; `screens.spec.ts` gains
(and loses `confirm` and `confirm-danger`): `question-trash`, `question-trash-many` (the first ten names and "and 32
more"), `question-delete-permanent`, `question-copy` (the destination field), `question-move`,
`question-conflict` (incoming newer), `question-conflict-every-answer` (Resume offered, "for all" shown),
`question-conflict-for-all-on`, `question-conflict-date-unknown`, `question-conflict-kind-differs`, `question-error`,
`question-error-skip-all`, `question-protected-locked`, `question-protected-read-only`, `question-form` (the four
kinds), `question-form-refused` (a problem under the name), `question-pending` (an answer in flight),
`question-contrast-more` (the conflict under `prefers-contrast: more`); `settings-confirmations` comes with 02/03.
Each image is looked at before its commit.

`app/ui/e2e/questions.spec.ts`, keyboard only, `describe('negative cases')` first: Enter on a permanent delete sends
Cancel; a letter typed in the name field types and answers nothing; a letter with ⌘ answers nothing; a second Enter
while an answer is in flight sends nothing; Tab never leaves the dialog; no panel key reaches the core while a
question is shown. Positive: Enter sends the default; Escape sends Cancel; each letter sends its answer; `A` toggles
"for all" and the answer carries it; a refused field shows its text and keeps the typed values; the focus returns to
what had it after the dialog closes (the panels have no focusable list, so the focus does not return to a panel).

### Tests (names; negative cases first)

- **core** `question.rs`: negative `refuses_a_question_without_answers`, `refuses_an_answer_twice`,
  `refuses_a_question_without_cancel`, `refuses_a_default_not_offered`, `refuses_a_destructive_default`,
  `refuses_the_permanent_delete_as_default`, `refuses_for_all_on_a_form`, `refuses_a_field_twice`,
  `refuses_a_choice_selecting_no_option`, `check_refuses_an_answer_not_offered`, `check_refuses_for_all_not_offered`,
  `check_refuses_an_unknown_field`, `check_refuses_a_value_of_the_wrong_kind`, `check_refuses_a_choice_not_offered`;
  positive `cancel_checks_no_field`, `a_view_holds_no_rule_and_no_taken_name`, `every_builder_makes_a_valid_question`,
  `the_letters_of_every_question_differ_in_every_locale`, `the_permanent_delete_says_its_danger_in_words`,
  `views_serialize_tagged_and_camel_case`. `form.rs` / `names.rs`: negative `an_empty_name_is_refused`,
  `a_blank_name_is_refused`, `a_slash_is_refused`, `a_nul_is_refused`, `dot_and_dot_dot_are_refused`,
  `a_name_over_255_bytes_is_refused`, `a_taken_name_is_refused_case_ignored`, `free_name_gives_up_past_9999`; positive
  `a_free_name_is_accepted`, `free_name_numbers_a_file_before_its_extension`, `free_name_continues_a_number`,
  `free_name_numbers_a_folder_and_a_dot_file`. `secret.rs`: negative `debug_never_shows_a_secret`,
  `values_debug_never_shows_a_secret`, `a_refusal_under_a_secret_never_quotes_it`,
  `a_view_of_a_secret_field_has_no_value`; positive `expose_reads_it`. `conflict.rs`: negative
  `resume_is_not_offered_when_not_a_prefix`, `resume_is_not_offered_unchecked`,
  `resume_is_not_offered_when_not_shorter`, `resume_is_not_offered_for_folders`,
  `replace_if_older_is_not_offered_without_a_date`, `replace_is_never_offered_across_kinds`, `compare_is_not_offered`,
  `replace_if_older_skips_a_newer_item`, `replace_if_older_skips_the_same_date`,
  `replace_if_size_differs_skips_the_same_size`, `a_stored_resume_skips_a_pair_that_is_not_a_prefix`,
  `a_stored_replace_skips_a_kind_that_differs`; positive `two_files_offer_the_base_answers`,
  `a_checked_prefix_offers_resume`, `each_answer_decides_one_pair`, `each_skip_reason_has_its_text`. `run_policies.rs`:
  negative `a_cancelled_question_ends_the_run`, `retry_is_never_stored`,
  `a_conflict_policy_never_decides_a_protected_item`, `not_owner_is_skipped_without_asking`,
  `for_all_is_not_offered_on_the_last_item`; positive `a_policy_for_all_decides_without_asking`,
  `skip_all_skips_every_later_error`, `a_protected_answer_for_all_is_reused`. `confirmations.rs`: negative
  `the_always_asked_have_no_setting`, `no_setting_names_an_always_asked_question`; positive
  `every_confirmation_but_the_always_asked_has_its_setting`, `the_four_settings_are_on_by_default_in_confirmations`.
  `error.rs`: the existing code tests cover the three codes; positive `an_invalid_fields_refusal_carries_its_fields`.
- **operations** `prefix.rs`: negative `a_longer_existing_file_is_no_prefix`,
  `a_difference_in_the_last_byte_is_no_prefix`, `a_cancelled_check_stops`, `a_read_failure_is_reported`; positive
  `an_equal_start_is_a_prefix`, `an_empty_existing_file_is_a_prefix`, `files_of_a_fixture_tree_are_compared_in_blocks`.
  `guarded.rs`: positive `the_executor_gets_the_questions_port`.
- **engine** `questions.rs` (the queue, pure): negative `an_answer_to_a_waiting_question_is_unknown`,
  `an_answer_twice_is_unknown`, `a_refused_answer_keeps_the_question_shown_and_sends_nothing`; positive
  `a_second_question_waits_and_is_shown_next`, `purge_wakes_only_its_asker`, `shut_down_wakes_every_asker`.
  `tests/questions.rs` (through `Engine`, `RecordingOperations::asking`): negative
  `cancel_ends_the_operation_with_its_done_part`, `cancel_operation_closes_its_question`,
  `a_zone_gone_closes_its_question`, `shutdown_wakes_a_waiting_operation`,
  `the_always_asked_questions_are_shown_with_every_setting_off`, `a_module_question_that_is_not_a_form_is_refused`,
  `a_module_question_with_a_foreign_text_is_refused`, `no_event_carries_a_secret` (every event of a form flow with a
  canary secret, serialized, holds no canary); positive `an_operation_waits_for_its_answer`,
  `an_answer_for_all_reaches_the_run`, `a_skippable_confirmation_turned_off_is_answered_without_showing`,
  `the_snapshot_holds_the_shown_question`, `a_module_asks_and_gets_its_values`.
- **testing**: `ScriptedQuestions` over `ScriptedReply::{Answer { answer, for_all, values }, Unanswered(_)}`
  (`ScriptedReply::key`): each question takes the next reply, an answer checked by `Question::check` — a refused one
  recorded (`refused()`) and the next reply tried on the same question —, Cancel and a missing reply `Cancelled`,
  every question recorded (`questions()`); the harness's `answering(Vec<ScriptedReply>)` with
  `HarnessRun.questions`; `RecordingOperations::asking(questions)` asks after its progress steps and before its gate,
  an `Unanswered` ending the run `Cancelled` with the last step's report, and `replies()`; their own tests, negatives
  first.
- **demo** `ask.rs`: negative `an_empty_name_is_refused_by_the_core` (through the harness's check),
  `cancel_shows_nothing`, `the_result_never_holds_the_password`; positive `the_form_has_four_fields`,
  `a_taken_name_comes_from_the_listing`, `a_valid_answer_shows_the_values`.
- **sandbox** `case_file.rs`: negative `rejects_an_unknown_answer`; positive `reads_an_answer_with_values`.
- **e2e** `sandboxes.rs`: the demo's cases as above; `crates/e2e/tests/lines` new lines' tests.
- **app** `commands.rs`: negative `answering_no_question_is_refused`, positive `the_arguments_the_ui_sends_deserialize`
  (02/04); positive `answer_question_reaches_the_engine` (04/01, through `demo.ask`: the app's composition has no
  other asker).
  `tests/config.rs`: as above, and the count 18.
- **ui**: `state/reduce.test.ts` (asked, closed, snapshot), `logic/question-keys.test.ts` (each rule above, negatives
  first), `logic/question-model.test.ts` (texts resolved, no arithmetic, the core's selection),
  `logic/use-question.test.tsx` (values kept, refusal under its field, pending),
  `kit/focus-trap.test.ts`, `themes/modern/question.test.tsx` (roles, describedby, alertdialog on danger, default
  focused, `<kbd>` letters), `app/kit-swap.test.tsx`, `app/screen.test.tsx` (the question slot, the keymap paused),
  `logic/use-settings.test.tsx` (the always-asked rows, searched, no control).

### What plan 005 wires

This plan ends with every question built, checked, queued, drawn and answerable, and with the policies that apply
an answer for one item or for all. Plan 005's executor and module do the rest, and each of its acts is tested by its
sandbox cases:

- its plan step reads each item's flags and permissions, builds `ItemFacts` and `ConflictPair` (calling
  `is_prefix_of` for a shorter existing file), and asks `delete_question` or `transfer_question` before the first
  act, with the destination, "Only files matching" and "Verify" as fields;
- its executor keeps one `RunPolicies` per run and calls `conflict`, `error` and `protected` per item; it applies
  `Replace`, `KeepBoth` and `RenameExisting` (with `free_name` over the destination's names, the renaming a move
  through `commander-operations` before the copy writes), `Resume` (the prefix checked again right before the append,
  a mismatch asked again as a conflict), clears the locked flag only on the item answered and only after the answer,
  and lists every skip with `SkipReason::text` in its report;
- its new folder and new file ask `form_question` with one text field (`NewName` over the folder's names); a name
  taken between the answer and the create (`O_EXCL`) is asked again `with_problems`;
- the sandbox cases of the design's "Testing" (resume refused on a file that is not a prefix, "replace if older"
  skipping a newer item, a locked item never replaced without its answer) are its, on real files.

### Repository

No new scope, crate, dependency or script. `README.md` and `CLAUDE.md` do not change.

### Docs changed by the plan

Each doc is written by the step whose change makes it true, in that step's commit; the last step checks and
completes.

- `docs/architecture/README.md`: "Modules and operations" — the question, the port, `cx.ask`, the policies (01/03,
  02/01, 02/02); "Events and commands" — eighteen commands, `answer_question`, `QuestionAsked`, `QuestionClosed`,
  `Snapshot.question`, `Refusal.fields`, the argument-name test (02/01, 02/04); "UI" — `ThemeKit.Question`,
  `FrameProps.question`, `useQuestion`, the keys, the focus trap (03/01); the settings' "Confirmations" (01/04, 02/03);
  the views text, list and progress, no confirm (03/03).
- `docs/architecture/modules.md`: "The contract in short" — the views without the confirm (03/03); "The contract in
  short" and the template — asking a form with `cx.ask` (04/01); the case-file section — an `answer` step (04/02).
- `docs/restrictions/deletion-safety.md`: "Only on an explicit action" — the delete's question, the default never
  destructive (01/01); "Overwrite is asked, never assumed" — enforced now by the offers and `RunPolicies`, an item of
  another kind never replaced (01/03); "No administrator rights" — `NotOwner` is skipped, never asked to replace
  (01/03); the always-asked questions no setting can skip (02/03).
- `docs/restrictions/privacy.md`: a section "Secrets typed in a dialog": never logged, journaled, put in an event, a
  view, a refusal or a golden file; enforced by `Secret` and the tests above (01/02, 02/01, 04/02).
- `docs/testing.md`: the fakes and the harness — `ScriptedQuestions` (01/03), `.answering(replies)` and
  `HarnessRun.questions` (02/01), `RecordingOperations::asking` (02/02); "Sandboxes" — the `answer` step and its
  lines (04/02); "Where things live" — `questions.spec.ts` and the `question-*` screenshots (03/04).
- `docs/deferred/`: `ipc-argument-names-test.md` and its row removed (02/04).
- `docs/plans/005-first-operations/`: its design's dated line naming what this plan hands it (written with this
  section); checked by 04/03.

### Plans (proposed)

| #   | Plan                   | Steps | After      | What                                                                              |
| --- | ---------------------- | ----- | ---------- | --------------------------------------------------------------------------------- |
| 01  | `01-questions-in-core` | 4     | —          | the question and its builders, the form and the secret, the policies, the resume check |
| 02  | `02-engine-questions`  | 4     | 01         | the queue, the port wired, events and snapshot, the confirmations, `answer_question` |
| 03  | `03-dialogs-in-ui`     | 4     | 02         | the model and the keys, every kit's dialog, `Confirm` removed, screenshots and e2e |
| 04  | `04-cases-and-docs`    | 3     | 02, 03     | the demo's form, the `answer` step and its goldens, docs and conclusions          |

The steps, one commit each:

- **01**: 01 `QuestionId`, `AnswerKey`, `Answer`, `ForAll`, `QuestionBody` (its `more`), `Transfer`, `DeleteMode`'s
  serde, `Question` (`new`, `built`), `QuestionParts`, `QuestionError`, `QuestionView`, `delete_question` (the size
  in its message), the answer and delete texts, the letters' test; 02 `FieldId`, `Field`, `FieldKind`, `Selection`,
  `TextRange`, `FieldView`, `FieldAnswer`, `FieldValue`, `Secret`, `Values`, `Reply`, `AnswerError`, `TextRule`,
  `NameSet`, `NameProblem`, `check_new_name`, `free_name`, `Question::check`, `with_problems`, `own_texts`,
  `transfer_question`, `form_question`, the field texts, privacy's section; 03 the port (`Questions`, `Unanswered`),
  `ItemFacts`, `ConflictPair`, `Prefix`, the offers, `ConflictPolicy`, `SkipReason`, `ErrorAnswer`, `Why`,
  `RunPolicies`, `conflict_question`, `error_question`, `protected_question`, `ScriptedQuestions` and
  `ScriptedReply` in `commander-testing`; 04 `is_prefix_of` in `commander-operations` and `Confirmation`,
  `ALWAYS_ASKED`, `CoreSection::Confirmations` and the four settings (the settings screen's existing rows show them;
  the `settings` screenshots updated).
- **02**: 01 the queue with its first asker, so no part of it is dead code: `QuestionQueue` (`push`, `answer`,
  `shut_down`, `view`), `EngineQuestions` for an action, `ModuleContext.questions` and `cx.ask`, the module checks,
  `Engine::answer_question` (Cancel cancels the action), shutdown's wake, the harness's `answering`, and every IPC
  type of the questions in one commit — the new `CommandError`s, `Refusal.fields`, `QuestionAsked`,
  `QuestionClosed`, `Snapshot.question`, the bindings, the UI's `ipc/` types and `state/` (stored, not yet drawn),
  the fixtures' `question: null` and `fields: []`; 02 the operations ask — `Operations::run` takes the port
  (`GuardedOperations`, `NoOperations`, `RecordingOperations::asking`), `Asker::Operation`, `purge` for
  `cancel_operation` and a zone gone, Cancel cancelling the operation; no IPC type changes; 03 the confirmations
  skipped by their settings, `SettingsView.alwaysAsked`, the always-asked rows in both kits' settings screens,
  `ui.settings.always-asked`, the `settings-confirmations` screenshot; 04 `answer_question` in the app, the
  eighteenth command everywhere, `answerQuestion` in `ipc/`, `FieldAnswer` and `FieldValue` in the bindings, the
  argument-name test, the deferred item removed.
- **03**: 01 `useQuestion`, `questionModel`, `keyOutcome`, `nextFocus`, the models, `QuestionProps`,
  `ThemeKit.Question`, `FrameProps.question`, the keymap paused, the plain kit's `Question`, the modern kit's dialog
  with the delete, transfer, error and form bodies, `ui.question.press`; 02 the modern kit's conflict and protected
  bodies and the three other field kinds, the other `ui.question.*` keys; 03 `ViewBody::Confirm`, `ConfirmView`,
  `Confirm` and `confirm.tsx` removed through the whole stack (core, bindings, both kits, `use-module-views`, the
  fixtures, the `confirm` screenshots), `kit-swap` over every question; 04 `fixtures/questions.ts`, `holding()` in the
  e2e mock, the screenshots listed above, `questions.spec.ts`.
- **04**: 01 `demo.ask`, its texts and tests, the app's `answer_question_reaches_the_engine`, the two `.json`
  goldens' new action, `modules.md`; 02 `Step::Answer`, the runner, the lines, the demo's
  cases and goldens (`.txt` and `.json`), `sandbox-cases.ts` and `sandboxes.spec.ts` answering, `testing.md`; 03 the
  docs listed above checked and completed, the plan's conclusions, `npm run pre-push` and `npm run test:e2e`, and the
  user's look at the dialogs in `npm run dev:sandbox -- demo` (the checkpoint).

15 steps, in the order of the table: 02 consumes 01's types, 03 draws what 02 sends, 04 plays 02's flow through 03's
dialog. Two steps never edit the same files at once; `Cargo.lock` is never merged by hand.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-04 (the recommended ones, and one addition on plan 004):

1. **Ask before every delete**, to the Trash too, as the classic layout does; a setting may skip the question for the
   Trash only, never for a permanent delete.
2. **A centred dialog drawn by the theme**, not a native sheet.

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

3. **The conflict answers grow** by replace if older, replace if the size differs, rename the existing item and
   resume, each with "for all".
4. **Resume only on a checked prefix**: the existing file's bytes must equal the start of the incoming one.
5. **"Skip all" for errors**, every skipped item still in the report.
6. **Ask before writing into a locked or read-only item**; never elevate.
7. **A "Confirmations" section** lists every question; the permanent delete's, the conflict's and the locked item's
   are always asked and cannot be turned off.
8. **A `Form` view with typed fields** (text, choice, secret, check box), validated by the core and answered as data,
   for every later dialog that asks for values.

The user, 2026-12-09, while checking sandbox case 33 (the question "“notes.txt” is protected / It is locked." with
Replace, Skip and Cancel was unclear):

9. **The protected question asks "Replace it anyway?"** in this form:

   ```
   🔒 “notes.txt” is locked. Replace it anyway?

   The item is locked against changes. Replacing it removes the old item with its lock.
   /Users/me/notes.txt

               [ Yes, replace ]  [ No ]
   ☐ Do the same for the remaining items
   ```

   A read-only item: "“{name}” is read-only. Replace it anyway?", "The item is read-only. Replacing it removes the old
   read-only item." "Yes, replace" is Replace (a danger, letter Y), "No" is Skip (the default, letter N: only this
   item, the run goes on); their texts are the question's own (`core.question.protected.yes|no.label|key`), so the
   conflict's Replace and Skip keep their words. Cancel stays offered (`NoCancel` holds) but is drawn as no button
   (`CancelShown::CloseOnly`): Escape and the dialog's close button stop the whole operation. A locked item's title
   starts with a lock. Another user's item keeps Skip and a Cancel button, titled "“{name}” belongs to another user".

## Agent's calls (to check)

1. "Keep both" names the new item `name 2.ext`, as Finder does.
2. "Compare" shows sizes and dates only in this plan; comparing contents is the viewer's later work.
3. "Rename the existing item" uses the same `name 2.ext` rule as "keep both".
4. A rule "for all" that does not fit an item skips that item rather than asking again; the report names it.
5. The drag-and-drop switch is listed from the start and takes effect with plan 019.

Made with the section "Implementation" (2026-12-07):

6. **The asker blocks its own thread**: an operation or an action calls `Questions::ask` and waits on a channel; the
   engine's queue wakes it. Chosen over a module returning an `Ask` outcome and being run again with the answer,
   which would make every module a state machine. Cost if wrong: the port becomes asynchronous, the queue stays.
7. **`Compare` is in `ConflictAnswer` but never offered in this plan**: the conflict dialog always shows both items'
   sizes and dates side by side, which is what call 2 gave "compare"; the answer is offered when the viewer of plan
   014 compares contents. Cost if wrong: a button that re-asks with the facts expanded.
8. **The defaults**: Confirm for the Trash, a copy, a move and a form; Cancel for a permanent delete; Skip for a
   conflict and a protected item; Retry for an error. Alternative: Keep both for a conflict, as the system's own
   dialogs lean. Cost if wrong: one argument of a builder.
9. **A file never replaces a folder nor a folder a file**: across kinds only Keep both, Rename the existing and Skip
   are offered; two folders are merged by plan 005 without a question, each item inside asked on its own. Cost if
   wrong: a danger-styled Replace for kinds that differ.
10. **`NotOwner` is skipped without a question** and reported; Replace is offered only for `Locked` and `ReadOnly`
    (both the user may change). Cost if wrong: a question with Skip alone.
11. **The settings decide in the engine, not in the executor**: every confirmation is always asked through the port,
    and the engine answers `Confirm` itself when its setting is off; the always-asked kinds have no setting at all.
    So no executor can forget a setting or skip an always-asked question. Cost if wrong: the check moves into plan
    005's executor.
12. **`ViewBody::Confirm`, `ConfirmView` and the kit's `Confirm` are removed**, replaced by the question: one dialog
    system, and the confirm that only closed itself does not stay as a second one. Cost if wrong: a body kept for
    nothing.
13. **Names are compared case-insensitively without Unicode normalization**, no new dependency; plan 005's exclusive
    create is the last guard. Alternative: a normalization crate (`unicode-normalization`, MIT OR Apache-2.0). Cost
    if wrong: a dependency and one line of `NameSet`.
14. **A secret is not zeroed in memory** when dropped: no `unsafe`, no new dependency; it is never logged, sent or
    shown. Alternative: `zeroize` (MIT OR Apache-2.0). Cost if wrong: a dependency and a `Drop`.
15. **The demo module's `demo.ask` is the form's first user in this plan** and drives the sandbox cases; plan 005's
    new-folder name is its first real user. Chosen over a test-only module, which the sandboxes' rule would require a
    case file of anyway. Cost if wrong: the action moves to a test registry.
16. **The rules of a field (`TextRule`) are data the core checks, the taken names among them**, sent with the
    question by its asker, never to the UI; a check that needs IO after the answer is asked again `with_problems`.
    Chosen over a validator callback held by the queue. Cost if wrong: a trait object per question.
17. **`answer_question`'s parameters are `id, answer, for_all, values`**, `values` a list of `FieldAnswer { field,
    value }` rather than the design's tuples, so the TypeScript side reads named fields. Cost if wrong: a tuple type.
18. **Letters are dictionary texts** (`core.answer.<key>.key`), so a translation picks its own, and a test checks that
    the letters of one question differ in every shipped locale. Cost if wrong: fixed Latin letters.
19. **The argument-name test is one Rust test reading both files** (`commands.rs` and `ipc/index.ts`), beside the
    command-name test it extends; no Vitest twin. Cost if wrong: a second parser in TypeScript.
20. **Acceptance items that need real files** ("every conflict answer works", "a locked item is never written without
    its answer") are proven in this plan on the core's policies and the engine's scripted operation, and on disk by
    plan 005's sandbox cases (listed in "What plan 005 wires"). Cost if wrong: 006 waits for 005's executor.
