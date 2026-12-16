# 023/03/02 — States and the joined zones

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, engine, mtp, e2e, app, ui,
docs

The phones join the disk's zones and the app composes them: from here a phone is seen. `JoinedZones` makes one `Zones`
of the local ones and `PhoneZones`; a zone's state is said on its tab as the refusal an open would get; opening a phone
that is not ready tries once and answers, the panel keeping its folder. The IPC change is whole in this commit:
`ZoneView` gains `notice`. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The core: zones",
"Phones as zones", "The IPC and the UI", "Dictionary keys"); decisions 7 and 10 to 12; agent's calls 2, 7, 9, 41 and
43.

**After this step** a phone plugged in is a tab per storage, with its free space. A phone that gives no storage (its
access not allowed, or only charging), is busy or silent is one tab with an exclamation mark beside its name; what to do
on the phone shows on hover and on keyboard focus (the user's decision 11). A phone whose screen locks while it is used
changes nothing (decision 10). Plugged in with its screen locked, the first phone was not on USB until it was unlocked
(the user's account): there is no tab then, and nothing can be said. Opening that tab tries once: the notice line says
the reason again, or that the phone answers now and its storages are above. When the access is allowed the storages
come in the same session, or the phone leaves USB first and comes back (seen once, 01/02): either way its tab goes and
its storages' tabs come, without an error. Opening a storage fails with "The folder
could not be listed." until 03/03. No folder and no file of the phone is read.

## Consumes

03/01: `Ports.zone_operations`, `NoZoneOperations`, `ZoneKind::is_on_disk`, `Zones::files`, `ZoneError`. 02/04:
`PhoneZones::new(bus, host)`, its list, the thread `commander-phones` with its `Wake`s and "Opening", `ZoneState` and
`ZoneInfo.state` (made there, where they are first needed). 02/01: `HostRules`, `LocalTime`,
`commander_macos::{composed, local_time_to_utc}`. 02/02: `FakeUsbBus`, `FakePhone` (`locked`, `charging`,
`leaving_as_failed`, `hold`, `let_go`, `unlock`, `allow_access`, `plug`, `unplug`, `opened`, `hold_at`, `calls`). 01/01:
`UsbBus`, `NusbBus`. As built: `SourceError` (`source.rs`), `ZoneView`, `ZoneTable::views`, `refresh_table`
(`engine.rs`), `end_listing` (`listing.rs`), `Panel::pending_zone`, `Host`, `compose`, `test_host`; `useZoneTabs`,
`ZoneTabModel`, both kits' `ZoneTabs`.

## Files

- `crates/core/src/source.rs` — the five variants of `SourceError`; `crates/core/src/error.rs` — the list in
  `every_source_error_text_matches_the_source_key`.
- `crates/core/src/zone.rs` — `ZoneState::refusal`; `ZoneView.notice`.
- `crates/core/src/zone_files.rs` — `ZoneError::source`.
- `crates/core/src/joined_zones.rs` (new), `lib.rs`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — the five keys below.
- `crates/engine/src/zones.rs` — `views` fills `notice`; `crates/engine/src/{engine,listing}.rs` — an open whose zone
  went away meanwhile.
- `crates/mtp/src/zones.rs`, `zones/keeper.rs` — `source`, `Wake::Try`; `crates/mtp/src/zones/opening.rs` (new) —
  `PhoneSource`; `crates/mtp/tests/it/zones.rs` — its tests.
- `app/tauri/Cargo.toml` — `commander-mtp`; `app/tauri/src/compose.rs` — `Usb`, `Host.usb`, `Host.phone_rules`, the
  joined zones; `compose/tests.rs`; `app/tauri/tests/bindings.rs` unchanged (`ZoneView` is listed already).
- `crates/e2e/Cargo.toml` (dev: `commander-mtp`), `crates/e2e/tests/it/sandboxes/run.rs` — the two new fields of
  `Host` (an empty simulated bus); `crates/e2e/tests/it/phones/{mod,support}.rs` (new, declared in `main.rs`).
- `app/ui/src/ipc/bindings.generated.ts` — generated again.
- `app/ui/src/logic/{models,use-zone-tabs}.ts`, `use-zone-tabs.test.tsx`.
- `app/ui/src/themes/modern/{zone-notice.tsx
  (new),zone-tabs.tsx,zone-tabs.test.tsx,modern.css,icons.tsx,icons.test.tsx}`; `app/ui/src/test/plain-kit/index.tsx`.
- `app/ui/src/test/fixtures.ts` — `notice: null` in `ZONES`, `ZONE_LOCKED`, the text `core.source.locked`; the other
  `ZoneTabModel` literals (`modern.test.tsx`, `icons.test.tsx`) gain `notice: null`.
- `app/ui/e2e/mouse.spec.ts`, `app/ui/e2e/screens.spec.ts`, `app/ui/e2e/fixtures/screens.ts`; the new screenshots.

## Produces

### The core

```rust
// crates/core/src/source.rs, SourceError gains (Copy as today):
/// The phone shows no storage: the access to its files is not allowed, or it is not set to File transfer.
Locked,      // `locked`
/// The phone only charges: it shows the debugging interface alone. Not seen on the first phone.
Charging,    // `charging`
/// Another program holds the phone.
Busy,        // `busy`
/// It stopped answering.
Silent,      // `silent`
/// The zone answers now: its storages are listed as zones of their own.
Answered,    // `answered`

// crates/core/src/zone.rs
impl ZoneState {
    /// What an open of the zone is refused with; `None` when it is ready.
    pub fn refusal(self) -> Option<SourceError>;      // Locked, Charging, Busy, Silent: the variant of the same name
}
pub struct ZoneView { /* as today, then: */
    /// Why the zone cannot be used now, in the core's words; `None` when it can.
    pub notice: Option<Text> }

// crates/core/src/zone_files.rs
impl ZoneError {
    /// The error as a listing says it.
    pub fn source(&self) -> SourceError;
}

// crates/core/src/joined_zones.rs
pub struct JoinedZones { parts: Vec<Arc<dyn Zones>> }
impl JoinedZones { pub fn new(parts: Vec<Arc<dyn Zones>>) -> Self; }
```

- `ZoneError::source`: `Cancelled`, `Gone`, `Silent`, `Busy`, `Locked`, `NotFound` and `PermissionDenied` to the variant
  of their name; `Changed` to `NotFound`; every other to `Failed`.
- `JoinedZones`: `list` is the parts' lists in order, an entry whose key an earlier one has left out (the engine's table
  is a map by key: without this the later zone would take the earlier one's place, a phone a disk's). `source` is the
  first part's that answers one. `files` asks **only the part that answers the key's `source`**, so a key of the disk is
  never given a phone's files. `watch` gives each part a closure over one shared watcher. No IO, no lock of its own:
  `list` costs what the parts cost, and no part is asked to list for one key.
- Wire: `{"id":3,"kind":"phone","name":"My phone","space":null,"notice":{"key":"core.source.locked","args":{}}}`.

| Constant          | Key                    | English                                                                  |
| ----------------- | ---------------------- | ------------------------------------------------------------------------ |
| `SOURCE_LOCKED`   | `core.source.locked`   | Unlock the phone and allow access to its files, or choose File transfer in its USB notification. |
| `SOURCE_CHARGING` | `core.source.charging` | The phone is only charging. Choose File transfer in its USB notification. |
| `SOURCE_BUSY`     | `core.source.busy`     | Another program is using the phone. Close Image Capture or Photos, then open this place again. |
| `SOURCE_SILENT`   | `core.source.silent`   | The phone stopped answering. Unplug it and plug it in again.             |
| `SOURCE_ANSWERED` | `core.source.answered` | The phone answers now. Choose its storage above.                         |

- The words of `locked` name both ways to the files: the access allowed on the phone, or File transfer chosen, after
  which the first phone gave its storage. Those of `busy` name the Mac's programs that make its photo service hold a
  phone: Image Capture was seen to, Photos was not tried. The service lets go within 1 s of the program's closing, and
  nothing tries again by itself, so the words say to open the place again. There is no button that frees the phone
  (decision 12).

### The engine

- `ZoneTable::views`: `notice: info.state.refusal().map(|refusal| Text::new(refusal.text()))`. A state that changes is a
  view that changes, so `ZonesChanged` is sent as for a space.
- **An open whose zone goes away meanwhile keeps the panel.** A phone that answers replaces its one zone by its
  storages' while the open is still running, and today `refresh_table` would cancel that open and move the panel home
  with "the place is gone". From here only a panel that **shows** a gone zone is moved home. A pending open of a gone
  zone runs on and ends in its source's own words (`OpenFailed`, the panel keeping its folder); one that listed all the
  same is `Gone` (`end_listing`, under the lock, before the order is looked at: the pending location's zone is not in
  the table). This holds for a volume too: a better end than today's, and the one existing test of it changes (below).

### The phones' sources

`PhoneZones::source(key)`: `None` for a key not listed, else a `FolderSource` over the phone, `capabilities` none. Its
`list` follows the zone's state **now**, not the one at the click:

- not ready: one new attempt, by a new `Wake::Try(UsbId, Sender<SourceError>)` to `commander-phones`, the only thread
  that adds or changes phones: `Locked` reads the storages again in the open session, `Silent` and `Busy` open the phone
  anew, `Charging` reads the bus again. The caller waits for the answer on the channel, its token looked at every 250 ms
  (`Cancelled`; the attempt goes on and only changes the list); a thread that ended answers `Gone`. Its answer is the
  state's refusal, or `Answered` when the storages came. A phone that was `Locked` and leaves the bus meanwhile is taken
  to be given its access: the answer is `Locked`, the words the user is following, not `Gone` (02/04's `is_there` says
  that it left). A phone in any other state that leaves is `Gone`. Every `Try` of one phone waiting in the channel is
  answered by one attempt. Nothing tries again by itself.
- a ready storage: `SourceError::Failed`, replaced by the listing in 03/03.

The watcher is called after the attempt with no lock held, as for a plug (the design, "Threads and locks").

### The composition

```rust
// app/tauri/src/compose.rs
/// The phones' bus, and whether its phones are real: only a simulated one's may ever be written by a debug build.
pub enum Usb { Real(Arc<dyn UsbBus>), Simulated(Arc<dyn UsbBus>) }
pub struct Host { /* as today, then: */
    /// The USB bus the phones are on.
    pub usb: Usb,
    /// What the phones' crate needs of the Mac: composed names and the local time.
    pub phone_rules: HostRules }
```

`Host::system` has `Usb::Real` over `NusbBus`, the two functions of `commander-macos` and `UsbEvents::next` as
`wait_event`. `compose` gives the engine
`JoinedZones::new(vec![local, phones])`, keeping its own `Arc<LocalZones>` for `live()`. `zone_operations` stays
`NoZoneOperations`. Every mode has the phones: a development build browses them, decision 9.

**No test opens the real bus**: `test_host()` and the case runner use `Usb::Simulated(Arc::new(FakeUsbBus::new()))` and
`HostRules { composed: str::to_owned, utc_of, wait_event }` with a `wait_event` that never waits (02/04) and a `utc_of`
that takes the local time as UTC, so a golden never depends on the Mac's time zone. `Host::system` is called by `setup`
alone.

### The UI

```ts
// app/ui/src/logic/models.ts, ZoneTabModel gains
/** Why the place cannot be used now, in the core's words; `null` when it can. */
readonly notice: null | string;
```

- `useZoneTabs`: `notice: zone.notice === null ? null : tText(zone.notice)`. `open` is the same for every tab: the core
  answers.
- **The mark.** Such a tab keeps its kind's icon and its name, and gains the icon `alert` (our own triangle with an
  exclamation mark) after the name, in `var(--notice-warning-icon)`: the form says it, not the colour alone. It stays a
  tab that can be focused and pressed, never `disabled`.
