# 009/03/02 — Compare's IPC and the `command` step

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** sandbox, e2e, app, ui, docs

The IPC change of the compare, whole in this commit: the command `compare_panels()` from the UI to
`Engine::compare_panels`; `compare-panels` in the keymap's `commandFor` (reached from the menu, the palette and any key
the user binds: it has no default key); the compare form's fixture, its UI flow and its screenshot. And the sandbox's
new step `do = "command"`, which plays a core command by its id as the menu or the palette would: the runner maps it
through `command_named` and `core_call` (here `ComparePanels`; 03/03 and 03/05 add theirs), the checklist says it, and
the UI's replay skips a case that holds one (the menu is native). No case file uses the step yet (`selection.toml` is
05/01's). The design: [`../00-design.md`](../00-design.md), "Implementation" ("The shell", "The UI", "The sandbox
cases"); agent's calls 10 and 18.

## Consumes

03/01: `Engine::compare_panels`, the compare form (`compare_question`, its field ids and texts). 01/01:
`KeyCommand::ComparePanels` (`{"kind":"compare-panels"}`) and the core command `compare-panels` (Selection 3, 0; name
`core.command.compare-panels.name`). 01/04: the runner's `core_call` and `CoreCall` as 01/04 left them. 02/04: `app/ui/e2e/selection.spec.ts` (created
there with "Space through a folder"). The stack as built: `app/tauri/src/{commands,lib}.rs`, `build.rs`,
`capabilities/default.json`, `tests/config.rs`; `app/ui/src/ipc/{commands,index}.ts`, `logic/use-keymap.ts`
(`commandFor`); `app/ui/src/test/questions.ts`; e2e `fixtures/questions.ts` (`questions`, `titles`, `openAsking`),
`screens.spec.ts` ("questions" list), `sandbox-cases.ts` (`SandboxStep`, `CORE_ONLY_STEPS`); the sandbox's
`case_file.rs` (`Step`, `CaseFileError`), `case_checks.rs`, `checklist.rs`; the runner `crates/e2e/tests/sandboxes/run.rs`
(`step_words`, `step_side`, `Player::play`, `press`, `ask_mask`, `masking`, `command_named`, `core_call`, `End`).

## Files

- `app/tauri/tests/config.rs` — `handler().len()` 33.
- `app/tauri/src/commands.rs` — `compare_panels` and its test; `app/tauri/src/lib.rs` — the handler, right before
  `ask_quit`; `app/tauri/build.rs` — `"compare_panels"` right before `"ask_quit"`; `app/tauri/capabilities/default.json`
  — `"allow-compare-panels"` right before `"allow-ask-quit"`. `tests/bindings.rs` unchanged (no new type on the wire).
- `app/ui/src/ipc/commands.ts` — `comparePanels: 'compare_panels'` (alphabetical); `app/ui/src/ipc/index.ts` —
  `comparePanels`; `app/ui/src/ipc/index.test.ts` — its test.
- `app/ui/src/logic/use-keymap.ts` — `case 'compare-panels'`; `app/ui/src/logic/use-keymap.test.tsx` — its test
  (the mocked core gains `comparePanels`).
- `app/ui/src/test/questions.ts` — `compareQuestion(id = 1): QuestionView`, the view `compare_question(default)`
  gives (body `form`, title `core.question.compare.title`, the choice `differ` with its four options and `selected:
  'newer'`, the checks `folders` off and `ignore-case` on, each with its label and no hint, Compare
  `core.answer.compare.label` with no letter, then Cancel; default Confirm), and the form's eleven English words (the
  keys of 03/01, `core.panel.compared.one`/`.other`/`.none` included) in its dictionary of core words, as in `en.json`.
- `app/ui/e2e/fixtures/questions.ts` — `questions.comparePanels` (`compareQuestion()`), `titles.comparePanels:
  'Compare the panels'`.
- `app/ui/e2e/selection.spec.ts` — the compare form's flow (below).
- `app/ui/e2e/screens.spec.ts` — `['question-compare', 'comparePanels', titles.comparePanels]` in the "questions"
  list; `app/ui/e2e/screenshots/screens.spec.ts/modern/question-compare-{chromium,webkit}.png` (new, looked at before
  the commit).
