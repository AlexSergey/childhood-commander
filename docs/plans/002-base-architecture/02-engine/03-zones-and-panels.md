# 002/02/03 — Zones and the panels' model

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** engine

The engine's state as plain data and plain functions, tested without threads: the zone table that gives the port's
zones their session ids, and the two panels with their folder, listing, cursor and selection. Step 04 puts them behind
the engine's lock and its threads. The design: [`../00-design.md`](../00-design.md), "Zones", "The panels' model lives
in the core".

## Consumes

Plan 01: `ZoneInfo`, `ZoneKey`, `ZoneId`, `ZoneView`, `PanelId`, `PanelView`, `EntryView`, `EntryId`, `Entry`,
`sort_for_panel`, `CursorMove`, `Location`, `PathView`, `ListingState`, `Sort`, `Text`, `Target`, `EntryRef`,
`CommandError`, `SourceError`.

## Files

- `crates/engine/src/zones.rs` — `ZoneTable` (crate-private).
- `crates/engine/src/panels.rs` — `Panel`, `Panels` (crate-private).
- `crates/engine/src/ids.rs` — `IdCounter`: the next `u32`, refusing to wrap (`CommandError::Internal`).
- `crates/engine/src/lib.rs` — the modules (nothing new in the public API).

## Produces (crate-private, for step 04)

```rust
pub(crate) struct ZoneTable { .. }
impl ZoneTable {
    /// Gives each key a `ZoneId` the first time it is seen, keeps it while the zone stays, never reuses one.
    /// Returns the ids of the zones that are gone.
    pub(crate) fn refresh(&mut self, zones: Vec<ZoneInfo>, ids: &mut IdCounter) -> Result<Vec<ZoneId>, CommandError>;
    pub(crate) fn views(&self) -> Vec<ZoneView>;                 // ordered by kind, then name
    pub(crate) fn info(&self, zone: ZoneId) -> Option<&ZoneInfo>;
    pub(crate) fn startup_disk(&self) -> Option<ZoneId>;
}

pub(crate) struct Panel { location: Location, root: PathBuf, entries: Vec<(EntryView, PathBuf)>,
                          cursor: Option<EntryId>, selected: BTreeSet<EntryId>, listing: ListingState,
                          status: Text }
impl Panel {
    pub(crate) fn loading(location: Location, root: PathBuf) -> Self;           // status `core.panel.loading`
    /// Sorts with `sort_for_panel`, gives ids, puts the cursor on the first entry, clears the selection.
    pub(crate) fn listed(&mut self, entries: Vec<Entry>, ids: &mut IdCounter) -> Result<(), CommandError>;
    pub(crate) fn failed(&mut self, error: &SourceError);                       // status: the source's text
    pub(crate) fn move_cursor(&mut self, to: &CursorMove) -> Result<(), CommandError>;   // UnknownEntry
    pub(crate) fn toggle_select(&mut self, entry: EntryId) -> Result<(), CommandError>;
    /// The folder to open for `entry`: `NotAFolder` for a file or a link, `UnknownEntry` for a stale id.
    pub(crate) fn folder_of(&self, entry: EntryId) -> Result<Location, CommandError>;
    pub(crate) fn target(&self, panel: PanelId) -> Target;
    pub(crate) fn view(&self, space: Option<Space>) -> PanelView;
}
pub(crate) struct Panels { left: Panel, right: Panel, active: PanelId }
impl Panels { pub(crate) fn get(&self, id: PanelId) -> &Panel; pub(crate) fn get_mut(…); pub(crate) fn active(…); … }
```

- The status of a ready panel is `core.panel.summary` with `count` (entries) and `selected` (both `Count`).
- `PathView` segments are the folder's path relative to the zone's root, one name each; the root is empty.
- `Next` past the last entry and `Previous` before the first stay where they are; an empty panel has no cursor.

## Tests

- Negative: `a_stale_entry_id_is_unknown`, `opening_a_file_is_not_a_folder`, `opening_a_link_is_not_a_folder`,
  `next_on_the_last_entry_stays`, `an_empty_listing_has_no_cursor`, `a_failed_listing_keeps_no_entries_and_says_why`,
  `a_zone_id_is_never_reused_after_its_zone_is_gone`, `the_id_counter_refuses_to_wrap`.
- Positive: `lists_folders_first_and_gives_fresh_ids`, `moves_the_cursor_to_an_entry_and_by_steps`,
  `toggles_the_selection_and_keeps_it_in_listing_order`, `the_target_holds_the_cursor_and_the_selection`,
  `a_kept_zone_keeps_its_id`, `zone_views_put_the_startup_disk_first`, `path_view_names_the_folders_from_the_root`.

## Checks

- `cargo nextest run -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None.

## Commit

`feat(engine): the zone table and the panels' model`

## Notes from the implementation

- `Panel::failed` takes `SourceError` by value (it is `Copy`). The core keys were first built by an engine helper under
  `#[expect(clippy::expect_used)]`, accepted as interim; step 04/01 replaced it with the catalog, and no `expect`
  remains.
- Extra tests: a zone refresh and a listing stay unchanged when the id counter is exhausted.
