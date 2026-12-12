# Copying the ACL carries the quarantine mark too

**Status:** open · **Updated:** 2026-12-12

## Symptom

`DiskCopier::copy_metadata` with `Metadata::Acl` but without `Metadata::Quarantine` in `keep` still leaves the source's
`com.apple.quarantine` on the copy, with the same value. The user never sees it: the executor always asks for both, and
the mark is meant to be kept. The read-back compares what is really on the disk, so a mark that is lost is reported.

It was found through `lost_metadata_is_reported`, which failed from 2026-12-12: its fake copier only left `Quarantine`
out of `keep`, so the mark was not lost and no line was due.

## Cause

`copy_acl` (`crates/macos`) calls `fcopyfile` with `COPYFILE_ACL` only. On macOS 27.2.1 `fcopyfile` copies the quarantine
mark for any flags, `0` included; other extended attributes are copied only with `COPYFILE_XATTR`. Opening, reading,
writing and renaming do not carry the mark.

The test passed on 2026-12-11 on the same macOS version; why is not known. A process that does not inherit the
terminal's Developer Tools permission carries the mark too, so that permission alone does not explain it.

## What was tried

`FakeCopier::losing` now removes the lost kinds' attributes from the copy after the inner copier ran, so the executor's
test meets a real loss and does not depend on what the system carries.

## Options left

- Copy the ACL with `acl_get_fd_np` and `acl_set_fd_np` instead of `fcopyfile`. It needs more `unsafe` calls, and the
  handling of inherited rules must be compared with `fcopyfile`'s first.
