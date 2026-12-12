# 023 — Android phones as folders

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, engine, mtp, operations, macos,
testing, sandbox, e2e, app, ui, deny, scripts, docs

## Goal

An Android phone plugged in by USB becomes a place a panel opens, each of its storages a zone by its own name, and
the user browses, copies both ways, moves, renames, deletes and views its files as in any folder — the user's most
important idea. Our own MTP client over USB, under the same operations, dialogs and progress as the disk. The design:
[`00-design.md`](./00-design.md).

## Plans

Argued in the design's "Implementation" ([`00-design.md`](./00-design.md)); not approved yet, so the plans have no
folders of their own. Twenty steps, one commit each, in order:

| #   | Plan                     | Status  | Steps | Depends on | What                                                                      |
| --- | ------------------------ | ------- | ----- | ---------- | ------------------------------------------------------------------------- |
| 01  | `01-on-the-phones`       | 📝 draft | 3     | —          | the containers and the USB link, the reading probe, the writing probe     |
| 02  | `02-the-client`          | 📝 draft | 4     | 01/01      | the datasets and their fuzzing, the fake phone, the session, hot plug     |
| 03  | `03-phones-as-zones`     | 📝 draft | 4     | 02         | the engine by zone, states and the joined zones, the listing, the release |
| 04  | `04-files-between-zones` | 📝 draft | 6     | 03         | the reach, the disk's side, copy, replace, delete, move                   |
| 05  | `05-cases-and-docs`      | 📝 draft | 3     | all        | `android.toml`, the docs, both phones by hand                             |

Steps 01/02, 01/03 and 05/03 need the user's phones; the others are built without them on the design's assumptions.

## Acceptance

- Both of the user's phones at once appear by name, one storage per zone, and work in either panel.
- Copy to and from a phone, move, rename, new folder and delete pass on the fake device, negatives first, and by hand on
  both phones; a phone unplugged mid-copy ends the operation in a defined state with no half file under a real name
  where the phone can rename, and with the file named in the report where it cannot.
- What a phone does not keep (dates, rename) is said in the operation's report, never lost silently.
- The transfer speed of both phones is measured and written in the conclusions.
- Nothing on a phone is removed before what replaces it was checked, or the user was asked about exactly that.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
