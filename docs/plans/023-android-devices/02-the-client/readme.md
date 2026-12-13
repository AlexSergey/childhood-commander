# 023/02 — The client

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** core, mtp, macos, testing, docs

The MTP client without a phone: what the protocol says in bytes, a fake phone that answers it on the wire, one session
per phone with its turns, time limits and recovery, and the phones that come and go as a `Zones`. Nothing of it is in
the app yet: `PhoneZones` is composed by 03/02, so no engine sees a phone before 03/01 made it safe. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core: USB", "The protocol", "Phones as zones", "Privacy",
"Test doubles and fixtures"); decisions 1, 2 and 7; agent's calls 7–9, 11, 12, 14, 15 and 17.

**Depends on:** 01/01 (the crate `commander-mtp` with its guard rows, `codes`, `codec`, `container`, the datasets
`DeviceInfo`, `StorageInfo`, `ObjectInfo`, the ports of `crates/core/src/usb.rs`, `NusbBus` without its hot plug), and
the code of the two probes: 01/02 made `Turn` with its recovery, `Limits`, `Flow`, `Property` and `ScriptedLink`, 01/03
`Turn::write` and `NewObject`. The steps extend them. Where a phone is not at hand the probes' **code** still
comes first; only their runs wait. What they measured is in the design when this starts.

## Steps

| #   | Step                                              | Status      | Consumes            |
| --- | ------------------------------------------------- | ----------- | ------------------- |
| 01  | [The datasets](./01-the-datasets.md)              | ✔️ done     | 01                  |
| 02  | [The fake phone](./02-the-fake-phone.md)          | ✔️ done     | 01/01, 02/01        |
| 03  | [The session](./03-the-session.md)                | ✔️ done     | 01, 02/01, 02/02    |
| 04  | [Phones come and go](./04-phones-come-and-go.md)  | ✔️ done     | 02/01, 02/02, 02/03 |

They run in this order. 01 is pure (bytes, names, dates) but for two functions of `commander-macos`;
02 touches only `commander-testing`; 03 is the state machine, tested on the fake; 04 adds the threads, the states, the
keys and the names, and the hot plug of the real bus.

**Code that nothing calls yet.** The crate's modules are `pub(crate)` and their first caller outside the tests often
comes one step later. Such a module is declared `#[cfg_attr(not(test), expect(dead_code, reason = "used from <step>"))]
mod x;`: an `expect` fails the build once everything in the module is used, so the step that uses the last of it removes
the line. Never `allow`, never on the crate. Within a test build every item must be used by a test.

## What the later plans take from here

| From  | What                                                                                          | Used by             |
| ----- | --------------------------------------------------------------------------------------------- | ------------------- |
| 02/01 | `HostRules`, `LocalTime`, `names`, `dates`, the property lists                                | 03/02, 03/03, 04    |
| 02/02 | `FakeUsbBus`, `FakePhone`, `Fault`, `Ability`                                                 | 03, 04, 05/01       |
| 02/03 | `Session`, `Turn`, `Epoch`, `Abilities`, the rule of what an error means                      | 02/04, 03/03, 04    |
| 02/04 | `PhoneZones`, `ZoneState` and `ZoneInfo.state`, `Shared::refresh_storages`, the keys          | 03/02, 03/03, 04/05 |

## Conclusions

The four steps are done. The user saw what they make in the app, with the first phone: the looks of
[03](../03-phones-as-zones/readme.md) (2026-12-12).

- **No length and no count of a phone is trusted.** Ten million changed messages went through the decoders without a
  panic, in 12 s.
- **A refusal alone does not mean "not done"**: some codes say that a part was done. Only the codes that say that
  nothing began count so; every other end of an act is unknown.
- **Every question has a limit for all its waits together.** A limit for each wait alone let a phone that trickles go on
  without an end.
- **The news of a plug is not enough**: the first phone was found four times of six only by the look 250 ms later.
- **The fake phone is the harder one** wherever nobody measured, and says so. What it guesses is listed in
  [02/02](./02-the-fake-phone.md).
- **A phone left in the middle of a transaction** is told so before its link is dropped, and an opening without an
  answer brings it back once (after the final review). That a real phone needs it is read in the sources alone.
- **Not measured on a real phone**: the recovery as it was built in the end, which reads until a slice brings nothing.
  The probe's 1.3 s are from the one before it.
