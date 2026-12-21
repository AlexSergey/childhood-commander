# 010/02/01 — Back and forward

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control,
testing, sandbox, e2e, app, ui

Each panel keeps the folders it left by the user's commands; `⌘[` goes back to the last one, `⌘]` forward again. A
folder found gone on the way is forgotten and the next one is tried; with none left nothing moves and the notice says
so. Going back up lands the cursor on the folder that was left. The design: [`../../00-design.md`](../../00-design.md),
"Behaviour" (History), "Implementation" ("History", "Commands", "The engine": `go_back`, `go_forward`, the new
arrivals, State); decision 5; agent's call 14.

**After this step** back and forward work in both panels, from the keys, the Go menu, the palette, the sandbox and the
agent's `run_command`.

## Consumes

- 01/01: `crates/engine/src/navigation.rs`, the empty `NavigationState` and `State.navigation` (under an
  `expect(dead_code)` this step removes).
- 01/02: `Arrived { left }`, `Panel::arrive() -> Option<Arrived>`, `navigation::filters::arrived` called from
  `end_listing` (the hook of ruling C13).
- 01/04: `fixtures/sandboxes/navigation.toml`, `navigation` in `CORE_FEATURES` and `TESTED`
  (`crates/e2e/tests/it/sandboxes.rs`), its goldens `fixtures/sandboxes/golden/navigation.{txt,json}`.
- As built: `start_listing`, `prepare_listing`, `prepare`, `spawn_listing`, `end_listing`, `Arrival`
  (`crates/engine/src/listing.rs`); `Panel::{arrive, abandon, begin, heading_to, location, user_open, asker_of}`,
  `Pending`, `AskedFor::by` (`crates/engine/src/panels.rs`); `Player::{finish, listed_again_from}`, `End`
  (`crates/control/src/player.rs`, `player/end.rs`); `core_call` (`player/calls.rs`).

## Files

- `crates/core/src/history.rs` (new), `crates/core/src/lib.rs` (`mod history; pub use history::{History,
  HISTORY_DEPTH};`), `crates/core/src/keymap.rs`, `crates/core/src/commands.rs`, `crates/core/src/texts.rs`,
  `crates/core/locales/en.json`.
