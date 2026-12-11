# 009/03/01 — Compare's core and engine

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, docs

The core compares two listings with no IO and words the compare form; the engine asks the form as a question of its own
(as the mask dialog, plan 026) and applies the answer under its lock: it keeps the options for the session and, when
both panels still show the folders it was asked about and are `Ready`, replaces both selections with what differs and
says in each status line how many entries it selected. Nothing calls `Engine::compare_panels` yet: 03/02 wires it. The
design: [`../00-design.md`](../00-design.md), "Implementation" ("The core": `compare.rs`; "The engine": "Compare";
"Dictionary keys"); decision 5; agent's call 10.

## Consumes

01/01: `KeyCommand::ComparePanels` and the core command `compare-panels` (declared there, not used here). 01/05:
`FieldKind::Text.suggestions` (no text field here; named so the reader knows the form's fields are built after it).
02/01: `EntryView.size: SizeView`, `SizeView::known()`. The engine as built: `Asker`, `Pending::own`,
`Answered::reply` (`crates/engine/src/questions.rs`), `Engine::answer_question` (`engine.rs`), `State` (`queue`,
`queue_panel`, `question_ids`, `questions`, `shut_down`), `Panel` (`panels.rs`: `entries`, `selected`, `status`,
`zone_gone`, `location`, `is_ready`); the core's `Question::built`, `QuestionParts`, `Field`, `FieldKind::{Choice,
Check}`, `ChoiceOption`, `Values::{choice, check}`, `cancel_answer`.

## Files

- `crates/core/src/compare.rs` (new) — `Differ`, `CompareCase`, `CompareOptions` and its `Default`, the three field ids,
  `compare_question`, `compare_options`, `compare_listings`; unit tests.
- `crates/core/src/texts.rs` — the eleven keys below.
- `crates/core/locales/en.json` — their English.
- `crates/core/src/lib.rs` — `mod compare;` and its exports.
- `crates/engine/src/compare.rs` (new) — `CompareAsk`, `ask_compare`, `apply_compare`.
- `crates/engine/src/questions.rs` — `Asker::Compare(CompareAsk)`; `EngineQuestions`'s match (`Asker::Mask(_) |
  Asker::Compare(_) | Asker::Quit => false`); a unit test.
- `crates/engine/src/panels.rs` — `Panel::listed_rows`, `Panel::select_only` and their tests.
- `crates/engine/src/state.rs` — `State.compare: CompareOptions` (`CompareOptions::default()` in `State::new`).
- `crates/engine/src/engine.rs` — `Engine::compare_panels`; `answer_question`'s arm `Asker::Compare(ask)`.
- `crates/engine/src/lib.rs` — `mod compare;`.
- `crates/engine/tests/compare.rs` (new) — the integration tests below, on `support::engine_on`.

## Produces

```rust
// crates/core/src/compare.rs (new)
/// What `Differ` adds to the entries the other side lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Differ {
    /// A file both sides have, when the sizes differ.
    Size,
    /// A file both sides have, when the dates differ.
    Date,
    /// A file both sides have, in the panel whose copy is newer.
    Newer,
}
/// How names are paired (not `CaseRule`: `crates/core/src/volume.rs` exports one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareCase {
    /// Names differing only in case are one name.
    Ignore,
    /// Names are compared as they are.
    Match,
}
/// The compare's options; the default: `differ: Some(Newer)`, `folders: false`, `case: Ignore`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompareOptions { pub differ: Option<Differ>, pub folders: bool, pub case: CompareCase }
impl Default for CompareOptions { /* the default above */ }

/// The ids of the compare form's fields.
pub const COMPARE_DIFFER_FIELD: &str = "differ";
pub const COMPARE_FOLDERS_FIELD: &str = "folders";
pub const COMPARE_CASE_FIELD: &str = "ignore-case";

/// The form: a choice `differ` (`core.field.differ.label`; options `none`, `size`, `date`, `newer`, labelled
/// `core.field.differ.option.<value>`), check boxes `folders` (`core.field.folders-too.label`) and `ignore-case`
/// (`core.field.ignore-case.label`), each set from `options`; title `core.question.compare.title`; Compare
/// (`AnswerKey::Confirm`, `core.answer.compare.label`, no letter, `Tone::Normal`) and Cancel, the default Compare;
/// body `Form`, `CancelShown::Button`, no "for all", no message. No confirmation: no setting skips it.
pub fn compare_question(options: CompareOptions) -> Question;
/// The options of an answered compare form: `differ` `none` → `None`, `size`/`date`/`newer` → that `Differ`;
/// `folders` as checked; `ignore-case` checked → `Ignore`, else `Match`. `None` when a field is missing or a choice is
/// none of the four (never, for values the form checked).
pub fn compare_options(values: &Values) -> Option<CompareOptions>;
/// Pure, no IO: the ids to select in each listing (each in its listing's order).
pub fn compare_listings(left: &[EntryView], right: &[EntryView], options: CompareOptions)
    -> (Vec<EntryId>, Vec<EntryId>);
