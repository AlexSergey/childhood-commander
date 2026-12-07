# 006/01/03 — Conflicts, errors, protected items and the port

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, testing, docs

The questions a running operation asks per item, and the port it asks through. A conflict pair offers only the
answers that make sense for it (never Replace across kinds, Resume only on a checked prefix, "older" only with both
dates, `Compare` never in this plan), and one decision rule serves a single answer and a stored one: a rule "for all"
that does not fit an item skips it with a reason the report can say. The error question (Retry, Skip, Skip all) and
the protected-item question (Replace unless the user does not own it, Skip). `RunPolicies` keeps the answers given
"for all" during one run and asks the rest through `Questions`; `Unanswered` says why no answer came. In
`commander-testing`, `ScriptedQuestions` answers by script and records what was asked. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("Conflicts, errors and protected items", "The port" without the
two ports' wiring, "Dictionary keys", the `conflict.rs` and `run_policies.rs` tests, "commander-testing"); agent's
calls 1–4, 7–10 and 20 of the design; agent's calls 10–14 of [the plan](./readme.md); review focus 8 of
[the global plan](../readme.md).

## Consumes

01/01: `Question`, `QuestionParts`, `QuestionBody`, `Answer`, `AnswerKey` (`writes_over`), `ForAll`, `cancel_answer`,
`built`, the builders' table and the letters' test. 01/02: `Reply`, `AnswerError`, `Question::check`, `FieldAnswer`.
Plan 002: `EntryKind`, `ByteSize`, `Timestamp`, `Text`, `TextArg::{Text, Path}`; `commander-testing`'s `lock.rs`
(`locked`).

## Files

- `crates/core/src/conflict.rs` (new) — `ItemFacts`, `Newer`, `Prefix`, `ConflictPair`, `ConflictAnswer`,
  `ConflictPolicy`, `ConflictDecision`, `SkipReason`, `conflict_question`; its tests.
- `crates/core/src/run_policies.rs` (new) — `ErrorAnswer`, `ErrorDecision`, `Why`, `ProtectedDecision`,
  `RunPolicies`, `error_question`, `protected_question`; its tests.
- `crates/core/src/questions.rs` (new) — `Questions`, `Unanswered`.
- `crates/core/src/question.rs` — `QuestionBody::Conflict` and `::Protected`.
- `crates/core/src/question/tests.rs` — the builders' table and the letters' test gain the three builders.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the keys below.
- `crates/core/src/lib.rs` — `mod conflict; mod questions; mod run_policies;` and their exports.
- `crates/testing/src/scripted_questions.rs` (new) — `ScriptedQuestions`, `ScriptedReply`; its tests.
- `crates/testing/src/lib.rs` — `mod scripted_questions;`, `pub use scripted_questions::{ScriptedQuestions,
  ScriptedReply};`.
- `docs/restrictions/deletion-safety.md`, `docs/architecture/README.md`, `docs/testing.md` — below.

## Produces

```rust
// conflict.rs — derives and serde as the design spells them
pub struct ItemFacts { pub name: String, pub kind: EntryKind, pub size: Option<ByteSize>,
                       pub modified: Option<Timestamp> }
pub enum Newer { Existing, Incoming, Same }
pub enum Prefix { NotChecked, Matches, Differs }
pub struct ConflictPair { pub existing: ItemFacts, pub incoming: ItemFacts, pub prefix: Prefix }
impl ConflictPair {
    /// By `modified`; `None` when either date is unknown.
    pub fn newer(&self) -> Option<Newer>;
    /// In the dialog's order Replace, KeepBoth, RenameExisting, ReplaceIfOlder, ReplaceIfSizeDiffers, Resume, Skip.
    /// One kind, not a folder: Replace, KeepBoth, RenameExisting, Skip; ReplaceIfOlder with both dates;
    /// ReplaceIfSizeDiffers with both sizes; Resume for two files when the existing size < the incoming size and
    /// `prefix == Matches`. Two folders or two kinds: KeepBoth, RenameExisting, Skip. Never Compare.
    pub fn offered(&self) -> Vec<ConflictAnswer>;
}
pub enum ConflictAnswer { Replace, Skip, KeepBoth, RenameExisting, ReplaceIfOlder, ReplaceIfSizeDiffers, Resume,
                          Compare }
impl From<ConflictAnswer> for AnswerKey { … }
impl TryFrom<AnswerKey> for ConflictAnswer { type Error = AnswerKey; … }      // Confirm, Cancel, Retry, SkipAll fail
pub struct ConflictPolicy(ConflictAnswer);
impl ConflictPolicy {
    pub fn new(answer: ConflictAnswer) -> ConflictPolicy;
    /// Skip → `Skip(None)`; KeepBoth, RenameExisting → themselves; Compare → `Skip(None)`.
    /// Replace, ReplaceIfOlder, ReplaceIfSizeDiffers on two kinds or two folders → `Skip(Some(KindDiffers))`.
    /// Replace → `Replace`. ReplaceIfOlder → `Skip(Some(DateUnknown))` without both dates, `Replace` when the
    /// existing is older, else `Skip(Some(NotOlder))`. ReplaceIfSizeDiffers → `Skip(Some(SizeUnknown))` without both
    /// sizes, `Replace` when they differ, else `Skip(Some(SameSize))`. Resume → `Resume` when offered for the pair,
    /// else `Skip(Some(NotResumable))`.
    pub fn decide(self, pair: &ConflictPair) -> ConflictDecision;
}
pub enum ConflictDecision { Replace, Skip(Option<SkipReason>), KeepBoth, RenameExisting, Resume }
/// `SizeUnknown` is added to the design's five, for a stored "replace if the size differs" meeting an item of
/// unknown size.
pub enum SkipReason { NotOlder, DateUnknown, SameSize, SizeUnknown, NotResumable, KindDiffers }
impl SkipReason { pub fn text(self, name: &str) -> Text; }   // core.report.skipped.<kebab>, argument `name`
/// Title `core.question.conflict.title` (`name` the existing's); body `Conflict { existing, incoming, newer }`; the
/// offered answers with their labels and letters (`core.answer.<key>.label|key`), each `writes_over()` one `Danger`;
/// then Cancel; default Skip; `for_all` (`core.question.for-all.label|key`) when `for_all`.
pub fn conflict_question(pair: &ConflictPair, for_all: bool) -> Question;

// run_policies.rs
pub enum ErrorAnswer { Retry, Skip, SkipAll, Cancel }        // TryFrom<AnswerKey>
pub enum ErrorDecision { Retry, Skip }
pub enum Why { Locked, ReadOnly, NotOwner }                    // Serialize + TS, kebab-case
pub enum ProtectedDecision { Replace, Skip }
#[derive(Clone, Debug, Default)]
pub struct RunPolicies { conflict: Option<ConflictPolicy>, skip_errors: bool, protected: Option<ProtectedDecision> }
impl RunPolicies {
    pub fn conflict(&mut self, pair: &ConflictPair, more: bool, questions: &dyn Questions)
        -> Result<ConflictDecision, Unanswered>;
    pub fn error(&mut self, item: &Path, reason: Text, more: bool, questions: &dyn Questions)
        -> Result<ErrorDecision, Unanswered>;
    pub fn protected(&mut self, item: &Path, why: Why, more: bool, questions: &dyn Questions)
        -> Result<ProtectedDecision, Unanswered>;
}
/// Title `core.question.error.title` (`name`: the item's file name); body `Error { item, reason }`; Retry, Skip,
/// Skip all (when `for_all`), Cancel; default Retry; no "for all" box.
pub fn error_question(item: &Path, reason: Text, for_all: bool) -> Question;
/// Title `core.question.protected.title` (`name`); body `Protected { item, why }`; message
/// `core.question.protected.why.<why>`; Replace (`Danger`) unless `NotOwner`, Skip, Cancel; default Skip;
/// `for_all` when `for_all`.
pub fn protected_question(item: &Path, why: Why, for_all: bool) -> Question;

// question.rs
pub enum QuestionBody { …, Conflict { existing: ItemFacts, incoming: ItemFacts, newer: Option<Newer> },
                        Protected { item: String, why: Why } }

// questions.rs — as the design spells them
pub trait Questions: Send + Sync { fn ask(&self, question: Question) -> Result<Reply, Unanswered>; }
pub enum Unanswered { Cancelled, ShutDown, Refused }

// commander-testing, scripted_questions.rs
/// One scripted reply: an answer the question's `check` judges, or no answer.
#[derive(Clone, Debug)]
pub enum ScriptedReply { Answer { answer: AnswerKey, for_all: bool, values: Vec<FieldAnswer> }, Unanswered(Unanswered) }
impl ScriptedReply {
    /// `answer` without "for all" and without values.
    pub fn key(answer: AnswerKey) -> ScriptedReply;
}
/// Answers by script: each question takes the next reply; an answer is checked with `Question::check` — a refused one
/// is recorded and the next reply is tried on the same question; Cancel is `Err(Cancelled)`; no reply left is
/// `Err(Cancelled)`.
#[derive(Debug)]
pub struct ScriptedQuestions { replies: Mutex<VecDeque<ScriptedReply>>, asked: Mutex<Vec<Question>>,
                               refused: Mutex<Vec<AnswerError>> }
impl ScriptedQuestions {
    pub fn new(replies: Vec<ScriptedReply>) -> ScriptedQuestions;
    /// Every question asked, in order.
    pub fn questions(&self) -> Vec<Question>;
    /// Every scripted answer `check` refused, in order.
    pub fn refused(&self) -> Vec<AnswerError>;
}
impl Questions for ScriptedQuestions { … }
```

`RunPolicies`' rules: **conflict** — a stored policy decides without asking; else `conflict_question(pair, more)` is
asked, the reply's key turned into a `ConflictAnswer` (a key that is not one, Cancel included, is
`Err(Cancelled)`), decided by `ConflictPolicy::new(answer).decide(pair)`, and stored when the reply is "for all".
**error** — after Skip all, `Skip` without asking; Retry → `Retry`, Skip → `Skip`, Skip all → `Skip` and stored;
Retry is never stored. **protected** — `NotOwner` → `Skip` without asking (the app never elevates); a stored decision
is reused; else asked, stored when "for all". A conflict policy never decides a protected item: `protected` reads only
its own store. Every `Err(Unanswered)` of the port is passed on.

