# 023/03 — Phones as zones

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, engine, mtp, macos, testing,
e2e, app, ui, docs

A phone becomes a place a panel opens. First the engine learns that not every path is the Mac's: one function chooses
the port of an operation by the zones it names, and a list, a user command and the end of an operation follow the zone
too. Only then is a phone composed into the app: seen, with its state said on its tab, then browsed. Nothing is written
to a phone in this plan, nor read from its files: every operation that touches one is refused until plan 04. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core: zones", "Phones as zones", "The operations", "The
engine", "The IPC and the UI"); decisions 5, 7 and 9 to 12; agent's calls 2, 6, 7, 9, 14–18 and 39–43.

**Depends on:** 02 (`PhoneZones`, `HostRules`, the session, the names and dates, `FakePhone`, `FakeUsbBus`) for the
steps 02 and 03; 01/02's measurements for 02 (what a phone that is not ready does) and 03 (how a folder is listed). Step
01 needs nothing of 01 or 02: it runs on fake zones.

## Steps

| #   | Step                                                          | Status      | Consumes            |
| --- | ------------------------------------------------------------- | ----------- | ------------------- |
| 01  | [The engine by zone](./01-the-engine-by-zone.md)              | ✔️ done     | the code as built   |
| 02  | [States and the joined zones](./02-states-and-joined-zones.md) | ✔️ done     | 03/01, 02/04        |
| 03  | [The listing](./03-the-listing.md)                            | ✔️ done     | 03/02, 02/01, 02/03 |
| 04  | [Release the phone](./04-release-the-phone.md)                | 🔒 closed   | —                   |

The steps run in the order of the table. 01 is first on purpose: no phone may be seen by an engine that would take its
paths for the Mac's. Step 04 is closed by the user's decision 12: the photo service holds a phone only while a program
such as Image Capture is open, so the busy phone's words say to close it. Nothing of it is built.

## What the app can do after each step

| After | On a phone                                                                                                                                                                    |
| ----- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 01    | nothing new: no phone is seen. On the Mac everything works as before                                                                                                          |
| 02    | each storage is a tab with its space; a phone that is not ready is a tab with an exclamation mark that says why on hover and on focus; opening it tries once and says the answer. A storage does not open yet          |
| 03    | a storage opens: browsing, sorting, masks, folder sizes, the breakdown, comparing. Copy, move, delete, new, rename, saving a list: refused, "not available yet". A list on the phone does not load yet; a user command is refused and says why |

## The invariant

**No path of a zone off the disk ever reaches the disk's executor, a program or the disk's content port.** Its tests are
written in 01 and kept by every later step:

| Port                  | Held by                                                                                  | Proved by                                                                              |
| --------------------- | ---------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| `Ports.operations`    | `run_on`, its only caller: `ZonePlaces::all_on_disk`                                     | `no_operation_that_names_a_phone_reaches_the_disks_port` (every operation, every side) |
| `Ports.content`       | `ListPlace`, resolved under the lock                                                     | `a_list_on_a_phone_is_never_read_from_the_disk`                                        |
| `Ports.programs`      | the check in `start_user_command`; `invocation_of` leaves out the other folder's variable | `a_command_never_gets_a_path_of_a_phone`                                              |
| `Ports.selection_list` | the same check, before the list is written                                              | `a_command_on_a_phone_panel_is_refused_and_writes_no_list`                             |

## Agent's calls (to check)

1. **An open whose zone goes away keeps the panel** (02), for a volume too: only a panel that shows a gone zone goes
   home. Without it a phone that answers would throw the panel home instead of saying so. One existing test changes.
2. **A program is not told the other panel's folder when that is off the disk** (01), even if its command never names
   it.
3. **An operation whose zones are not all known never goes to the disk's port** (01): no place is not "on the disk".
4. **The tests read a phone's dates as UTC** through `Host.phone_rules` (02), so no golden depends on the Mac's time
   zone.

## Conclusions

01, 02 and 03 are done, step 04 is closed: a phone is seen and browsed, nothing on it is changed.

- **03, the user's look** (2026-12-12, the first phone, a development build): "everything works great". The folders
  open, names and sizes are right, a new photo was seen. Both panels on the phone, the locked screen, F5 and F8 refused
  and the cable pulled were asked about and not confirmed one by one. Hidden files of the phone's camera are listed as
  the Mac's are; the setting to hide them is plan [010](../../010-navigation/readme.md)'s.
- **03, our own cost of a listing** (2026-12-12, release, one run on the fake phone, its answers in the time, no cable):
  10 000 objects by the infos 26 ms the first time, by the property lists 17 ms; again, with every object known, 8 ms.
  So 1 to 3 µs an object against the 1.6 ms the first phone took for one info: the time of a listing is the phone's.
- **02, the first run with a phone** (2026-12-12, the first phone, one Mac): of the six times the log has, the phone was
  listed twice with the news of its plug (2 and 8 ms) and four times only by the look 250 ms later (253 to 256 ms). The
  system tells a plug before the phone shows its interfaces, so reading the list once at the news would have missed it
  more often than not.
- Allowing the access made the phone leave USB and come back, by the user's account: its storage took the marked tab's
  place, without an error.
- A locked screen changed nothing; the cable pulled three times, Image Capture open beside and quitting worked as
  designed, by the user's word.
