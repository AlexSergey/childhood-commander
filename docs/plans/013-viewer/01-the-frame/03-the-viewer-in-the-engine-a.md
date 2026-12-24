# 013/01/03a — The viewer in the engine, part A: a file of a disk

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, app, ui, testing,
scripts, docs

The request, the view and the session: the engine opens the file under the cursor, looks at it on a thread of its own
and publishes its info. The whole wire comes with it. The design: [`../00-design.md`](../00-design.md), "The request and
its parts", "The view", "The engine", "The shell and the wire", "Dictionary keys"; agent's calls 11 and 13.

**After this step** `viewer` opens and closes through the IPC; the only mode is `info`, and nothing in the window asks
for it yet (01/04) or draws it (01/05). A folder, a link and a phone's file open in part B: until then they are shown
with their name and `Failed { failed.unreadable }`.

## Consumes

- 01/01: `FileStamp`, `FileFacts`, `Chunk`, `ContentSource::{facts, read_at}`, `ContentError`, `FakeContent`.
- 01/02: `Bytes`, `detect`, `FileKind`, `PictureKind`, `HEAD_BYTES`.
- As built: `session_id!`, `Workers::spawn`, `Readers::enter`, `state.queue`, `inner.send_events`, `breakdown.rs` as the
  model of an overlay, `zone_acts.rs::close`, `engine_with_content` (`crates/engine/tests/it/support/mod.rs`),
  `engine_over_content` (`crates/engine/src/testing.rs`).

## Files

- `crates/core/src/viewer.rs`, `viewer/{request,view}.rs` (new); `lib.rs`, `ids.rs`, `error.rs`, `event.rs`,
  `command.rs` (`Snapshot`), `texts.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/viewer.rs`, `viewer/{session,worker,reader,info}.rs` (new); `lib.rs`, `engine.rs`, `state.rs`,
  `zone_acts.rs`, `crates/engine/Cargo.toml` (`commander-content`); `scripts/check-crate-deps.ts` (`TABLE`: the engine).
- `crates/engine/tests/it/viewer.rs` (new), `main.rs`, `support/mod.rs`; `crates/e2e/tests/it/lines/mod.rs`
  (`viewer-changed name=<name> mode=<mode> body=<kind> notes=[…]`, or `closed`: never the body, whose `Debug` would put
  content and a token in a golden).
- `app/tauri/src/{commands,lib}.rs`, `app/tauri/build.rs`, `app/tauri/capabilities/default.json`,
  `app/tauri/tests/{bindings,config}.rs`, `app/ui/src/ipc/bindings.generated.ts` (written by the test).
- `app/ui/src/ipc/{commands,index}.ts`, `ipc/index.test.ts`, `state/reduce.ts`, `state/reduce.test.ts`,
  `test/fixtures.ts`, `app/ui/e2e/core-mock.ts`.

## Produces

```rust
// crates/core/src/ids.rs: session_id! ViewerId, a new number for each file shown

// crates/core/src/viewer/request.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ViewerMode { Image, Markdown, Html, Table, Tree, Text, Hex, Info }

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ViewerRequest {
    Open { panel: PanelId },
    Close,
}                                                                         // part B adds `SetMode` and `Reload`

// crates/core/src/viewer/view.rs
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ViewerView {
    pub viewer: ViewerId,
    pub panel: PanelId,                 // whose entry it is
    pub name: String,
    pub modes: Vec<ViewerMode>,         // those the file has, in the order of the enum
    pub mode: ViewerMode,
    pub facts: Vec<FactView>,           // the info; it fills in as it is known
    pub body: ViewerBody,
    pub notes: Vec<Text>,               // what the user must know: grown, changed, fell back to text and why
}
pub struct FactView { pub label: Text, pub value: Text }

#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ViewerBody {
    Opening,                                                    // nothing is read yet
    Failed { reason: Text },
    Info { preview: Option<String>, quick_look: bool },         // `None` and `false` until 08/02 fills them
}

// command.rs: Snapshot { …, pub viewer: Option<ViewerView> }
// event.rs:   Event::ViewerChanged { viewer: Option<ViewerView> }      wire: { "type": "viewer-changed", "viewer": … }

// crates/engine/src/engine.rs
/// Refused or accepted at once; the answer comes as `ViewerChanged`.
pub fn viewer(&self, request: ViewerRequest) -> Result<(), CommandError>;

// app/tauri/src/commands.rs
#[tauri::command(async)]
pub(crate) fn viewer(engine: State<'_, Engine>, request: ViewerRequest) -> Result<(), Refusal>;
```

The fields `said`, `browse`, `find` and `can_go_back` of the design come with the steps that fill them.

