# 022/03/01 — The zones' worker

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** engine, docs

One thread of the engine, `commander-zones`, reads the zones. The adapters' watcher and the end of a listing only wake
it, so a ready panel is sent before the zones are read again and no thread of an adapter ever holds the engine. The
design: [`../00-design.md`](../00-design.md), "The engine", first point.

**After this step** a listing that is done is shown at once, however slow a mounted volume is. The zones themselves may
still come late: their space is read inside `list` until 03/02.

## Consumes

- 02/01: the epoch in `ZoneTable::refresh`.
- As built: `refresh_zones`, `refresh_table`, `zones_changed`, `Inner.watching` (`engine.rs`), `finish`, `end_listing`
  (`listing.rs`), `Workers` with its private `Count` and `Running` (`workers.rs`), `FakeZones`, `Gate`.

## Files

- `crates/engine/src/zone_worker.rs` (new); `workers.rs`, `engine.rs`, `listing.rs`, `lib.rs`.
- Tests that read a snapshot right after a change of `FakeZones`: `crates/engine/src/operations.rs` (`connect`,
  `opening_while_a_run_ends`), `crates/engine/src/actions.rs`, `crates/engine/tests/it/support/mod.rs`
  (`connect_phone`), `browsing.rs`, `breakdown.rs`, `questions.rs`, `sorting.rs`.

## Produces

```rust
// crates/engine/src/zone_worker.rs
/// Asks for a look at the zones. Cheap to clone; holds nothing of the engine, so an adapter may keep it for good.
#[derive(Clone)]
pub(crate) struct ZoneWakes(Arc<Wakes>);
impl ZoneWakes {
    pub(crate) fn new(workers: &Workers) -> Self;
    /// A look begins after this call, one for all the calls before it begins. Returns at once; nothing after `close`.
    pub(crate) fn wake(&self);
    /// No look begins from now on, and the worker ends; a look that was only asked for is dropped.
    pub(crate) fn close(&self);
}
/// Starts `commander-zones`: waits for a wake, calls `look`, again. A look that panics ends alone.
pub(crate) fn start(wakes: ZoneWakes, look: impl Fn() + Send + 'static) -> io::Result<JoinHandle<()>>;

// crates/engine/src/workers.rs
impl Workers {
    /// Counts as a running thread until it is dropped, for `wait`; `None` once the workers are closed.
    pub(crate) fn hold(&self) -> Option<Running>;
}

// crates/engine/src/engine.rs
/// Reads `Zones::list` and refreshes the table (`refresh_zones` of today); called by `commander-zones` alone.
fn look_at_zones(inner: &Arc<Inner>);
```

- `Wakes { asked: Mutex<Asked>, woken: Condvar }`, `Asked { look: Option<Running>, closed: bool }`. A wake puts a
  `Running` there when there is none; the worker takes it out, looks, and drops it after the look. So `Workers::wait`,
  and with it `wait_idle` of the tests and `shutdown`, waits for every look asked for and under way, but not for the
  thread that only sleeps. **The thread is therefore not started by `Workers::spawn`**: `wait` joins what `spawn`
  started, and would wait for ever.
- The worker takes the wake **before** it calls `list`: a change during a look leaves a wake for the next one.
- `Inner.zone_wakes: ZoneWakes`; `Inner.watching` goes, as one thread reads the zones. `Engine` keeps the `JoinHandle`,
  not `Inner`: the worker has a `Weak<Inner>`, upgrades it for one look, and may be the last to drop it.
- `Engine::start`: the first list as today, the worker, `zones.watch(Box::new(move || wakes.wake()))`, then one `wake`,
  for what changed between the first list and the watch. A thread that cannot start is `EngineError::Spawn`.
- `finish` (`listing.rs`): `end_listing`, **`inner.send_events()`**, `zone_wakes.wake()`, then the folder to be listed
  again, if there is one. `refresh_table` and what a gone zone does to a panel, a run, a question and a breakdown stay.
- `shutdown`: `shut_down` is set, `zone_wakes.close()`, `workers.close()`, `workers.wait(limit)`. Only when that says
  all ended is the handle joined; a look that hangs is left to the process's end. It finds `shut_down` and changes
  nothing.

