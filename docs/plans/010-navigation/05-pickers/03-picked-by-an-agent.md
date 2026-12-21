# 010/05/03 — Picked by an agent

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** control, sandbox, e2e, ui, docs

An agent connected to the window reads the open picker in `read_window`, opens one by `run_command` (`show-history`,
`show-recent`, `show-places`, `show-places-left`, `show-places-right`) and picks an item by its label with the tool
`pick`; the sandbox plays the same through a `pick` step. The design: [`../00-design.md`](../00-design.md), "The agent"
(`read_window`'s `picker`, `run_command`, the tool `pick`), "Test doubles and fixtures"; agent's call 18.

**After this step** the pickers are played by the agent and by the sandbox's cases, byte for byte the same.

## Consumes

- 05/01: `PickerView`, `PickerItemView`, `PickerRequest::{Open, Pick}`, `PickTarget`, `KeyCommand::ShowPicker` and its
  `CoreCall::ShowPicker` (the five `show-*` already play), `Engine::picker`, `CommandError::{NoPicker,
  UnknownPickerItem, PlaceMissing}`.
- 02/01: `End::Arrived { panels }` and its tests (ruling C15).
- 01/04: the tool `filter` after `select` in `tools/list` (sixteen tools), `navigation.toml` and its golden,
  `Step::Filter`, `Step::QuickSearch`.
- As built: `Call`, `core_call` / `plays`, `End`, `PlayError::{NotListed, AmbiguousName}`, `refused.rs`, `Words`,
  `WindowRead`, `fixtures/control/tools.json`, the sandbox runner (`run.rs`, `run/agent.rs`), `lines/mod.rs`.

## Files

- `crates/control/src/player.rs` (`Call::Pick`, `PlayError::NoPicker`, `Player::picker_item`).
- `crates/control/src/tools.rs` (`Tool::Pick`, `ALL` of seventeen, its fields, description),
  `crates/control/src/tools/acts.rs` (`pick`), `crates/control/src/tools/refused.rs`,
  `crates/control/src/tools/reads.rs` (`picker_of`), `crates/control/src/words.rs` (`PickerRead`, `PickerItemRead`,
  `WindowRead.picker`), `crates/control/src/words/tests.rs`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` (the agent's words).
- `crates/sandbox/src/case_file.rs` (`Step::Pick`), `crates/sandbox/src/checklist.rs` (its English line).
- `crates/e2e/tests/it/sandboxes/run.rs` (`step_words`, `step_side`, the play),
  `crates/e2e/tests/it/sandboxes/run/agent.rs` (the step as the tool `pick`), `crates/e2e/tests/it/lines/mod.rs`
  (`picker_line`), `crates/e2e/tests/it/agent/{acts,reads,parity}.rs`.
- `fixtures/control/tools.json`, `fixtures/sandboxes/navigation.toml`,
  `fixtures/sandboxes/golden/navigation.{json,txt}`.
- `app/ui/e2e/sandbox-cases.ts` (`pick` in `CORE_ONLY_STEPS`; its type in `SandboxStep`).

## Produces

```rust
// crates/control/src/player.rs
pub enum Call<'a> {
    /// Picks `item` of the open picker for `target`.
    Pick { item: PickerItemId, target: PickTarget },
}
pub enum PlayError {
    /// No picker is open.
    NoPicker,
}
impl Player<'_> {
    /// The open picker's panel and the item whose label, in the window's words, is `label`; when two labels are
    /// `label`, the one whose detail is `label` too, else `AmbiguousName`; `NotListed` for none; `NoPicker`.
    pub fn picker_item(&self, label: &str) -> Result<(PanelId, PickerItemId), PlayError>;
}

// crates/control/src/words.rs, WindowRead
    /// The picker open now, worded; `null` without one.
    pub picker: Option<PickerRead>,
/// `{ kind, panel, title, group, typed, items: [{ label, detail, letter, state, kind, current }] }`.
pub(crate) struct PickerRead { … }
pub(crate) struct PickerItemRead { … }

