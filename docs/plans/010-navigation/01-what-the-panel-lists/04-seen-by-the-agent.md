# 010/01/04 — Seen by the agent

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** control, sandbox, e2e, ui, docs

An agent connected to the window reads each panel's filter as the user sees it and filters a panel by a new tool,
`filter`; "Show hidden files" stays the user's (01/01). The sandbox learns two steps, `filter` and `quick-search`, and
the case file `navigation.toml` starts with the cases of this plan, negatives first, played by the runner and by an
agent alike. The design: [`../00-design.md`](../00-design.md), "The agent", "Test doubles and fixtures", "Tests by plan"
1; agent's call 18.

**After this step** `read_window` shows `filter: { quick, mask, leftOut }` on each panel, `filter(L, "rep")` filters the
left panel, and `the_navigation_cases_hold` passes, also played by an agent.

## Consumes

- 01/01: `PanelView.filter` (`FilterView`), `toggle-hidden` in `NOT_EXPOSED`, the `filter=` part of the `panel-changed`
  line. 01/02: `Engine::filter`, `FilterRequest`, `filter-by-mask` and `clear-filters` playing, `Asker::FilterMask`.
  01/03: `Engine::quick_search`.
- As built: `Tool`, `Field`, `Call`, `Player::finish`, `End::Nothing`, `Step`, `step_words`, the runner's
  `play_step`, `AgentRun`'s step table, `CORE_FEATURES`, `TESTED`, `assert_feature`, `fixtures/control/tools.json`.

## Files