- **The message**: `ZoneNotice` (`zone-notice.tsx`), a small bubble with the notice, `role="tooltip"`, under the row of
  tabs and outside `.mk-track`, so it is never cut. `ZoneTabs` keeps which tab's is shown: the one under the pointer,
  else the one that has the keyboard's focus; none otherwise. Its colours, border and radius are the semantic tokens the
  notice line uses. The system's `title` is not used: it does not come on focus. Without a transition.
- Each tab with a notice has `aria-describedby` to a `hidden` span with the notice, in the tab list's wrapper (an
  element that is `hidden` still describes), so a screen reader says it whether the bubble shows or not.
- **Choosing the tab** says the notice in the panel's notice line: the refusal of the open, as below.
- The plain kit: the mark as `!` in an `aria-hidden` span in the tab, the notice in a `<span>` after the tab's button,
  always shown and tied by `aria-describedby`. It is the tests' kit, has no styles and is mounted by no page, so its
  proof is `kit-swap.test.tsx`, not an image.
- `icons.tsx`: the icon `phone` (`<rect height="13" rx="1.5" width="7.5" x="4.25" y="1.5" />` and
  `<path d="M7 12h2" />`), and `zoneIcons.phone: 'phone'`; today a phone is drawn with the volume's.

## Tests

`crates/core/src/joined_zones.rs`, negative: `a_key_no_part_lists_has_no_source_and_no_files`,
`a_key_two_parts_list_is_the_first_ones`, `a_disks_key_never_gets_another_parts_files`; positive:
`the_lists_come_in_the_parts_order`, `a_change_in_any_part_calls_the_one_watcher`,
`a_later_watcher_replaces_the_earlier_in_every_part`.

