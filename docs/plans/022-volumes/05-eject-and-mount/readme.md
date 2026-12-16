# 022/05 — Eject and mount

**Status:** 🔨 in progress, waiting for the user's look · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core,
macos, operations, system, engine, modules, testing, e2e, app, ui, scripts, docs

A volume is ejected, unmounted and mounted from its tab, by `⌘E` and by the menu of a right-click. First the one place
that asks macOS for it and the guard of a development build, then the engine that lets go of the disk before it asks,
then the tab, the key and the menu in both kits, and last the partitions of a connected disk that are not mounted. The
design: [`../00-design.md`](../00-design.md), "The core: disks", "The Mac's disks", "The engine" ("Acts"), "A
development build", "The IPC and the UI", "Limits", "Dictionary keys"; decisions 6 and 11; agent's calls 2, 4, 8, 10
and 13.

**Depends on:** 02 (`LocalZones` over `Disks`, `VolumeInfo`, `VolumeView`, `FakeDisks`, `Host.disks`) and 03 (the
zones' worker, the space beside it, the refusal of an operation by a zone's state).

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The system's calls](./01-the-systems-calls.md) | ✔️ done | 01/01, 02/01 |
| 02 | [The engine](./02-the-engine.md) | ✔️ done | 05/01, 02/02, 03/01, 03/03 |
| 03 | [The tab](./03-the-tab.md) | ✔️ done | 05/02, 02/02 |
| 04 | [Not mounted](./04-not-mounted.md) | ✔️ done | 05/02, 05/03 |

The steps run in this order, after 04; each is one commit that builds and passes alone, 03 two (part A, part B).

## What holds in every step

1. **Never by force.** No call of the plan has a force, none is offered, and `clippy.toml` refuses the ones that have
   one. A file that is open keeps its disk.
2. **One place asks macOS**: `crates/macos/src/ffi/acts.rs` holds the only call that unmounts and the only one that
   mounts. Everything else goes through `Disks::act`, and the app's `Disks` is always behind `GuardedDisks`.
3. **Never the Mac's own disk.** The startup disk and a volume of an internal disk are offered no act (decision 6), and
   `MacDisks::act` refuses them once more.
4. **We let go first.** Our own readers are cancelled and waited for, at most 2 s, before macOS is asked; an operation
   is never cancelled for an eject, it refuses it.
5. **No wait without an end.** Each wait has its limit, hears its token every 250 ms and is a `Duration` or a number of
   looks that a test gives as zero. Every worker's body is inside `catch_unwind`, and every mark is taken away by a
   guard.
6. **No step touches a real disk.** No test and no command of this plan mounts, unmounts or ejects anything, opens
   `/Volumes` or uses `hdiutil`. What macOS does is proved in 06/03, by the controller with the user, on an image first.

## Conclusions

Built on 2026-12-14 and 15, 05/03 in two commits. No test calls the system; the controller tried `MacDisks`' acts once
on a FAT32 image of its own, through `GuardedDisks` with the sandbox's rule, from a worker thread: the unmount answered
in 394 ms (on a thread with no run loop), the mount in 199 ms (inside its first slice), the eject in 210 ms; the image's
file was whole after the mount, and nothing else was acted on.

- **Decided while it was built**: an act asked while another act holds a zone of the same disk is refused with
  `disk-busy`, never dropped; the act goes to the epoch it was accepted on, and the zone is looked at again just before
  it; the readers' wait hears the act's cancel; only a listing that reads the leaving zone is let go; a volume not
  mounted is listed only after 1 s, an unmount the user asked for at once (found on the image: it vanished for 60 ms);
  an eject takes the whole physical disk, so an exFAT partition beside an APFS volume is taken with it; the eject button
  is `aria-hidden`, the keyboard has `⌘E` and the tab's menu; "leaving" is worded "ejected or unmounted".
- **Left to 06/03, by hand**: the tab menu's position and the focus after Escape; the real 1 s of a volume that is not
  mounted, on a plug; the whole disk of an external disk with an APFS container beside another partition; a right-click
  on a tab while a module's view is open (its choice may be dropped without a word); eject, unmount and mount on the
  stick and the SSD, and an eject refused for a file open in another program.