- `crates/engine/src/navigation.rs`, `crates/engine/src/navigation/history.rs` (new), `crates/engine/src/listing.rs`,
  `crates/engine/src/panels.rs`, `crates/engine/src/sorting.rs` (its test's `abandon`), `crates/engine/src/engine.rs`,
  `crates/engine/src/state.rs` (the `expect` goes);
  `crates/engine/tests/it/history.rs` (new), `crates/engine/tests/it/main.rs` (`mod history;`).
- `crates/testing/src/fake_source.rs` (`remove`).
- `modules/hotkeys/src/presets.rs`.
- `crates/control/src/player.rs`, `crates/control/src/player/end.rs`, `crates/control/src/player/calls.rs`,
  `crates/control/src/player/calls/tests.rs`.
- `app/tauri/src/commands.rs`, `app/tauri/src/lib.rs`, `app/tauri/build.rs`, `app/tauri/capabilities/default.json`,
  `app/tauri/src/menu/tests.rs` (`EXPECTED`).
- `app/ui/src/ipc/bindings.generated.ts` (regenerated: `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test
  bindings`), `app/ui/src/ipc/commands.ts`, `app/ui/src/ipc/index.ts`, `app/ui/src/ipc/index.test.ts`,
  `app/ui/src/logic/use-keymap.ts`, `app/ui/src/logic/use-keymap.test.tsx`, `app/ui/e2e/sandbox-cases.ts`
  (`effective`).
- `fixtures/sandboxes/navigation.toml`; goldens regenerated (`UPDATE_GOLDEN=1 npm run test:e2e:core`):
  `fixtures/sandboxes/golden/*.json` (the keymap they record), `navigation.txt`,
  `fixtures/golden/menu-bar-classic.json`, `fixtures/golden/menu-bar-mac.json`.

## Produces

```rust
// crates/core/src/history.rs
/// How many folders back, and forward, each keep.
pub const HISTORY_DEPTH: usize = 64;

/// One panel's back and forward, newest last. Pure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History<T> { back: Vec<T>, forward: Vec<T> }
/// Empty for any `T`: written by hand, as a derived default would ask `T: Default` (`Location` is not).
impl<T> Default for History<T>;

impl<T: Clone + PartialEq> History<T> {
    /// `from` was left for another folder by a user's command: pushed on back (an equal top is not pushed twice),
    /// forward emptied; the oldest past `HISTORY_DEPTH` dropped.
    pub fn left(&mut self, from: T);
    /// The folder back goes to (back's top, taken off), `current` pushed on forward (the oldest past
    /// `HISTORY_DEPTH` dropped); `None`, and nothing changes, when back is empty.
    pub fn back(&mut self, current: T) -> Option<T>;
    /// The mirror of `back`.
    pub fn forward(&mut self, current: T) -> Option<T>;
    /// Drops back's newest folder alone (one equal to the folder shown); `drop_forward` the mirror.
    pub fn drop_back(&mut self);
    pub fn drop_forward(&mut self);
    /// Drops a folder found gone, wherever it is, in back and in forward.
    pub fn forget(&mut self, gone: &T);
    /// Oldest first.
    pub fn back_list(&self) -> &[T];
    /// The next folder forward last.
    pub fn forward_list(&self) -> &[T];
    pub fn clear(&mut self);
}

// crates/core/src/keymap.rs, KeyCommand (kebab `kind`: "go-back", "go-forward"), after `OpenParent`
    /// Lists the folder the active panel showed before, by its history.
    GoBack,
    /// Lists again the folder Back left.
    GoForward,

// crates/engine/src/navigation.rs, NavigationState (01/01's, empty) gains its first field; the `expect(dead_code)`
// on `State.navigation` goes
pub(crate) history: [History<Location>; 2],          // [left, right]
impl NavigationState {
    pub(crate) fn history_mut(&mut self, panel: PanelId) -> &mut History<Location>;
}

// crates/engine/src/listing.rs, Arrival gains
    /// Back along the panel's history; the cursor lands on `land_on` (the folder left, when it is in this one).
    Back { land_on: Option<OsString> },
    /// Forward along the panel's history; as `Back`.
    Forward { land_on: Option<OsString> },

// crates/engine/src/panels.rs
// `Arrived` (01/02's) gains the arrival the panel came by:
pub(crate) struct Arrived { pub(crate) left: Location, pub(crate) arrival: Arrival }
pub(crate) fn abandon(&mut self) -> Option<Pending>;         // was `bool`: the open that was pending
/// The folder the history counts from: the one a pending Back or Forward goes to, else the one shown.
pub(crate) fn history_place(&self) -> &Location;

// crates/engine/src/navigation/history.rs
pub(crate) enum Way { Back, Forward }
/// `Engine::go_back` / `go_forward`, under one lock.
pub(crate) fn go(inner: &Arc<Inner>, panel: PanelId, way: Way) -> Result<(), CommandError>;
/// Under the lock, from `end_listing` after `arrive`: writes `arrived.left` to the panel's history (`History::left`)
/// when the arrival is `Opened` or `Up` (03/02 adds `Linked`, 04 `GoneTo`, 05 `Picked`) and the panel is in
/// another folder; never for `Back` or `Forward`, which moved it at the press.
pub(crate) fn arrived(state: &mut State, panel: PanelId, arrived: &Arrived);
/// Under the lock, from `end_listing`, for an open that failed with `error`.
pub(crate) fn missed(state: &mut State, panel: PanelId, pending: &Pending, error: SourceError) -> Missed;
pub(crate) enum Missed {
    /// Not a Back or Forward: the failure is told as today.
    Other,
    /// Failed otherwise than gone: the history is set back (the target stays), the failure is told as today.
    Kept,
    /// The target was gone and is forgotten; the next one is prepared: no `PanelChanged` `Ready`, no `OpenFailed`.
    Next(Prepared),
    /// The target was gone, none is left: the panel is told `Ready` as today and `OpenFailed` says
    /// `core.history.gone` in place of the source's words.
    NoneLeft,
}

// crates/engine/src/engine.rs
impl Engine {
    /// Back in `panel`'s history: lists the folder; one found gone (`NotFound`, `NotAFolder`, `Gone`, its zone not
    /// listed) is forgotten and the next one tried; none left: nothing moves, `OpenFailed` with `core.history.gone`.
    /// At the end of the list: nothing. After shutdown nothing starts.
    pub fn go_back(&self, panel: PanelId) -> Result<(), CommandError>;
    pub fn go_forward(&self, panel: PanelId) -> Result<(), CommandError>;
}

// crates/testing/src/fake_source.rs
/// From now on `path` and everything below it are not there: a listing of it is `NotFound`, its parent lists without
/// it. Behind a lock, as `disappear` is behind an atomic.
pub fn remove(&self, path: &str);

// crates/control/src/player/end.rs, End gains
    /// Each of `panels` `Ready` again (a failed open is `Ready` over its old rows, before its `OpenFailed`); waited
    /// for by `finish` through `listed_again_from`, so the left panel's lines come first.
    Arrived { panels: Vec<PanelId> },
```

**`go`, under one lock** (after shutdown: `Ok`, nothing):

1. `current = history_place()` of the panel.
2. The target: `History::back(current)` (`forward` for `Way::Forward`). `None` → `Ok`, nothing moves, no event; but
   when a target was forgotten in this call → `OpenFailed { panel, reason: core.history.gone }`, the panel unchanged.
3. A target whose zone is not listed (`state.zones.info` is `None`) is set back and forgotten: `forward(target)` then
   `forget(&target)` for Back (`back(target)`, `forget` for Forward). One equal to `current` (two equal folders meet
   once a gone one between them is forgotten) is set back and dropped alone (`History::drop_back`, `drop_forward`),
   an older visit of it kept (the controller's ruling, fix round 1) — then step 2 again.
4. `land_on`: the first name of `current.path` below `target.path`, when both are in one zone and `current` is below
   `target`; else `None`.
5. `prepare_listing(state, panel, &target, Arrival::Back { land_on })`; an error sets the history back (as in 3,
   without `forget`) and is returned. Then, the lock released, `send_events` and `spawn_listing`.

**`end_listing`** (`listing.rs`): `Ok` → `if let Some(arrived) = shown.arrive()`, 01/02's `filters::arrived(shown,
&arrived)`, then `history::arrived(state, panel, &arrived)`, before `listed`. `Err(error)` → `match shown.abandon()`:
`Some(pending)` → `history::missed`: `Next(prepared)` → `return Step::Ended(Some(prepared))` (neither `finish_sort` nor
`queue_panel`, nor `apply_waiting`: the next listing ends it); `NoneLeft` → as today with `core.history.gone` as the
reason; `Other`, `Kept` → as today. `None` → `failed`, as today. `missed` sets the history back as `go`'s step 3,
forgets for `NotFound`, `NotAFolder`, `Gone`, and aims at the next target by `go`'s steps 2 to 5 with `prepare`.

**Every match on `Arrival`** takes the two: `is_users` (true), `asker_of` (`Asker::User`), `user_open` (listed),
`AskedFor::by` (`land_on`), `prepare_listing`'s panel without rows (`loading.land_on(name)` when `Some`), `arrive`
(`self.land_on = land_on` when `Some`, else as `Opened` to another folder).

**`core_commands()`**, after `switch-panel`: `go-back` (`GoBack`, `Applies::Anywhere`, Go 1, 0), `go-forward`
(`GoForward`, Anywhere, Go 1, 1); no context menu.

**Keys** (`presets.rs`, rows after `SwitchPanel`, both presets): `GoBack` `("[", COMMAND)`, `GoForward`
`("]", COMMAND)`. `EXPECTED` gains `("⌘[", Some("Cmd+BracketLeft"))`, `("⌘]", Some("Cmd+BracketRight"))`.

**IPC**: `go_back(panel: PanelId)`, `go_forward(panel: PanelId)` (`#[tauri::command(async)]`, `Result<(), Refusal>`),
one line each in `lib.rs`'s handler, `build.rs`'s `COMMANDS` and `capabilities/default.json` (`allow-go-back`,
`allow-go-forward`), after `open_ancestor`; `COMMANDS.goBack: 'go_back'`, `goForward: 'go_forward'`;
`goBack(panel)`, `goForward(panel)` in `ipc/index.ts`; `use-keymap.ts`: `'go-back'` → `goBack(active)`, `'go-forward'`
→ `goForward(active)`; `effective` returns `null` for both (the core's runner alone plays them).

**The agent**: `CoreCall::GoBack`, `CoreCall::GoForward` call `go_back(panel)` / `go_forward(panel)`; the end is
`End::Arrived { panels }` of the panels the call began to list: those whose view is `Loading` in `peek()` right after
the call, or whose `Loading` `PanelChanged` is among the events the call sent before it returned (taken with
`try_iter`, as a fast listing may end before `peek`) (none: `Done` at once). `finish` handles `End::Arrived` as
`End::Program` is handled: `listed_again_from(panels, sent, witness)`, the events taken told first, ended when it
returns none; `reached` answers a `Ready` `PanelChanged` of one of them or its `OpenFailed`.

| Key | English |
| --- | --- |
| `core.command.go-back.name` / `.description` | Back / Goes back to the folder this panel showed before. |
| `core.command.go-forward.name` / `.description` | Forward / Goes forward again to the folder Back left. |
| `core.history.gone` (`HISTORY_GONE`) | The folders back there are gone. |

**Fix rounds** (2026-12-18): `prepare_listing` calls `history::replaced` before a pending open gives way. The Back and
Forward presses pending that an open of another kind replaces are undone whole: `NavigationState.pressed_from` keeps
each panel's history at the first press (`press`, while none is pending), and `replaced` puts it back whole whenever
one is kept (after a round trip or on a run's refresh it equals the history; with none, after Clear history, the history
stays); `arrived` drops it; `missed` restores and drops it, and a skip's next target keeps a fresh one as `press` does.
Two presses whose second target is gone land one press short of it (counted from the folder shown); nothing is lost.

## Tests

`crates/core/src/history.rs`, negative: `back_at_the_start_is_none`, `forward_at_the_end_is_none`,
`the_oldest_past_64_is_dropped`, `a_folder_left_twice_is_one_entry`. Positive: `left_empties_forward`,
`back_then_forward_returns`, `forget_drops_a_folder_wherever_it_is`.

`crates/engine/tests/it/history.rs` (the support's `engine_on`; `FakeFolderSource::remove`), negative:
`back_at_the_start_does_nothing` (no event before the barrier), `a_re_read_is_not_history` (`open_zone` of the startup
disk while at home lists home again; back then does nothing), `back_skips_a_folder_gone_and_forgets_it` (home → a → home
→ c, `a` and `c` siblings, as `remove` takes what is below too; `remove("home/a")`, back twice lands in home, the second
skipping `a` and the `home` before it and saying `core.history.gone`; forward then gives c),
`back_over_a_folder_gone_lists_the_one_before_it` (home → a → b, `remove("home/a")`: back lands in home),
`back_with_every_folder_gone_says_so_and_stays` (`OpenFailed` with `core.history.gone`, the panel's folder as it was),
`back_from_a_folder_that_cannot_be_read_keeps_it` (the startup disk's source replaced by one `with_denied` home through
`FakeZones::add`: `OpenFailed` `permission-denied`, back again tries it again). Positive:
`back_returns_with_the_cursor_on_the_folder_left`, `forward_after_back_returns`,
`a_new_open_after_back_empties_forward`, `each_panel_has_its_own_history`.

`crates/testing/src/fake_source.rs`, negative: `a_removed_folder_lists_as_not_found`. Positive:
`a_removed_folder_is_left_out_of_its_parent`.

`crates/core/src/commands.rs`: `the_core_commands_are_in_order` and `the_core_commands_have_the_designs_places` gain the
two. `modules/hotkeys/src/presets.rs`: both preset tables gain `⌘[`, `⌘]`. `crates/control/src/player/calls/tests.rs`:
`the_core_calls_play` gains both. `crates/control/src/player/end/tests.rs`: negative
`arrived_is_not_reached_by_a_loading_view`; positive `arrived_is_reached_by_an_open_failed`.

`app/ui/src/logic/use-keymap.test.tsx`, positive: `sends go_back for ⌘[ on the active panel`, `sends go_forward for
⌘]`. `app/ui/src/ipc/index.test.ts`: `sends each command under its Rust name with its arguments` gains both.

`fixtures/sandboxes/navigation.toml` (negatives after the file's last negative case, positives at its end), negative:
"back with nothing behind does nothing" (`key` `[` with `command`). Positive: "back and forward walk the folders"
(open `a`, open `b`, `key` `[` twice — the cursor on `b`, then on `a` —, `key` `]`), "back over a folder that is gone
says so" (open `a`, `parent`, `run` `file-operations.trash` on `a` and its answers as the trash cases of
`file-operations.toml` give them, then `key` `[`: `open-failed … core.history.gone()`; positive, as a negative case may
not change the sandbox).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-testing -p commander-module-hotkeys -p
  commander-control -p commander-app`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, then `npm run test:e2e:core`; the goldens' diff holds only the two commands,
  their keys and the new cases
- `npx vitest run app/ui/src/logic/use-keymap.test.tsx app/ui/src/ipc/index.test.ts`, `npm run lint:ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run knip`

## Docs

`docs/architecture/README.md` (ruling C9): "The panels" — each panel's back and forward (`History`, 64 each), written
on the user's arrivals by `history::arrived`, never on a re-read; a folder found gone by its listing is forgotten and
the next one tried; "Events and commands" — `go_back`, `go_forward`. 08/02 reads it again against the whole plan.

## Commit

`feat(engine): back and forward through each panel's folders`

## Pre-flight

- This step makes no `NavigationState` and no `arrive` hook of its own: both exist (01/01, 01/02, ruling C13); it gives
  `NavigationState` its first field and `Arrived` its `arrival`.
- A gone folder is found when its listing fails (ruling C14): `abandon` returns `Option<Pending>`, `history::missed`
  answers `Other`, `Kept`, `Next(Prepared)` or `NoneLeft`, and `Arrival::Back` / `Forward` carry `land_on`. Nothing
  looks at the disk to decide.
- `Missed::Next` queues neither `PanelChanged` `Ready` nor `OpenFailed`, so the player's `End::Arrived` (ruling C15)
  waits for the next listing's end.
- 04/01 dispatches its `GoneTo` failure in the same `Some(pending)` arm, by `pending.arrival`, before `missed`, which
  answers `Other` for any arrival but `Back` and `Forward`.
- The quick text is cleared on a Back or Forward that changes the folder (01/02's `filters::arrived`, ruling C8).
