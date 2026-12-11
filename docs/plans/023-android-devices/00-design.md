# 023 — Android phones as folders: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, mtp, operations,
testing, sandbox, e2e, app, ui, deny, scripts, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits; secondary
things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user, 2026-12-07).

It takes up the user's most important idea, of 2026-12-04, carried here whole and deleted: a long-standing pain of the
user is that there is no good way on the Mac to work with an Android phone's files. The user has two Android phones
and wants to connect them and work with them as with a folder — browse, copy both ways, move, delete, view — right in
the panels (the user, 2026-12-04).

## Goals

1. **A phone is a place a panel opens**: each connected phone, and each storage on it (the internal one, a memory
   card), is a zone by its own name; both phones at once, one in each panel or both in one.
2. **The seam exists** (plan [002](../002-base-architecture/00-design.md)): a phone is one more `FolderSource`, and
   its writes go through `commander-operations` with the confirmations, conflicts and progress of plans
   [005](../005-first-operations/readme.md) and [006](../006-dialogs/readme.md); the panels, the viewer (plan
   [013](../013-viewer/readme.md)) and the themes need no change.
3. **What makes it hard is planned for**: macOS's own photo import service claiming the phone, a locked phone, a phone
   set to charging only, no partial writes, no rename on some phones, slow listings of big folders, dates a phone does
   not keep — each shown plainly, never silently lost; a phone unplugged mid-operation ends it in a defined state.
4. **Tested without a phone**, then by hand on both of the user's phones.

## Non-goals

- Over Wi-Fi: a network connection, allowed only as a connection the user sets up
  ([privacy](../../restrictions/privacy.md)); a later idea, by plan [028](../028-servers/readme.md)'s rules.
- iPhones by the same seam, ADB access (developer options, the whole file system), a special view for photos
  (thumbnails are plan [025](../025-appearance/readme.md)'s view modes): later ideas.
- What the catalogue's phone app does beyond the phone as a place (its own editor, archives, cloud): other plans.

## Design

### The protocol: our own MTP client over USB

Android phones share their files over USB by MTP, which macOS does not support by itself. The candidates compared:

| Way                                    | For                                                                  | Against                                                                                          |
| -------------------------------------- | -------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------ |
| Our own MTP client over `nusb`         | every phone in "File transfer", no setup; MIT/Apache crates; control | the most work                                                                                    |
| An existing MTP library                | less work                                                            | the known ones are LGPL, which [rule 7](../../rules.md) does not allow in the app; or bind `libusb` (LGPL) |
| ADB over USB                           | fast, sees more of the file system                                   | the user must turn on the developer options and approve a key on each phone; a debugging channel |

Recommended and decided: **our own MTP client**, written from the published MTP specification and Android's documented
extensions, over `nusb` (pure Rust, IOKit underneath, no `libusb`; its licence checked when it is added). ADB stays a
later idea for those who want more than the shared storage.

### Where the code lives

- **`commander-mtp`** (`crates/mtp`, new, may depend on core; a row in the crate table and the crate guard): the
  protocol over a `UsbLink` trait (bulk in, bulk out, interrupt in, with time limits), so the same code runs on `nusb`
  and on the fake device. It holds `PhoneZones` (a `Zones` for the phones) and, per storage, a `FolderSource` and the
  `ZoneFiles` write port, which this plan adds (built before plan [028](../028-servers/00-design.md), whose servers
  implement it too). No `unsafe` of our own: `nusb` holds it.
- **The engine** joins `LocalZones` and `PhoneZones` in one composite `Zones` (plan 028's remote zones join it later); a phone's zone
  is `ZoneKind::Phone`, its `ZoneKey` the phone's serial number and the storage's id, its name "<phone> — <storage>"
  from the device's own strings, its space from the storage's info.
- **The operations** drive `ZoneFiles` as for a server; the single deletion point calls its `remove`, so nothing else
  deletes on a phone.

### The device and its states

- **Found by events, never by polling**: `nusb`'s hot-plug watch; an MTP interface is the still-image class or a
  vendor interface named "MTP". The zones change on plug, unplug and the device's own events (storage added or
  removed, which Android sends when the phone is unlocked).
- **States shown on the zone's tab, in the core's words**: locked (no storage yet: "unlock the phone"), charging only
  (no MTP interface: "choose File transfer on the phone"), busy (another program holds the interface).
- **macOS's photo import service** may claim the phone first. The app never stops a system service on its own: a busy
  phone is reported with the reason, and the first plan measures on the user's phones whether this happens on the
  current macOS. If it does, the zone offers an explicit "Release the phone" the user presses (it asks that service,
  a process of the user's own, to let go; macOS starts it again when needed), never done automatically.

### The client

- One session per phone, one transaction at a time on a worker thread, every transaction with a time limit; a phone
  that stops answering ends the session as `SourceError::Gone`.
- **The device's abilities** (`GetDeviceInfo`'s supported operations) become the source's capabilities: `Rename`
  (setting the object's file name), `PartialWrites` (Android's partial send and truncate), partial reads (the 64-bit
  partial get) for resume and the viewer; `KeepsDates` only when the phone keeps the date it was sent, which is
  checked after the first write, not assumed.
- **Listing**: MTP names objects by handles, not paths; the client keeps a path-to-handle map per session, filled as
  folders are listed and dropped on the device's change events. A big folder is listed in pages (the bulk property
  list when the phone has it, else the object infos one by one), streamed and cancellable.