The catalog and `en.json`:

| Constant(s)                                         | Key(s)                                                | English                                   |
| --------------------------------------------------- | ----------------------------------------------------- | ----------------------------------------- |
| `ANSWER_REPLACE_LABEL`, `_KEY`                      | `core.answer.replace.label`, `.key`                   | Replace · R                               |
| `ANSWER_SKIP_LABEL`, `_KEY`                         | `core.answer.skip.label`, `.key`                      | Skip · S                                  |
| `ANSWER_KEEP_BOTH_LABEL`, `_KEY`                    | `core.answer.keep-both.label`, `.key`                 | Keep both · K                             |
| `ANSWER_RENAME_EXISTING_LABEL`, `_KEY`              | `core.answer.rename-existing.label`, `.key`           | Rename the existing · E                   |
| `ANSWER_REPLACE_IF_OLDER_LABEL`, `_KEY`             | `core.answer.replace-if-older.label`, `.key`          | Replace if older · O                      |
| `ANSWER_REPLACE_IF_SIZE_DIFFERS_LABEL`, `_KEY`      | `core.answer.replace-if-size-differs.label`, `.key`   | Replace if the size differs · Z           |
| `ANSWER_RESUME_LABEL`, `_KEY`                       | `core.answer.resume.label`, `.key`                    | Resume · U                                |
| `ANSWER_COMPARE_LABEL`, `_KEY`                      | `core.answer.compare.label`, `.key`                   | Compare · P                               |
| `ANSWER_RETRY_LABEL`, `_KEY`                        | `core.answer.retry.label`, `.key`                     | Retry · R                                 |
| `ANSWER_SKIP_ALL_LABEL`, `_KEY`                     | `core.answer.skip-all.label`, `.key`                  | Skip all · A                              |
| `QUESTION_FOR_ALL_LABEL`, `_KEY`                    | `core.question.for-all.label`, `.key`                 | Do the same for the remaining items · A   |
| `QUESTION_CONFLICT_TITLE`                           | `core.question.conflict.title`                        | “{name}” already exists                   |
| `QUESTION_ERROR_TITLE`                              | `core.question.error.title`                           | “{name}” could not be done                |
| `QUESTION_PROTECTED_TITLE`                          | `core.question.protected.title`                       | “{name}” is protected                     |
| `QUESTION_PROTECTED_WHY_LOCKED`                     | `core.question.protected.why.locked`                  | It is locked.                             |
| `QUESTION_PROTECTED_WHY_READ_ONLY`                  | `core.question.protected.why.read-only`               | It is read-only.                          |
| `QUESTION_PROTECTED_WHY_NOT_OWNER`                  | `core.question.protected.why.not-owner`               | It belongs to another user.               |
| `REPORT_SKIPPED_NOT_OLDER`                          | `core.report.skipped.not-older`                       | “{name}” was skipped: the existing item is not older. |
| `REPORT_SKIPPED_DATE_UNKNOWN`                       | `core.report.skipped.date-unknown`                    | “{name}” was skipped: a date is unknown.  |
| `REPORT_SKIPPED_SAME_SIZE`                          | `core.report.skipped.same-size`                       | “{name}” was skipped: the sizes are the same. |
| `REPORT_SKIPPED_SIZE_UNKNOWN`                       | `core.report.skipped.size-unknown`                    | “{name}” was skipped: a size is unknown.  |
| `REPORT_SKIPPED_NOT_RESUMABLE`                      | `core.report.skipped.not-resumable`                   | “{name}” was skipped: the existing file is not the start of the incoming one. |
| `REPORT_SKIPPED_KIND_DIFFERS`                       | `core.report.skipped.kind-differs`                    | “{name}” was skipped: one is a folder and the other is not. |

