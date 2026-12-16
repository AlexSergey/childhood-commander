# 022/01/02 — What other disks do with files

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** operations, scripts, docs

The writing probe as a test of the repository: the calls the operations rest on, asked of a folder on another disk, one
line an answer. Here it runs on new images of FAT32, exFAT, HFS+ and APFS, and nowhere else; in 06/03 the same probe
runs on a real disk with the user's word. It repeats the design's first table and adds the time of the syncs. No
operation changes. The design: [`../00-design.md`](../00-design.md), "Measured first", "Files on other disks"; decisions
5, 7, 9.

## Consumes

Nothing of 01/01. As built, in `commander-operations`: `Reach::RealDisk` (a release build's) and `Reach::admit`,
`Role`, `Admitted`; `deletion::{remove, Removal}`; `system::{settled, MacSystem}`. In `commander-macos`: `path_limits`,
`set_flags`, `UF_IMMUTABLE`. `DELETION_POINT_ALLOWLIST` (`scripts/check-crate-deps.ts`).

## Files

- `crates/operations/src/volume_probe.rs` (new, `#[cfg(test)] mod volume_probe;` in `lib.rs`) — what is asked for and
  how to run it; the probe itself, `#[cfg(not(debug_assertions))]`.
- `crates/operations/src/volume_probe/fence.rs` (new) — which folder is taken, pure and tested in every build.
- `crates/operations/src/volume_probe/{ground,names,marks,syncs}.rs` (new, `#[cfg(not(debug_assertions))]`) — its folder
  and what it removes; the groups of questions.
- `scripts/check-crate-deps.ts`, `scripts/check-crate-deps.test.ts` — the row
  `['crates/operations/src/volume_probe/ground.rs', 1]`.
- `docs/testing.md`, `docs/restrictions/deletion-safety.md`, `docs/plans/022-volumes/00-design.md`.

## Produces

`volume_probe::asks_a_disk`, `#[ignore = "writes to the disk it is given; run by hand, in release"]`. Without
`COMMANDER_VOLUME_PROBE=<folder>` it stops with how to run it and touches nothing.

```rust
// crates/operations/src/volume_probe/fence.rs
/// What is known of the folder before anything is written.
pub(crate) struct Ground { pub(crate) is_absolute: bool, pub(crate) is_folder: bool, pub(crate) is_link: bool,
    pub(crate) is_empty: bool, pub(crate) device: u64,
    /// The devices of `/`, of the temporary folder and of the repository.
    pub(crate) of_the_mac: [u64; 3] }
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unfit { NotAbsolute, NotAFolder, ALink, NotEmpty, OnTheMacsDisk }
/// Pure: the first reason against it.
pub(crate) fn fits(ground: &Ground) -> Result<(), Unfit>;
/// Whether `name` is one the probe may use: one plain part, not empty, not `.` or `..`.
pub(crate) fn is_plain(name: &str) -> bool;
```

```rust
// crates/operations/src/volume_probe/ground.rs, a release build's
/// The probe's own folder, `commander-probe-<process>`, opened once. Every name below it is plain and goes by its
/// descriptor, so nothing outside is ever named.
pub(crate) struct OwnFolder { /* path, descriptor, device */ }
impl OwnFolder {
    pub(crate) fn make(given: &Path) -> io::Result<Self>;
    /// The system's own rename, its answer as it is: `NOREPLACE`, `EXCHANGE` or no flag. The one banned call here.
    pub(crate) fn rename(&self, from: &str, to: &str, flags: RenameFlags) -> Result<(), Errno>;
    /// Removes one item it made, through `deletion::remove`.
    pub(crate) fn remove(&self, name: &str, removal: Removal) -> io::Result<()>;
    /// Removes what is left, then itself; how many items stayed.
    pub(crate) fn clear(self) -> usize;
}
```

- **The raw rename, not `deletion::rename_new`**: 04/02 teaches that one a way round, and this probe must go on saying
  what the disk answers. So the file has one `expect` and a row of 1, for good; `deletion.rs` stays at 8.
- The folder's device is looked at again before each group: another one ends the run, and nothing more is written or
  removed. A folder that has the mount point's name but is the Mac's own is never written to.
- A line is `<question>: <answer>`, the answer a fixed word (`ok`, `ENOTSUP`, `EEXIST`, …), a number, yes or no. No path
  and no name but the probe's own.
- The last line says `left: 0`, or how many items stayed; the run then fails.

**The questions**, by group, each on fresh items:

| Group | Asked |
| --- | --- |
| facts | the file system's name; `path_limits` as it prints itself (04/04 makes it say more) |
| names | the exclusive rename onto a free and onto a taken name, of a file and of a folder; the swap of two files; the plain rename of a full and of an empty file onto an empty file; of a folder onto a free name, a file, a full folder and an empty one; another case of its own name |
| inodes | of a full file after a rename and an append; of an empty one while nothing happens, after a rename, a first write and a cut to nothing; of a descriptor opened before the rename; of a folder |
| marks | the dates set and read back (an odd second and a fraction), and the same date before and after a rename, a plain and a full sync; whether a file just made has an attribute, and a `._` file, by itself; the permissions `0600` and `0755` set and read back; the lock and "hidden"; an attribute, and what is listed beside the file; it after a rename and after a rename onto an empty file; an attribute set on the **empty** file, then a file without one renamed onto it: whose marks the finished file has |
| sidecars | `._x` with its `x` after a rename and a removal; `._x` alone, then `x` made as a file, as a folder and by a rename: is `._x` there, and are its bytes; a `._x` **without marks** (plain text) beside `x`: is it there after a rename and after a removal of `x`; `._x` and `x` after a refused `RENAME_EXCL` and a refused `RENAME_SWAP` of `x` |
| syncs | the full and the plain sync of a file and of a folder; then the times below |

The inode after a new mount is not asked: the person would have to mount in the middle. It is measured already.

**The times**, 1 000 files of 4 KiB each, in milliseconds: written alone; written, each with a full sync; written, each
with a plain sync, and one full sync for every 128 (`GROUP` of `executor/copy/settle.rs`); one full sync of a folder. A
measurement prints, it asserts nothing.

### The images

Made by the runner in the session's scratchpad, `I` below an absolute path there with no link on the way:

```sh
for kind in "fat32:MS-DOS FAT32" "exfat:ExFAT" "hfs:Journaled HFS+" "apfs:APFS"; do
  name=${kind%%:*}
  hdiutil create -quiet -size 200m -fs "${kind#*:}" -volname PROBE "$I/$name.dmg"
  mkdir "$I/$name"
  hdiutil attach -quiet -nobrowse -mountpoint "$I/$name" "$I/$name.dmg"
  mkdir "$I/$name/ours"
  COMMANDER_VOLUME_PROBE="$I/$name/ours" cargo nextest run --release -p commander-operations --run-ignored only \
    --no-capture -E 'test(=volume_probe::asks_a_disk)'
  hdiutil detach -quiet "$I/$name"
done
```

`-nobrowse` and the mount point of our own keep `/Volumes` out of it. After the last one `hdiutil info` names no image
of `$I`, and the runner removes `$I`. A detach that is refused is tried again by name, never with force. If an image
cannot be made or attached, the step stops.

**Then the answers are held against the design's first table**, and the five questions of its second table that name
01/02 are answered: each moves to the first. The same: the table's sentence says that the probe of the repository gave
them, and a row "The time of the syncs" is added with the four numbers of each image and what follows for 04 (nothing,
or a proposal). **Any other answer: the step ends blocked, the row named; 04/02 and 04/03 are not begun before the user
has seen it.** One of the five that is not as assumed ends the step with a report of the step of 04 it breaks; the
controller rules before that step is begun. An image is a file on a fast disk, so the times are a lower bound; 06/03
measures a real stick.

## Tests

- `crates/operations/src/volume_probe/fence.rs`, every build, negative: `a_relative_folder_does_not_fit`,
  `a_file_does_not_fit`, `a_link_does_not_fit`, `a_folder_with_something_in_it_does_not_fit`,
  `a_folder_on_the_macs_own_disk_does_not_fit`, `a_name_with_a_folder_in_it_is_not_plain`. Positive:
  `an_empty_folder_on_another_disk_fits`.
- `crates/operations/src/volume_probe.rs`, every build, negative: `without_its_word_nothing_is_asked`,
  `a_folder_of_the_temporary_disk_is_refused_and_stays_as_it_was` (a `FixtureTree`). Positive: `asks_a_disk` (ignored,
  a release build's).
- `crates/operations/src/volume_probe/ground.rs`, a release build's, on a `FixtureTree`, negative:
  `a_folder_on_another_device_is_not_cleared` (the device it was made on is given). Positive:
  `clearing_removes_only_what_the_probe_made`.
- `scripts/check-crate-deps.test.ts`, negative: a second `expect` in `ground.rs` is refused.

## Checks

- `cargo nextest run -p commander-operations volume_probe`, the same with `--release`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo clippy --release -p commander-operations
  --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`, `npm run test:scripts`, `npm run check:machete`, `npm run check:typos`
- The four runs above, each ending `left: 0`; `hdiutil info` names none of the images

## Docs

- `docs/testing.md`, "Measurements": the writing probe, its word, the folder it takes, the images; the list of what no
  hook starts; what is compiled in a release build only.
- `docs/restrictions/deletion-safety.md`, "One single deletion point": the probe's row of 1, why it stands outside, and
  what holds it in (plain names below its own folder, the device looked at again).
- The design's "Measured first": the time of the syncs; "Guards": the probe's row.

## Commit

`test(operations): what other disks do with files`

## Pre-flight

- Five questions were added for plan 04: what each of its steps assumes is in the design's second table.
- The raw rename and its row of 1 in the allowlist are ruled: `deletion::rename_new` learns a way round in 04/02.
- The capabilities that 04/04 reads are not printed yet: `path_limits` says them from 04/04 on.
- No part of this step runs on a real disk. 06/03 does that, after the user's word for each disk.

## Notes from the implementation

- **What the probe answered** is in the design, "Measured first"; no row of the first table differs, and the five
  questions came out as assumed. One is open all the same: on FAT and exFAT a user's `._x` without marks goes with `x`
  when `x` alone is renamed, moved, removed or replaced. What the app does then is ruled before 04/04.
- **A new file had no attribute by itself**, but the system marks the files of some programs (`com.apple.provenance`),
  and the probe was none of them: it names that mark, so a run by such a program would show it.
- The times are of an image on a fast disk. On FAT a full sync for each file takes about four to six times as long as
  the groups do, on HFS+ and APFS more than twenty-five times. Nothing follows for 04.
- `volume_probe/answers.rs` and `volume_probe/sidecars.rs` are two files beyond the list: the words of a line, and the
  questions about `._x`, which are more than the step named (`x` moved, written to, replaced in three ways, a folder; an
  attribute set on it).
- Every question has a folder of its own in the probe's, so each listing shows its items alone. `rename_into` is the raw
  rename for two of them; it holds the one banned call.
- The probe remembers the names it gave and removes nothing else. The device and the inode of its folder are looked at
  before every name that is made, renamed or removed, not before each group alone. Two tests more hold this:
  `a_file_of_another_program_stays_and_is_counted` and `a_name_outside_is_refused`.
- **A start that is refused says a fixed word, never the path**, which would name the disk; and the device is compared
  by the descriptor before the first folder is made, so nothing is written where a pulled disk left its mount point.
- `.config/nextest.toml`: the probe is not ended after two minutes, as a slow stick may need longer.
