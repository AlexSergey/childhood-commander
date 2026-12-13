# 023/05/02 — The docs

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** docs

Every doc the design names read against what was built, and completed where a step left it short (each step updated the
docs its change affects). No code changes: a check that finds a defect has it fixed in a commit of its own before this
one. The second phone is still to be measured, so whatever rests on the first alone says so. The design:
[`../00-design.md`](../00-design.md), "Docs changed by the plan", "Privacy".

## Consumes

Every step of 023 up to 05/01, and 01's conclusions.

## Files

- `docs/architecture/README.md`
  - "Layers": `Ports` gains `zone_operations`; `Host` gains `usb` and `phone_rules`; the UI's way to a phone is the
    disk's: the same commands, the same events.
  - "Crates": `commander-mtp` (`built`; its modules; core alone; the one crate that reaches USB); the core's USB ports,
    `ZoneFiles`, `JoinedZones`, `ZoneOperations`; `commander-operations`' second executor, `ZoneReach` and the deletion
    point's eight functions; `commander-macos`' `local_time_to_utc` and `composed`; `commander-testing`'s fakes.
  - "Zones": a phone's zones, their names, states and notices, that a locked screen is no state; what is read at a plug;
    what opening one that is not ready does; an open whose zone goes away; the keys. "Phones and servers are plans of
    their own" goes: servers are.
  - "Phones": the session (one a phone, turns, limits, recovery, epochs), the threads and the order of the four locks
    (the session's turn, the tree, the list, the hold, which is a leaf), the hold of a listing and of a run,
    paths and handles, names, dates, the two ways of listing as built.
  - "Modules and operations": one function chooses the port by the zones; the two executors and the parity table; the
    three kinds of `Placing`; a replacement on each; the delete-first question; what a run leaves when the cable is out.
  - "Events and commands": `ZoneView.notice`, `not-on-disk`, the number of commands.
- `docs/restrictions/deletion-safety.md`, each rule with what enforces it on a phone:
  - "Only on an explicit action", "Trash first": a phone has no Trash; the Trash is refused before a question, and no
    question turns it into a permanent delete.
  - "Overwrite is asked": another case of a name is a conflict; the old item stays until the new one is checked; a phone
    that cannot rename asks a question of its own, always, Skip by default.
  - "One single deletion point": the four functions on a zone, the bans on `ZoneFiles` and on the three calls that send,
    the allowlist's counts, the probe's row and why it stands outside.
  - "No half file under a real name": the one exception (no rename) and how it is said.
  - New, "A folder on a phone": deleting one deletes what is in it; it is listed right before; what an app adds in that
    instant is lost with it.
  - New, "Names on a phone": its storage holds one file for `a.jpg` and `A.JPG`, and replaces the one by the other
    without a word, so before a run writes into a folder it reads every name there from the phone, never from the panel,
    and again when the folder's list changed or the phone told of a change. **What remains, in these words**: a program
    on the phone that gives a file the target's name in another case, between two acts of a run or while its question is
    open, without the phone telling us in time, can have that file replaced by ours. The protocol has no "only if free".
    Two entries that may be one file: neither is replaced, and a delete or a move of one alone says that it may take
    both, also of two items of exactly one name, of which neither is replaced either.
  - New, "A listed file may be gone": an entry may be listed when its file is gone, and a phone may call a rename or a
    move done that its disk did not do. So the first bytes of a source are read before anything at its target is
    touched, of an old file before and after it is renamed, of the new one before the old one or the source is removed,
    and of every item moved or renamed on the phone before it is called done. **What remains, in these words**: an entry
    whose file is gone, that says it has 0 bytes and whose read the phone calls done, looks like an empty file; when the
    user replaces a file by it, that file is replaced by an empty one. And on a phone that cannot rename, the old file
    is deleted before the source is moved or copied within the phone; a program on the phone that deletes the source in
    that instant, after we read it, leaves neither. The protocol cannot hold a file. After a line that an item changed
    while it was moved or renamed, the phone's list and its disk may differ: the page says to unplug the phone and plug
    it in again before anything there is deleted or that name is used again.
  - New, "What is left of a copy": a part or an empty entry of ours is deleted only when no other entry of that name is
    in the folder, read again right before; else it stays, and the report names it. A folder listed under two names that
    differ in case has no note when a file in it is deleted: nobody has seen one.
  - New, "A development build never changes a phone": `ZoneRule`, `Usb::Simulated`.
- `docs/restrictions/privacy.md`, "Phones" (rule, why, enforced by): read at a plug: the phone's name, its abilities,
  the storages' names and sizes; no folder and no file before the user opens the zone; the serial number in memory only,
  a fingerprint in the zone's key, what that does and does not hide; the dry run's log names a phone by its shown name;
  USB is no network; the recorded fixtures cleaned. The canary tests by name.
- `docs/dependencies.md` — checked against `Cargo.lock` and `cargo metadata --locked`: `nusb`, `futures-core`, and what
  they bring; every "Used by"; the number of packages; the date.
- `docs/testing.md` — the probes, the fixtures, the fakes, the parity table, the fuzzing with its long run's command,
  the sandbox's phones; the list of what is never run by a hook.
- `docs/deferred/signing-and-notarization.md` — a line in "What doing it needs": with the first signed build, check that
  the hardened runtime lets the app use USB without an entitlement; the two entitlements that are not asked for and why.
- `docs/known-issues/core-case-clash-without-normalisation.md` — what holds on a phone: names are compared composed,
  with case folded and without the characters that are not seen, so two forms of one name are one there; between the
  Mac's names the issue stands.
- `docs/plans/028-servers/00-design.md` — the sentence on the reach (a debug build's remote write only to a loopback
  connection) says that it becomes a `ZoneRule` of `ZoneReach`; that `ZoneFiles`, `ZoneExecutor` and `JoinedZones` are
  built, and where; the key's prefix it must take.
- `docs/ideas/iphones.md`, `docs/ideas/android-over-wifi-and-adb.md` — "the same seam" links what was built.
- `docs/goal.md`, `README.md` — read; a sentence only if they list what the app opens.
- `docs/plans/023-android-devices/00-design.md` — every change a step made to a contract is there (each step changes it
  first); this step lists them for the conclusions. The plans' `readme.md` and the steps: their statuses.
- `docs/plans/README.md` — 023's row stays 🔨 in progress.

## Produces

The docs as the code is, and the list of the design's changes for the controller.

## Tests

None new.

## Checks

- Every path, type and key a changed page names exists: `git grep` for each, one by one; the number of commands against
  `app/tauri/src/lib.rs`, the counts of the allowlist against `scripts/check-crate-deps.ts`, the cases against
  `android.toml`
- `git grep -n "Phones and servers are plans of their own\|later phones" -- docs ':!docs/plans'` is empty
- `git grep -nE "thirty-(seven|eight|nine) commands" -- docs ':!docs/plans'`: one number, the code's
- No doc names a phone's maker or model, or another program: read for it, `git diff main -- docs` whole
- Every relative link of a changed page leads to a file
- `npm run check:crate-deps`, `npm run check:deny`, `npm run check:machete`, `npm run test:scripts`,
  `npm run check:typos`

## Docs

Every file above.

## Notes from the check

- **Where this text and the code differ, the code won.** The deletion point's bans cover eight calls on a phone, not
  three: those that make or write an object came in 04/05 and 04/10. Nothing is written into a folder with a double,
  which this text did not know. "Can have that file replaced by ours" holds for the instant before each act as well.
- **Stale in the architecture**: that a phone takes only some operations, that `commander-mtp` is in progress, the list
  of the second executor's operations. The deletion safety page named test files by their old paths.
- **New known issues**: [folder watches](../../../known-issues/system-folder-watches-answer-slowly.md), [FAT, exFAT and
  SMB](../../../known-issues/operations-nothing-is-copied-to-fat-exfat-smb.md), [the copy that is not
  synced](../../../known-issues/operations-old-file-goes-before-the-copy-is-synced.md), [the goldens and the temp
  path](../../../known-issues/repo-goldens-hold-the-length-of-the-temp-path.md). The last was tried: with a longer
  `TMPDIR` the cases of four features fail, by nothing but the cursor's place. The others were found by reading, or in
  tests.
- **Deferred**: [one plan for both executors](../../../deferred/one-plan-for-both-executors.md).
- **05/03 got a list** of what the steps left for a real phone.
- **After the final review** its fixes were put into the same pages: the look at a folder after the answer, the lines of
  a source that stayed, the summaries of a copy under a new name, the end of a walk, a phone left in the middle.
- `README.md` and `docs/goal.md` say nothing of what the app opens, so they stay.

## Commit

`docs(docs): plan 023 — the docs checked against the phones`
