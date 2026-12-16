# Folder watches answer slowly when many are asked at once, and the app's start waits for one

**Status:** fixed ([plan 022, step 02/01](../../plans/022-volumes/02-volumes-as-zones/01-the-list.md): no folder is
watched any more, the volumes come from the system's disks) · **Updated:** 2026-12-14

## Symptom

Seen in tests only. Many tests that each compose an engine over a volumes folder ran at once, and each waited for
seconds before its first act: 4 to 27 s in the app's tests, once 46 s. The app asks for one watch, of `/Volumes`, and
waits for its answer before its window has anything to show. So on a Mac whose file events service is busy the start
could take as long. That was not seen, and the app's start was not measured.

## Cause

`LocalZones::watch` (`crates/system/src/local_zones.rs`) starts the watch through `notify`, which calls the system's
`FSEventStreamStart`. A sample of a waiting test showed that this call waits for the answer of the system's service,
`fseventsd`, and the service answers many such calls slowly. `Engine::new` (`crates/engine/src/engine.rs`) calls
`Zones::watch` on its own thread, before the first listings are started, and `compose` (`app/tauri/src/compose.rs`)
calls `Engine::new` in the app's setup.

## What was tried

In the tests: the fixtures of the app, the sandboxes' runner and the phones' tests name a volumes folder that is not
there, so nothing is registered (plan [023](../../plans/023-android-devices/readme.md), step 04/04). The 118 tests of
the app took 0.26 s after that. The watch itself is tested in `commander-system`. `crates/e2e/tests/it/browse.rs` needs
its folder and still takes 11 to 17 s; the cause is taken to be the same, it was not sampled.

In the app: nothing.

## Options left

None is needed: the crate `notify` is gone, and no folder is watched. The app's start was not measured; plan 022 looks
at it on a real Mac in step 06/03. As they were:

- Start the watch on a thread of its own, so that the engine starts without it. A volume mounted before the watch
  answers is then seen by listing the zones once more when it has.
- Measure the start first, on a Mac whose file events service is busy.
