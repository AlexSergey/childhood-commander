# 013/01/03b — The viewer in the engine, part B: folders, links, phones and changes

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, app, ui, testing,
docs

Everything else that can be under the cursor, and what changes while it is shown: a folder, a link, a phone's file, a
file that grew or was replaced, a disk that does not answer. The design: [`../00-design.md`](../00-design.md), "The
engine", "Dictionary keys", "Limits"; agent's calls 11 and 13.

**After this step** the engine answers `Open` for every entry of a panel, and `Reload` and `SetMode` with it. Nothing in
the window asks for it yet (01/04).

## Consumes

- 01/03 part A: `ViewerRequest`, `ViewerView`, `ViewerBody`, `Viewers`, `Session`, `Shown`, `Mailbox`, `begin`, `spawn`,
  the worker with its `catch_unwind`, `viewer::zones_changed`, `CommandError::NothingToView`,
  `crates/engine/tests/it/viewer.rs`.
- 01/01: `ContentSource::resolve`, `Chunk.grown`, `ContentError::{Changed, TooLarge}`,
  `FakeContent::{grow, replace, link, folder, held}`.
- As built: `walk` (`crates/engine/src/walk.rs`), `ZoneFiles::{look, open}`, `ZoneError::of`, `Zones::files`,
  `ZoneKind::is_on_disk`, `ZoneTable::zone_at`, `Gate`.

## Files

- `crates/core/src/viewer/request.rs`, `crates/core/src/{zone_files,error,texts}.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/viewer.rs`, `crates/engine/src/viewer/{session,worker,reader,info}.rs`;
  `crates/engine/tests/it/viewer.rs`.
- `app/ui/src/ipc/bindings.generated.ts` (written by its test); `app/ui/src/ipc/index.test.ts`.
- Docs, below.

## Produces

```rust
// crates/core/src/viewer/request.rs, ViewerRequest
    SetMode { viewer: ViewerId, mode: ViewerMode },
    Reload { viewer: ViewerId },

// crates/core/src/zone_files.rs
/// The file `path` of a zone, whole: read 64 KiB at a time, `cancel` looked at between two; `TooLarge` above `limit`, by
/// the size the zone tells before a byte is asked for, and by the bytes that came.
pub fn zone_whole(files: &dyn ZoneFiles, path: &Path, limit: u64, cancel: &CancelToken) -> Result<Vec<u8>, ContentError>;

// crates/engine/src/viewer/session.rs
pub(crate) const HUNG_VIEWERS: usize = 4;
pub(crate) const PHONE_LIMIT: u64 = 64 * 1024 * 1024;
Viewers { …, away: usize }                  // the closed sessions whose threads are not all back
// `held`: a phone's file, whole; `row`: the panel's row; `link`: the name of the link followed; `looked`: Open was
// answered; `unread`: what every mode shows when a look found nothing to read
Shown { …, held: Option<Arc<Vec<u8>>>, unread: Option<ViewerBody>, row: Option<Row>, link: Option<String>,
        looked: bool }
// `work`: a new token for each work the worker takes, cancelled by `Reload` and the session's end; `back`: no thread
// could start
Session { …, work: CancelToken, back: bool }
Start { viewer: ViewerId, mailbox: Mailbox }
/// Held by each thread of a session, a clone of its `Arc` each; its last `Drop` tells the engine that the session's
/// threads are back.
pub(crate) struct Held;
```

A cancelled `zone_whole` answers `Failed`: nobody reads the answer of a cancelled work.

`Start` lost part A's `zone`, `on_disk` and `cancel`: a followed link moves the session to another zone, so the worker
reads the zone under the lock for each work, together with that work's token.

### Errors

| `CommandError`  | Code             | English                                                               |
| --------------- | ---------------- | --------------------------------------------------------------------- |
| `UnknownViewer` | `unknown-viewer` | The file is no longer shown.                                          |
| `ViewerBusy`    | `viewer-busy`    | The disk of the files opened before does not answer. Try again later. |

### Dictionary keys (`core.viewer.…`)

| Key                               | English                                                             |
| --------------------------------- | ------------------------------------------------------------------- |
| `fact.link`                       | Points to                                                           |
| `fact.holds` / `fact.holds.value` | Holds / {count} item · {count} items                                |
| `kind.folder`, `kind.link`        | Folder · Link                                                       |
| `failed.changing`                 | The file keeps changing. Press ⌘R to read it again.                 |
| `failed.phone-too-large`          | Files on a phone are shown up to {limit}. Copy it to the Mac first. |
| `note.link`                       | This is what the link "{name}" points to.                           |
| `note.grown`                      | The file has grown since it was opened. Press ⌘R to read it again.  |
| `note.changed`                    | The file changed and was read again.                                |

## The engine

- **A `viewer` that is not the open one**, and a mode not in `modes`, are `UnknownViewer`; `SetMode` to the mode shown
  is `Ok` and publishes nothing. `SetMode` too says its first word under the lock: when `Engine::viewer` returns, the
  snapshot holds the new mode, with `Opening` where its body is not at hand.
- **`Reload`** looks at the same path again from the start: a new stamp, no notes; the `ViewerId` stays. It follows no
  link: of a link that was followed it looks at the resolved path again, and `note.link` stays, being still true. It
  cancels `Session.work`, so the new look begins without a wait for a folder's walk or a phone's read; the late result
  is dropped under the lock that queues the event. A phone's read stops between two blocks.
