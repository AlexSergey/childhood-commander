# 023/02/04 — Phones come and go

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, mtp, testing, system, engine,
docs

`PhoneZones`: the phones plugged in now as a `Zones`, kept by a thread of its own that hears the bus, opens the sessions
and reads the storages; what a phone that is not ready is called and why; the keys that hold a fingerprint and never a
serial number. And the hot plug of the real bus. Nothing composes it yet: 03/02 does, after 03/01 made the engine safe
for a path that is not the Mac's. The design: [`../00-design.md`](../00-design.md), "The core: zones" (`ZoneState`),
"The core: USB", "Time limits", "Threads and locks", "Phones as zones", "Privacy"; decisions 7, 10 and 11; agent's calls
2, 7, 8, 9 and 39 to 41.

**What the first phone did** (01/02), which this step is built for: right after a plug it opened a session without a
storage and sent `StoreAdded` 1 to 11 ms later, in the same session. It left USB twice as File transfer was chosen, and
once as the access to its files was allowed, by the user's account (the cause is not confirmed); the next run found it
back. Each time the link or the events said `Failed` first, and the bus did not list it any more a few ms later. A
pulled cable said the same, once (01/03); `Failed` and `Gone` are handled alike. With
its screen locked it went on working. Plugged in with its screen locked it was not on USB at all (the user's account),
so there is nothing to list then.

## Consumes

01/01: `UsbBus`, `UsbPhone`, `UsbId`, `PhoneInterface`, `UsbEvents`, `UsbError`, `NusbBus`. 02/01: `HostRules`. 02/02:
`FakeUsbBus` (its own `watch`, `allow_access`), `FakePhone` (`showing_storages_late`, `leaving_as_failed`), `Fault`.
02/03: `Session`, `Epochs`, `SessionEnd`, `Notice`, `Turn::storages`, `decode_event`, `PhoneEvent`. As built: `Zones`,
`ZoneInfo`, `ZoneKey`, `ZoneKind::Phone`, `Space`, `ZonesWatcher`, `FolderSource` (`crates/core/src/zone.rs`,
`source.rs`), `CancelToken`.

## Files

- `crates/core/src/zone.rs` — `ZoneState`, `ZoneInfo.state`; `crates/core/src/lib.rs` — its export.
- Every place that builds a `ZoneInfo` gains `state: ZoneState::Ready`: `crates/testing/src/fake_zones.rs`,
  `crates/system/src/local_zones.rs` (two), and the tests in `crates/core/src/zone.rs`,
  `crates/engine/src/{actions,engine,operations,zones}.rs`, `crates/engine/tests/it/{browsing,questions,sorting}.rs`.
- `crates/core/src/usb.rs` — `UsbBus::watch`; `crates/testing/src/fake_usb_bus.rs` — its `watch` becomes the trait's.
- `crates/mtp/src/zones.rs` (new) — `PhoneZones`, its `Zones`.
- `crates/mtp/src/zones/list.rs` (new) — `Listed`: the phones, their states, the zones made of them; pure.
- `crates/mtp/src/zones/keys.rs` (new) — the fingerprint, the keys, the shown names; pure.
- `crates/mtp/src/zones/keeper.rs` (new) — the thread `commander-phones`.
- `crates/mtp/src/zones/hearing.rs` (new) — the threads `commander-phone-events`.
- `crates/mtp/src/usb/hot_plug.rs` (new), `crates/mtp/src/usb.rs` — `NusbBus::watch`.
- `crates/mtp/src/lib.rs` — `pub use`; the `expect(dead_code)` lines that no longer hold.
- `crates/mtp/tests/it/{main,zones}.rs` (new) — the tests through the public API.
- `crates/mtp/Cargo.toml` — `blake3` (the workspace's), `futures-core`; `Cargo.toml` — `futures-core =
  { version = "=0.3.34", default-features = false }`, the version `Cargo.lock` already holds.
- `docs/architecture/README.md`, `docs/dependencies.md`, `docs/restrictions/privacy.md`, `docs/testing.md`.

## Produces

```rust
// crates/core/src/zone.rs
/// Whether a zone can be used now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ZoneState {
    #[default] Ready,
    /// A phone that shows no storage: the access to its files is not allowed yet, or its USB mode is not File transfer.
    /// The two look the same. A locked screen alone is not this: a phone that answers is `Ready`.
    Locked,
    /// A phone that shows only its debugging interface. Not seen on the first phone: charging only, it was `Locked`.
    Charging,
    /// Another program holds the phone.
    Busy,
    /// It stopped answering.
    Silent,
}
pub struct ZoneInfo { /* as today, then: */ /// Whether it can be used now; a place on the disk always is `Ready`.
    pub state: ZoneState }

// crates/core/src/usb.rs, in `UsbBus`
    /// Calls `changed` again a few times, some moments apart, then no more: a phone said that it is gone, and the list
    /// may not say so yet, or it may be coming back. It never blocks.
    fn look_again(&self);
    /// Calls `changed` after every plug and unplug, and again some moments later, from a thread of the bus, until it is
    /// dropped; a later one replaces it. Started before the first `phones`, so nothing is missed. It never blocks.
    fn watch(&self, changed: Box<dyn Fn() + Send + Sync>);

// crates/mtp/src/zones.rs
/// The phones plugged into this Mac, a zone for each of their storages.
pub struct PhoneZones;                                     // implements Zones; `Debug`: the number of phones alone
impl PhoneZones {
    /// Starts `commander-phones`, which hears `bus` from then on; returns at once, with no phone yet. When the thread
    /// cannot start there are never any phones.
    pub fn new(bus: Arc<dyn UsbBus>, host: HostRules) -> Self;
}
```

- `ZoneState::refusal`, the refusals' words and `ZoneView.notice` are 03/02's: here no state is sent to the UI and
  nothing of the IPC changes.
- `Zones::list` and `source` take the list's lock alone and never wait for a phone. `source` is `None` for every key
  until 03/02 (a phone that is not ready) and 03/03 (a storage's folders): nothing can be opened.
- `HostRules`: `wait_event` is read here (the grace); the rest is kept for those steps. Where that leaves a field
  unread, the field carries
  `#[expect(dead_code, reason = "the folders read it (plan 023, 03/03)")]`.

```rust
// crates/mtp/src/zones/keys.rs (new)
/// What of a phone its keys are made of: 16 hexadecimal digits of `blake3::derive_key` over the vendor and the serial
/// number. Never the product, which a phone changes with its USB mode. `Debug` and `Display` are the digits.
pub(crate) struct Fingerprint(String);
impl Fingerprint { pub(crate) fn of(phone: &UsbPhone) -> Self; }
/// `phone:<digits>` with `#<n>` from the second phone of one fingerprint on.
pub(crate) fn phone_key(fingerprint: &Fingerprint, copy: u32) -> String;
/// `<phone key>:<storage, 8 hexadecimal digits>`; a phone that is not ready has its phone key alone.
pub(crate) fn storage_key(phone_key: &str, storage: u32) -> ZoneKey;
/// A name a tab can show: control characters and those nobody sees or that turn the text around dropped, trimmed,
/// at most 64 characters; `None` when nothing is left.
pub(crate) fn clean_name(raw: &str) -> Option<String>;
```

- The context of `derive_key` is `"childhood-commander phone zone key v1"`; the material is the vendor as two little
  endian bytes, then the serial number's bytes. The digits are the first 8 bytes.
- **A phone without a serial number of its own** (none, a blank one, or only its hub's) gets a key for this plug alone:
  the context `"childhood-commander phone zone key for one plug v1"`, a random number of this run of the app and the
  plug's `UsbId`. So no stored folder and no panel that was kept opens on another phone by it.
- **The phone's name**: the model of its device info, else the bus's `model`, else its `maker`, each by `clean_name`,
  else `<vendor>:<product>` in four hexadecimal digits each. With the session open (locked too) it is the first;
  charging or busy, the bus's. Two phones of one name: the one plugged in later gets ` (2)`, the next ` (3)`, kept until
  it is unplugged. Copies of a fingerprint are numbered the same way.
- **The storage's name**: the storage info's, by `clean_name`, else its 8 hexadecimal digits; two of one name on a phone
  are numbered the same way, by their ids.
- **A zone**: kind `Phone`, root `/`, name `<phone> — <storage>` or `<phone>`, its space `None` when the phone does not
  know it (a free space of all ones) or is not ready. The list: the phones as they were plugged in, the storages by id.

### The threads

| Thread                                    | Does                                                                                                                                             | Ends                                                                                                |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------- |
| `commander-phones`, one                   | takes `Wake`s from a channel, one after another; reads the bus, opens sessions, reads storages; **alone** adds, removes and changes phones        | on `Wake::Stop`                                                                                     |
| `commander-phone-events`, one per session | `UsbEvents::next(1 s)`, decodes, sends a `Wake`, on an error `Wake::Unheard`; asks nothing of the phone and takes no lock                                                     | when the events answer an error, or its session's end was told: at most 1 s later, at once on the fake |
| `commander-usb`, one, the real bus's      | drains the hot-plug stream, calls `changed` after every wake and past three pauses after it (250 ms, 1 s, 3 s)                                                                                                      | when `NusbBus` is dropped                                                                           |

```rust
// crates/mtp/src/zones/keeper.rs (new)
pub(crate) enum Wake {
    /// The bus changed; also the first one, sent by the thread itself.
    Bus,
    /// The storages of this phone may have changed: a storage event, or somebody wrote (`Shared::refresh_storages`).
    Storages(UsbId, Epoch),
    /// This session is over.
    Ended(UsbId, Epoch, SessionEnd),
    /// The first event of this session came.
    Heard(UsbId, Epoch),
    /// The events of this session failed: nobody hears the phone any more.
    Unheard(UsbId, Epoch),
    Stop,
}
// crates/mtp/src/zones.rs
impl Shared {
    /// Reads this phone's storages again soon, on `commander-phones`; returns at once. The storage events and
    /// `Notice::Idle` come through it here, 04/05's writes later.
    pub(crate) fn refresh_storages(&self, phone: UsbId, epoch: Epoch);
    /// Whether the bus still lists this phone; reads the bus, with no lock of ours held. What a link's `Failed` means:
    /// the phone is gone when this is `false`.
    pub(crate) fn is_there(&self, phone: UsbId) -> bool;
}
```

**One wake**: every wake already in the channel is taken with it and equal ones count once. The change is made, the list
of `ZoneInfo`s before and after is compared, and only when it differs the watcher is called, once, **with no lock
held**, from `commander-phones`. A `Wake` with an epoch that is not the phone's current one changes nothing.

**`Wake::Bus`**: `bus.phones()` against the known ones, by `UsbId`:

1. Known and no longer there, or there with another `shows`: its session is `unplugged()`, its events thread joined, the
   phone removed. The second kind then counts as new.
2. New: opened as below, in the bus's order; it is in the list once that is over, so a phone never flashes by a wrong
   state. Phones are opened one after another: a silent one delays the next by the opening's limits.

**Opening** (also a `Stuck` session's):

| What                                               | The phone's state                                               |
| -------------------------------------------------- | --------------------------------------------------------------- |
| `shows` is `Debugging`                             | `Charging`; nothing is opened                                   |
| `bus.open` says `Busy`, the claim another program's | `Busy` at once; not tried again by itself                      |
| `bus.open` says `Busy` after our own claim of it   | tried again quietly, 8 times 250 ms apart (2 s); then `Busy`    |
| `bus.open` or `Session::open` says `Gone`          | not in the list; the bus looks again, once until the phone has a session |
| any other error of the two                         | `is_there`, asked twice 250 ms apart: `Silent`, and the bus looks again: each of its looks opens the phone once more, unless it ran out of time; else as `Gone` |
| the session is open, no storage comes in the grace | `Locked`; the session stays open and its events are heard       |
| the storages come                                  | `Ready`, a zone for each; one whose info is refused is left out, or is what it was when it was known at this plug |
| the info of every storage is refused               | `Locked`, one zone: the phone never vanishes without a word     |

**The grace.** A session just opened that has no storage gets 500 ms, by the injected wait: `HostRules::wait_event`,
twice for 250 ms on this thread, before the phone's events thread starts, the stop token looked at between the two. A
storage event ends it and the storages are asked again; any other event, and none, counts as its 250 ms. Only then is
the phone `Locked`, so no tab flashes by that state after a plug. A storage that comes later still makes it `Ready`, by
its event.

In the app `wait_event` is `UsbEvents::next`, so each phone without a storage keeps this thread for that half second,
once for each opening. **In the tests it never waits**: it takes the event that is queued or answers `None` at once, so
no test depends on the wall clock and a locked phone costs none.

**The screen.** Nothing asks for it and nothing is concluded about it: `Locked` is made of an answered `GetStorageIDs`
without a storage that says its info, never of a refusal or an error of another question. Only at the opening is a phone
that refuses `GetStorageIDs` itself `Locked` too, when none of its storages is known: it must be shown as something; at
a later opening its zones stay as they were. A phone that answers stays `Ready` with
its screen locked, its session and its operations untouched (decision 10).

**A session's life in the list:**

| Wake                          | From               | To                                                                                                                                        |
| ----------------------------- | ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `Storages`                    | `Locked`, `Ready`  | asked by `turn_if_free`: `Ready` with what came, a known storage whose info is refused as it was last, one that is no longer named gone; `Locked` when no storage is named that could be shown. The turn taken: the phone is marked, and `Notice::Idle` sends the same wake again |
| `Ended(Silent)`               | any                | `is_there`, asked twice 250 ms apart: `Silent`, one zone, no session, nothing tries again by itself; else as `Ended(Gone)`                                                                             |
| `Ended(Stuck)`                | any                | the events thread joined, then opened once more under a new epoch; that failing, `Silent`, or `Busy` after the 2 s. The zones' keys stay, so a panel keeps its place |
| `Ended(Gone)`                 | any                | removed; the bus looks again, and one it still lists is opened                                                          |
| `Ended(Closed)`               | any                | nothing: we closed it                                                                                                                     |
| `Unheard`                     | any                | the bus no longer lists it (asked twice): as `Ended(Gone)`. Else it is opened once more, as after `Stuck`, once nobody has its turn and no listing is under way (03/03; after 5 000 questions a listing is waited for no longer, and begins again): nothing else is cut. Failing again with no event heard since: it stays as it is, unheard, as long as it answers, until it is plugged anew |

The session's `notify` only sends to the channel: `Idle` → `Storages`, `Ended` → `Ended`. `Idle` may come after `Ended`:
a wake of a session that is over, as of one whose epoch is not the current one, changes nothing. Of the events,
`Storages` sends `Wake::Storages`; those of objects are dropped until 03/03 gives them to the tree.

**A phone that leaves to come back** (File transfer chosen, the access allowed perhaps) is an unplug and a plug under
another `UsbId`: its one zone goes, then its storages come, two changes of the list and no error. An error of its link
or its events on the way only makes the thread ask the bus whether it is there. A phone that shows its storages without
leaving does it by its storage event, in the same session: both ways are tested.

**What later steps add here**, so they fit: 03/02 a `Wake` that tries a phone that is not ready once, with an answer
(`Locked`: the storages again; `Silent`, `Busy`: opened anew; `Charging`: the bus read again); 03/03 the space of a
storage, which the thread of a listing may store under the list's lock (the only change not made by this thread, and
only of the phone's current epoch), and `PhoneEvent::{Added, Removed, Changed}` to the tree.

**A panic** in one wake is caught (`catch_unwind` around its work): the phone it was about becomes `Silent` without a
session, the thread goes on with the next wake. An events thread that panics counts as one whose events ended.

### Who waits for how long

| Thread                   | Waits for                                                                          | At most                                                          |
| ------------------------ | ---------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
| `commander-phones`       | an opening, until the stop token or the limits of 02/03                            | a slice (250 ms) after the stop, or what is under way: 8 s   |
| `commander-phones`       | the storages of one phone, by `turn_if_free`: never for the turn                   | 10 s in all, the sends counted; with transfers that come just within a slice 25 s, and the time to clear halts; the stop ends it at the next slice      |
| `commander-phones`       | `Session::close`                                                                   | 3 s                                                              |
| `commander-phones`       | the join of a phone's events thread                                                | 1 s, its one wait for an event                                   |
| a caller's worker        | its turn                                                                           | no limit but its token and the session's end                     |
| a caller's worker        | a question, an act, a block                                                        | the limits of 02/03                                              |

**A phone is opened again only after its events thread is joined**: the interface is let go when the link *and* the
events are dropped, so an `open` before that is `Busy`, by ourselves. This holds for `Stuck` and for every later way to
open one anew (03/02). After both are dropped the system may take a moment more; `Busy` there is tried again quietly,
as the probe did it, for at most 2 s of pauses. The keeper knows the phones it held since they were plugged in: `Busy`
of any other is another program's, shown at once and not tried again by itself. The pauses go by
`HostRules::wait_event` on events that never come, so no test waits them out, and the stop cuts them short.

### The locks

Four in the crate, taken only in this order: a session's turn, the tree, the list, the hold of the listings under way
(the second and the last by 03/03; the last is a leaf). `commander-phones` never holds the list while it opens, asks or
joins: it works on its own copy of the phones and locks the list for the moment of the swap. The watcher's own mutex is
held to clone the `Arc` out of it, never over the call. The engine's watcher reads `list()` in the call: a test does the
same.

### The end

Dropping `PhoneZones`: the keeper's stop token is cancelled (an opening ends at its next 250 ms), `Wake::Stop` is sent,
the thread is joined. Before it ends it closes every session (`Session::close`: at most 3 s each, 1.5 s for a holder
that does not let go and 1.5 s for the goodbye, one phone after another), then joins their events threads. Dropped
**on** `commander-phones` (the watcher held the last reference) it does not join itself: the thread ends after the call.
The stop is looked at before each wake and before each claim, and it ends a reading of the storages as if the session
were closed (`turn_if_free` takes it), so nothing that waits for that phone waits on.

**How long quitting takes.** With phones that answer, up to 1 s: the goodbyes take some milliseconds, then the events
threads, told before, end their one wait of at most 1 s, all at the same time. With a phone that hangs, what is under
way ends first: a wait for an answer within 250 ms; a command of a reading that does not go out 2 s (1 s and 1 s to take
it back); one of an opening 6 s (5 s and 1 s); a claim 5 s; the clearing of a halt 6 s; an opening whose phone is being
brought back 8 s (its cancel request 2 s, then the halts). That session is over then and costs nothing more. Every other
open phone costs at most 3 s, one after another; the events threads, told before, at most 1 s. So at worst 9 s with one
phone and 3 s more for each other one that hangs; before, the reading of the storages alone could take 25 s. Since 03/02
nobody waits that long: `PhoneZones::close` is given a limit, 5 s in a quit together with the engine's own shutdown, and
lets the thread go when it passed.

The watcher is not called any more once the drop began. The keeper holds no strong reference to `PhoneZones`.

### The real bus

```rust
// crates/mtp/src/usb/hot_plug.rs (new)
/// Polls `events` until it ends or `bell` is stopped, asleep while there is nothing. Calls `changed` after each item and
/// each ring of the bell, then again past each pause of `looks`; then it sleeps without a limit.
pub(crate) fn drain(events: impl Stream + Unpin, bell: &Arc<Bell>, looks: &[Duration], changed: &dyn Fn());
```

`NusbBus::watch` starts `nusb::watch_devices()` **before it returns**, so a `phones()` after it misses nothing, then the
thread `commander-usb` over `drain`, its `Waker` the `Bell` (a lock and a `Condvar`): no async runtime, no `unsafe`.
Every wake calls `changed`, an item or not, as the library drops a device it could not read without a word; then a short
fixed row of looks follows (past pauses of 250 ms, 1 s and 3 s, the last 4.25 s after the wake), as a phone's interfaces
may come after its plug is told, and then nothing until the next wake or `look_again`, which start the row anew. Every
item calls `changed` too, its content unread (a device's `Debug` holds its serial number). A watch that cannot start
leaves the phones that were there at the start. Dropping the bus stops the bell and joins. A list that cannot be read is
the last one that was, never an empty one.

## Tests

In `crates/mtp/src/zones/keys.rs`, negative: `the_key_never_holds_the_serial_number`,
`a_phone_without_a_serial_number_has_a_key`, `a_name_of_control_characters_is_none`; positive:
`one_phone_has_one_key_whenever_it_is_plugged_in` (the digits pinned for a fixed phone: stored keys depend on them),
`another_usb_mode_is_the_same_key` (another product number), `another_serial_number_is_another_key`,
`a_storage_key_names_its_storage`.

In `crates/mtp/src/zones/list.rs`, negative: `a_phone_that_is_not_ready_is_one_zone_without_a_space`; positive:
`twins_get_a_number_and_keep_it`, `two_storages_of_one_name_are_numbered`, `a_removed_twin_leaves_the_others_name`.

In `crates/mtp/src/usb/hot_plug.rs` (a stream of the test's own), negative: `a_stopped_watch_ends`,
`a_stream_that_ends_ends_the_watch`; positive: `every_event_calls_the_watcher`, `a_wake_from_another_thread_is_heard`.

In `crates/core/src/zone.rs`, positive: `a_zone_is_ready_unless_said_otherwise`.

In `crates/mtp/tests/it/zones.rs`, on `FakeUsbBus`; a helper waits on a channel the watcher sends to, with a guard of
10 s that is never a timing assumption. Every test ends with `assert_kept()` of each phone. Negative:

- `a_locked_phone_is_one_zone_that_says_so`, `a_charging_phone_is_not_opened` (`opened` is 0), `a_busy_phone_says_so`,
  `a_silent_phone_says_so`, `a_phone_unplugged_while_it_opens_is_never_listed`.
- `nothing_is_tried_again_by_itself` (busy, let go, another phone plugged: `opened` stays 1).
- `no_folder_and_no_file_is_asked_at_a_plug` (`calls()` holds only `GetDeviceInfo`, `OpenSession`, `GetStorageIds`,
  `GetStorageInfo`), `no_zone_and_no_debug_text_holds_the_serial_number` (the canary; every `Debug` of the crate's
  public types and of the list), `a_key_not_listed_has_no_source`.
- `a_phone_that_leaves_as_failed_is_gone_and_never_silent` (idle, and in the middle of a question: no list the watcher
  saw holds `Silent`), `a_phone_that_leaves_as_gone_is_gone_the_same_way`, `late_storages_are_never_shown_as_locked` (no
  list holds `Locked`), `the_grace_is_two_waits_and_no_more` (a `wait_event` of the test's that counts its calls and
  limits).
- `a_session_that_goes_silent_turns_its_zones_into_one`, `an_old_sessions_news_change_nothing`,
  `a_phone_that_does_not_change_calls_no_watcher`, `a_silent_phone_does_not_stop_the_next_one`.
- `dropping_the_zones_closes_the_sessions` (`CloseSession` is the last call),
  `dropping_them_in_the_middle_of_an_opening_ends` (a gate), `dropping_them_from_the_watcher_ends`,
  `the_watcher_is_not_called_after_the_drop`.

Positive:

- `each_storage_is_a_zone_with_its_name_and_space`, `two_phones_are_there_at_once`,
  `two_phones_of_one_name_are_told_apart`, `two_phones_of_one_serial_number_have_two_keys`.
- `unlocking_brings_the_storages`, `allowing_access_puts_the_storages_in_the_locked_zones_place` (the lists the watcher
  saw: locked, without it, ready; `leaving_as_failed`), `a_storage_that_comes_and_goes_changes_the_list`,
  `unplugging_takes_the_zones_away`, `a_replugged_phone_has_its_keys_again` (a key is of the phone and the storage,
  never of a handle: those move on at every plug of the fake, `allow_access` too).
- `a_phone_there_at_the_start_is_seen`, `the_watcher_may_read_the_list_it_was_called_about`.

In `crates/mtp/src/zones/keeper.rs`, where the test needs the session: negative: `a_stuck_session_is_opened_once_more`
(`Fault::NoCancel`; the keys stay, the epoch does not), `a_panic_in_a_wake_does_not_end_the_thread` (a watcher
that panics once; the next plug is still seen), `a_storage_event_in_the_middle_of_a_turn_waits_for_its_end` (a
gate; the list is read meanwhile without waiting).

## Checks

- `cargo nextest run -p commander-core -p commander-mtp -p commander-testing -p commander-system -p commander-engine`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `taplo fmt --check`
- `npm run check:crate-deps`, `npm run check:deny`, `npm run check:machete`, `npm run check:locks`
- `git diff -- Cargo.lock`: no new package, only the two edges of `commander-mtp`
- `UPDATE_BINDINGS` is not needed: `cargo nextest run -p commander-app --test bindings` passes unchanged
- No test calls `NusbBus::watch`, `phones` or `open` (`git grep -n "NusbBus" -- 'crates/*/tests' 'crates/mtp/src'`): it
  is read in review and seen first in 03/02 by the controller with the user

## Docs

- `docs/architecture/README.md`: the section "Phones": the states (a locked screen is none), the grace, what a `Failed`
  means, the threads, the lock order, the keys; `ZoneInfo.state` under "Zones"; that nothing composes it yet.
- `docs/restrictions/privacy.md`, "Phones": the fingerprint in the key, the serial number only in memory. 03/02 adds
  what is read at a plug, with the composition.
- `docs/dependencies.md`: `futures-core` (MIT OR Apache-2.0, already in the lock) and `blake3`'s "Used by"; that
  `nusb`'s hot plug is in use.
- `docs/testing.md`: the tests of `commander-mtp` through its public API.

## Commit

`feat(mtp): phones come and go as zones`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- The fingerprint is over the vendor and the serial number alone. Two models of one maker with one serial number get
  `#2`. The pinned digits of the test are made by this rule: stored keys of later plans depend on them.
- Each worker body is inside `catch_unwind`, as the engine's are; a panic never leaves the list stuck or a lock held.
- `Session::turn_if_free` keeps this thread free during a long send, so a plug or an unplug is always heard.

## Notes from the implementation

- **`Busy`**: the table and "A phone is opened again" contradicted each other; both say the controller's ruling now.
- **The bus is asked twice before a phone is `Silent`**, 250 ms apart: the first phone said `Failed` a few ms before the
  bus missed it, so one look could have flashed `Silent` at every unplug.
- **A phone without texts of its own gets its hub's** from `nusb` 0.2.9: its search for a property goes on through the
  parents (`platform/macos_iokit/enumeration.rs`, `get_property`). What is found above a hub is said of the hub as well,
  so `own_texts` (`usb/finding.rs`) drops each text that the hub, found by its ports in the same list, says too, and
  every text of a phone behind a hub that is not listed. It costs a phone its name from the bus when the hub says the
  same, or its serial number (its key is then for this plug alone). Not proved without a device: that the system lists
  hubs among the devices, and that nothing between a hub and the phone, or above the first hub, has such a text.
- **A phone's interfaces are often not there yet when its plug is told**: 03/02's run with the first phone found it four
  times of six only by the look at 250 ms, the other two 2 and 8 ms after the news. So the row of looks is needed, not a
  precaution. With it the hot plug of the real bus has run on one Mac with one phone.
- A phone that was once named by itself keeps that name when it is `Silent` or `Busy` later.
- A name that looks numbered (`One (2)`) counts as taken, so no two tabs are equal. A storage said twice is one zone.
- `keeper/opening.rs` beside `keeper.rs`. `keeper/tests.rs` drives a keeper without its thread, wake after wake;
  `an_old_sessions_news_change_nothing` is there, as it needs an epoch.
- The fake phone got `put_card_in` and `take_card_out`: a storage that comes and goes with its event.
- No field of `HostRules` needed an `expect`: the struct is public.

After the review (fix round 1):

- `Turn::storages` names every storage, with `None` for an info that was refused, so a refusal takes none away.
- `UsbBus::look_again` is new: the keeper asks for the row when a phone said `Gone`. Once for each plug, as each look
  may hear `Gone` again and would ask for ever.
- A phone whose events failed is closed within its own free turn (`turn_if_free`), so no operation is cut for it.
- The fake phone got `fail_events`. `a_phone_that_does_not_change_calls_no_watcher` moved to `keeper/tests.rs`.
- `NusbEvents` takes the fourth wait in a row that the system stops at once as a failure.

After the second review, with 03/02 (its findings N1 to N7):

- A `GetStorageIDs` refused at a later opening is no news of the storages: the zones stay.
- A phone whose events fail twice stays `Ready` as long as it answers. An event heard between makes the next failure a
  first one again.
- Every `Gone` gets the row of looks, not the first of a plug alone, and so does an opening that failed at once, also
  when the bus's list could not be read: the looks open the phone again. An opening that ran out of time is not tried
  again, as each try would keep the other phones waiting; `UsbBus::open` says `TimedOut` for it.
- What is done by itself at one plug (rows asked for, openings after the events failed) is counted, 16 at most, so a
  phone that answers and leaves again and again does not keep the thread busy for ever.
