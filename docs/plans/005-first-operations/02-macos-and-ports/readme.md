# 005/02 — `commander-macos` and the executor's ports

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** macos, core, operations, system,
testing, app, ui, docs

The three ports the executor of plan 03 writes through, each with its real adapter and its fake, before the executor
exists: the Trash (the system's, with Put Back, the sandbox's, the refusing one, and a fake that records), the volumes
(what a destination is: its device, its file system, read only or not, whether it clones and has a Trash, its free
space and the names and sizes it accepts) and the copier (the clone, the data in cancellable blocks, the metadata, the
flags, the read-back and the uncached reader of the verify). The crate `commander-macos` is created for what `rustix`
lacks, the only `unsafe` code of the workspace. The ports live in the core, so their fakes live in
`commander-testing`; no test calls the real Trash.

The design: [`../00-design.md`](../00-design.md), "Implementation" ("The executor's ports", "`commander-macos`", the
`SandboxTrash` and `TrashError` lines of "The single deletion point", the `volume.rs`, `disk.rs`, macos, `trash.rs`,
system and testing tests, the `Host` line of "The app and the UI"); agent's calls 7, 8 and 19; review focus 4 (the
Trash says no: the sandbox's Trash stands in for a volume without one) and 5 (a foreign volume: every limit is the
core's pure check) of [the global plan](../readme.md).

**Depends on:** plan 01 (step 01's `Operation`, `Destination`; step 03's report lines are not used here). Plan 03's
executor and deletion point call these ports; plan 04's runner composes `FakeVolumes` per case.

## Steps

