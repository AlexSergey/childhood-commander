# A name that is not valid UTF-8 gets a lossy name and a wrong path

**Status:** fixed ([plan 005, step 01/02](../../plans/005-first-operations/01-contracts/02-exact-names.md)) · **Updated:** 2026-12-08

## Symptom

A file whose name is not valid UTF-8 (possible on FAT, exFAT and network volumes) is listed under a name with the
replacement character `U+FFFD`, and the path the engine keeps for it points to a file that does not exist or, worse,
to another real file whose name is literally that replacement string. Two entries can then share one path.

## Cause

The local source turns each name into a `String` with `to_string_lossy` (`crates/system/src/local_source.rs`,
`entry_of`), because `Entry.name` is a `String`. The engine builds each listed entry's path from that lossy name
(`crates/engine/src/panels.rs`, `listed`: `location.path.join(name)`). The path of an `EntryRef` is what the listed
check accepts and what the `Operations` port receives, so an operation would act on the wrong path.

Harmless until plan 005: the operations' stand-in of that time refused every operation.

## What was tried

Nothing in plan 002: the contract (`Entry { name: String }`) was kept, by the controller's ruling of the final review
(2026-12-04). Fixed in plan 005, step 01/02.

## Options left

None. Fixed by the first option: `Entry` carries the system's exact name (`exact`, set only when the name is not valid
UTF-8), the local source builds entries with `Entry::from_os`, and the panel joins every row's path and every ancestor
from the exact name, so two lossy names never share a path. The display name stays lossy.