```

- `compare_listings`: the parent row (`EntryKind::Parent`) is never taken. Each row's name key is its `name`, or
  `name.to_lowercase()` with `CompareCase::Ignore`. A file or a link is paired with the first file or link of the other
  side with the same key (listing order); a folder with the first folder of the same key; a file and a folder of one
  name are not a pair. A file or a link with no pair is selected. A paired file or link is selected only with `differ`:
  `Size` — both `size.known()` are `Some` and differ (both sides selected); `Date` — both `modified` are `Some` and
  differ (both sides); `Newer` — both `modified` are `Some` and differ, only the side with the later one. A folder is
  taken only with `folders`, and then only when it has no pair (by name only: its size and date are never compared).
- `CompareOptions`, `Differ` and `CompareCase` are never sent (`compare_panels` has no argument): no serde or TS
  derive, nothing in `tests/bindings.rs`.

```rust
// crates/core/src/texts.rs — fixed keys (plural forms in en.json where marked)
QUESTION_COMPARE_TITLE = "core.question.compare.title";            // Compare the panels
ANSWER_COMPARE_LABEL = "core.answer.compare.label";                // Compare
FIELD_DIFFER_LABEL = "core.field.differ.label";                    // Also select
FIELD_DIFFER_OPTION_NONE = "core.field.differ.option.none";        // Nothing more
FIELD_DIFFER_OPTION_SIZE = "core.field.differ.option.size";        // Files of another size
FIELD_DIFFER_OPTION_DATE = "core.field.differ.option.date";        // Files of another date
FIELD_DIFFER_OPTION_NEWER = "core.field.differ.option.newer";      // The newer file
FIELD_FOLDERS_TOO_LABEL = "core.field.folders-too.label";          // Folders too
FIELD_IGNORE_CASE_LABEL = "core.field.ignore-case.label";          // Ignore case
/// The status line after a compare: `{count}` entries selected in this panel (plural on `count`).
PANEL_COMPARED = "core.panel.compared";   // .one "{count} entry differs from the other panel"
                                          // .other "{count} entries differ from the other panel"
/// The status line when a compare selected nothing in this panel.
PANEL_COMPARED_NONE = "core.panel.compared.none";                  // Nothing differs from the other panel
```

```rust
// crates/engine/src/compare.rs (new)
/// What a compare question was asked about: the folders both panels showed then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CompareAsk { pub(crate) left: Location, pub(crate) right: Location }
/// Queues the compare form with the session's options; after shutdown asks nothing.
pub(crate) fn ask_compare(state: &mut State) -> Result<(), CommandError>;
/// Keeps the answered options, then, when both panels still show `ask`'s folders and are `Ready`, replaces both
/// selections and statuses and queues both panels.
pub(crate) fn apply_compare(state: &mut State, ask: &CompareAsk, reply: &Reply);

// crates/engine/src/questions.rs
pub(crate) enum Asker { /* … as today, */ Compare(CompareAsk) }

// crates/engine/src/panels.rs
impl Panel {
    /// The rows as listed, the parent row included, each with its path.
    pub(crate) fn listed_rows(&self) -> &[(EntryView, PathBuf)];
    /// Replaces the selection with the rows of `ids` (an id not listed, and the parent row, left out) and sets
    /// `status`; the cursor and the window do not move; clears `zone_gone`.
    pub(crate) fn select_only(&mut self, ids: &[EntryId], status: Text);
}

// crates/engine/src/state.rs
pub(crate) struct State { /* … */ /// The compare's options, kept for the session.
    pub(crate) compare: CompareOptions }