`crates/core/src/zone.rs`, negative: `a_ready_zone_has_no_refusal`; positive: `every_other_state_has_its_refusal`,
`zone_view_serializes_camel_case` (kept, with `notice`). `source.rs`: `source_errors_have_their_text_keys` with the
five. `zone_files.rs`, positive: `every_zone_error_has_a_listings_word`.

`crates/engine/src/zones.rs`, positive: `a_changed_state_is_a_change_and_gives_its_notice`.

`crates/engine/tests/it/browsing.rs`, negative:
- `a_zone_removed_under_a_pending_open_keeps_the_panel_and_says_gone` (was `…_moves_the_panel_home`)
- `an_open_of_a_zone_that_answers_keeps_the_panel_and_says_so` (the zone replaced by two others before the source
  returns `Answered`; then the other way round)
- `a_panel_that_shows_a_zone_that_goes_away_still_goes_home_while_it_opens_another`

`crates/mtp/tests/it/zones.rs` (over `FakeUsbBus`), negative: `opening_a_locked_phone_asks_once_and_says_locked`,
`opening_a_locked_phone_that_leaves_to_come_back_still_says_locked` (`when` its `GetStorageIDs` came: `allow_access`),
`opening_a_busy_phone_says_busy_and_takes_nothing`, `a_charging_phone_says_charging`, `a_silent_phone_says_silent`,
`a_cancelled_open_does_not_wait_for_the_phone`, `a_phone_unplugged_has_no_source`, `nothing_asks_again_by_itself`
(`calls()` unchanged after the refusal), `a_seen_phone_has_no_folder_read` (no `GetObjectHandles` in `calls()`);
positive: `opening_an_unlocked_phone_answers_and_lists_its_storages`, `two_opens_share_one_attempt`.