## Tests

The core's tests ask through a local fake in each test module (`Answers`: replies in order, the questions recorded);
`ScriptedQuestions` is tested in its own crate. `file(name, size, secs)` and `folder(name)` build `ItemFacts`.

- `conflict.rs`: negative `resume_is_not_offered_when_not_a_prefix` (`Differs`), `resume_is_not_offered_unchecked`
  (`NotChecked`), `resume_is_not_offered_when_not_shorter` (equal and longer existing),
  `resume_is_not_offered_for_folders`,
  `replace_if_older_is_not_offered_without_a_date`, `replace_is_never_offered_across_kinds` (file against folder and
  folder against file: exactly KeepBoth, RenameExisting, Skip), `compare_is_not_offered`,
  `replace_if_older_skips_a_newer_item` (`Skip(Some(NotOlder))`), `replace_if_older_skips_the_same_date`,
  `replace_if_size_differs_skips_the_same_size`, `replace_if_size_differs_skips_an_unknown_size`
  (`Skip(Some(SizeUnknown))`), `a_stored_resume_skips_a_pair_that_is_not_a_prefix`
  (`Skip(Some(NotResumable))`), `a_stored_replace_skips_a_kind_that_differs` (`Skip(Some(KindDiffers))`),
  `a_conflict_question_never_defaults_to_replace` (default Skip, Replace's tone `Danger`); positive
  `two_files_offer_the_base_answers` (no dates, no sizes: Replace, KeepBoth, RenameExisting, Skip),
  `a_checked_prefix_offers_resume` (all seven in the dialog's order), `each_answer_decides_one_pair`,
  `newer_compares_the_dates`, `each_skip_reason_has_its_text` (key and `name` argument).
- `run_policies.rs`: negative `a_cancelled_question_ends_the_run` (each of the three: `Err(Cancelled)`),
  `retry_is_never_stored` (two errors answered Retry then Skip: both asked),
  `a_conflict_policy_never_decides_a_protected_item`
  (Replace "for all" on a conflict, then a `Locked` item: asked), `not_owner_is_skipped_without_asking` (no question
  recorded), `for_all_is_not_offered_on_the_last_item` (`more == false`: the conflict's and the protected's `for_all` is
  `None`, the error offers no Skip all), `the_error_question_never_defaults_to_skip`,
  `the_protected_question_never_defaults_to_replace` (default Skip; no Replace for `NotOwner`); positive
  `a_policy_for_all_decides_without_asking` (KeepBoth "for all": the next two pairs decided, one question in all),
  `a_stored_rule_that_does_not_fit_skips_with_its_reason` (ReplaceIfOlder "for all", then a newer existing item:
  `Skip(Some(NotOlder))`, not asked), `skip_all_skips_every_later_error`, `a_protected_answer_for_all_is_reused`.
- `question/tests.rs`: the builders' table gains `conflict_question` (two files with a checked prefix, "for all" on and
  off; file against folder), `error_question` (with and without Skip all), `protected_question` (each `Why`); the
  letters' test covers them with the "for all" letter `A`.
- `crates/testing/src/scripted_questions.rs`: negative `a_missing_reply_is_cancelled`,
  `a_scripted_cancel_is_cancelled`, `a_refused_answer_is_recorded_and_the_next_reply_is_tried` (an empty required name,
  then a valid one: one `Fields` refusal, the second reply returned); positive
  `replies_come_in_order_and_each_question_is_recorded`,
  `an_unanswered_reply_is_passed_on` (`ShutDown`).

## Checks

- `cargo nextest run -p commander-core -p commander-testing`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/restrictions/deletion-safety.md`, "Overwrite is asked, never assumed", **Enforced by**: the core offers only
  the answers that fit a pair (an item of another kind is never replaced), defaults to Skip, and `RunPolicies` applies
  an answer "for all" per item, skipping with its reason an item the rule does not fit; plan 005's executor asks it.
  "No administrator rights", **Enforced by**: a `NotOwner` item is skipped without a question and never offered
  Replace (`RunPolicies::protected`).
- `docs/architecture/README.md`, "Modules and operations": a paragraph — an operation or a module asks the user through
  the port `Questions` (`crates/core/src/questions.rs`) and waits for a `Reply` or an `Unanswered`; every question is
  built by the core (`delete_question`, `transfer_question`, `conflict_question`, `error_question`,
  `protected_question`, `form_question`), checked by `Question::new`, and its answer checked by `Question::check`; the
  answers given "for all" in a run live in `RunPolicies`.
- `docs/testing.md`, the fakes of `commander-testing`: `ScriptedQuestions` — answers questions by script, each answer
  checked as the engine checks it, and records what was asked.

## Commit

`feat(core): conflicts, errors and protected items, their policies and the questions port`
