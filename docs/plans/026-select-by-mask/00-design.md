# 026 — Select by mask: design

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, operations,
modules, testing, sandbox, e2e, app, ui, docs

**Updated:** 2026-12-10 — approved by the user ("take the recommended decisions"): the agent's calls of the draft
became decisions; the "Implementation" written from the code at `0278810`, the plans and their steps.

## Intent

The user's task (translated): "I want the copy by mask to work differently. The selection key is `+`: the cursor is on
a file, I press `+`, a window asks for the mask, by default `*.<ext>` with the extension of the file under the cursor;
when the cursor is not on a file, `*.txt`. Take the mask out of the copy. Make it a separate small plan, a draft for
now." (the user, 2026-12-09, after checking plan 005 in its sandbox).

## Goals

1. **`+` selects by mask**: a small dialog asks for a mask and adds every entry it matches to the panel's selection;
   `-` asks the same way and removes the matches from the selection.
2. **A mask proposed from the cursor**: `*.<ext>` when the cursor is on a file with an extension, else `*.txt`; the
   proposal is selected in the field, so typing replaces it and Enter takes it as it is.
3. **The copy without a mask**: the copy's confirmation (plan [005](../005-first-operations/00-design.md)) loses its
   "only" field; what is copied is what is selected, or the cursor's entry.
4. **The status line** says how many entries the mask selected, and the panel's summary shows the new selection.

## Non-goals

- Every other selection command (all, none, invert, same extension, restore, Shift with the arrows), compare the
  panels, save and load a selection, folder sizes: plan [009](../009-selection-and-folder-sizes/00-design.md), which
  builds on this plan's command.
- Remembering the last masks: plan 009 (`recent.json`), which adds them to this dialog.
- Copying only the files of a whole tree that match a mask (what the copy's "only" field did inside the folders it
  copied): the search's results panel of plan [012](../012-search/00-design.md) finds them across a tree, `+` there
  selects them, the copy takes them.
- Rebinding the keys: plan [021](../021-commands/00-design.md).

## Design

### What exists

Space is the only selection command (`KeyCommand::ToggleSelect`, sent as `toggle_select`; `Panel::toggle_select` in
`crates/engine/src/panels.rs`). The core has `NamePattern` (plan 005: `*`, `?`, `;` between masks, `|` before
exclusions, a trailing `/` for folders only, case ignored), used by `CopyOptions::only`, which the copy's confirmation
fills from its `only` text field (`transfer_fields` in `crates/core/src/question.rs`).

### The command