- `crates/control/src/words.rs` (`FilterRead`, `PanelRead.filter`), `crates/control/src/words/tests.rs`,
  `crates/control/src/tools.rs`, `crates/control/src/tools/{reads,acts}.rs`, `crates/control/src/player.rs`
  (`Call::Filter`), `crates/control/src/protocol/tests.rs` (its golden), `fixtures/control/tools.json`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` (`core.agent.tool.filter`).
- `crates/sandbox/src/case_file.rs` (`Step::Filter`, `Step::QuickSearch`, their checks and tests),
  `crates/sandbox/src/checklist.rs` (their English lines).
- `crates/e2e/tests/it/sandboxes.rs` (`CORE_FEATURES`, `TESTED`, `the_navigation_cases_hold`),
  `crates/e2e/tests/it/sandboxes/run.rs` (the two steps, their words), `crates/e2e/tests/it/sandboxes/run/agent.rs`,
  `crates/e2e/tests/it/agent/{reads,acts}.rs`.
- `fixtures/sandboxes/navigation.toml` (new), `fixtures/sandboxes/golden/navigation.{txt,json}` (new).
- `app/ui/e2e/sandbox-cases.ts`, `app/ui/e2e/sandboxes.spec.ts`.
- `docs/testing.md`.

## Produces

### `read_window`

```rust
// crates/control/src/words.rs
/// A panel's filter as the window shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FilterRead { pub(crate) quick: Option<String>, pub(crate) mask: Option<String>, pub(crate) left_out: u32 }
```

`PanelRead` gains `filter: FilterRead`, after `stale`, from `view.filter`:
`"filter":{"quick":"rep","mask":null,"leftOut":12}`.

### The tool `filter`

- `Tool::Filter`, after `Tool::Select` in `Tool::ALL` (16 tools); name `filter`; fields
  `const FILTER: [Field; 2] = [PANEL, Field::required("text", Kind::Typed)]` (a text taken
  as typed, empty too: `Kind::Text` refuses an empty one); description "Filters a panel's rows as its
  quick filter does: the names holding the text, or those a mask matches when it has * or ?; folders are filtered
  too. An empty text clears it."; words `core.agent.tool.filter` (`AGENT_TOOL_FILTER`) “Filtered”.
- `Call::Filter { panel: PanelId, text: &'a str }` ("Sets `panel`'s quick filter to `text`; an empty one clears it.")
  plays `engine.filter(panel, FilterRequest::Quick { text: text.to_owned() })` and ends with `End::Nothing`: the rows
  are shown again under the lock before the call returns, with no listing.
- `acts::filter(session, panel, text, witness) -> Answered`: `play(session, Call::Filter { panel, text }, witness)`.
  `details` writes `panel`, `text` (the default branch).

### The sandbox's steps

```rust
// crates/sandbox/src/case_file.rs, Step
/// Type `text` in the quick filter of `panel` (an empty text clears it), as `filter` does.
Filter { panel: Side, text: String },
/// Type `text` in `panel` as the quick search takes it, the whole text at once.
QuickSearch { panel: Side, text: String },
```

TOML: `do = "filter"`, `do = "quick-search"`. The runner: `filter` plays `Call::Filter` (the agent's run sends the
tool `filter`); `quick-search` makes the panel active, calls `engine.quick_search` and writes the line
`    quick-search found=<true|false>` (the agent's run plays it on the session's player: no tool does it). Step words:
`filter left rep`, `quick-search left re`.

### The case file `fixtures/sandboxes/navigation.toml` (`feature = "navigation"`), its first cases

Negative:

1. "a quick text that is a broken mask shows only the parent row" (`filter` `*|a|b`; `left-out` all).
2. "hidden files off leave dot names out of the count and the selection" (a `.hidden` file; `setting`
   `core.panels.show-hidden` false; `key` `a` with `command` (select all); the status counts the shown rows).
3. "a quick search for a name no row holds leaves the cursor" (`quick-search` `zzz`, `found=false`).

Positive (the first changes the tree, which a negative case may not):

4. "an operation never sees an entry the filter leaves out" (`filter` `a`; select all; `run` `file-operations.copy` to
   the right panel, `answer confirm`; `after`: only the shown files in the destination, the others not copied).
5. "the quick filter keeps names holding the text and clears on leaving" (`filter` `rep`, then `open` a folder, then
   `parent`).
6. "the mask filter stays across folders and keeps every folder" (`command filter-by-mask`, `answer confirm` with
   `mask = "*.md"`, `open` a folder, `command clear-filters`).
7. "quick search goes to a name's start, then to a part" (`quick-search` `re`, then `port`).

Each case's tree lies in `home/<case>/`, as the other case files do; the golden is written once with `UPDATE_GOLDEN=1`
and read whole before it is committed.

### The Playwright replay

`SandboxStep` gains `(PanelStep & { readonly do: 'filter'; readonly text: string })` and
`(PanelStep & { readonly do: 'quick-search'; readonly text: string })`; both join `CORE_ONLY_STEPS`
(`sandbox-cases.ts`), and `sandboxes.spec.ts`'s switch on `step.do` lists both with the steps only the core's runner
plays (their screen flow is `filters.spec.ts`, 08/01).

## Tests

`crates/control/src/words/tests.rs`, positive: `a_panels_filter_is_read_in_its_own_words`. `protocol/tests.rs`:
`tools_list_is_its_golden` (rewritten). `crates/sandbox/src/case_file.rs`, negative:
`a_filter_step_without_a_panel_is_refused`; positive: `the_filter_and_quick_search_steps_are_read`.

`crates/e2e/tests/it/agent/reads.rs`, negative: `a_panel_without_a_filter_reads_it_empty`. Positive:
`the_filter_is_read_and_set_by_the_agent` (a `filter` call, then `read_window` gives `quick`, `leftOut`; an empty text
clears it; nothing of the tree changes). `crates/e2e/tests/it/agent/acts.rs`, negative:
`a_filter_on_a_panel_still_listing_changes_no_file`.

`crates/e2e/tests/it/sandboxes.rs`: `the_navigation_cases_hold`; `every_case_file_has_its_test` (`TESTED` gains
`navigation`); `every_sandbox_case_played_by_an_agent_gives_its_golden` covers the new file.

## Checks

- `cargo nextest run -p commander-control -p commander-sandbox`; `UPDATE_GOLDEN=1 cargo nextest run -p
  commander-control tools_list_is_its_golden`, then without it
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the new golden read whole, every other golden unchanged; then
  `npm run test:e2e:core`
- `npm run sandbox -- navigation` builds the sandbox and nothing outside it
- `npm run test:e2e:ui`, `npm run lint`, `npm run knip`

## Docs

- `docs/testing.md`: the steps `filter` and `quick-search` in the case file's table; `navigation` among the core's
  features.
- `docs/architecture/README.md`, the agent's part: `read_window`'s `filter`, the tool `filter`.

## Commit

`feat(control): an agent reads and sets the panel's filter; the navigation cases begin`

## Pre-flight

- The checklist's lines (`crates/sandbox/src/checklist.rs`): Filter “In the {side} panel, type `{text}` in the quick
  filter.” (an empty text: “clear the quick filter”), QuickSearch “In the {side} panel, type `{text}` (quick search).”
  The matches on `Step` in `checklist.rs`, `run.rs` (`step_words`, the play) and `run/agent.rs` (`tool_of`: `filter` is
  the tool `filter`; `quick-search` has no tool, played on the session's player) are exhaustive: each gains its arms.
- Case 2 turns "Show hidden files" off by a `setting` step: the agent's run plays a `setting` step on the player, as
  the user's (the agent may not turn it: `not-exposed`).
- `tools/list` holds sixteen tools after this step; 05/03 puts `pick` between `select` and `filter` (seventeen).
- `filter` ends with `End::Nothing` (gap 01-7): the rows are shown again under the lock before the call returns.
