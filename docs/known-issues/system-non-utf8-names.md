# A name that is not valid UTF-8 gets a lossy name and a wrong path

**Status:** open · **Updated:** 2026-12-04

## Symptom

A file whose name is not valid UTF-8 (possible on FAT, exFAT and network volumes) is listed under a name with the
replacement character `U+FFFD`, and the path the engine keeps for it points to a file that does not exist or, worse,
to another real file whose name is literally that replacement string. Two entries can then share one path.

## Cause

The local source turns each name into a `String` with `to_string_lossy` (`crates/system/src/local_source.rs`,
`entry_of`), because `Entry.name` is a `String`. The engine builds each listed entry's path from that lossy name
(`crates/engine/src/panels.rs`, `listed`: `location.path.join(name)`). The path of an `EntryRef` is what the listed
check accepts and what the `Operations` port receives, so an operation would act on the wrong path.

Harmless today: the operations stand-in (`NoOperations`, [`../hacks/`](../hacks/README.md)) refuses every operation.

## What was tried

Nothing yet: the contract (`Entry { name: String }`) was kept for plan 002, by the controller's ruling of the final
review (2026-12-04).

## Options left

Must be fixed before plan 005 wires real operations:

- carry the exact OS name through `Entry` and the panel's row (`OsString` or the full `PathBuf`), with the display
  name the only lossy part; or
- mark such entries when they are listed and have the listed check refuse any operation on them.