- One IPC command `select_by_mask { panel, mode: MaskMode }`, `MaskMode = Add | Remove`, asks; the mask comes back
  as the answer of the dialog (`answer_question`, agent's call 1). The core parses the pattern into `NamePattern` (an
  invalid one is refused under the field with the core's text, the dialog stays, nothing changes) and the engine adds
  or removes every listed entry whose name matches; `..` never. Files only, unless the mask ends in `/` (folders) —
  the classic default. Plan 009 later folds the selecting into its `select { request }` as `ByMask`.
- **The proposal** is the core's: `mask_proposal(cursor: Option<&EntryView>) -> String` gives `*.<ext>` for a file
  with an extension and `*.txt` for anything else (a folder, `..`, a file with no extension, an empty panel). The UI
  shows it, never computes it.
- **The dialog** is a `Form` of plan [006](../006-dialogs/00-design.md): one text field holding the proposal, all of
  it selected; Enter selects, Escape cancels. The title says which: "Select by mask" or "Unselect by mask".

### Keys

`+` and keypad `+` select by mask; `-` and keypad `-` unselect by mask (the core's keymap; on a Mac keyboard `+` is
`⇧=`, so the keymap matches the character, not the key). Plan 009's ⌘= and ⌘- join them later.

### The copy without its mask

`CopyOptions::only` and the `only` field go; the copy's confirmation keeps the destination and verify. The executor's
filtering by mask (the walk that skips names and leaves no empty folder) is removed with its tests; the sandbox case
"a copy by mask *.txt creates no empty folder" is replaced by "a selection by mask, then a copy, takes only the
selected". `NamePattern` stays: this plan, search and compare use it.

### Testing

Negatives first: an invalid mask refused and nothing changes; a mask matching nothing selects nothing and says so;
`..` never selected; `-` on an empty selection changes nothing; a folder not selected by `*.txt`; the proposal for a
folder, `..`, a file without an extension and an empty panel is `*.txt`. Then: `*.jpg` proposed on `a.jpg` selects
every `.jpg`; `-` removes them; `*.txt;*.md`; `*|b*` excludes; a trailing `/` selects folders. The engine's tests, the
module harness for the copy without `only`, a sandbox case file `fixtures/sandboxes/select-by-mask.toml` with its
golden, e2e: `+`, Enter, the selection and the status line; `-`.

## Implementation

Written on 2026-12-10 from the code at `0278810` (plans 002–008 built). Every contract below is exact: a step that
needs a change to it changes it here first, in the same commit, and names it in its plan's conclusions. The agent's
calls this section takes are listed at the end.

### What exists and this plan changes

- **The selection**: `KeyCommand::ToggleSelect` bound to `Space` (`crates/core/src/keymap.rs`), `toggle_select`
  through the stack, `Panel::toggle_select` (`crates/engine/src/panels.rs`: the parent row ignored, then
  `refresh_status`, the status `core.panel.summary`). Nothing selects by name.
- **The keys**: the UI's `matches` (`app/ui/src/logic/use-keymap.ts`) compares `KeyboardEvent.key` and every modifier,
  Shift included, exactly: `⇧=` arrives as key `+` with Shift held, keypad `+` as key `+` without it.
- **The questions**: every question is the engine's (`QuestionQueue`, `crates/engine/src/questions.rs`); an asker is
  an operation or an action whose thread waits on a channel; the UI draws only `QuestionAsked` and answers with
  `answer_question`; `TextRule::Pattern` already refuses an unparsable mask under its field.
- **The copy's mask**: `CopyOptions::only`, the transfer's `only` field, and in the executor `mask()`,
  `kept_by_mask`, `holding`, `without_emptied_folders`, the masked walk of a move within one volume and
  `Acts::MoveWithin` (`crates/operations/src/executor/plan.rs`, `plan/select.rs`, `plan/confirm.rs`, `copy.rs`,
  `transfer.rs`).

### Where the code lives

| Crate / folder          | Files added or changed                                                                          |
| ----------------------- | ----------------------------------------------------------------------------------------------- |
| `commander-core`        | `mask_question.rs` (new: `MaskMode`, `MASK_FIELD`, `mask_proposal`, `mask_question`); `name_pattern.rs` (`selects`); `keymap.rs` (`SelectByMask`, four chords); `texts.rs`, `locales/en.json`; `operation.rs`, `question.rs` (the `only` field gone); `lib.rs` |
| `commander-engine`      | `masks.rs` (new: `MaskAsk`, `ask_mask`, `apply_mask`); `questions.rs` (`Asker::Mask`, a reply-less `Pending`, `Answered::reply`); `panels.rs` (`select_by_mask`, `cursor_entry`); `engine.rs` (`select_by_mask`, `answer_question`); `lib.rs`; `tests/select_by_mask.rs` |
| `commander-operations`  | the mask removed from `executor/plan.rs`, `plan/select.rs`, `plan/confirm.rs`, `copy.rs`, `transfer.rs` and their tests |
| `commander-sandbox`     | `case_file.rs` (`Step::SelectByMask`, `Step::UnselectByMask`), `checklist.rs`                  |
| `commander-e2e`         | `tests/sandboxes.rs` (`TESTED`, `CORE_FEATURES`), `tests/sandboxes/run.rs` (the two steps, the mask answer's end) |
| `commander-app`         | `commands.rs` (`select_by_mask`), `lib.rs`, `build.rs`, `capabilities/default.json`, `tests/bindings.rs` |
| `app/ui`                | `ipc/commands.ts`, `ipc/index.ts`, `logic/use-keymap.ts`, `test/questions.ts`; e2e `select-by-mask.spec.ts`, `fixtures/browse.ts`, `fixtures/questions.ts`, `screens.spec.ts`, `sandbox-cases.ts`, `sandboxes.spec.ts`, screenshots |
| `fixtures/sandboxes`    | `select-by-mask.toml` (new) and its goldens; `file-operations.toml` (case p5 replaced); every `.json` golden (the keymap) |

No new crate, no new dependency, no new port.

### The core (`commander-core`)

```rust
// crates/core/src/name_pattern.rs
impl NamePattern {
    /// Whether a selection by this pattern takes an entry: a file or a link when `matches` takes its name, a folder
    /// only when a folders-only mask (`…/`) of the includes matches it and no exclusion does; the parent row never.
    /// An exclusion alone (`|*.tmp`) takes every file it does not exclude and no folder.
    pub fn selects(&self, name: &str, kind: EntryKind) -> bool;
}

// crates/core/src/mask_question.rs (new; re-exported from lib.rs)
/// Whether a selection by mask adds the matches or takes them away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum MaskMode { Add, Remove }

/// The id of the mask dialog's one field.
pub const MASK_FIELD: &str = "mask";

/// The mask proposed from the cursor's entry: `*.<ext>` for a file with an extension holding none of `*`, `?`, `;`,
/// `|`; `*.txt` for anything else (a folder, a link, the parent row, a file without an extension, no cursor).
pub fn mask_proposal(cursor: Option<&EntryView>) -> String;

/// The mask dialog: a `Form` titled `core.question.select-by-mask.title` (Add) or
/// `core.question.unselect-by-mask.title` (Remove); one text field `mask` (label `core.field.mask.label`, hint
/// `core.field.mask.hint`, value `proposal`, `Selection::All`, `TextRule::Pattern`); Confirm labelled
/// `core.answer.select.label` or `core.answer.unselect.label` (no letter, `Tone::Normal`), then Cancel as a button;
/// the default Confirm. Built with `Question::built`, never fails.
pub fn mask_question(mode: MaskMode, proposal: &str) -> Question;

// crates/core/src/keymap.rs
pub enum KeyCommand {
    // … as today, then:
    /// Asks for a mask and selects (Add) or unselects (Remove) what it matches in the active panel.
    SelectByMask { mode: MaskMode },
}
// default_keymap(): after `Space`, `+` and `⇧+` → SelectByMask { mode: Add }; `-` and `⇧-` → SelectByMask { mode:
// Remove } (17 bindings). On the wire: `{"kind":"select-by-mask","mode":"add"}`.
```

**Dictionary keys** (`texts.rs` catalog and `locales/en.json`; the only new on-screen words):

| Constant                          | Key                                     | English                                                                                   |
| --------------------------------- | --------------------------------------- | ----------------------------------------------------------------------------------------- |
| `QUESTION_SELECT_BY_MASK_TITLE`   | `core.question.select-by-mask.title`    | Select by mask                                                                            |
| `QUESTION_UNSELECT_BY_MASK_TITLE` | `core.question.unselect-by-mask.title`  | Unselect by mask                                                                          |
| `ANSWER_SELECT_LABEL`             | `core.answer.select.label`              | Select                                                                                    |
| `ANSWER_UNSELECT_LABEL`           | `core.answer.unselect.label`            | Unselect                                                                                  |
| `FIELD_MASK_LABEL`                | `core.field.mask.label`                 | Mask                                                                                      |
| `FIELD_MASK_HINT`                 | `core.field.mask.hint`                  | Masks such as \*.txt; separate them with “;”, exclude with “\|”, end one with “/” for folders. |
| `PANEL_MASK_MATCHED` (plural on `count`) | `core.panel.mask.matched.one` / `.other` | “{mask}” matches {count} entry, {selected} selected / “{mask}” matches {count} entries, {selected} selected |
| `PANEL_MASK_NONE`                 | `core.panel.mask.none`                  | Nothing matches “{mask}”, {selected} selected                                             |

Step 02/01 removes `FIELD_ONLY_LABEL` (`core.field.only.label`) and `FIELD_ONLY_HINT` (`core.field.only.hint`).

### The engine (`commander-engine`)

```rust
// crates/engine/src/questions.rs
pub(crate) enum Asker {
    Operation(OperationId),
    Action(ActionId),
    /// The engine's own mask dialog: no thread waits; `answer_question` applies the answer.
    Mask(MaskAsk),
}
pub(crate) struct Pending { id, asker, question, reply: Option<SyncSender<Result<Reply, Unanswered>>> }
impl Pending {
    pub(crate) fn new(id, asker, question, reply: SyncSender<…>) -> Pending;   // unchanged for runs
    /// A question of the engine's own, answered under the lock: no one to wake.
    pub(crate) fn own(id: QuestionId, asker: Asker, question: Question) -> Pending;
}
impl Answered {
    /// The accepted reply; `None` for Cancel.
    pub(crate) fn reply(&self) -> Option<&Reply>;
}

// crates/engine/src/masks.rs (new)
/// What a mask dialog was asked for: the panel, the mode and the folder the panel showed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MaskAsk { pub(crate) panel: PanelId, pub(crate) mode: MaskMode, pub(crate) folder: Location }
/// Builds `mask_question(mode, &mask_proposal(cursor))` from the panel's cursor and pushes it as `Asker::Mask`
/// (`Pending::own`), its `QuestionAsked` queued when it is shown at once; after shutdown nothing is asked.
pub(crate) fn ask_mask(state: &mut State, panel: PanelId, mode: MaskMode) -> Result<(), CommandError>;
/// The answer of a mask dialog: when the panel still shows `ask.folder` and its listing is `Ready`, parses the
/// `MASK_FIELD` text (the field's rule already refused a bad one), `Panel::select_by_mask`, queues the panel; else
/// nothing changes.
pub(crate) fn apply_mask(state: &mut State, ask: &MaskAsk, reply: &Reply);

// crates/engine/src/panels.rs
impl Panel {
    /// The entry under the cursor.
    pub(crate) fn cursor_entry(&self) -> Option<&EntryView>;
    /// Adds (Add) or removes (Remove) every listed entry `pattern.selects`; the status says `mask` and how many it
    /// matched (`core.panel.mask.matched`, `count`, `mask`, `selected`) or that none did (`core.panel.mask.none`,
    /// `mask`, `selected`). The next command that refreshes the status (a cursor move, a toggle, a listing) brings the
    /// summary back.
    pub(crate) fn select_by_mask(&mut self, pattern: &NamePattern, mode: MaskMode, mask: &str);
}

// crates/engine/src/engine.rs
impl Engine {
    /// Asks for a mask with the proposal of `panel`'s cursor; returns once asked. The answer, through
    /// `answer_question`, selects or unselects what the mask matches and publishes the panel; Cancel changes nothing.
    pub fn select_by_mask(&self, panel: PanelId, mode: MaskMode) -> Result<(), CommandError>;
}
```

`answer_question` keeps its order: the queue checks the answer (`InvalidFields` for a bad mask, the dialog kept),
queues `QuestionClosed` and the next `QuestionAsked`; for `Asker::Mask(ask)` and an accepted reply it calls
`apply_mask` under the same lock (Cancel has no run to cancel); then wakes (a reply-less `Pending` wakes no one) and
sends the events, so the closed question and the changed panel are published before the command returns. A mask
dialog waits behind a shown question like any other; shutdown drops it with the rest.

### The command (`commander-app`) and the UI

```rust
// app/tauri/src/commands.rs
/// Asks for a mask and selects, or unselects, what it matches in `panel`.
#[tauri::command(async)]
pub(crate) fn select_by_mask(engine: State<'_, Engine>, panel: PanelId, mode: MaskMode) -> Result<(), Refusal>;
```

Registered after `toggle_select` in `lib.rs`'s handler, `build.rs`'s `COMMANDS` and the capability
(`allow-select-by-mask`); `MaskMode` listed in `tests/bindings.rs`; nineteen commands.

```ts
// app/ui/src/ipc/commands.ts: selectByMask: 'select_by_mask'
// app/ui/src/ipc/index.ts
export const selectByMask = (panel: PanelId, mode: MaskMode): Promise<void> => call('selectByMask', { mode, panel });
// app/ui/src/logic/use-keymap.ts, commandFor:
case 'select-by-mask': {
  return (): Promise<void> => selectByMask(active, command.mode);
}
```

**The dialog flow**: a key the keymap binds to `select-by-mask` sends `select_by_mask` on the active panel → the engine
pushes the mask `Form` → `QuestionAsked` → the UI's existing question view draws it (the proposal all selected) → Enter
sends `answer_question` with `mask` → a bad mask comes back `invalid-fields` under the field, the dialog stays; a good
one closes it (`QuestionClosed`) and the `PanelChanged` that follows carries the new selection, `selected`, and the
status line from the core's dictionary (`core.panel.mask.matched` or `.none`); Escape answers Cancel and nothing
changes. The UI computes nothing: no proposal, no match, no count. No new component.

### The copy without its mask

`CopyOptions { verify: bool }` (the struct and its `Default` stay); `transfer_fields(destination)` returns
`destination` and `verify`; `FIELD_ONLY_*` and their English go. In the executor: `mask()`, `kept_by_mask`,
`holding`, `without_emptied_folders` (and `hold` when nothing else calls it), `Acts::MoveWithin`, the `pattern`
branches of `plan()` (a move within one volume always renames its top items unwalked), `TransferValues.only`,
`ONLY_FIELD` and the mask comparison of `confirm` (a confirmed proposed destination ends the loop). `NamePattern`,
`PatternProblem` and `TextRule::Pattern` stay: the mask dialog uses them, and search and compare will.

### The sandbox cases

The case file gains two steps, `do = "select-by-mask"` and `do = "unselect-by-mask"`, each with `panel`
(`Step::SelectByMask { panel: Side }`, `Step::UnselectByMask { panel: Side }`): the runner calls
`Engine::select_by_mask(panel, Add|Remove)`, the step ends when the command returns (`End::Nothing`), and the next
`answer` step, answering the mask dialog, also ends when its command returns (the player's `masking` flag): the engine
publishes the closed question and the panel before `answer_question` returns. Report words: `select-by-mask left`,
`unselect-by-mask left`; checklist: "In the left panel, press `+` (select by mask)." and "… press `-` (unselect by
mask).". `select-by-mask` joins `CORE_FEATURES` and `TESTED`. The UI player presses `+` or `-` (the panel active after
its `cursor` step), checks `select_by_mask` was sent and the dialog shown; `caseAnswers` answers `selectByMask` in step
order over both kinds.

`fixtures/sandboxes/select-by-mask.toml`, every case in its own folder (`home/n<k>/`, `home/p<k>/`), each opened in the
left panel with the cursor set first. Negative: 1 an invalid mask (`*|a|b`) is refused under the field and Cancel then
selects nothing; 2 a mask matching nothing (`*.png`) selects nothing and says so; 3 `*.txt` selects neither the parent
row nor the folder `old.txt`, only `b.txt`; 4 `-` on an empty selection changes nothing; 5 Cancel selects nothing.
Positive: 1 on `a.jpg`, `+` then Enter selects `a.jpg` and `b.jpg`, not `c.txt`; 2 on a folder the proposal is
`*.txt`; 3 `+` with `*` then `-` on `a.jpg` with its proposal leaves `c.txt`; 4 `*.txt;*.md|b*` selects `a.txt` and
`c.md`; 5 `*/` selects the two folders and no file. Every case leaves the tree unchanged; the `.txt` golden proves the
selection (`selected=` and `status=` of each `panel-changed`).

`file-operations.toml`'s case p5 "a copy by mask *.txt creates no empty folder" becomes "a selection by mask, then a
copy, takes only the selected" (`home/p5/src/{a.txt,b.jpg,c.txt}` into `home/p5/dst`: `+` with `*.txt`, F5, confirm;
`dst/a.txt` and `dst/c.txt` there, `dst/b.jpg` absent).

