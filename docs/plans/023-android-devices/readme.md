# 023 — Android phones as folders

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** core, engine, mtp, operations,
macos, testing, sandbox, e2e, app, ui, deny, scripts, docs

## Goal

An Android phone plugged in by USB becomes a place a panel opens, each of its storages a zone by its own name, and
the user browses, copies both ways, moves, renames, deletes and views its files as in any folder — the user's most
important idea. Our own MTP client over USB, under the same operations, dialogs and progress as the disk. The design:
[`00-design.md`](./00-design.md).

## Plans

Argued in the design's "Implementation" ([`00-design.md`](./00-design.md)), approved by the user on
2026-12-12. Twenty-three steps in order, the large ones in parts with a commit each; one more, 03/04, is closed. All but
the last, [05/03](./05-cases-and-docs/03-both-phones-by-hand.md), are built:

| #   | Plan                     | Status  | Steps | Depends on | What                                                                      |
| --- | ------------------------ | ------- | ----- | ---------- | ------------------------------------------------------------------------- |
| 01  | [`01-on-the-phones`](./01-on-the-phones/readme.md)       | 🔨 in progress | 3     | —          | the containers and the USB link, the reading probe, the writing probe     |
| 02  | [`02-the-client`](./02-the-client/readme.md)          | ✔️ done | 4     | 01/01      | the datasets and their fuzzing, the fake phone, the session, hot plug     |
| 03  | [`03-phones-as-zones`](./03-phones-as-zones/readme.md)     | ✔️ done | 3     | 02         | the engine by zone, states and the joined zones, the listing |
| 04  | [`04-files-between-zones`](./04-files-between-zones/readme.md) | 🔨 in progress | 10    | 03         | the reach, the disk's side, copy, replace, delete, move                   |
| 05  | [`05-cases-and-docs`](./05-cases-and-docs/readme.md)      | 🔨 in progress | 3     | all        | `android.toml`, the docs, both phones by hand                             |

1. [**On the phones**](./01-on-the-phones/readme.md)
   1. [The containers and the link](./01-on-the-phones/01-the-containers-and-the-link.md)
   2. [The reading probe](./01-on-the-phones/02-the-reading-probe.md)
   3. [The writing probe](./01-on-the-phones/03-the-writing-probe.md)
2. [**The client**](./02-the-client/readme.md)
   1. [The datasets](./02-the-client/01-the-datasets.md)
   2. [The fake phone](./02-the-client/02-the-fake-phone.md)
   3. [The session](./02-the-client/03-the-session.md)
   4. [Phones come and go](./02-the-client/04-phones-come-and-go.md)
3. [**Phones as zones**](./03-phones-as-zones/readme.md)
   1. [The engine by zone](./03-phones-as-zones/01-the-engine-by-zone.md)
   2. [States and the joined zones](./03-phones-as-zones/02-states-and-joined-zones.md)
   3. [The listing](./03-phones-as-zones/03-the-listing.md)
   4. [Release the phone](./03-phones-as-zones/04-release-the-phone.md), closed (decision 12)
4. [**Files between zones**](./04-files-between-zones/readme.md)
   1. [The reach and the deletion point](./04-files-between-zones/01-the-reach.md)
   2. [The files of a phone](./04-files-between-zones/02-the-files-of-a-phone.md)
   3. [The Mac's side](./04-files-between-zones/03-the-macs-side.md)
   4. [Copy from a phone](./04-files-between-zones/04-copy-from-a-phone.md)
   5. [Writing on a phone](./04-files-between-zones/05-writing-on-a-phone.md)
   6. [Replace by two renames](./04-files-between-zones/06-replace-by-two-renames.md)
   7. [Copy to a phone](./04-files-between-zones/07-copy-to-a-phone.md)
   8. [Delete, new, rename](./04-files-between-zones/08-delete-new-rename.md)
   9. [Moves across devices](./04-files-between-zones/09-moves-across-devices.md)
   10. [Moves and copies within](./04-files-between-zones/10-moves-and-copies-within.md)
5. [**Cases and docs**](./05-cases-and-docs/readme.md)
   1. [The cases](./05-cases-and-docs/01-the-cases.md)
   2. [The docs](./05-cases-and-docs/02-the-docs.md)
   3. [Both phones by hand](./05-cases-and-docs/03-both-phones-by-hand.md)

Steps 01/02, 01/03 and 05/03 need the user's phones; the others are built without them on the design's assumptions.

## Acceptance

- Both of the user's phones at once appear by name, one storage per zone, and work in either panel.
- Copy to and from a phone, move, rename, new folder and delete pass on the fake device, negatives first, and by hand on
  both phones; a phone unplugged mid-copy ends the operation in a defined state with no half file under a real name
  where the phone can rename, and with the file named in the report where it cannot.
- What a phone does not keep (dates, rename) is said in the operation's report, never lost silently.
- Both phones are read and written with their screens locked as with them unlocked.
- The transfer speed of both phones is measured and written in the conclusions.
- Nothing on a phone is removed before what replaces it was checked, or the user was asked about exactly that.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Written by 05/03, which is open: both phones are tried by hand there, on a release build. Until then:

- **Built**: every step but 05/03. The phones are zones, and every operation works between them and the Mac, proved on
  simulated phones. The conclusions of each part are in its own readme.
- **Seen on a real phone**: the two probes of 01, and browsing in the app (03). No operation of the app has changed a
  real phone yet. All of it on the first phone; the second was never plugged in.
- **Not met yet** of the acceptance: both phones at once, the operations by hand, the speeds of the app, the second
  phone.
- **Found on the way**, all older than this plan: six [known issues](../../known-issues/README.md). Two are to be fixed
  right after it: [the old file goes before its copy is
  synced](../../known-issues/operations-old-file-goes-before-the-copy-is-synced.md), and ["Replace for all" can reach an
  item that the same run renamed](../../known-issues/operations-replace-for-all-reaches-a-renamed-item.md). The others
  stay open: [FAT, exFAT and SMB](../../known-issues/operations-nothing-is-copied-to-fat-exfat-smb.md) (plan 022), [the
  folder watches](../../known-issues/system-folder-watches-answer-slowly.md), [the goldens and the temp
  path](../../known-issues/repo-goldens-hold-the-length-of-the-temp-path.md), and [an open that fails during a
  refresh](../../known-issues/engine-failed-open-loses-the-refresh-after-a-run.md).