- `app/ui/e2e/sandbox-cases.ts` — `SandboxStep` gains `(PanelStep & { readonly command: string; readonly do:
  'command' })`; `CORE_ONLY_STEPS` gains `'command'`, its comment adding "or play a core command from the menu, which is
  native". `effective` unchanged: these commands have no default key, so a case reaches them only by a `command` step,
  which makes the case core-only.
- `crates/sandbox/src/case_file.rs` — `Step::Command { panel: Side, command: String }` (after `RunCommand`);
  `CaseFileError::BadCommand { case: String, command: String }`; tests.
- `crates/sandbox/src/case_checks.rs` — `check_commands`: every `command` step names a core command
  (`core_commands()`'s ids); called from `check` after `check_outputs`.
- `crates/sandbox/src/checklist.rs` — the step's line; a test.
- `crates/e2e/tests/sandboxes/run.rs` — `step_words`, `step_side`, `Player::play` for `Step::Command`;
  `CoreCall::ComparePanels`; `core_call`'s arm; `Player::command`; `masking` renamed `own_question` (the mask dialog or
  the compare form is shown: its answer ends when its command returns).

## Produces

```rust
// app/tauri/src/commands.rs
/// Asks the compare form; its answer selects in both panels what differs.
#[tauri::command(async)]
pub(crate) fn compare_panels(engine: State<'_, Engine>) -> Result<(), Refusal> {
    engine.compare_panels().map_err(|error| error.refusal())
}
```

```ts
// app/ui/src/ipc/index.ts
/** Asks the compare form; the answer selects, in both panels, what the other one lacks or what differs. */
export const comparePanels = (): Promise<void> => call('comparePanels');
// app/ui/src/logic/use-keymap.ts, commandFor
case 'compare-panels': {
  return (): Promise<void> => comparePanels();
}
```

```rust
// crates/sandbox/src/case_file.rs
pub enum Step { /* … */
    /// Choose a core command from the menu on `panel` (made active first): the runner calls what the menu would.
    Command {
        /// The panel.
        panel: Side,
        /// A core command's id, as `bind` names one (`compare-panels`); checked when the file is read.
        command: String,
    },
}
pub enum CaseFileError { /* … */
    /// A `command` step names no core command.
    #[error("case `{case}`: `{command}` is not a core command")]
    BadCommand { case: String, command: String },
}
```

- Wire form in a case file: `{ do = "command", panel = "left", command = "compare-panels" }`; in the golden JSON's
  steps `{"do":"command","panel":"left","command":"compare-panels",…}`.
- Checklist line: `In the left panel, choose “<name>” from the menu.`, `<name>` the English of
  `core.command.<command>.name` from `core_dictionary(&Locale::english())` (the id itself when the dictionary has none):
  `In the left panel, choose “Compare the panels…” from the menu.`
- Runner: `step_words` → `command left compare-panels`; `step_side` → `Some(panel)`; `play` →
  `self.command(*panel, command)`:

```rust
/// Plays a core command as the menu would on `side`'s panel, made active first: `command_named` gives its
/// `KeyCommand`, `core_call` what to call; a command with no core call calls nothing.
fn command(&mut self, side: Side, command: &str) -> Result<(), String>;
enum CoreCall<'a> { /* … */ ComparePanels }
// core_call: KeyCommand::ComparePanels => CoreCall::ComparePanels
// press and command share one `call(&mut self, side: Side, call: CoreCall<'_>)`, split out of `press`:
// CoreCall::ComparePanels => { let result = self.engine.compare_panels(); self.own_question = result.is_ok();
//                              self.finish(result, &End::Nothing) }
```

  A `bind` command id with a dot is an action: `command` refuses it (`"`{command}` is an action: use a `run` step"`);
  `check_commands` refuses it when the file is read. The `answer` step ends at `End::Nothing` while `own_question`
  (was `masking`), as for the mask dialog.

## Tests

- `app/tauri/src/commands.rs`, positive `compare_panels_asks_the_compare_form` (ready snapshot, the command → `Ok`, the
  snapshot's `question` has the fields `differ`, `folders`, `ignore-case`).
- `app/tauri/tests/config.rs`: the four spellings agree, at 33.
- `app/ui/src/ipc/index.test.ts`, positive `sends compare_panels`.
- `app/ui/src/logic/use-keymap.test.tsx`, negative `runs nothing for compare-panels while paused`; positive
  `sends compare_panels for the menu's compare-panels` (`runCommand({ kind: 'compare-panels' })`).
- `app/ui/e2e/selection.spec.ts` (the left panel on `notes.txt`; `comparePanels` answered with
  `asked(questions.comparePanels)`), `describe('negative cases')`: `Escape on the compare form selects nothing` (Cancel
  sent, the dialog gone, no row `[data-selected]`); `describe('positive cases')`: `the menu's compare asks the form and
  Enter compares` (a `menu-activated` event of the menu item whose command is `compare-panels`, as `menu.spec.ts` pushes one →
  `compare_panels` sent; the dialog titled
  “Compare the panels” shows “Also select” on “The newer file”, “Folders too” off, “Ignore case” on; Enter →
  `answer_question` with Confirm; the mocked answer pushes `closed(1)` and a `panel-changed` with `notes.txt` selected
  and the status `core.panel.compared` (count 1) → the row `[data-selected]` and the status line “1 entry differs from
  the other panel”), `the choice and the boxes are sent as set` (arrow keys on the choice to “Files of another size”,
  Space on “Folders too” → `answer_question` values `differ: 'size'`, `folders: true`, `ignore-case: true`).
- `app/ui/e2e/screens.spec.ts`: `question-compare looks the same`.
- `crates/sandbox/src/case_file.rs`, negative: `a_command_step_without_a_command_is_refused`,
  `a_command_step_naming_no_core_command_is_refused` (`command = "compare"` → `BadCommand`),
  `a_command_step_naming_an_action_is_refused` (`command = "demo.hello"` → `BadCommand`); positive:
  `reads_a_command_step`.
- `crates/sandbox/src/checklist.rs`, positive `a_command_step_names_the_command_in_english` (the line above);
  `every_step_and_expectation_has_its_sentence` (kept) covers the new step.
- The runner: no case file plays the step yet; `npm run test:e2e:core` passes with every golden unchanged.

## Checks

- `cargo nextest run -p commander-sandbox -p commander-app`, `cargo nextest run -p commander-e2e --test sandboxes`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` → no change to `bindings.generated.ts`
- `npm run test:e2e:core` (every golden unchanged)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/logic` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:update --workspace app/ui` for the new screenshot only (look at both images), then
  `npm run test:e2e:ui` (every other screenshot unchanged)

## Docs

`docs/architecture/README.md`, the layer line and "Events and commands": thirty-three commands, `compare_panels` (no
argument: it asks; the answer comes back through `answer_question`). `docs/testing.md`, "Sandboxes": the step `do = "command"` (`panel`,
`command`: a core command's id) plays what the menu would; the checklist names the command in English; the UI's replay
skips a case that holds one, as for `bind` or `setting`.

## Commit

`feat(app): compare the panels from the menu and the palette`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- 33 commands after this step (ruling C3): `tests/config.rs` asserts 33.
- `call(side, CoreCall)` takes every arm of `press`, the sizing ones of 02/04 included, with their ends and their
  `settling` (set inside `call` before `SizeFolders`, `CountEntries` and Space's `ToggleSelect`, cleared after
  `finish`), so a `command` step of `size-selected-folders`, `size-all-folders` or `count-entries` (05/01) ends at
  `End::Settled` as the key does; `cancel-sizing` ends at `End::Nothing`.
- A core command with no core call in the runner (`show-breakdown`, the UI's own) calls nothing and writes nothing;
  no case uses one.
- `app/ui/e2e/selection.spec.ts` exists (02/04): this step adds its compare flow, never re-creates it (ruling C8);
  the screenshot `question-compare` is taken here once.