// crates/engine/src/engine.rs
impl Engine {
    /// Asks the compare form; returns once asked. The answer, through `answer_question`, selects in both panels what
    /// differs and publishes them; Cancel changes nothing.
    pub fn compare_panels(&self) -> Result<(), CommandError>;
}
```

- `ask_compare`: after shutdown `Ok(())`; else `CompareAsk { left: panels.get(Left).location().clone(), right: …Right
  … }`, the question `compare_question(state.compare)`, the id `QuestionId::new(state.question_ids.next()?)`, pushed with
  `Pending::own(id, Asker::Compare(ask), question)`; the `QuestionAsked` it returns is queued. `Engine::compare_panels`
  locks, calls it, unlocks, sends the events (as `select_by_mask`).
- `answer_question`: the arm `Asker::Compare(ask) => if let Some(reply) = answered.reply() { apply_compare(&mut state,
  ask, reply) }`, beside `Asker::Mask`.
- `apply_compare`: `let Some(options) = compare_options(&reply.values) else { return }`; `state.compare = options`
  (kept even when the panels moved); then nothing unless both panels' `location()` equal `ask.left` / `ask.right` and
  both `is_ready()`; the views `listed_rows().iter().map(|(view, _)| view.clone())` of each panel go to
  `compare_listings`; each panel `select_only(&ids, status)` with `status` = `core_text(PANEL_COMPARED).with("count",
  TextArg::Count(ids.len()))` or `core_text(PANEL_COMPARED_NONE)` when `ids` is empty; `queue_panel(Left)`,
  `queue_panel(Right)`.

## Tests

- `crates/core/src/compare.rs` (rows built as in `mask_question.rs`'s tests, `size: SizeView::Bytes`, a folder
  `SizeView::Unknown`), negative: `the_parent_row_is_never_selected`, `a_file_both_sides_have_is_not_selected_without_differ`,
  `a_date_unknown_on_one_side_selects_neither_copy` (`Date` and `Newer`), `newer_selects_neither_copy_of_one_date`,
  `a_folder_is_not_selected_without_folders_too`, `a_folder_both_sides_have_is_not_selected_whatever_its_size`
  (`folders`, `Size`, two `Counted` sizes that differ), `a_file_and_a_folder_of_one_name_are_not_a_pair` (left file
  `x`, right folder `x`, `folders` off → the left `x` selected, nothing on the right),
  `names_differing_in_case_are_one_name_when_case_is_ignored`, `a_choice_outside_the_options_is_refused`
  (`compare_question(default).check(Confirm, false, [differ = "bigger"])` → `AnswerError::BadValues`). Positive:
  `of_ten_common_files_the_eleventh_only_on_the_right_is_selected_alone`, `size_selects_both_copies_of_another_size`,
  `date_selects_both_copies_of_another_date`, `newer_selects_only_the_newer_copy`,
  `folders_too_selects_a_folder_the_other_side_lacks`, `names_differing_in_case_are_two_names_when_case_matters`,
  `a_link_is_compared_as_a_file`, `the_form_starts_from_the_options` (the default's view: title, the three fields with
  their labels, `differ` selected `newer`, `folders` off, `ignore-case` on, answers Compare then Cancel, default
  Confirm; then `CompareOptions { differ: None, folders: true, case: Match }` → `none`, on, off),
  `the_answered_form_gives_its_options` (Confirm with `differ` `size`, `folders` on, `ignore-case` off →
  `Some(CompareOptions { differ: Some(Size), folders: true, case: Match })`; Confirm with nothing sent → the
  default).
- `crates/engine/src/panels.rs`, negative: `select_only_leaves_out_the_parent_row_and_ids_not_listed`; positive:
  `select_only_replaces_the_selection_and_sets_the_status` (a toggled entry first; the cursor stays).
- `crates/engine/src/questions.rs`, negative: `a_compare_question_is_never_a_modules` (the `EngineQuestions` match
  refuses to ask for it, as for the mask).
- `crates/engine/tests/compare.rs` (`TREE`: `home/left/` holding `common-01.txt` … `common-10.txt` (1 byte each) and
  `home/right/` holding the same ten and `only-right.txt`; a helper opens the left panel on `left` and the right on
  `right` and waits for both `Ready`), negative: `cancel_selects_nothing` (no `PanelChanged` before the barrier),
  `an_answer_after_a_panel_moved_selects_nothing` (ask, open the left panel's parent, wait for `Ready`, answer Confirm
  → `QuestionClosed`, no selection in either panel), `nothing_differs_says_so_in_both_panels` (both panels on `left`
  → both `selected == 0`, status `core.panel.compared.none`), `shutdown_drops_a_waiting_compare_question` (ask,
  `shutdown()`, `answer_question` of its id → `UnknownQuestion`, no panic). Positive:
  `asks_the_compare_form_with_the_default_options` (`QuestionAsked`, title `core.question.compare.title`, the
  `differ` choice `newer`), `the_eleventh_file_only_in_the_right_panel_is_selected_alone` (Confirm with no values →
  the two `PanelChanged` before the barrier: left `selected == 0`, `core.panel.compared.none`; right `selected == 1`
  on `only-right.txt`, `core.panel.compared(count=1)`), `the_compare_replaces_both_selections` (`common-01.txt`
  selected first in the left panel → gone after the compare), `the_options_answered_are_kept_for_the_next_compare`
  (answer `differ` `size`, ask again → the form's `differ` is `size`).

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md`, "Questions": the engine's own questions are the mask dialog and the compare form; the
compare applies only while both panels show the folders it was asked about. "The panels": compare the panels (the core's
`compare_listings`, no IO; the options kept for the session, in memory).

## Commit

`feat(engine): compare the panels by the engine's own form`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- `CompareCase`, not `CaseRule` (ruling C11: `crates/core/src/volume.rs` exports `CaseRule { Sensitive, Insensitive }`
  from `lib.rs`); the design says so now.
- `Differ`, `CompareCase` and `CompareOptions` derive no serde or TS: nothing sends them (the design's derives
  dropped, its agent's call 26).
- `Panel::listed_rows` and `Panel::select_only` are born here; 03/03 and 03/05 reuse them.