```ts
// app/ui/src/ipc/index.ts
/** Opens, changes or closes the viewer; the view comes by `viewer-changed`. */
export const viewer = (request: ViewerRequest): Promise<void>;
```

`COMMANDS` (`ipc/commands.ts`), `build.rs`, `generate_handler!` and the capability (`allow-viewer`) gain `viewer`;
`tests/config.rs` counts 62 handlers. `reduce.ts` sets `snapshot.viewer` on `viewer-changed`; the mock answers `viewer`
with `null` and its snapshot has `viewer: null`. `viewer` of `ipc/index.ts` has its test as its only user until 01/04.

### Errors

| `CommandError`  | Code              | English                            |
| --------------- | ----------------- | ---------------------------------- |
| `NothingToView` | `nothing-to-view` | There is no file under the cursor. |

`UnknownViewer` and `ViewerBusy` come with part B, their first user.

### Dictionary keys (`core.viewer.…`)

| Key                                                                                                 | English                                                                                |
| --------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| `mode.image`, `.markdown`, `.html`, `.table`, `.tree`                                               | Picture · Document · Page · Table · Tree                                               |
| `mode.text`, `.hex`, `.info`                                                                        | Text · Hex · Info                                                                      |
| `fact.name`, `.kind`, `.size`, `.created`, `.modified`                                              | Name · Kind · Size · Created · Modified                                                |
| `fact.permissions`, `.owner`, `.group`                                                              | Permissions · Owner · Group                                                            |
| `fact.value`                                                                                        | {value}                                                                                |
| `kind.picture`, `.markdown`, `.html`, `.csv`, `.tsv`, `.json`, `.xml`, `.text`, `.drawn`, `.binary` | Picture · Markdown · HTML · CSV · TSV · JSON · XML · Text · Document or media · Binary |
| `failed.gone`                                                                                       | The file is no longer there.                                                           |
| `failed.permission`                                                                                 | You have no permission to read this file.                                              |
| `failed.unreadable`                                                                                 | The file could not be read.                                                            |

The labels of the modes are read by the UI from the dictionary by the mode's name (`core.viewer.mode.<mode>`). The kinds
have no value but their own text, so `value` of the fact "Kind" is that text itself. Permissions are written `rwxr-xr-x`
with `s` and `t` where those bits are set, then the number: `rwxr-xr-x (755)`.

## The engine

```rust
// crates/engine/src/viewer/session.rs
#[derive(Debug, Default)]
pub(crate) struct Viewers { full: Option<Session> }                          // part B adds `away`, 08/01 `quick`
pub(crate) struct Session { view: ViewerView, file: Shown, cancel: CancelToken, mailbox: Mailbox }
/// What is shown: where it is and the stamp it was looked at with.
pub(crate) struct Shown { at: Location, stamp: Option<FileStamp>, kind: Option<FileKind> }   // part B adds `held`
// crates/engine/src/viewer/reader.rs
/// The engine's `Bytes` of a file shown: `ContentSource::read_at` with its stamp, each read inside `readers.enter(&zone)`, the token
/// looked at after entering. Every mode reads by it; part B reads a phone's bytes, held whole, by the same type.
pub(crate) struct ShownBytes;
// crates/engine/src/viewer/session.rs
/// Under the lock: a new `ViewerId` and a session of `panel` on `at`, in `Opening`. Who calls it closes the one before, puts
/// the session in its place, queues its event, and gives `Start` to `spawn` once the lock is released.
/// `UnknownZone` for a zone that is gone, `Internal` when the numbers of the viewers ran out; nothing changed then.
pub(crate) fn begin(state: &mut State, panel: PanelId, at: Location, name: String)
    -> Result<(Session, Start), CommandError>;
/// The worker of a session begun; `Failed { failed.unreadable }` when no thread can start.
pub(crate) fn spawn(inner: &Arc<Inner>, start: Start);
```

`begin` and `spawn` are the one way to a session: a link followed (06/03) and the quick view (08/01) take it too. The
channel's token comes with 02/01, the way back with 06/03.

- **`Open`**, under the lock: a zone that is closed or leaving is refused as the breakdown refuses it (`refuse_closed`);
  no row, or `..`, is `NothingToView`. Then the session before is closed, a new `ViewerId` taken, the view published at
  once with the name, `modes: [Info]`, `mode: Info`, `facts: []`, `body: Opening`; the lock is dropped, the events sent,
  and the worker spawned. A thread that cannot start is `Failed { failed.unreadable }`.
- **The worker**, `commander-viewer`, one per session, takes requests from its mailbox: **one waiting request per kind,
  numbered**, given in the order they came; a newer one replaces the older of its own kind alone. It is a
  `Mutex` and a `Condvar`, and is closed with the session, which wakes the worker; the worker then ends. Its work is in
  `catch_unwind`: a panic is `Failed { failed.unreadable }` and the thread goes on with the next request.
