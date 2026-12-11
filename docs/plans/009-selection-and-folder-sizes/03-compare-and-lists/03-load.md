# 009/03/03 — Load a list

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, system, testing,
e2e, app, ui, docs

The selection loaded from the file under the cursor, through the stack in this commit. A new port reads the start of a
file, `ContentSource::read_head` (`LocalContent` on the local disk, `FakeContent` in tests; plan 013's viewer reuses
it); the core matches the lines against the listing (`match_list`); the engine reads on a worker and replaces the
panel's selection, saying every problem in the status line instead of refusing the command; one IPC command
`load_selection(panel, entry)`, `load-selection` in `commandFor` (the cursor's entry) and in the sandbox runner. The
design: [`../00-design.md`](../00-design.md), "Implementation" ("The core": `content.rs`, `list_question.rs`; "The
engine": "Load"; "The adapters"; "The shell"; "Dictionary keys"); decision 6; agent's calls 12 and 13.

## Consumes

03/01: `Panel::listed_rows`, `Panel::select_only`. 02/03: `Panel::say` (the status line until the next command).
03/02: `Step::Command`, `Player::command` and its `call`, the
`compare_panels` lines this step's IPC lines sit after. 02/04: `End::Settled { panel }`. 01/01: `KeyCommand::LoadSelection`
(`{"kind":"load-selection"}`, `Applies::Entry`, Selection 4, 1). The engine as built: `Ports` and its seven
construction sites (`app/tauri/src/compose.rs`, `crates/engine/src/testing.rs`, `crates/engine/tests/support/mod.rs`
twice, `crates/e2e/tests/{browse,menu,menu_changes}.rs`, `crates/e2e/tests/support/mod.rs`), `inner.workers.spawn`,
`catch_unwind` as the listing's worker, `State::queue_panel`; `Panel::{row, is_ready, location}`.

## Files

- `crates/core/src/content.rs` (new) — `ContentSource`, `Head`, `ContentError`.
- `crates/core/src/list_question.rs` (new) — `LIST_LIMIT`, `match_list` and their tests (03/05 adds the save form
  here).
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the six keys below.
- `crates/core/src/lib.rs` — the two modules and their exports.
- `crates/system/src/content.rs` (new) — `LocalContent` and its tests; `crates/system/src/lib.rs` — `mod content; pub
  use content::LocalContent;` and the crate doc naming it.
- `crates/testing/src/fake_content.rs` (new) — `FakeContent`; `crates/testing/src/lib.rs` — export and crate doc.
- `crates/engine/src/engine.rs` — `Ports.content`; `Engine::load_selection`.
- `crates/engine/src/lists.rs` (new) — `load_list` and the worker; `crates/engine/src/lib.rs` — `mod lists;`.
- `crates/engine/src/testing.rs` — `content: Arc::new(FakeContent::new())`.
- `crates/engine/tests/support/mod.rs` — `Setup.content: Arc<FakeContent>`, set into `Ports` by every builder
  (`ports_over`, `engine_with_programs`, 01/05's `engine_with_recent`, 02/02's `engine_with_source`); 02/02's
  `engine_over_source` in `crates/engine/src/testing.rs` too.
- `crates/engine/tests/lists.rs` (new) — the integration tests below.
- `crates/e2e/tests/{browse,menu,menu_changes}.rs`, `crates/e2e/tests/support/mod.rs` — `content: Arc::new(LocalContent)`.
- `app/tauri/src/compose.rs` — `content: Arc::new(LocalContent)` in `compose`'s `Ports` (its doc names it);
  `app/tauri/src/commands.rs` — `load_selection` and its test; `lib.rs`, `build.rs`, `capabilities/default.json` — the
  command right after `compare_panels`; `app/tauri/tests/config.rs` — `handler().len()` 34.
- `app/ui/src/ipc/commands.ts`, `index.ts`, `index.test.ts` — `loadSelection`.
- `app/ui/src/logic/use-keymap.ts`, `use-keymap.test.tsx` — `case 'load-selection'`.
- `crates/e2e/tests/sandboxes/run.rs` — `CoreCall::LoadSelection`, its arm in `core_call` and in `call`.

## Produces

```rust
// crates/core/src/content.rs (new)
/// Reads the start of a file; `commander-system` reads the local disk, `commander-testing` fakes it. Plan 013's
/// viewer reuses it.
pub trait ContentSource: Send + Sync {
    /// At most `limit` bytes from the start of the file `path`, never through a link; `whole` when the file ended
    /// within them.
    fn read_head(&self, path: &Path, limit: u64) -> Result<Head, ContentError>;
}
/// The start of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head { pub bytes: Vec<u8>, pub whole: bool }
/// Why a file's start could not be read.
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum ContentError {
    #[error("the file is not there")] NotFound,
    #[error("it is not a file")] NotAFile,
    #[error("the file may not be read")] PermissionDenied,
    #[error("the file could not be read")] Failed,
}

// crates/core/src/list_question.rs (new)
/// The most a loaded list may hold: 1 MiB.
pub const LIST_LIMIT: u64 = 1_048_576;
/// Pure: the lines of a loaded list matched against a listing: a bare name (no `/`), or an absolute path whose parent
/// is `folder`, selects the row whose path's file name is exactly it (the parent row never); a line empty or only
/// whitespace is skipped and not counted; one `\r` before `\n` (and at the end) dropped; no other trimming. Returns the
/// ids in the listing's order, each once, and how many non-blank lines matched nothing.
pub fn match_list(text: &str, folder: &Path, rows: &[(EntryView, PathBuf)]) -> (Vec<EntryId>, u64);
```

```rust
// crates/core/src/texts.rs — fixed keys
PANEL_LIST_LOADED = "core.panel.list.loaded";          // plural on `count`; `{selected}`, `{count}`:
    // .one "{selected} selected from the list; {count} line matched nothing"
    // .other "{selected} selected from the list; {count} lines matched nothing"
PANEL_LIST_LOADED_ALL = "core.panel.list.loaded-all";  // "{selected} selected from the list"
PANEL_LIST_NOT_A_FILE = "core.panel.list.not-a-file";  // "Only a file holds a list; nothing was selected."
PANEL_LIST_TOO_LARGE = "core.panel.list.too-large";    // "The list is larger than 1 MiB; nothing was selected."
PANEL_LIST_NOT_TEXT = "core.panel.list.not-text";      // "The list is not plain text (UTF-8); nothing was selected."
PANEL_LIST_UNREADABLE = "core.panel.list.unreadable";  // "The list could not be read; nothing was selected."
```

```rust
// crates/system/src/content.rs (new)
/// The local disk's content: a file opened as itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalContent;
impl ContentSource for LocalContent { /* below */ }

// crates/testing/src/fake_content.rs (new)
/// Files by path in memory, scripted errors, a gate that holds every read.
#[derive(Debug, Default)]
pub struct FakeContent { /* Mutex<BTreeMap<PathBuf, Result<Vec<u8>, ContentError>>>, reads, Option<Arc<Gate>> */ }
impl FakeContent {
    pub fn new() -> Self;
    /// The file `path` holds `bytes` from now on.
    pub fn put(&self, path: &Path, bytes: &[u8]);
    /// A read of `path` fails with `error` from now on.
    pub fn fail(&self, path: &Path, error: ContentError);
    /// Every read held until the gate opens.
    pub fn held(self) -> (Self, Arc<Gate>);
    /// The reads so far: path and limit.
    pub fn reads(&self) -> Vec<(PathBuf, u64)>;
}
// read_head: an unknown path → NotFound; else the first `limit` bytes, `whole` = the bytes' length <= limit.
```

- `LocalContent::read_head`: `rustix::fs::open(path, OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC |
  OFlags::NONBLOCK, Mode::empty())` (a FIFO never blocks the open); `ELOOP` (a link) and a `fstat` that is not a
  regular file → `NotAFile`; `ENOENT`/`ENOTDIR` → `NotFound`; `EACCES`/`EPERM` → `PermissionDenied`; any other error
  → `Failed`. Then reads into a buffer until `limit` bytes or the end (`EINTR` retried); at `limit` bytes, one more
  1-byte read tells `whole` (0 bytes: `true`). No unsafe code; the crate's `#![forbid(unsafe_code)]` stays.

```rust
// crates/engine/src/engine.rs
pub struct Ports { /* … */
    /// Reads a list file's content.
    pub content: Arc<dyn ContentSource>,
}
impl Engine {
    /// Reads the file `entry` of `panel` on a worker and replaces the selection with the entries it lists; every
    /// problem is said in the status line. `UnknownEntry` for a stale entry.
    pub fn load_selection(&self, panel: PanelId, entry: EntryId) -> Result<(), CommandError>;
}

// crates/engine/src/lists.rs (new)
/// The name of the list reader's thread.
const THREAD_NAME: &str = "commander-list";
/// Under the lock: refuses a stale entry; a row that is not a file says `not-a-file` and is queued; else returns the
/// read to start once the lock is released.
pub(crate) fn load_list(state: &mut State, panel: PanelId, entry: EntryId)
    -> Result<Option<ListRead>, CommandError>;
/// What a load reads: the panel, the folder it showed and the file.
pub(crate) struct ListRead { pub(crate) panel: PanelId, pub(crate) folder: Location, pub(crate) path: PathBuf }
/// Starts the read on a worker; a worker that cannot start says `unreadable`.
pub(crate) fn spawn_read(inner: &Arc<Inner>, read: ListRead);
```

- `Engine::load_selection`: locks; after shutdown `Ok(())`; `load_list` (`UnknownEntry` from the row lookup); unlocks,
  sends the events, then `spawn_read` when there is a read. Nothing is published when the read starts: the first
  `PanelChanged` of a load is its result.
- `load_list`: a row whose kind is not `EntryKind::File` (a folder, a link, the parent row) →
  `Panel::say(core_text(PANEL_LIST_NOT_A_FILE))`, `queue_panel(panel)`, `Ok(None)`; a file → `Ok(Some(ListRead {
  panel, folder: location().clone(), path }))`.
- The worker (`catch_unwind`; a panic leaves the panel as it is): `inner.ports.content.read_head(&path, LIST_LIMIT +
  1)`; then under the lock, nothing after shutdown, nothing unless the panel's `location()` is `folder` and it
  `is_ready()`; else the status: `bytes.len() > LIST_LIMIT` → `PANEL_LIST_TOO_LARGE`; not UTF-8
  (`String::from_utf8`) → `PANEL_LIST_NOT_TEXT`; `Err(NotAFile)` → `PANEL_LIST_NOT_A_FILE`; any other error →
  `PANEL_LIST_UNREADABLE`, each through `Panel::say`; else `match_list(&text, &folder.path, panel.listed_rows())` and
  `select_only(&ids, status)`, `status` = `core_text(PANEL_LIST_LOADED_ALL).with("selected", Count(ids.len()))` when
  `unmatched == 0`, else `core_text(PANEL_LIST_LOADED).with("count", Count(unmatched)).with("selected",
  Count(ids.len()))`; `queue_panel(panel)`; unlock; send.

```rust
// app/tauri/src/commands.rs
/// Selects in `panel` the entries the list file `entry` names.
#[tauri::command(async)]
pub(crate) fn load_selection(engine: State<'_, Engine>, panel: PanelId, entry: EntryId) -> Result<(), Refusal> {
    engine.load_selection(panel, entry).map_err(|error| error.refusal())
}
```

```ts
// app/ui/src/ipc/index.ts
/** Reads the list file `entry` and selects in `panel` the entries it names. */
export const loadSelection = (panel: PanelId, entry: EntryId): Promise<void> => call('loadSelection', { entry, panel });
// app/ui/src/logic/use-keymap.ts, commandFor
case 'load-selection': {
  return cursor === null ? null : (): Promise<void> => loadSelection(active, cursor);
}
```

- Runner: `core_call`: `KeyCommand::LoadSelection => CoreCall::LoadSelection`; `call`: the cursor's entry (none:
  nothing) → `self.engine.load_selection(panel, entry)`, ended at `End::Settled { panel }` with `settling = Some((panel,
  false))` set before the call and cleared after `finish`, as 02/04's sizing calls do.

## Tests

- `crates/core/src/list_question.rs` (rows: `..`, `a.txt`, `b.txt`, `notes`, folder `docs`, under `/home`), negative:
  `a_blank_line_is_skipped_and_not_counted`, `a_path_in_another_folder_matches_nothing`,
  `a_relative_path_matches_nothing`, `the_parent_row_is_never_matched` (`..` and `/home/..`), `names_are_matched_exactly`
  (`A.TXT` and `a.txt ` count as unmatched). Positive: `a_bare_name_selects_its_entry`, `a_full_path_selects_its_entry`,
  `a_folder_is_selected_by_its_name`, `crlf_line_ends_are_taken`, `a_name_listed_twice_selects_it_once`,
  `the_ids_come_in_the_listings_order`.
- `crates/system/src/content.rs` (a `FixtureTree`), negative: `a_link_is_never_followed` (a link to a file →
  `NotAFile`), `a_folder_is_not_a_file`, `a_missing_file_is_not_found`, `a_file_without_read_permission_is_denied`
  (mode `0o000`; skipped when the test runs as root, as the sandboxes' `root_reads_a_locked_folder` does). Positive:
  `a_short_file_is_whole`, `reads_at_most_the_limit` (11 bytes, limit 10 → 10 bytes, `whole` false),
  `a_file_of_exactly_the_limit_is_whole`, `an_empty_file_is_whole`.
- `crates/testing/src/fake_content.rs`, negative `an_unknown_path_is_not_found`, `a_failing_path_gives_its_error`;
  positive `gives_at_most_the_limit`, `the_gate_holds_a_read`.
- `crates/engine/tests/lists.rs` (`TREE`: `home/list.txt`, `home/a.txt`, `home/b.txt`, `home/c.txt`, `home/docs/`;
  `setup.content.put(root().join("home/list.txt"), …)`), negative: `loading_a_folder_says_not_a_file_and_selects_nothing`
  (the status before the command returns, no read), `loading_the_parent_row_says_not_a_file` (in `docs`),
  `a_stale_entry_is_refused` (`UnknownEntry`), `a_list_over_one_mib_is_refused` (`LIST_LIMIT + 1` bytes → status
  `core.panel.list.too-large`, the selection unchanged), `a_list_that_is_not_utf8_is_refused`,
  `an_unreadable_list_says_so` (`fail(PermissionDenied)`), `a_load_ended_after_the_panel_moved_changes_nothing`
  (`FakeContent::held`; load, open `docs`, wait for `Ready`, open the gate → no `PanelChanged` of the old folder's
  selection before the barrier). Positive: `a_list_of_names_replaces_the_selection` (`c.txt` selected first; `a.txt\nb.txt\n`
  → `a.txt`, `b.txt` selected, status `core.panel.list.loaded-all(selected=2)`),
  `full_paths_in_the_panels_folder_select_their_entries`, `lines_naming_nothing_are_counted` (`a.txt\nzzz\n/tmp/a.txt\n`
  → status `core.panel.list.loaded(count=2, selected=1)`), `a_list_of_exactly_one_mib_is_loaded`, `reads_once_with_the_limit_plus_one`
  (`reads()` is `[(…/list.txt, LIST_LIMIT + 1)]`).
- `app/tauri/src/commands.rs`, negative `load_selection_of_a_stale_entry_is_refused` (`unknown-entry`).
- `app/ui/src/ipc/index.test.ts`, positive `sends load_selection with the panel and the entry`.
- `app/ui/src/logic/use-keymap.test.tsx`, negative `runs nothing for load-selection without a cursor`; positive
  `sends load_selection with the cursor for the menu's load-selection`.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-testing -p commander-engine -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` → no change to `bindings.generated.ts`
- `npm run test:e2e:core` (every golden unchanged: no case loads a list yet)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/logic` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`

## Docs

`docs/architecture/README.md`: the ports — `ContentSource` (`read_head`, never through a link; `LocalContent` in
`commander-system`, one adapter of the local disk for every zone, agent's call 13); "The panels" — load a selection
(at most 1 MiB of UTF-8, a bare name or a full path in the panel's folder per line, the problems said in the status
line); the layer line and "Events and commands" — thirty-four commands, `load_selection { panel, entry }`. `docs/restrictions/privacy.md`:
a list is read only on the user's command, from the file the user points at, and stays on the Mac.

## Commit

`feat(engine): load a selection from a list file`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- `Panel::say` is 02/03's (R1): this step uses it and does not make it again (its own `say` and test dropped).
- 34 commands after this step (ruling C3): `tests/config.rs` asserts 34.
- `LocalContent` opens with `O_NOFOLLOW` and `O_NONBLOCK` through `rustix` (already a dependency of
  `commander-system`, feature `fs`): no new dependency, no unsafe code, a link never followed, a FIFO never blocks.
- The list reader runs inside `catch_unwind`; it changes nothing after shutdown or when the panel left the folder.
  It has no cancel token: one read of at most 1 MiB + 1 byte from a local file.
- No IPC type is added (`load_selection` takes `PanelId` and `EntryId`): the bindings are unchanged.
