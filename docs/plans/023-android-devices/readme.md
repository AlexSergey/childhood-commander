# 023 — Android phones as folders

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, mtp, operations,
testing, sandbox, e2e, app, ui, deny, scripts, docs

## Goal

An Android phone plugged in by USB becomes a place a panel opens, each of its storages a zone by its own name, and
the user browses, copies both ways, moves, renames, deletes and views its files as in any folder — the user's most
important idea. Our own MTP client over USB, under the same operations, dialogs and progress as the disk. The design:
[`00-design.md`](./00-design.md).

## Plans

1. **USB and the device**: finding MTP phones with `nusb`, hot plug, the session, the phone's states (locked, charging
   only, busy).
2. **The MTP client**: the protocol's containers and operations, the device's abilities, recorded fixtures, the fake
   device.
3. **The phone as a zone**: storages as zones, listing by pages, the path-to-object map.
4. **Writes through the operations**: copy both ways, move, rename, new folder, delete, with what the phone cannot do
   reported.
5. **Reading for the viewer and the run by hand** on both of the user's phones, with the measured speed.

## Acceptance

- Both of the user's phones at once appear by name, one storage per zone, and work in either panel.
- Copy to and from a phone, move, rename, new folder and delete pass on the fake device, negatives first, and by hand
  on both phones; a phone unplugged mid-copy ends the operation in a defined state with no half file under a real name.
- What a phone does not keep (dates, rename) is said in the operation's report, never lost silently.
- The transfer speed of both phones is measured and written in the conclusions.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