- **The order of a file's info**: `facts` (name, size, created, modified, permissions, owner, group are published), then
  `read_at(0, HEAD_BYTES)` and `detect` (the kind is put after the name, `body: Info`). Two events at most. A failure of
  the second leaves the facts and says why in `Failed`.
- **The first word is said under the lock**: when `Engine::viewer` returns, the snapshot already holds the
  new viewer in `Opening`. Whoever waits looks at the snapshot until the body is not `Opening`.
- **An answer is published only** while `viewers.full` holds the session's id and its token is not cancelled, looked at
  under the lock that queues the event.
- **`Close`** cancels, takes the session out and publishes `None` at once, whatever its thread does. `Close` with
  nothing open is `Ok` and publishes nothing.
- **`viewer::zones_changed(state)`** beside `breakdown::zones_changed` in `refresh_table`: a session whose zone is gone
  or leaving is closed. `zone_acts.rs::close` calls it too, so an eject cancels first and then waits in `readers.wait`
  for the one read under way, as for any reader.
- **`shutdown`** cancels the session with the other kinds.
- **What a panel does meanwhile** changes nothing of the viewer: a listing, a sort or another folder leaves it open.

## Tests

`crates/engine/tests/it/viewer.rs`, on `engine_with_content` (a file is in the tree and in `FakeContent`). Every wait is
on an event or a `Gate`. `mod negative`:

- `open_on_the_parent_row_is_refused_nothing_to_view`, `open_in_an_empty_root_is_refused_nothing_to_view`
- `open_in_a_zone_that_is_leaving_is_refused`, `close_without_a_viewer_is_ok_and_says_nothing`
- `a_file_that_is_gone_is_failed_gone`, `a_file_without_permission_keeps_its_facts_and_says_so`
- `a_panic_of_the_disk_is_failed_and_the_next_open_works`
- `a_disk_that_does_not_answer_leaves_the_engine_usable_and_closes_at_once` (`held()`: a command answers, `Close`
  publishes `None` while the gate is shut, and what the read brings later is never published)
- `a_file_opened_over_another_never_shows_the_first_ones_answer`
- `a_zone_that_goes_away_closes_its_viewer`, `an_eject_cancels_the_viewer_and_waits_for_its_read`
- `shutdown_ends_a_viewer_that_waits`

`mod positive`: `open_says_opening_at_once_with_the_name`, `the_info_of_a_file_names_its_facts_in_order`,
`the_kind_comes_from_the_bytes_not_the_name`, `the_snapshot_holds_the_viewer`,
`the_viewer_stays_while_its_panel_goes_elsewhere`, `at_most_64_kib_are_read_for_the_info`,
`the_snapshot_says_opening_before_open_returns`. In `viewer/session.rs`: negative `a_closed_mailbox_gives_nothing`;
positive `a_newer_request_replaces_its_own_kind_alone`, `the_waiting_requests_come_in_order`.

`crates/core`: `error.rs` (the code is in `CODES`), `event.rs` `viewer_changed_has_its_wire_form` (open and closed),
`viewer/request.rs`: negative `an_unknown_kind_is_refused`, positive `every_request_reads_its_wire_form`;
`viewer/view.rs` `a_view_has_its_wire_form`.

`app/tauri/src/commands.rs`: negative `viewer_open_on_the_parent_row_is_refused_nothing_to_view`; positive
`viewer_close_without_one_is_ok`. UI: `ipc/index.test.ts` `sends a viewer request as it is`; `state/reduce.test.ts`
negative `a closed viewer leaves the snapshot`, positive `an open viewer is kept in the snapshot`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine --locked`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then
  `cargo nextest run -p commander-app --locked`
- `npm run test:e2e:core` (no golden may change); `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo fmt --all --check`; `npm run check:crate-deps`; `npm run test:scripts`; `npm run check:machete`
- `npm run test:ui`; `npm run test:e2e:ui`; `npm run lint:ts`; `npm run lint:code`; `npm run knip`

## Docs

- `docs/architecture/README.md`: the engine's edge to `commander-content`; the thread `commander-viewer`; a section "The
  viewer" (the session, its answers, what closes it); `Snapshot`, the event, the command and the count of commands.

## Pre-flight

- One mailbox for the whole plan: one waiting request **of each kind**, numbered. No later step builds it again.
- `Engine::viewer` says the first word under the lock before it returns; the player and the cases lean on it.
- The worker's body is in `catch_unwind(AssertUnwindSafe(..))`; no read under the lock; each read inside
  `readers.enter(&zone)`.
- `event_line` never prints the body: its `Debug` would put content and a token in a golden.

## Commit

`feat(engine): a file opens in the viewer with its info`