- **Writes**: a copy to the phone sends the object's info then its data; MTP has no temporary name on most phones, so a
  cancelled or failed send deletes the partial object through the deletion point and says so in the report. A move on
  the phone uses the move operation when supported, else copy then delete after the copy is verified (its size read
  back). A rename unsupported is refused before planning, in the core's words.
- **Delete**: a phone has no Trash: a delete to the Trash is refused with that reason; the permanent delete is the
  user's separate choice with its own confirmation ([deletion safety](../../restrictions/deletion-safety.md)).
- **Reading**: `ZoneFiles::read` streams an object for plan 013's viewer and plan 005's copy from the phone.

### Safety and privacy

Nothing is read from a phone before the user opens its zone; nothing of a phone is stored but the panels' last
folders. A development build browses a phone but writes to it only in a sandbox case with the fake device: the reach
refuses every phone write in a debug build, as the phone is outside the sandbox's `home`.

### Testing

- **Negatives first**: a phone unplugged mid-listing and mid-copy, a locked phone, charging only, a busy interface, a
  transaction that times out, a malformed container, a rename unsupported, a date not kept, a full storage.
- **Protocol**: container encoding and decoding on recorded byte fixtures (`fixtures/mtp/`), fuzzed for panics.
- **The fake device** (`FakeMtpDevice` in `commander-testing`): a `UsbLink` that answers MTP from a fixture tree, with
  switchable abilities (no rename, no partial writes, dates dropped) and failures on cue; the sandbox's case file
  `fixtures/sandboxes/android.toml` runs every operation on it.
- **By hand**: both of the user's phones, one in each panel, every operation, an unplug mid-copy; speed measured (MB/s
  for one big file and for many small ones) and written in the conclusions.

## Open questions

1. **The two phones**: their models and Android versions, for the run by hand and to know whether macOS's photo import
   service claims them (only the user has these facts).

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Our own MTP client over `nusb`**, not an LGPL library and not ADB; ADB is a later idea.
2. **USB only** in this plan; Wi-Fi is a later idea under the network rule.
3. **No special view for photos**: thumbnails come with the view modes of plan 025.
4. **iPhones later** by the same seam, as an idea of their own.
5. **The app never stops macOS's photo service by itself**; if measured to be needed, only by the user's explicit
   "Release the phone".

## Agent's calls (to check)

1. A crate of its own, `commander-mtp`, rather than a part of `commander-system`, so the protocol is tested apart.
2. One zone per storage, named "<phone> — <storage>", rather than one zone per phone with storages as folders.
3. A cancelled send deletes the partial object on the phone, through the deletion point, and the report says so.
4. A move on the phone without the move operation is a copy then a delete after the size is read back.
5. The speed bar is set from the first measurement, not before.
