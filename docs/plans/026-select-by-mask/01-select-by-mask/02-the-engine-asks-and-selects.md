# 026/01/02 — The engine asks and selects

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** engine, docs

The engine asks the mask dialog as a question of its own and applies the answer under its lock: `Engine::select_by_mask`
pushes `mask_question` with the proposal of the panel's cursor; `answer_question` checks the answer as for any question
(a bad mask stays under its field), then selects or unselects what the mask matches in the folder it was asked about and
publishes the panel, its status line saying what matched. No thread waits on this question, nothing is spawned. Nothing
calls the command yet: 01/03 wires it. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The
engine", "Tests": engine); decisions 5 and 6; agent's calls 2, 3 and 4.

## Consumes

01/01: `MaskMode`, `MASK_FIELD`, `mask_proposal`, `mask_question`, `NamePattern::selects`, `PANEL_MASK_MATCHED`,
`PANEL_MASK_NONE`. The engine as built: `QuestionQueue`, `Pending`, `Answered`, `Asker`
(`crates/engine/src/questions.rs`), `Engine::answer_question` and `change_panel` (`engine.rs`), `State` (`queue`,
`queue_panel`, `question_ids`, `questions`, `shut_down`), `Panel` (`panels.rs`: `entries`, `cursor`, `selected`,
`listing`, `status`, `location`, `refresh_status`).

## Files

- `crates/engine/src/questions.rs` — `Asker::Mask(MaskAsk)`; `Pending.reply: Option<SyncSender<…>>`; `Pending::own`;
  `wake` sends only when there is a sender; `Answered::reply`; two unit tests.
- `crates/engine/src/masks.rs` (new) — `MaskAsk`, `ask_mask`, `apply_mask`.
- `crates/engine/src/panels.rs` — `Panel::cursor_entry`, `Panel::select_by_mask` and their tests.
- `crates/engine/src/engine.rs` — `Engine::select_by_mask`; `answer_question`'s match on the asker.
- `crates/engine/src/lib.rs` — `mod masks;`.
- `crates/engine/tests/select_by_mask.rs` (new) — the integration tests below, on `support::engine_on`.

## Produces

```rust
// questions.rs
pub(crate) enum Asker { Operation(OperationId), Action(ActionId), Mask(MaskAsk) }
impl Pending {
    pub(crate) fn new(id: QuestionId, asker: Asker, question: Question,
                      reply: SyncSender<Result<Reply, Unanswered>>) -> Pending;     // unchanged signature
    /// A question of the engine's own, answered under the lock: no one to wake.
    pub(crate) fn own(id: QuestionId, asker: Asker, question: Question) -> Pending;
}
impl Answered {
    /// The accepted reply; `None` for Cancel.
    pub(crate) fn reply(&self) -> Option<&Reply>;
}

// masks.rs
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MaskAsk { pub(crate) panel: PanelId, pub(crate) mode: MaskMode, pub(crate) folder: Location }
pub(crate) fn ask_mask(state: &mut State, panel: PanelId, mode: MaskMode) -> Result<(), CommandError>;
pub(crate) fn apply_mask(state: &mut State, ask: &MaskAsk, reply: &Reply);

// panels.rs
impl Panel {
    pub(crate) fn cursor_entry(&self) -> Option<&EntryView>;
    pub(crate) fn select_by_mask(&mut self, pattern: &NamePattern, mode: MaskMode, mask: &str);
}

// engine.rs
impl Engine {
    /// Asks for a mask with the proposal of `panel`'s cursor; returns once asked. The answer, through
    /// `answer_question`, selects or unselects what the mask matches and publishes the panel; Cancel changes nothing.
    pub fn select_by_mask(&self, panel: PanelId, mode: MaskMode) -> Result<(), CommandError>;
}
```

- `ask_mask`: after shutdown returns `Ok(())` and asks nothing; else `folder` is the panel's `location()`, the
  question `mask_question(mode, &mask_proposal(panel.cursor_entry()))`, the id `QuestionId::new(state.question_ids
  .next()?)`, pushed with `Pending::own(id, Asker::Mask(MaskAsk { panel, mode, folder }), question)`; the
  `QuestionAsked` it returns is queued. `Engine::select_by_mask` locks, calls it, unlocks and sends the events.
- `answer_question`: unchanged up to the queued events; then `match answered.asker()`: `Operation` and `Action` as
  today on Cancel; `Mask(ask)` → `if let Some(reply) = answered.reply() { apply_mask(&mut state, ask, reply) }`
  (`answered` owns its pending question, so borrowing it never borrows the state); then `answered.wake()`, unlock,
  send.
