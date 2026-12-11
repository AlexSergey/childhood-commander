# 009/02/03 — Counting

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, docs

"Count the selection" walks the selection (or the cursor's entry) as a sizing does and says in the status line what it
holds: files, folders, links, the bytes in all and, when a folder could not be read, how many could not and that the
size is a minimum. Files and links are counted from the listing; folders are walked on a worker `commander-counting`
whose token joins the panel's sizings, so Escape, a re-read, another folder and shutdown cancel it alike. While it
runs, the status says the bytes so far, at most every 100 ms; each folder it walked to its end gets its size in the
column too. A count of files and links only is said at once. `Engine::count_entries` exists from here; 02/04 brings it
to the app. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The core": `Tally::text`; "The
engine": "Counting"; "Dictionary keys"), "Plans" 02/03; decisions 7, 11, 15; agent's calls 7, 8; this plan's calls 5
and 7.

## Consumes

02/01: `SizeView`, `Clock::millis`. 02/02: `Tally`, `Tally::add`, `walk`, `Cancelled`, `Throttle`, `State.sizings`,
`cancel_sizings` (the count's token is cancelled with the sizings' and the status refreshed by `cancel_sizing`),
`Panel::set_size`, `engine_with_source`, `FakeFolderSource::{with_link_to_folder, with_held}`. The engine as built:
`Panel` (`selected`, `cursor`, `row`, `refresh_status`, `zone_gone`), `Inner`, `Workers::spawn`, `core_text`,
`TextArg::{Count, Size}`.

## Files

- `crates/core/src/selection.rs` — `Tally::text` and its tests.
- `crates/core/src/texts.rs` — `PANEL_COUNTING`, `PANEL_COUNTED`, `PANEL_COUNTED_PARTIAL`, each with its doc line;
  `crates/core/locales/en.json` — their English, in key order.
- `crates/engine/src/sizes.rs` — `count_entries` and the counting worker.
- `crates/engine/src/panels.rs` — `Panel::acted_on`, `Panel::say`; tests.
- `crates/engine/src/engine.rs` — `Engine::count_entries`.
- `crates/engine/tests/counting.rs` (new) — the integration tests below.

## Produces

```rust
// crates/core/src/selection.rs
impl Tally {
    /// The tally as the status line says it: `core.panel.counted` (`files`, `folders`, `links` as counts, `size` as a
    /// size) or, with an unreadable folder, `core.panel.counted.partial` (the same and `unreadable`).
    pub fn text(&self) -> Text;
}

// crates/engine/src/panels.rs
impl Panel {
    /// What a command on the selection acts on, with paths, in listing order: the selected rows, or the cursor's row
    /// when nothing is selected; never the parent row.
    pub(crate) fn acted_on(&self) -> Vec<(EntryView, PathBuf)>;
    /// Shows `text` in the status line until the next command refreshes it (the zone-gone notice ends too).
    pub(crate) fn say(&mut self, text: Text);
}

// crates/engine/src/sizes.rs
/// `Engine::count_entries`.
pub(crate) fn count_entries(inner: &Arc<Inner>, panel: PanelId) -> Result<(), CommandError>;

// crates/engine/src/engine.rs
impl Engine {
    /// Counts the cursor's entry or the selection on a worker; the status line says the tally. The panel is published
    /// even when there is nothing to count. After shutdown nothing starts.
    pub fn count_entries(&self, panel: PanelId) -> Result<(), CommandError>;
}
```

- **`count_entries`**: locks; after shutdown returns `Ok(())`; `acted_on()`; nothing (no cursor, the cursor on `..`
  with nothing selected): the panel is queued unchanged. Else a `Tally` adds every top item (`add(kind, bytes)`: a
  file's or a link's `Bytes`, a folder with 0). With no folder among them, `say(tally.text())` and the panel is queued
  (no worker, this plan's call 7). Else a token joins `state.sizings[panel]`, `say(core_text(PANEL_COUNTING).with(
  "size", Size(tally.bytes)))`, the panel is queued; unlocks, sends; then the worker starts (a thread that cannot start:
  the token is cancelled and removed, the status refreshed, the panel published).
- **The worker** (`commander-counting`, in `catch_unwind` as the sizing's): the source by the panel's zone key (none:
  the status refreshed, published, end); `Throttle::new(clock.millis())`; one running `Tally` for the whole count,
  passed to `walk` for each top folder in order, its `seen` publishing `core.panel.counting` with the running bytes
  when `throttle.due(clock.millis())` (under the lock, only while the token holds). After a top folder's walk ends
  `Ok`, its size is the difference of the running tally's `bytes` before and after, `partial` when `unreadable` grew:
  under the lock and while the token holds, `set_size(entry, Counted { bytes, partial })`, then `say` the counting
  status again (a selected row's `set_size` refreshed it). `Err(Cancelled)` ends the loop with nothing more said. At
  the end, under the lock: unless cancelled, `say(tally.text())` and the panel queued; the worker cancels its own token
  and `state.sizings[panel]` keeps only the tokens not cancelled; the events are sent. A panic refreshes the status
  and publishes the panel (unless cancelled).
- A count does not mark rows `counting` and walks a folder already `counted` again (it needs its files and links); a
  sizing and a count of the same folder may both set its size, to the same value.
- `cancel_sizing` (02/02) cancels a count as it cancels a sizing: its status is refreshed to the summary.

Catalog (`texts.rs`) and English (`en.json`):

| Constant                | Key                          | English |
| ----------------------- | ---------------------------- | ------- |
| `PANEL_COUNTING`        | `core.panel.counting`        | `Counting… {size} so far` |
| `PANEL_COUNTED`         | `core.panel.counted`         | `Files: {files}, folders: {folders}, links: {links}; {size} in all` |
| `PANEL_COUNTED_PARTIAL` | `core.panel.counted.partial` | `Files: {files}, folders: {folders}, links: {links}; at least {size}; {unreadable} could not be read` |

## Tests

- `crates/core/src/selection.rs`, negative `an_unreadable_folder_makes_the_text_partial` (`unreadable 2` →
  `core.panel.counted.partial` with `unreadable=2` and every other argument). Positive
  `the_text_says_files_folders_links_and_size` (`files 3, folders 2, links 1, bytes 311` → `core.panel.counted(files=3,
  folders=2, links=1, size=311B)`, no `unreadable`).
- `crates/engine/src/panels.rs`, negative `acted_on_is_empty_on_the_parent_row_with_nothing_selected`. Positive
  `acted_on_is_the_selection_or_else_the_cursor` (with `b.txt` and `docs` selected → those two in listing order, with
  their paths; with nothing selected → the cursor's row), `say_shows_a_text_until_the_next_command` (after `say`, a
  cursor move brings the summary back).
- `crates/engine/tests/counting.rs` — `TREE`: `home/a.txt` 3, `home/docs/b.txt` 100, `home/docs/inner/c.txt` 200,
  `home/docs/out` (a link to the folder `home/far`, own size 8), `home/far/big.bin` 1000, `home/locked/x.txt` 5,
  `home/locked/closed/y.txt` 7 (`home/locked/closed` denied), `home/slow/d.txt` 1; both panels at `home`. Negative:
  `nothing_is_counted_on_the_parent_row` (the cursor on `..`, nothing selected → one `PanelChanged`, the status the
  plain summary; barrier), `a_link_to_a_folder_is_counted_as_one_link` (the cursor on `docs` → the last status
  `core.panel.counted(files=2, folders=2, links=1, size=308B)`; `docs` `Counted { 308, false }`),
  `an_unreadable_subfolder_makes_the_count_partial` (`locked` → `core.panel.counted.partial(files=1, folders=2,
  links=0, size=5B, unreadable=1)`; `locked` `Counted { 5, true }`), `cancel_sizing_stops_a_count_and_brings_the_
  summary_back` (`with_held("home/slow")`; the cursor on `slow` → `core.panel.counting(size=0B)`; `cancel_sizing(Left)`
  → a `PanelChanged` with `core.panel.summary`; `gate.open()`; barrier: nothing more). Positive:
  `counting_files_only_says_the_tally_at_once` (`a.txt` selected → one `PanelChanged` with `core.panel.counted(files=1,
  folders=0, links=0, size=3B)`; barrier), `counting_a_selection_walks_its_folders_and_sizes_them` (`a.txt` and `docs`
  selected → first `core.panel.counting(size=3B)`; last `core.panel.counted(files=3, folders=2, links=1, size=311B)`
  with `docs` `Counted { 308, false }`), `with_the_clock_standing_still_a_count_publishes_its_start_and_its_end` (the
  fake clock at 0, `docs` and `locked` selected → exactly two `PanelChanged` before the barrier).
- The catalog's tests (`texts.rs`) pass with the three new keys.

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md`, "The panels": "Count the selection" walks the selection or the cursor's entry as a
sizing does (the same token, so the same cancels), says the bytes so far at most every 100 ms and then the counts in
the status line (`core.panel.counted`, or `.partial` with the folders that could not be read), and sizes the folders it
walked.

## Commit

`feat(engine): count what the selection holds`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- `Panel::acted_on` and `Panel::say` are born here (R1): 03/03's load and 03/05's save reuse them and never make them
  again.
- The counting worker runs inside `catch_unwind`; its token joins `State.sizings`, so Escape (`cancel_sizing`), a
  re-read, another folder and shutdown cancel it; a link is counted as itself, never followed.
- `Engine::count_entries` is not reachable from the app until 02/04.