- **After a look that failed** `SetMode` shows the failure again in the new mode, never `Opening`; so does what has no
  bytes, a folder.
- **`Changed`** in a read: the file is looked at again and the same request answered once more, with `note.changed`. A
  second `Changed` in a row is `Failed { failed.changing }`. **`grown`** adds `note.grown` once; nothing is read again
  unasked.
- **A folder**: `modes: [Info]`; its facts without the size, then, on a zone whose volume is not `network`, `fact.holds`
  (files, folders and links together) and `fact.size` from `walk` with `Session.work`, published once at the end. Read
  only in part, it has a note too: `core.panel.counted.partial` (`Tally::text`), or `core.breakdown.unreadable` and no
  count when the folder itself could not be listed.
- **A link**: `resolve`, then the file or the folder it leads to is shown under its own name, with `fact.link` (the
  resolved path) and `note.link` (the link's name). A link to nothing shows the link's own facts, the kind `kind.link`,
  `fact.link` with the link's own text, and `Failed { failed.gone }`. What it leads to may be on another volume: the
  session then belongs to the zone of the resolved path (`state.zones.zone_at`), and is read there; with no zone for it,
  `Failed { failed.gone }`.
- **A phone's file** (`!info.kind.is_on_disk()`): the name, the size and the time are the row's; permissions, owner and
  group are left out. `zone_whole` with `PHONE_LIMIT` (64 MiB), also for the info alone, as every later
  mode needs it; the bytes are kept in `Shown.held`, then `detect`. Above it
  `failed.phone-too-large` with `limit` as a size, the facts staying. A phone's folder has its name and kind alone.
- **`HUNG_VIEWERS`** (4): a closed session whose threads have not all come back is counted in `away`; `Held` takes it
  off whether they returned or panicked, by one function of `viewer.rs` that 08/01 extends to wake its follower. 03/02's
  index and 03/03's search take a clone of the same `Held`. At 4 the file opened takes the place of the one shown and
  waits at `Opening`; after `VIEWER_PATIENCE` (1 s) it is `Failed` with the text of `ViewerBusy` (V110, V115; this step
  was built with a refusal that left what was shown).

## Tests

`crates/engine/tests/it/viewer.rs`. Every wait is on an event or a `Gate`. `mod negative`:

- `a_mode_the_file_does_not_have_is_refused_unknown_viewer` (asked of a folder, which never gains one),
  `a_request_for_a_closed_viewer_is_refused_unknown_viewer`
- `four_viewers_that_do_not_come_back_refuse_the_fifth`, `one_that_comes_back_lets_the_next_open`
- `a_file_that_changes_twice_in_a_row_is_failed_changing`, `a_link_to_nothing_shows_the_link_and_says_so`
- `a_phones_file_above_the_limit_is_not_read_and_says_so`, `closing_stops_the_read_of_a_phones_file`
- `a_folder_of_a_network_volume_is_not_counted`, `a_folder_read_in_part_says_so_once`,
  `a_folder_that_cannot_be_listed_says_so_and_is_not_called_empty`
- `a_reload_does_not_wait_for_the_walk_of_a_folder`, `a_reload_does_not_wait_for_the_read_of_a_phones_file`,
  `closing_stops_the_walk_of_a_folder`; in `viewer.rs`
  `another_mode_of_a_file_that_could_not_be_looked_at_says_why_again`

`mod positive`: `a_file_that_changed_is_read_again_once_with_a_note`,
`a_file_that_grew_has_a_note_and_is_not_read_again`, `reload_reads_the_file_again_and_drops_the_notes`,
`the_info_of_a_folder_counts_what_it_holds`, `a_link_shows_its_target_with_a_note`, `the_info_of_a_phones_file`.

`crates/core`: `error.rs` (the two codes are in `CODES`); `viewer/request.rs`:
`set_mode_and_reload_read_their_wire_form`; `zone_files.rs`: negative `a_file_above_the_limit_is_not_opened`,
`a_file_longer_than_the_zone_told_is_too_large`, `a_cancelled_read_stops_between_two_blocks`; positive
`a_file_of_a_zone_is_read_whole`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine --locked`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then
  `cargo nextest run -p commander-app --locked`
- `npm run test:e2e:core` (no golden may change); `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo fmt --all --check`; `npm run check:crate-deps`; `npm run test:scripts`; `npm run check:machete`
- `npm run test:ui`; `npm run test:e2e:ui`; `npm run lint:ts`; `npm run lint:code`; `npm run knip`

## Docs

- `docs/architecture/README.md`, "The viewer": a folder, a link, a phone's file, a file that changes, the hung threads.

## Pre-flight

- A link is followed only here, on the user's own `Open`, and what it leads to is said (`note.link`). The quick view
  (08/01) never comes to this branch.
- `state.lock` is never held while `zone_whole`, `walk` or `resolve` runs; `Held`'s `Drop` takes the lock, so no guard
  is dropped under it.
- The view and the wire gain variants only: the bindings change by `SetMode` and `Reload`, no golden does.

## Commit

`feat(engine): folders, links and phones in the viewer`