**What the user may see now.** A volume pulled out during its own listing: the panel says that its folder is not there
and goes home a moment later, where today both came as one. A listing that ended well a moment after the pull is shown,
then the panel goes home.

## Concurrency: what the tests must prove

| Risk | Rule | Test |
| --- | --- | --- |
| a wake lost while a look runs | taken before the look, not after | `a_change_during_a_look_is_seen_by_the_next` |
| a wake lost before the watch | one wake after `watch` | `a_zone_that_came_before_the_watch_is_seen` |
| a wake lost, or waited for, at shutdown | `close` drops it with its `Running`, and wakes the sleeper under the same lock | `shutdown_ends_a_worker_that_waits`, `a_wake_after_shutdown_does_nothing` |
| a look that never returns | the limit of `shutdown`, no join without it | `shutdown_gives_up_on_a_look_that_hangs` |
| a look that panics leaves the zones dead | `catch_unwind` around each | `a_list_that_panics_does_not_end_the_worker` |
| lock order | `list` is called with no lock of the engine's; `wake` takes only the wakes' lock, then the workers' count | `a_watcher_called_under_the_state_lock_returns` |
| a deadlock by dropping the engine on an adapter's thread | the watcher holds `ZoneWakes` alone | `the_watcher_does_not_keep_the_engine_alive` |

## Tests

`crates/engine/src/zone_worker.rs`, negative: `a_wake_after_close_starts_no_look`, `close_ends_a_worker_that_waits`,
`a_look_that_panics_is_not_the_last`; positive: `many_wakes_before_a_look_are_one_look`,
`a_wake_during_a_look_is_one_more`, `wait_waits_for_a_look_asked_for` (each with a `Gate` in `look`).

`crates/engine/src/engine.rs`, negative: the rows of the table above from `shutdown_…` and `a_list_that_…` on, over a
`Zones` whose `list` waits at a `Gate`; positive: `a_ready_panel_is_sent_while_the_zones_are_still_read` (the gate of
`list` is closed when `PanelChanged` with `Ready` comes), `a_change_during_a_look_is_seen_by_the_next`,
`a_zone_that_came_before_the_watch_is_seen`; `a_changed_space_is_sent_after_the_next_listing` stays as it is.

**The tests that change** wait for what they read: a unit test by `wait_idle`, an integration test by the next
`ZonesChanged`. In `a_panel_that_shows_a_zone_that_goes_away_still_goes_home_while_it_opens_another` and
`a_zone_removed_under_a_pending_open_keeps_the_panel_and_says_gone` the gate opens only after that event. No assertion
gets weaker; each changed test is named in the report.

## Checks

- `cargo nextest run -p commander-engine`, then twenty times over:
  `cargo nextest run -p commander-engine --stress-count 20 zone`
- `npm run test:e2e:core` (no golden changes), `npm run lint:rust`

## Docs

- `docs/known-issues/system-watcher-holds-the-engine.md`: `fixed` by this step, moved to `fixed/` with its row and the
  links in `docs/plans/003-base-ui/` and `docs/plans/023-android-devices/`.
- `docs/known-issues/engine-zones-list-delays-listings.md`: the listings do not wait any more; what is left is the space
  (03/02). Its status stays `open`.
- `docs/architecture/README.md`: "Zones" (who reads them, the order of the events), the threads, "Phones" where
  `commander-phones` is said to refresh the zones.

## Commit

`feat(engine): the zones are read by a worker, after the panel is shown`

## Pre-flight

- `Running` (`workers.rs`) becomes `pub(crate)`, its field private: `hold` gives it away.
- `refresh_zones` has two callers today, `finish` and the watcher: both wake now, `look_at_zones` is called by the
  worker alone. `Inner.shutdown_limit` stays; 05/02 turns it into `Limits`.

## Notes from the implementation

- `Wakes` has a clone of `Workers` too, for `hold`: a clone is the same count and the same handles, nothing of the
  engine.
- A look that finds nothing changed sends no events; `finish` sends its own before the wake.
- `a_listing_with_unchanged_zones_sends_no_zones_changed` is a unit test now: from outside nobody can tell that the look
  after a listing is over. `all_none_and_invert_publish_the_panel_before_they_return` is one too: it holds only when no
  other thread is sending, which it did not wait for.