`app/tauri/src/compose/tests.rs`, positive: `a_simulated_phone_is_a_zone_after_the_disks`.

`crates/e2e/tests/it/phones/mod.rs` (`support.rs` composes the app in a sandbox with a simulated bus), negative:
`a_locked_phone_is_one_zone_that_says_why`, `opening_it_keeps_the_panel_and_says_the_same`,
`an_unplugged_phones_zones_go`, `no_event_or_snapshot_holds_the_serial_number`; positive:
`unlocking_gives_a_zone_per_storage_with_its_space`, `allowing_access_replaces_the_tab_and_no_event_says_an_error` (a
phone `leaving_as_failed`; both panels keep their folders; its handles are others after it, so nothing is kept by one).

`app/ui/src/logic/use-zone-tabs.test.tsx`, negative: `a zone that is not ready has its notice in words`; positive:
`a zone that is not ready still opens`, `a ready zone has no notice`. `zone-tabs.test.tsx`, negative:
`a tab with a notice is described by it and is not drawn by colour alone`, `a tab with a notice is not disabled`,
`a ready tab has no mark and no message`, `the message goes with the pointer and with the focus`; positive: `a click on
it opens it`, `the message shows on hover`, `the message shows on keyboard focus`, `every state with a notice is marked`
(the texts of locked, charging, busy and silent). `icons.test.tsx`: `maps every zone kind to an icon` →
`['startup-disk', 'volume', 'phone', 'volume']`. `app/ui/src/app/kit-swap.test.tsx`: the swap proof's state gains the
locked zone.

`app/ui/e2e/mouse.spec.ts`, negative:
`a phone that is not ready: its tab sends open_zone and the panel keeps its folder` (the mock answers with an
`open-failed` event of `core.source.locked`; the notice line says it). `screens.spec.ts`:
`a phone that is not ready looks the same` → `zone-not-ready-{chromium,webkit}.png`;
`its message looks the same on keyboard focus` → `zone-not-ready-message-{chromium,webkit}.png`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-mtp -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff only `ZoneView.notice`
- `npm run test:e2e:core` (every golden unchanged)
- `grep -rn "Host::system" app crates --include='*.rs'` → its definition and `setup` only
- `npm run lint`, `npm run check:crate-deps`, `npm run check:deny`, `npm run check:machete`, `npx knip`
- `npx vitest run src/logic src/themes src/app` (in `app/ui`), then `npm run test:ui`
- `npx playwright test --update-snapshots=missing` (in `app/ui`; the four images looked at), then `npm run test:e2e:ui`
- The app is **not** started here: a development build would open the plugged-in phone. The first look at a real phone
  is the controller's, with the user's word.