### Tests (names; negative cases first)

- core `name_pattern.rs`: negative `selects_no_folder_without_a_folders_only_mask`, `selects_never_the_parent_row`,
  `an_exclusion_wins_over_a_folders_only_mask`; positive `selects_files_and_links_by_their_masks`,
  `selects_folders_by_a_trailing_slash`, `an_exclusion_alone_selects_every_other_file`.
- core `mask_question.rs`: negative `proposes_txt_for_a_folder_a_link_the_parent_row_and_no_cursor`,
  `proposes_txt_for_a_file_without_an_extension`, `proposes_txt_for_an_extension_holding_a_mask_character`,
  `a_bad_mask_is_refused_under_the_field`, `an_empty_mask_is_refused`; positive
  `proposes_the_cursor_files_extension`, `the_question_holds_the_proposal_all_selected`,
  `the_title_and_the_confirm_follow_the_mode`, `a_good_mask_is_answered_as_typed`,
  `mask_mode_is_kebab_case_on_the_wire`.
- core `keymap.rs`: negative `the_default_keymap_binds_no_chord_twice` (kept); positive
  `plus_and_shift_plus_select_by_mask`, `minus_and_shift_minus_unselect_by_mask`,
  `select_by_mask_is_tagged_on_the_wire`, the length test at 17.
