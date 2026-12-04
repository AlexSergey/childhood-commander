# 002/02 — Engine

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** engine, testing

`commander-engine`: the module registry, the event bus, the zones and the panels' model, module actions and one
operation at a time — and the fakes of the ports in `commander-testing` it is tested with. The design:
[`../00-design.md`](../00-design.md), "Zones", "The panels' model lives in the core", "A module", "Events and
commands".

Depends on plan 01. The engine depends on `commander-core` (and `thiserror`) only; `commander-testing` is its
dev-dependency. No async runtime: `std::thread` and `std::sync::mpsc`; every wait in a test has a timeout used only as
a failure guard, never as a timing assumption.

## Steps

| #   | Step                                                    | Status      | Consumes    |
| --- | ------------------------------------------------------- | ----------- | ----------- |
| 01  | [Fakes of the ports](./01-fakes-of-the-ports.md)        | ✔️ done | 01          |
| 02  | [Registry and event bus](./02-registry-and-bus.md)      | ✔️ done | 01          |
| 03  | [Zones and the panels' model](./03-zones-and-panels.md) | ✔️ done | 01, 02/02   |
| 04  | [The engine and browsing](./04-engine-and-browsing.md)  | ✔️ done | 02/01–02/03 |
| 05  | [Module actions](./05-module-actions.md)                | ✔️ done | 02/04       |
| 06  | [One operation at a time](./06-one-operation.md)        | ✔️ done | 02/05       |

## Agent's calls (to check)

1. **A listing runs on its own thread per panel** and a new one cancels the old; the panel shows `Loading` with the
   core's status text until the whole listing is in, then one `PanelChanged`. Paging the view to the UI by visible
   rows stays with plan 003 (agent's call 6 of the design).
2. **Entry ids come from one counter per engine**, so an id from an old listing never matches an entry of a new one
   (`UnknownEntry`), whatever the folder.
3. **One module action at a time** (`ActionRunning` for a second one), on its own thread, a panic caught and reported
   as `ActionFailed` with `core.module.failed`; browsing never waits for it.
4. **Both panels start in the home folder on the startup disk**; the home is given to the engine
   (`EngineConfig::home`), looked up once by the app. Without a startup-disk zone the engine does not start.
5. **A zone that disappears** cancels its listings and its operation (which ends `Failed` with
   `core.operation.zone-gone`), and moves every panel showing it to the home folder; once listed there, the panel's
   status stays `core.panel.zone-gone` until the next command on that panel (pre-flight ruling F14).
6. **Operation progress is throttled by the `Clock` port**: at most one `OperationProgress` per second of the clock
   per operation, the first and the last always sent (the clock counts whole seconds).
7. **An operation's items must be entries the target listed**: the selected entries when something is selected (the
   cursor's entry counts only if it is selected), else the cursor's entry alone; a destination or a parent must be the target's folder
   or the other panel's folder (`check_listed(operation, target, other_folder)`, pre-flight ruling F10); anything else
   is refused as `NotListed` before the port is called.
9. **Engine test helpers exist twice**: `src/testing.rs` (`#[cfg(test)]`) for unit tests and `tests/support/mod.rs`
   for the integration tests, which cannot see `cfg(test)` code of `src/` (pre-flight ruling F2).
8. **`shutdown` cancels and waits at most 5 s** for the engine's threads, then leaves them to the app's exit; dropping
   the engine shuts it down.

## Conclusions

Built 2026-12-04: `commander-engine`, the one place that holds the app's state and drives modules, listings and
operations, tested on the fakes of `commander-testing`.

**Built**

- The fakes of every port (`FakeFolderSource`, `FakeZones`, `FakeClock`, `RecordingOperations`, `Gate`); the registry
  and the bus; the zone table and the panels' model; the engine with its listings and browsing commands; module actions;
  one operation at a time.
- Beyond the steps: `workers.rs` counts and joins every engine thread, and one outbox in the state sends events in the
  order of the changes, outside the lock. The lock order is `watching` → `state` and `settings_updates` → `state`; no
  port is called under the state lock.

**Decided**

- A module that fails or panics loses every outcome it reported (no partial operation request).
- A module's navigation stays inside its zone's root; its texts stay in its namespace; a foreign failure text becomes
  `core.module.failed`.
- An operation acts on the selection when it is not empty, else exactly on the cursor's entry, checked against the
  panel's current listing when the run ends; a new folder's name is one plain name. The check moved to the core in the
  final review (`check_listed`).
- Engine tests never sleep: they wait on events, gates and the workers' join; the suites ran repeatedly without a flake.

**Left for later**

- A relist after an operation loses the cursor and the selection (plan 005).
