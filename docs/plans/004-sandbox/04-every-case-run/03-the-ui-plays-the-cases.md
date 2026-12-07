# 004/04/03 — The UI plays the same cases

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** e2e, ui, repo, docs

The runner of step 01 also writes what the core answered to each case — every folder a panel showed, each step's
events but `panel-changed`, each refusal — to `fixtures/sandboxes/golden/<feature>.json`. The UI's end-to-end tests
read those files and play every case on the mocked core as a person would: a click, a double-click, `Backspace`,
`Space`, the action bar's button; and they check that what the core answered is on the screen. One set of cases for
the core and the screen, with no TOML reader in Node and no new dependency. The design:
[`../00-design.md`](../00-design.md), "Autotests and e2e", "Implementation" ("The UI's answers", "The UI e2e from the
same cases"); decision 2 and agent's call 17 of the design; agent's calls 6, 7 and 8 of [the plan](./readme.md).

## Consumes

Step 04/01: `run.rs` (`run_feature`, the case loop, the barrier), the goldens' convention. Step 03/02: `AppInfo.build`
(the fixtures' `appInfo`). Plan 01: `Step` and `CaseKind` (`Serialize`, `do`-tagged, kebab-case). Plan 002/003: the IPC
types (`Event`, `EntryView`, `ActionView`, `KeyBinding`, `Refusal` — `Serialize` as the IPC sends them),
`e2e/core-mock.ts` (`mockCore`, `answering`, `refusing`, `coreCalls`), `e2e/open-browse.ts` (`openBrowse` with
`options.snapshot`, `commandNames`), `e2e/fixtures/browse.ts` (`browseSnapshot`, `panelView`, `dictionary`), the rows as
`getByRole('option')` of a panel's `region` (`e2e/mouse.spec.ts`).

## Files

- `crates/e2e/Cargo.toml` — `[dev-dependencies]` gain `serde.workspace = true` (the JSON's derive); `Cargo.lock`
  follows.
- `crates/e2e/tests/sandboxes/run.rs` — the JSON types below; `run_feature` returns both reports.
- `crates/e2e/tests/sandboxes.rs` — `the_panels_cases_hold` and `the_demo_cases_hold` compare both goldens.
- `fixtures/sandboxes/golden/panels.json`, `fixtures/sandboxes/golden/demo.json` (new) — written by
  `UPDATE_GOLDEN=1 npm run test:e2e:core`, read before the commit.
- `.prettierignore` — `fixtures/sandboxes/golden` (agent's call 8 of the plan).
- `app/ui/e2e/core-mock.ts` — `inSequence` and its handling in the page.
- `app/ui/e2e/sandbox-cases.ts` (new) — the reader and the answers.
- `app/ui/e2e/sandboxes.spec.ts` (new) — the tests below.
- `docs/architecture/modules.md`, `docs/testing.md`, `docs/dependencies.md` — below.

## Produces

```rust
// run.rs
pub(crate) struct FeatureRun { pub(crate) report: String, pub(crate) answers: String }
pub(crate) fn run_feature(feature: &str) -> Result<FeatureRun, String>;   // replaces step 01's signature

#[derive(Serialize)] #[serde(rename_all = "camelCase")]
struct UiCases { feature: String, now: u64, cases: Vec<UiCase> }
#[derive(Serialize)] #[serde(rename_all = "camelCase")]
struct UiCase { name: String, kind: CaseKind, actions: Vec<ActionView>, keymap: Vec<KeyBinding>,
                folders: BTreeMap<String, Vec<UiEntry>>, steps: Vec<UiStep> }
/// A row as the core lists it, without its id (listing-scoped) and its selection.
#[derive(Serialize)] #[serde(rename_all = "camelCase")]
struct UiEntry { name: String, kind: EntryKind, size: Option<ByteSize>, modified: Option<Timestamp>,
                 hidden: bool, extension: Option<String> }
#[derive(Serialize)] #[serde(rename_all = "camelCase")]
struct UiStep { #[serde(flatten)] step: Step, folder: String, events: Vec<Event>, refusal: Option<Refusal> }
```

- `actions` and `keymap` are the engine's snapshot's once both panels are ready; `folders` holds, by the folder's
  segments joined with `/` (`home`, `home/photos`), the rows of the first `Ready` `panel-changed` of each folder a
  panel showed, the parent row included, in the core's order; `folder` is the step's panel's folder after the step;
  `events` every recorded event of the step but `panel-changed`, as serde writes them for the IPC; `refusal` the
  refused command's `Refusal`.
- The file is `serde_json::to_string_pretty` plus a final newline. A case whose serialized steps hold the temporary
  folder's path fails ("a golden would hold a path of this machine").

```ts
// e2e/core-mock.ts
type Sequenced = { readonly sequence: readonly Scripted[]; readonly sequenced: true };
/** A command answered by each answer in turn; once they are used up, the last one again. */
export const inSequence = (...answers: readonly Scripted[]): Sequenced;

// e2e/sandbox-cases.ts
export type SandboxEntry = Omit<EntryView, 'id' | 'selected'>;
type StepCore = {
  readonly events: readonly Event[];
  readonly folder: string;
  readonly panel: PanelId;
  readonly refusal: null | Refusal;
};
export type SandboxStep = StepCore &
  (
    | { readonly do: 'activate' }
    | { readonly do: 'cursor'; readonly name: string }
    | { readonly do: 'open'; readonly name: string }
    | { readonly do: 'parent' }
    | { readonly do: 'run'; readonly action: string }
    | { readonly do: 'select'; readonly names: readonly string[] }
  );
export type SandboxCase = {
  readonly actions: readonly ActionView[];
  readonly folders: Readonly<Record<string, readonly SandboxEntry[]>>;
  readonly keymap: readonly KeyBinding[];
  readonly kind: 'negative' | 'positive';
  readonly name: string;
  readonly steps: readonly SandboxStep[];
};
export type SandboxCases = { readonly cases: readonly SandboxCase[]; readonly feature: string; readonly now: number };

/** Every `fixtures/sandboxes/golden/*.json`, by feature name (`readdirSync`, `readFileSync`). */
export const sandboxCases = (): readonly SandboxCases[];
/**
 * A folder's `PanelView`, by `panelView()` of `e2e/fixtures/browse.ts`: `segments` from the key split on `/`, its
 * rows with ids by position (1, 2, …), the cursor on the first row, `parent: false` (the JSON's rows already hold
 * the parent row).
 */
export const folderView = (sandboxCase: SandboxCase, folder: string): PanelView;
/**
 * The `hello` answer: both panels on `home`, the left active, the case's actions and keymap; zones, locale and theme
 * as `browseSnapshot()`.
 */
export const caseSnapshot = (sandboxCase: SandboxCase): Snapshot;
/**
 * The answers of the case's steps, a sequence per command in step order: `openEntry` (`open`), `openParent`
 * (`parent`), `toggleSelect` (one per name of `select`), `runAction` (`run`) — each a refused step's
 * `refusing(refusal)`, an `open` or `parent` `answering(null, [panel-changed of folderView(step.folder), …events])`,
 * the others `answering(null, events)`. `moveCursor` and `activatePanel` are answered `null` every time: a click on a
 * row also sends both.
 */
export const caseAnswers = (sandboxCase: SandboxCase): Parameters<typeof mockCore>[1];
```

## Tests

`e2e/sandboxes.spec.ts`: for every file of `sandboxCases()`, its negative cases in `test.describe('negative cases')`
and its positive cases in `test.describe('positive cases')`, one test each named `<feature>: <case name>`. Each opens
the app with `openBrowse(page, caseAnswers(c), { snapshot: caseSnapshot(c) })`, checks the left panel's rows hold the
names of `folders.home` in order, then plays each step on the step's panel:

- `cursor`: a click on the row named; `commandNames` gains `move_cursor`.
- `open`: a double-click on the row named; with a refusal or an `open-failed` among its events, the notice line
  (`role="status"`) is visible and the rows are unchanged; otherwise the rows are those of `folders[step.folder]`.
- `parent`: `Backspace` in the panel's list; the rows are those of `folders[step.folder]`.
- `select`: per name, a click on the row and `Space`; `commandNames` gains `toggle_select`.
- `activate`: a click on the panel; `commandNames` gains `activate_panel`.
- `run`: a click on the action bar's button of the action (its label from the case's `actions`); a `module-shows`
  among the events: a dialog is visible holding the name of each item of its list, or its text; an `action-failed`
  or a refusal: the notice line is visible.

No screenshot. Every wait is Playwright's `expect` on the screen, never a fixed delay.

`panels` and `demo` give, with the case files of plan 01:
`panels: a folder that cannot be read keeps the panel where it was`, `panels: the parent row cannot be selected`,
`demo: a peek at a file shows that it is not a folder and changes nothing` (negative);
`panels: folders come before files, each in name order`, `panels: a folder is opened and left by its parent row`,
`panels: sizes and ages are shown as the case gives them`, `demo: a peek lists a folder's entries with their sizes`
(positive), each in WebKit and Chromium.

## Checks

- `npm run test:e2e:core`, and once with `UPDATE_GOLDEN=1`, the two `.json` goldens read (no temporary path, no id)
  and no `.txt` golden changed
- `npx prettier --check .` leaves `fixtures/sandboxes/golden/` alone
- `npx playwright test e2e/sandboxes.spec.ts` (in `app/ui`), then `npm run test:e2e:ui` (no screenshot changes)
- `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run check:machete`

## Docs

- `docs/architecture/modules.md`: the case-file section (owned by 04/02) names `fixtures/sandboxes/golden/<id>.json`
  beside the `.txt`.
- `docs/testing.md`, "Sandboxes" (owned by 01/03): the `.json` goldens (written by the same run, left alone by
  Prettier), the UI's answers (`app/ui/e2e/sandbox-cases.ts`, `inSequence`, `sandboxes.spec.ts`); the kinds' row
  "Sandbox cases" (04/01's) gains its UI cell, `app/ui/e2e/sandboxes.spec.ts`.
- `docs/dependencies.md`: `serde`'s "Used by" gains "e2e (tests)".
- 04/04 checks these and completes the counts.

## Commit

`test(e2e): the UI plays every sandbox case on the core's own answers`