- `apply_mask`: does nothing unless `state.panels.get(ask.panel).location() == &ask.folder` and the listing is
  `Ready`; the text is `reply.values.text(MASK_FIELD)`, trimmed; a text `NamePattern::parse` refuses (never: the
  field's rule refused it) does nothing; else `select_by_mask(&pattern, ask.mode, text)` and `queue_panel(ask.panel)`.
- `Panel::select_by_mask`: over `entries`, the ids of rows whose `pattern.selects(&view.name, view.kind)`; `Add`
  inserts them into `selected`, `Remove` removes them; `matched` is their count; the status is
  `core_text(PANEL_MASK_MATCHED).with("count", Count(matched)).with("mask", Text(mask)).with("selected",
  Count(selected.len()))`, or `core_text(PANEL_MASK_NONE).with("mask", …).with("selected", …)` when `matched == 0`.
  The cursor and the window do not move.

## Tests

- `questions.rs`, negative `an_own_question_cancelled_has_no_reply_and_wakes_no_one`; positive
  `an_own_question_answered_gives_its_reply` (pushed with `Pending::own`, answered Confirm → `reply()` is the
  checked reply; `wake()` returns the asker and does not panic).
- `panels.rs` (a panel listed with `a.jpg`, `b.jpg`, `c.txt`, the folder `old.txt` and, below the root, `..`),
  negative: `a_mask_matching_nothing_selects_nothing_and_says_so` (`*.png` → `selected` 0, status
  `core.panel.mask.none(mask=*.png, selected=0)`), `a_file_mask_selects_neither_the_parent_row_nor_a_folder`
  (`*.txt` → only `c.txt`), `unselecting_from_an_empty_selection_changes_nothing` (Remove `*.jpg` → 0 selected,
  status `core.panel.mask.matched(count=2, mask=*.jpg, selected=0)`). Positive:
  `a_mask_adds_its_matches_to_the_selection` (`c.txt` toggled first, then Add `*.jpg` → three selected, `count=2`),
  `a_mask_removes_its_matches_from_the_selection` (Add `*`, then Remove `*.jpg` → `c.txt` left),
  `the_next_cursor_move_brings_the_summary_back` (after a mask, `move_cursor(Next)` → `core.panel.summary`).
- `crates/engine/tests/select_by_mask.rs` (`TREE`: `home/a.jpg`, `home/b.jpg`, `home/c.txt`, `home/docs/`; both
  panels at `home`), negative: `an_invalid_mask_is_refused_under_the_field_and_selects_nothing` (answer `*|a|b` →
  `InvalidFields` under `mask`, the question still shown, then Cancel → `QuestionClosed`, no `PanelChanged` with a
  selection), `cancel_selects_nothing`, `a_mask_answered_after_the_panel_moved_changes_nothing` (ask, open `docs`,
  wait for its `Ready` listing, answer `*` → `QuestionClosed`, then no `PanelChanged` before the barrier, `docs`
  showing nothing selected),
  `shutdown_drops_a_waiting_mask_question` (ask, `shutdown()`, then `answer_question` of its id →
  `UnknownQuestion`, nothing selected, no panic: no thread was waiting on it). Positive: `asks_with_the_cursor_files_extension` (cursor on `a.jpg` → `QuestionAsked`, field
  value `*.jpg`, title `core.question.select-by-mask.title`), `asks_txt_when_the_cursor_is_on_a_folder`,
  `the_answer_selects_and_publishes_the_panel_before_it_returns` (cursor moved to `a.jpg`, answer Confirm with
  no values → the
  `PanelChanged` with `selected == 2` and status `core.panel.mask.matched` arrives with `QuestionClosed`, both before
  the barrier, no event after it), `remove_unselects_the_matches` (Add `*` → `selected == 3`, the folder `docs` not
  among them; Remove `*.jpg` → `selected == 1`, `c.txt`), `a_mask_question_waits_behind_a_shown_question`
  (a module's form shown first → the mask's `QuestionAsked` comes after that form is answered).

## Checks

- `cargo nextest run -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md`, "Questions": besides an operation and an action, the engine asks one question of its own,
the mask dialog: no thread waits on it, `answer_question` applies its answer under the lock before it returns, and it
applies only to the folder the panel showed when it was asked.

## Commit

`feat(engine): the mask dialog asked by the engine and its answer applied`