## Docs

- `docs/architecture/README.md`: the crate table (`commander-mtp` composed by the app); "Zones": `JoinedZones`, the
  states, the mark and the notice, what opening a zone that is not ready does, the open whose zone goes away; `Host`'s
  fields.
- `docs/restrictions/privacy.md`, "Phones": what is read at a plug (the name, the abilities, the storages' names and
  sizes), what is kept (a fingerprint in the zone's key, never the serial number), that nothing else is read unasked.
- `docs/testing.md`: the app's tests and the cases run on a simulated bus; nothing a hook runs opens a USB device.
- `docs/known-issues/fixed/system-watcher-holds-the-engine.md`: the phones' thread is a second one the note is about.

## Commit

`feat(app): show connected phones as places`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- Ruled: only a panel that **shows** a gone zone goes home. 05/01's n9 and n16 rest on it: the open fails in its own
  words and the panel keeps its folder. The changed test says why in its comment.
- **The first run with a real phone records the time from the notice of the plug to the phone's interfaces** (02/04
  could not): the list is read again only until 4.25 s after the notice.
- `Wake::Try` runs inside 02/04's `catch_unwind`; a `Sender` dropped by a panic is the caller's `Gone`, never a wait
  without an end.
- This step makes `crates/e2e/tests/it/phones/{mod,support}.rs`; 03/03, 04/02 and the later steps extend them.
- The whole IPC change is here: the bindings, `logic/`, both kits, the shared fixtures that the e2e mocks use, the
  screenshots.

## Notes from the implementation

- `Composition.phones` and `PhoneZones::close(limit)` are new: the process ends without dropping what Tauri holds, so a
  quit closes the phones by itself, after the engine and within the 5 s that the two have together (`shut_down`). A
  phone that hangs is left without a goodbye, and its next opening closes the session first.
- `Wake::Try` carries an `Asker` around the `Sender`, so wakes can still be compared; `two_opens_share_one_attempt` is
  in `keeper/tests.rs`, where both are heard at once for certain. An attempt by the user lets the bus's looks try again.
- The source remembers the state it was asked for in: a phone that was `Locked` and left before the open began is
  `Locked` too, not `Gone`.
- **The tabs are as wide as their names** (they all had the width of the widest): a phone that comes or goes after the
  others moved them, and three long names left the panel. Names that do not fit are cut, the mark stays. So every
  screenshot with tabs was written anew; the track alone differs.
- The message shows on `:focus-visible`, so a press of the pointer leaves none behind.

After the review (fix round 1):

- **`⌘Q` never came as `ExitRequested`**: the system's Quit tells only `Exit`. Both end the app now (`tells_the_end`).
- `ZoneView.parts` (`ZoneParts { device, storage }`): a tab shortens the phone's half alone. The free space is shown
  whole or not at all; a row that still has no room is scrolled. The whole name of a cut tab and the notice are one
  message, which Escape on the tab takes away.
- "The panel keeps its folder" is true of one that shows a folder. One whose folder failed or is still listed goes into
  the phone's zone, as into any other, and home again when the phone answers.
- A development build whose output is closed goes on: a warning that cannot be written is dropped.

**The run with the first phone** (2026-12-12, one Mac, a development build, by the user with the controller):

- **From the news of a plug to the list that holds the phone**: 8, 253, 255, 256, 2 and 256 ms, the six in the run's
  log. Four came only by the look at 250 ms, none needed a later one. A measurement built for this run told the times;
  it is out of the code again.
- Seen as designed: the mark and the message on hover; the access allowed on the phone, upon which it left USB and came
  back by itself and the storage's tab stood in the marked one's place; the screen locked for a minute, nothing
  changed; the cable pulled and put back three times.
- With Image Capture open, a quit, and the look of the tabs: the user was asked about them and answered "checked,
  everything works". The app ended with code 0. What each way to quit did was not noted apart.
- Not seen: `Charging`, `Silent`, a phone with two storages, two phones at once, the second phone (05/03).

**After it**: a name that gives way keeps two letters and the ellipsis at every width (`2.4em`; two of the widest
letters need a little more), and a row without room for that scrolls. At the default window a disk, a volume and two
storages of one phone fit.