// crates/sandbox/src/case_file.rs, Step
    /// Pick the item `label` of the open picker, for the other panel when `other`.
    Pick { label: String, #[serde(default)] other: bool },
```

- `Call::Pick` → `engine.picker(PickerRequest::Pick { item, target })`, 02/01's `End::Arrived { panels }` of the panels
  `Loading` after the call (the picker's panel for `ThisPanel`, its other for `OtherPanel`); a refusal ends at once.
- **The tool `pick`**, after `select` and before `filter` in `tools/list`: fields `item` (required, text: an item's
  label as `read_window` words it) and `other` (optional flag, false). It plays `Call::Pick` through
  `picker_item`; refusals `no-picker` (`core.agent.refused.no-picker`), `not-listed`, `ambiguous-name`, and the engine's
  (`place-missing`). Its answer is the acted result, as `open`'s; its line in the window `core.agent.tool.pick`.
- `run_command` plays the five `show-*` commands since 05/01 (none is in `NOT_EXPOSED`); `show-favourites` is
  07/04's.
- **The sandbox**: `do = "pick"`, `label`, `other`; the runner plays `Player::picker_item` then `Call::Pick`; its words
  `pick <label>` and ` other`; no side. In agent mode the step is the tool `pick` (`{ "item": label, "other": other }`);
  `parity.rs` counts it among the steps with a tool. The checklist's line: Pick “{label}” (in the other panel).
- **The line of `PickerChanged`** in a golden: `picker-changed list=<kind> panel=<Left|Right> typed="<typed>"
  items=[<name>[(<letter>)][:missing|:zone-absent][*], ..]` (`name`: the label's `name` argument, a place's key's last
  segment; `*` the current one), or `picker-changed closed`.

| Key | English |
| --- | --- |
| `core.agent.tool.pick` | Picked |
| `core.agent.refused.no-picker` | No list is open. |

## Tests

`crates/e2e/tests/it/agent/acts.rs`, negative: `pick_refuses_an_unknown_label`, `pick_refuses_without_a_picker`,
`pick_refuses_a_missing_folder`. Positive: `pick_opens_the_folder`, `pick_other_opens_it_in_the_other_panel`,
`run_command_show_places_opens_the_picker`. `crates/e2e/tests/it/agent/reads.rs`:
`read_window_reads_the_picker_in_words`. `crates/control/src/words/tests.rs`: the picker worded.
`crates/sandbox/src/case_file.rs`: a `pick` step read, `other` false by default; an unknown field refused.

`fixtures/sandboxes/navigation.toml`, negatives first: "a pick with no list open is refused", "a place whose folder is
missing fails as an open" (Downloads not made in the case); then "the places list the disk then the Mac's folders, Home
picked by its label" (a letter is typed only on screen: `pickers.spec.ts`), "the history lists where the panel was and
picks one", "a recent folder is picked for the other panel". The lists opened through `command` (`show-places`,
`show-history`, `show-recent`), the picks through `pick`.

## Checks

- `cargo nextest run -p commander-control -p commander-sandbox`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read: `tools.json` gains `pick`, `navigation.*` the cases;
  nothing else; then `npm run test:e2e:core` (the parity included)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npm run lint:ts`, `npm run test:e2e:ui` (the replay skips the new cases)

## Docs

`docs/testing.md`, "Sandboxes": the step `pick` (`label`, `other`), core-only for the UI's replay; the agent's tools
gain `pick`. `docs/architecture/README.md`, the agent: seventeen tools, `read_window`'s `picker`.

## Commit

`feat(control): the agent reads and picks the pickers`

## Pre-flight

- No `End` variant and no `CoreCall` is made here: `End::Arrived { panels }` is 02/01's (ruling C15),
  `CoreCall::ShowPicker` 05/01's (ruling C9).
- The step is `pick { label, other }` with no side: the open picker names its panel.
- `tools/list` holds seventeen tools: `pick` between `select` and `filter`.
- The matches on `Step` (`checklist.rs`, `run.rs`, `run/agent.rs`, `sandboxes.spec.ts`) are exhaustive: each gains the
  arm of `pick`; `pick` joins `CORE_ONLY_STEPS`.
