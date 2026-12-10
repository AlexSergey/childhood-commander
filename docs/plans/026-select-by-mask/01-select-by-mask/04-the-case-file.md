# 026/01/04 — The case file

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** sandbox, e2e, ui, docs

The selection by mask proved in the sandbox, as every feature a person can try is (rules, 6): the case file learns two
steps, `select-by-mask` and `unselect-by-mask`; the runner plays them on the engine and ends the answer to the mask
dialog when its command returns; `fixtures/sandboxes/select-by-mask.toml` holds the cases, negatives first, with its
goldens; `select-by-mask` is a feature of the core; the UI plays the same cases by `+`, `-` and the keyboard. The
design: [`../00-design.md`](../00-design.md), "Implementation" ("The sandbox cases", "Tests": sandbox); agent's call 8.

## Consumes

01/02: `Engine::select_by_mask`. 01/03: the keymap's `+` and `-`, `select_by_mask` in the UI's `ipc/`, the `.json`
goldens with the new keymap. Plan 004/005: `Step`, `Side`, `CaseFile`, the checklist (`crates/sandbox/src/checklist.rs`),
the runner (`crates/e2e/tests/sandboxes/run.rs`: `Player::play`, `End`, `step_words`, `step_side`, `finish`), the UI
player (`app/ui/e2e/sandbox-cases.ts`: `SandboxStep`, `caseAnswers`, `turns`; `app/ui/e2e/sandboxes.spec.ts`: `play`,
`answer`, `expectSent`, `expectQuestion`, `askedIn`).

## Files

- `crates/sandbox/src/case_file.rs` — `Step::SelectByMask { panel: Side }`, `Step::UnselectByMask { panel: Side }`
  (serde: `do = "select-by-mask"`, `do = "unselect-by-mask"`); the repository test's list gains `select-by-mask`
  (`["demo", "file-operations", "panels", "select-by-mask"]`); tests.
- `crates/sandbox/src/checklist.rs` — the two lines; a test.
- `crates/e2e/tests/sandboxes/run.rs` — `Player.masking: bool`; `play`: `SelectByMask`/`UnselectByMask` call
  `self.engine.select_by_mask(panel_of(*panel), MaskMode::Add|Remove)`, set `masking` when it is `Ok`, and end with
  `End::Nothing`; `Answer` ends with `End::Nothing` while `masking`, which an accepted answer or Cancel clears (a
  refused answer keeps the dialog, so `masking` stays for the next `answer`), else as today; `step_words`
  (`select-by-mask left`, `unselect-by-mask left`); `step_side` (`Some(*panel)`); `Player { masking: false, … }` in
  `run_case`.
- `crates/e2e/tests/sandboxes.rs` — `TESTED = ["demo", "file-operations", "panels", "select-by-mask"]`,
  `CORE_FEATURES = &["panels", "select-by-mask"]`, `the_select_by_mask_cases_hold`.
- `fixtures/sandboxes/select-by-mask.toml` (new), `fixtures/sandboxes/golden/select-by-mask.{txt,json}` (new, written
  by `UPDATE_GOLDEN=1`).
- `app/ui/e2e/sandbox-cases.ts` — `SandboxStep` gains `(PanelStep & { readonly do: 'select-by-mask' })` and
  `(PanelStep & { readonly do: 'unselect-by-mask' })`; `turns` takes the step kinds as a list
  (`turns(['open'], opened)`, …) so `selectByMask` is answered over both kinds in step order
  (`['selectByMask', turns(['select-by-mask', 'unselect-by-mask'], ran)]`); its doc comment names it.
- `app/ui/e2e/sandboxes.spec.ts` — `play`: `case 'select-by-mask'` presses `Shift+Equal` (the key `+`; Playwright
  reads a bare `+` as its chord separator) and `case 'unselect-by-mask'` presses `Minus` (one shared helper), then `expectSent(page, before, 'select_by_mask')`, `expectNotice(page, failure)` and, when
  the step asked, `expectQuestion(page, asked)`.

## Produces

The case file (`feature = "select-by-mask"`), each case opening its own folder in the left panel, setting the cursor,
then the steps named; `after` checks the files still there with their text:

| #  | Kind     | Name                                                         | Tree (`home/…/`)                       | Steps after `open`, `cursor`                                       |
| -- | -------- | ------------------------------------------------------------ | -------------------------------------- | ------------------------------------------------------------------ |
| n1 | negative | an invalid mask is refused and selects nothing               | `a.txt`, `b.txt`                       | cursor `a.txt`; `select-by-mask`; `answer confirm {mask="*\|a\|b"}` (refused under `mask`); `answer cancel` |
| n2 | negative | a mask matching nothing selects nothing and says so          | `a.txt`                                | cursor `a.txt`; `select-by-mask`; `answer confirm {mask="*.png"}`  |
| n3 | negative | a file mask selects neither the parent row nor a folder      | folder `old.txt/`, `b.txt`             | cursor `b.txt`; `select-by-mask`; `answer confirm` (`*.txt`): only `b.txt` |
| n4 | negative | unselecting from an empty selection changes nothing          | `a.txt`                                | cursor `a.txt`; `unselect-by-mask`; `answer confirm`               |
| n5 | negative | Cancel on the mask dialog selects nothing                    | `a.jpg`                                | cursor `a.jpg`; `select-by-mask`; `answer cancel`                  |
| p1 | positive | on a.jpg, + then Enter selects every .jpg                    | `a.jpg`, `b.jpg`, `c.txt`              | cursor `a.jpg`; `select-by-mask`; `answer confirm` (`*.jpg`: 2)    |
| p2 | positive | not on a file the proposal is *.txt                          | folder `docs/`, `a.txt`, `b.md`        | cursor `docs`; `select-by-mask`; `answer confirm` (`*.txt`: 1)     |
| p3 | positive | - unselects what the mask matches                            | `a.jpg`, `b.jpg`, `c.txt`              | cursor `a.jpg`; `select-by-mask`; `answer confirm {mask="*"}` (3); `unselect-by-mask`; `answer confirm` (`*.jpg`: `c.txt` left) |
| p4 | positive | several masks and an exclusion                               | `a.txt`, `b.txt`, `c.md`, `d.jpg`      | cursor `a.txt`; `select-by-mask`; `answer confirm {mask="*.txt;*.md\|b*"}` (`a.txt`, `c.md`) |
| p5 | positive | a trailing slash selects folders                             | folders `docs/`, `pics/`, `a.txt`      | cursor `a.txt`; `select-by-mask`; `answer confirm {mask="*/"}` (the two folders) |

A folder alone is laid out with `[[case.dir]]`. Every case leaves the tree unchanged ("tree unchanged"); the `.txt`
golden proves each selection by the `panel-changed` after the answer (`selected=<n>` and
`status=core.panel.mask.matched(count=…, mask=…, selected=…)` or `core.panel.mask.none(…)`).

## Tests

- `crates/sandbox/src/case_file.rs`, negative `rejects_a_mask_step_without_its_panel` (`do = "select-by-mask"` alone →
  refused, the message names `panel`); positive `reads_the_mask_steps` (both kinds read into their variants),
  `every_case_file_of_the_repository_is_valid` (the list with `select-by-mask`).
- `crates/sandbox/src/checklist.rs`, positive `the_mask_steps_say_which_key` ("In the left panel, press `+` (select by
  mask)." and "In the right panel, press `-` (unselect by mask).").
- `crates/e2e/tests/sandboxes.rs`, positive `the_select_by_mask_cases_hold`; `every_case_file_has_its_test` and
  `every_registered_module_has_a_case_file` pass with the new feature.
- `app/ui/e2e/sandboxes.spec.ts` plays the ten new cases (`select-by-mask: …`) with the others.

## Checks

- `cargo nextest run -p commander-sandbox`
- `npm run test:e2e:core` (fails only for the missing goldens), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the two new
  goldens read (every case "tree unchanged", the selections as in the table), no other golden changed, then
  `npm run test:e2e:core` again
- `npm run test:e2e:ui`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run sandbox -- select-by-mask` once (into the ignored `sandbox/`): its `EXPECTED.md` lists the ten cases with
  the `+` and `-` lines

## Docs

`docs/testing.md`, "Sandboxes": the steps `select-by-mask` and `unselect-by-mask` (`panel`; the runner calls
`select_by_mask`, the UI presses `+` or `-`); an answer to the mask dialog ends when its command returns; the
`CORE_FEATURES` line names `panels` and `select-by-mask`.

## Commit

`feat(sandbox): the select-by-mask steps and cases`