- engine `panels.rs`: negative `a_mask_matching_nothing_selects_nothing_and_says_so`,
  `a_file_mask_selects_neither_the_parent_row_nor_a_folder`, `unselecting_from_an_empty_selection_changes_nothing`;
  positive `a_mask_adds_its_matches_to_the_selection`, `a_mask_removes_its_matches_from_the_selection`,
  `the_next_cursor_move_brings_the_summary_back`.
- engine `questions.rs`: negative `an_own_question_cancelled_has_no_reply_and_wakes_no_one`; positive
  `an_own_question_answered_gives_its_reply`.
- engine `tests/select_by_mask.rs`: negative `an_invalid_mask_is_refused_under_the_field_and_selects_nothing`,
  `cancel_selects_nothing`, `a_mask_answered_after_the_panel_moved_changes_nothing`,
  `shutdown_drops_a_waiting_mask_question`; positive `asks_with_the_cursor_files_extension`,
  `asks_txt_when_the_cursor_is_on_a_folder`, `the_answer_selects_and_publishes_the_panel_before_it_returns`,
  `remove_unselects_the_matches`, `a_mask_question_waits_behind_a_shown_question`.
- app `commands.rs`: positive `select_by_mask_asks_the_mask_question`.
- ui `ipc/index.test.ts`: positive `sends select_by_mask with the panel and the mode`; `logic/use-keymap.test.tsx`:
  negative `sends nothing for + while paused (a question is shown)`; positive `sends select_by_mask add for + and Shift and +`,
  `sends select_by_mask remove for -`.
