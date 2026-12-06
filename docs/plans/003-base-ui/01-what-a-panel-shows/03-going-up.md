# 003/01/03 — Going up

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, app, ui

A folder below its zone's root lists `..` first; opening it, `Backspace` or `⌘↑` goes up and puts the cursor on the
folder that was left; a click on a folder of the path opens it; `⌘↓` opens the entry at the cursor. The design:
[`../00-design.md`](../00-design.md), "The core" ("The parent row", "The default keymap"), "The engine" ("The cursor
after a listing"); agent's call 8 of the design.

## Consumes

Step 02: `Window`, `CursorAt`, the window shift, `total`; plan 002: `Arrival`, `prepare_listing`, `Panel::folder_of`,
`Panel::target`, `PathView`.

## Files

- `crates/core/src/entry.rs` — `EntryKind::Parent` (`"parent"`); `sort_for_panel` never sees it (the engine adds the
  row after sorting).
- `crates/core/src/keymap.rs` — `KeyCommand::OpenParent`; `Backspace`, `⌘ArrowUp` → `OpenParent`, `⌘ArrowDown` →
  `Open`; the length test becomes 12. A sibling of the `browse` helper takes the modifiers (`⌘↑`, `⌘↓`; step 04/01
  reuses it for `⌘,`).
- `crates/engine/src/listing.rs` — `Arrival::Up { left: String }` (`Arrival` is no longer `Copy`); `prepare_listing`
  keeps the arrival on the loading panel and `finish` passes its `land_on` to `Panel::listed` (step 04 moves it into
  `Pending`).
- `crates/testing/src/tree_report.rs` — its `EntryKind` match gains `Parent`.
- `crates/engine/src/panels.rs` — the parent row; `listed` takes where the cursor lands; `folder_of`, `toggle_select`,
  `target` and the status count leave the parent row out.
- `crates/engine/src/engine.rs` — `open_parent`, `open_ancestor`; `open_entry` on the parent row is `open_parent`.
- `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/default.json` — `open_parent(panel)`,
  `open_ancestor(panel, depth)`; seventeen commands with step 02.
- `app/ui/src/ipc/bindings.generated.ts`, `ipc/commands.ts`, `ipc/index.ts` (+ test) — `openParent`, `openAncestor`.
- `app/ui/src/logic/models.ts`, `use-panel.ts` (+ test) — `path: readonly PathSegmentModel[]`, `openParent`.
- `app/ui/src/logic/use-keymap.ts` (+ test) — `open-parent` sends `openParent(active)`.
- `app/ui/src/themes/modern/panel.tsx`, `app/ui/src/test/plain-kit/index.tsx` (+ tests) — each path segment is a
  button calling `open`; a `parent` row draws its name `..`.
- `app/ui/src/test/fixtures.ts`, `app/ui/e2e/fixtures/demo.ts`, `app/ui/e2e/core-mock.ts` — a fixture panel below
  the root starts with `..`; the mock answers both commands.

## Produces

```rust
// crate-private
pub(crate) enum Arrival { Opened, Up { left: String }, ZoneGone }
impl Panel {
    pub(crate) fn listed(&mut self, entries: Vec<Entry>, ids: &mut IdCounter, land_on: Option<&str>)
        -> Result<(), CommandError>;          // land_on: the name to put the cursor on; else the first row
    pub(crate) fn is_parent(&self, entry: EntryId) -> bool;
}
// Engine::open_parent, Engine::open_ancestor as the design spells them
```

```ts
export const openParent = (panel: PanelId): Promise<void>;
export const openAncestor = (panel: PanelId, depth: number): Promise<void>;
// PathSegmentModel as the design spells it: [zone name → depth 0, segments[i] → depth i + 1]
```

- The parent row is built by the panel as an `EntryView` (`name: ".."`, no size, extension or date, `hidden: false`,
  `selected: false`), never through `Entry::new` (which would mark `..` hidden). It is row 0 and counted in `total`.
- `open_ancestor(depth)` lists `root` + the first `depth` segments and lands on `segments[depth]`; `open_parent` is
  `open_ancestor(current depth - 1)`. A folder left that is gone meanwhile lands the cursor on the first row.

## Tests

- Negative (engine): `the_root_lists_no_parent_row`, `open_parent_at_the_root_does_nothing` (Ok, no event),
  `open_ancestor_at_or_below_the_current_depth_does_nothing`, `toggling_the_parent_row_changes_nothing`,
  `the_parent_row_is_never_in_the_target` (cursor on `..`: `Target.cursor` is `None`),
  `the_status_count_leaves_the_parent_row_out`, `a_left_folder_gone_meanwhile_lands_on_the_first_row`.
- Negative (UI): `open-parent with no snapshot sends nothing`, `the parent row draws ".." and no size` (both
  kits; whether it is selected is the core's, not the kit's).
- Positive (engine): `a_folder_below_the_root_lists_the_parent_row_first`,
  `opening_the_parent_row_goes_up_to_the_left_folder`,
  `open_parent_lands_on_the_folder_left` (cursor index and window contain it, also past row 64),
  `open_ancestor_opens_the_path_segment` (depth 0 = the zone's root).
- Positive (core): `backspace_and_command_up_open_the_parent`, `command_down_opens`, `entry_kind_parent_is_kebab_case`.
- Positive (app): `open_parent_publishes_the_parent_folder`.
- Positive (UI): `the path starts with the zone's name and opens each ancestor`, `openParent sends the command`,
  `Backspace sends open-parent on the active panel`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-e2e`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `npx vitest run` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npm run test:e2e:ui`

## Docs

`docs/architecture/README.md`: the command list gains `open_parent`, `open_ancestor`; "The panels" names the parent
row.

## Notes from the implementation

- The panel stores the name to land on (`Panel::land_on`, set by `prepare_listing` for `Arrival::Up` and taken by
  `finish`); `Arrival` is `Clone` only.
- The parent row shows only when the folder is strictly below the zone's root by the path view (`depth() > 0`), so
  `..` and `open_parent` always agree. `Panel::ancestor` and `Panel::depth` serve `open_parent` and `open_ancestor`.
- `folder_of` on the parent row is `NotAFolder`; `Engine::open_entry` turns the row into `open_parent` first.
- Engine tests that act on the first entry of the home folder now move the cursor off `..` first (the home folder is
  below the fixture disk's root). The app tests' home folder moved inside the fixture disk for the same reason.
- `a_left_folder_gone_meanwhile_lands_on_the_first_row` is a unit test in `panels.rs` (the fake source cannot lose a
  folder).
- The modern kit styles the path buttons with `.mk-path button`; the screenshots were regenerated.

## Commit

`feat(engine): go up by the parent row, Backspace, ⌘↑ and the path`