| #   | Step                                                  | Status      | Consumes           |
| --- | ----------------------------------------------------- | ----------- | ------------------ |
| 01  | [`commander-macos` and its `ffi`](./01-commander-macos.md) | ✔️ done     | plan 004 (the guard) |
| 02  | [The Trash port in the core](./02-the-trash.md)       | ✔️ done     | 02/01              |
| 03  | [The volumes and the destination's limits](./03-the-volumes.md) | ✔️ done     | 02/01, 02/02 |
| 04  | [The copier](./04-the-copier.md)                      | ✔️ done     | 02/01, 02/03       |

The steps run in the order of the table: each adds to `crates/macos/src/ffi.rs`, `crates/core/src/lib.rs`,
`crates/core/locales/en.json`, `crates/testing/src/lib.rs` and `Cargo.lock`. Step 04 changes an IPC type
(`TextArg::List`) and does the whole change in its commit.

## Agent's calls (to check)

1. **`file_url` comes with step 02, not 01**: it returns an `NSURL`, and `objc2` and `objc2-foundation` become
   dependencies with the Trash that is their first user; step 01 adds `libc` only, so no dependency is declared
   before it is used (`cargo machete`) (02/01, 02/02).
2. **`blake3` is added by plan 03's verify, not by step 04**: nothing in the copier hashes, and `cargo machete` refuses
   a declared crate no code uses (02/04).
3. **The metadata copy is granular**: `commander-macos` copies only the ACL (`fcopyfile` with `COPYFILE_ACL`); the
   permissions, the owner, the dates and each extended attribute are set by `DiskCopier` through `rustix`, attribute
   by attribute and filtered by the `Metadata` asked, so a `keep` without `Tags` keeps every other attribute and
   `FakeCopier::losing` can drop exactly one kind. The design's `copy_metadata(.., CopyWhat)` with `COPYFILE_XATTR |
   COPYFILE_STAT` would copy all attributes or none (02/01, 02/04).
4. **The sandbox's Trash learns "no Trash" in step 03**, with the volumes it reads; step 02 fixes its kind, its
   numbering and its exclusive rename (02/02, 02/03).
5. **The sandbox's exclusive rename is a private function of `trash.rs` until plan 03** creates `deletion.rs` and the
   widened ban; MacTrash's one call gets its `#[expect(clippy::disallowed_methods)]` there too, since an expectation
   with no ban is itself a warning (02/02).
6. **The sandbox's refusals become `Failed { kind }`**: `outside-sandbox`, `in-trash`, `bad-trash`; an IO error is
   `Failed { kind }` with the `io::ErrorKind`'s kebab-case name (`not-found`, `permission-denied`, …), never a path
   (02/02).
7. **`TrashError::text(name)`** words a Trash failure for the report: `Unavailable` →
   `core.report.trash-unavailable` (`name`, `detail`), `Failed` → `core.report.failed.failed` (`name`, `kind`),
   `Refused` → `core.operation.unavailable` (02/02). The design names the keys, not the function.
8. **`MacTrash` maps `NSFeatureUnsupportedError` (3328, `NSCocoaErrorDomain`) to `Unavailable`**, the code the system
   gives for a volume without a Trash; every other error is `Failed { kind: "<domain> <code>" }`. No test can reach a
   real volume without a Trash, so the mapping is checked by hand (plan 04's `EXPECTED.md` says so) (02/02).
9. **`VolumeFacts.clones` is `file_system == "apfs"`** and `trash` is a local, writable volume (`MNT_LOCAL`, not
   `MNT_RDONLY`): advisory, read only by the sandbox's Trash (call 19 of the design). Nothing is invented: the size
   limit is `2^bits − 1` for whatever bits `pathconf` reports, and reserved Windows names (`CON`, `NUL`) are not
   refused, since the macOS drivers map them (02/03).
10. **`FakeVolumes` answers the longest matching prefix** and `Unreadable` outside every prefix; `apfs_volume(device)`
    builds the facts of an ordinary APFS folder for tests (02/03).
11. **`FakeCopier` wraps any `Copier` it is given**: `commander-testing` depends on the core alone, so it cannot name
    `DiskCopier`; a test of `commander-operations` writes `FakeCopier::new(Arc::new(DiskCopier))`. It records every
    call (`calls()`, so the executor's tests see a clone instead of a data copy) and can answer a foreign owner for one
    path (`owned_by`), which a test cannot make without root (02/04).
12. **`FakeCopier::failing_at(bytes, error)` takes the error it gives**, so one fake serves "disk full" and "permission
    denied" (02/04).
13. **A lost metadata kind is said with a list argument**: `TextArg::List(Vec<Text>)` joins the core's
    `core.metadata.*` texts in the UI's locale (`Intl.ListFormat`, conjunction), so `core.report.kept-partly` stays one
    line per item; `TextArg` has no list today (02/04).
14. **`CopyError::CloneUnsupported` is worded as `core.report.failed.failed`**: the executor falls back to the data
    copy and never reports it; the design lists no key for it (02/04).
15. **The verify reads the disk**: `open_uncached` syncs the file (`fsync`) before it sets `F_NOCACHE`, so the hash is
    not read from dirty pages; only the verify calls it, so a copy without verify is never synced (the controller's
    ruling) (02/04).
16. **"Locked" is one function**: `commander_macos::is_locked(flags)` (`UF_IMMUTABLE` or `SF_IMMUTABLE`) and the
    constant `UF_IMMUTABLE` are the crate's API, used by the deletion point, the conflicts, the sandbox's generator and
    the e2e runner; `effective_uid()` (`geteuid`) gives the executor its foreign-owner test, since `rustix` is built
    without its `process` feature (02/01).
17. **`FakeTrash::unavailable_for(items, detail)` takes the detail it answers**, so a test can follow the system's
    words into the report; it records the items it takes (`trashed()`) and moves nothing (02/02).

## Conclusions

Built in 4 steps, 5 commits (step 04 with its review's fix), on `feat/005-first-operations` (`63de698`, `e3f6fe8`,
`e2e223d`, `f04fd89`, `4a1e829`).

- **Built**: the crate `commander-macos` with its private `ffi` (`fpathconf`, `fcopyfile_acl`, `fsetattrlist_crtime`,
  `fchflags`, `acl_text`, later `file_url` and `url_path`) behind safe functions (`path_limits`, `copy_acl`,
  `set_created`, `set_flags`, `acl_text`, `acl_text_of`, `is_locked`, `UF_IMMUTABLE`, `effective_uid`) (01); the
  `Trash` port and `TrashError` in the core, `MacTrash` with Put Back, `SandboxTrash` with its exclusive rename and
  the core's `free_name`, `RefusingTrash`, `FakeTrash` (02); the `Volumes` port, `VolumeFacts`, `DestinationLimits`
  (`of`, `check_name`, `check_size`, `case_clashes`), `LimitProblem`, `LocalVolumes`, `FakeVolumes` and
  `apfs_volume`, the sandbox's Trash answering `Unavailable` on a volume without one (03); the `Copier` port,
  `CopyError`, `Metadata`, `MetadataFacts`, `Kept::of`, `TextArg::List` through the IPC, `DiskCopier` and
  `FakeCopier` (04).
- **Decided** (the rulings of the reviews, each written into the design by step 04/05): `ffi::file_url` returns an
  `Option` (a NUL in a path is `MacTrash`'s `Failed { kind: "invalid-input" }`); APFS reports `_PC_FILESIZEBITS` 56, so
  `apfs_volume` reports 56 too and `DestinationLimits::of` keeps its rule (a limit of 2^56 − 1 bytes never bites); the
  user-settable flags a copy keeps are `0x0000_ff1f`, since the kernel ignores setting `UF_COMPRESSED`, `UF_TRACKED` and
  `UF_DATAVAULT`; the modification date is set before the creation date, since the reverse lowers the birth time;
  `com.apple.provenance` is the system's, never copied nor compared (`Metadata::of_attribute` → `None`); an ACL that
  cannot be read is `Acl::Unreadable`, always reported lost and never a failure; `acl_text_of` opens the item for
  reading, so the copier never calls it on a FIFO, a socket or a device. The `MacTrash` checks a test cannot make (3328
  on a volume without a Trash, a link trashed as itself) went to `EXPECTED.md` (04/03). Case clashes without NFC/NFD
  folding are a known issue
  ([`core-case-clash-without-normalisation.md`](../../../known-issues/core-case-clash-without-normalisation.md)), its
  safety net the exclusive rename of 03/05.
- **Parked** (review minors, none a breach): `acl_text_of` fails on an item the user cannot read; the "the Trash, ASCII
  case ignored" rule written twice until 03/01 made it one function; a test of the sandbox's Trash that never reaches
  its retry; a test reading `/etc`; `MacTrash` does not refuse a relative path (callers pass admitted absolute paths);
  `MNT_RDONLY` and `MNT_LOCAL` written as local constants; `case_clashes` is O(n²); `file_system_name` is roundabout; a
  missing parent answers `unreadable-volume` before `outside-sandbox`; `disk_copier.rs` writes `0o7777` where
  `PERMISSION_BITS` exists; `clone_file` does not check that its source is a file or a link (the executor calls it only
  for those); a Resume opens its target for writing before checking its type (the user's existing file, the final review
  found, not a temporary one; still parked); one creation-date test sits in the negative block though it asserts
  success; the doc of `PathLimits::file_size_bits` said "64: no practical limit" while APFS answers 56 (step 01's
  review; the final review corrected it).
- **Left for later**: nothing deferred; one known issue added (above).