- e2e `app/ui/e2e/select-by-mask.spec.ts`: negative `an invalid mask keeps the dialog with the problem under the
  field`, `Escape cancels and nothing is selected`; positive `+ asks with the core's proposal selected whole and Enter selects`,
  `keypad + asks the same`, `- asks to unselect by mask`; `screens.spec.ts`: `question-select-by-mask looks the same`.
- sandbox `case_file.rs`: negative `rejects_a_mask_step_without_its_panel`; positive `reads_the_mask_steps`;
  `checklist.rs`: positive `the_mask_steps_say_which_key`; e2e `the_select_by_mask_cases_hold`.
- operations: the mask tests removed (step 02/01 lists them), `planned` without a mask; negative
  `a_move_within_a_volume_never_walks_its_top_folder`, positive `a_copy_walks_every_entry_of_a_folder`. The copy of a
  selection is the module's and the engine's existing behaviour (the module's harness tests build
  `CopyOptions::default()` and keep proving it); the replaced case p5 proves it again on real files.

### Docs changed by the plan

`docs/architecture/README.md` (the operation's shapes without the mask; the executor's plan and move paragraphs
without it; "Questions": the engine's own mask dialog; "The keymap": `+` and `-`; "Commands": nineteen, with
`select_by_mask`), `docs/testing.md` ("Sandboxes": the two steps, the mask answer's end, `CORE_FEATURES`, the counts),
`docs/plans/009-selection-and-folder-sizes/00-design.md` (one line: the mask dialog is the engine's, `select_by_mask`
asks and `ByMask` will apply), `docs/plans/README.md` (026's row), this plan's readmes and conclusions.

### Plans

| #   | Plan                                                  | Steps | After | What                                                                    |
| --- | ----------------------------------------------------- | ----- | ----- | ----------------------------------------------------------------------- |
| 01  | [`01-select-by-mask`](./01-select-by-mask/readme.md)   | 4     | —     | the core's mask, the engine's dialog, the keys and command, the cases   |
| 02  | [`02-copy-without-mask`](./02-copy-without-mask/readme.md) | 2 | 01    | the copy's mask removed, case p5 replaced; the docs and the checkpoint |

Six steps, one commit each, in order: 01/01 core → 01/02 engine → 01/03 the IPC (keymap, command, bindings, UI, e2e,
the `.json` goldens' keymap) → 01/04 the case file → 02/01 the copy without its mask (it uses 01/04's steps for the
new p5) → 02/02 docs and `npm run pre-push`.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-09:

1. **`+` opens a mask dialog that selects**; the mask proposed is `*.<ext>` of the file under the cursor, else
   `*.txt`.
2. **The copy loses its mask**; it copies the selection.
3. **A small plan of its own**, before plan 009's other selection commands: 005 → 026 → 009.
4. **Copying only the matching files from inside a whole tree is given up** until search (plan 012) brings it back
   through its results panel.

The user's decisions of 2026-12-10 (the draft's agent's calls, on the user's instruction "take the recommended
decisions"):

5. `-` unselects by mask with the same proposal.
6. Files only unless the mask ends in `/`, as plan 009 already says.
7. A file without an extension proposes `*.txt`, as a folder does.
8. The keymap matches the `+` character, so both `⇧=` and keypad `+` work.
9. No mask history in this plan: plan 009 adds it.

## Agent's calls (to check)

1. **The mask comes back as the dialog's answer, not as an argument of the command**: `select_by_mask { panel, mode }`
   asks, `answer_question` carries the mask. The UI draws only the core's questions, so the dialog must be the
   engine's; a bad mask is then refused under the field by the existing `TextRule::Pattern` and the dialog stays, with
   no new refusal code. Plan 009 keeps the asking command and applies through `ByMask`.
2. **The engine's own question, answered under the lock**: `Asker::Mask(MaskAsk)` with a reply-less `Pending`; no
   thread waits on it, so nothing is spawned and nothing blocks; `answer_question` applies it before it returns.
3. **An answer applies only to the folder it was asked about**: if the panel moved, or is not `Ready`, nothing changes
   (as an action's navigation yields to the user's move).
4. **The status line says what the mask matched**: `“*.jpg” matches 2 entries, 2 selected` or `Nothing matches
   “*.png”, 0 selected`, for both modes (always true, also when the matches were already selected or not selected);
   it lasts until the next command refreshes the summary.
5. **Four chords**: `+` and `⇧+`, `-` and `⇧-`; the UI's exact modifier matching is kept (no special case for
   Shift), and a layout where `-` needs Shift works too.
6. **An extension holding `*`, `?`, `;` or `|` proposes `*.txt`**, so the proposal always parses and means the
   extension; a link proposes `*.txt` (a link has no extension in the core).
7. **`NamePattern::selects`** holds the selection's rule: files and links by the file rule, folders only by a
   folders-only mask, the parent row never; an exclusion alone selects every file it does not exclude.
8. **Two case-file steps**, `select-by-mask` and `unselect-by-mask`, and the answer to a mask dialog ends when its
   command returns; `select-by-mask` is a core feature with its own case file.
9. **The copy's removal comes after the case file**, so the replaced case p5 uses the new step in the same commit that
   removes the `only` field.
