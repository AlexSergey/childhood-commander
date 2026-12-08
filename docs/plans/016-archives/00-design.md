# 016 — Archives: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, archive, operations,
system, macos, modules, app, ui, testing, sandbox, e2e, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up the idea of archives (formerly `docs/ideas/archives.md`): working with archives is missing — looking inside
a zip without extracting it, compressing the selected files and extracting an archive in place (the user, 2026-12-06,
from the survey of the menus, now plan [021](../021-commands/00-design.md)).

## Goals

1. **An archive is a folder**: Enter on it lists its entries in the panel; viewing (plan
   [013](../013-viewer/00-design.md)), copying out and searching (plan [012](../012-search/readme.md)) work as in a
   folder; `..` at its root returns to the folder holding it, the cursor on the archive. Copy (F5) from inside an
   archive to the other panel extracts the selected entries, or the entry under the cursor when nothing is selected,
   folders with their contents, through plan [005](../005-first-operations/00-design.md)'s plan, confirmation,
   progress and report, as a copy between folders does (the user, 2026-12-08).
   Inside an archive the panel works as in any folder (the user, 2026-12-08): the selection of plan
   [009](../009-selection-and-folder-sizes/00-design.md) (Space selects and sizes, Insert, the patterns), the folder
   sizes and counts, the summary, the sorting and the filter; an action that writes goes through "Write inside".
2. **Extract…**: the entries selected inside, or whole archives — one or several selected (the user, 2026-12-06) —
   in place or to the other panel, each into a folder of its name, in one operation with one progress and one report;
   conflicts through the dialogs of plan [006](../006-dialogs/readme.md).
3. **Compress…**: one file or many (the user, 2026-12-06), with a name, a format, a level, an optional password and
   an optional volume size.
4. **Write inside**: copy into an archive, add to an existing one, delete inside it, copy from one archive to another.
5. **Volumes** (the user, 2026-12-06): a volume size when compressing to ZIP or 7Z; a multi-volume archive read from
   its first part.
6. **Passwords** (the user, 2026-12-06): set when compressing, AES where the format has it, never ZIP's weak legacy
   cipher by default; asked for when an encrypted archive is opened or extracted.
7. **Name encodings**: legacy names decoded right, chosen by the user when the guess is wrong.
8. **Test archive**: reads every entry and reports the broken ones.
9. **Formats** (the user, 2026-12-06: "from 7z to RAR", reading wanted for all): the first set ZIP, TAR, GZ, TGZ, 7Z
   read and written; RAR read only.
10. **Disk images as archives** (the user, 2026-12-08): ISO, DMG and the other images macOS can attach open with Enter
    and are browsed, sized, viewed and copied out of like an archive; read only.

## Non-goals

- Running in the background while the user browses, the queue: plan
  [020](../020-background-operations/readme.md); here an archive operation is one operation of plan
  [005](../005-first-operations/00-design.md), with progress and cancel.
- Searching inside archives: plan 012. Synchronising with an archive: idea [`sync-with-archive.md`](../../ideas/sync-with-archive.md). Saving an archive's password in
  the Keychain: plan [022](../022-connections/readme.md)'s secure storage. The context menu and the final keys: plan
  [021](../021-commands/readme.md).
- Creating RAR (it needs RAR's own proprietary tool); BZ2, XZ, ZSTD, CAB, LZH and older formats: later, one at a
  time, each with a dependency under an allowed licence. Self-extracting archives have no Mac meaning; archivers as
  third-party plugins: idea [`third-party-modules.md`](../../ideas/third-party-modules.md).

## Design

### Where the code lives

- **`crates/archive`, `commander-archive`** (new; may depend on core): the formats over streams it is handed — it never
  opens a path for writing. ZIP by `zip` (MIT; features deflate and AES only), TAR by `tar`, GZ by `flate2` (both
  MIT or Apache-2.0, the pure Rust backend), 7Z by `sevenz-rust2` (Apache-2.0). It reads an archive's index and
  entries (a `FolderSource` and a `ContentSource` of plan 013 for an archive), and packs and repacks into a writer.
- **`commander-operations`**, the only writer, drives it: it opens every file written, temporary first, and every
  delete goes through its single deletion point. New operations, as data:
  `Pack { items, archive: Location, format, level, password: Option<SecretId>, volume: Option<u64>, metadata }`,
  `Extract { from: ExtractSource, to: Location, layout: FolderPerArchive | Here }` (`ExtractSource`: whole archives
  or entries of one), `AddToArchive { items, archive, inside }`, `DeleteInArchive { archive, entries }`,
  `CopyBetweenArchives { from, entries, to, inside }`, `TestArchive { archives }` (reads only, run as an operation for
  its progress, cancel and report).
- **`commander-module-archives`** (`modules/archives`): the actions Compress…, Extract…, Test archive; it builds the
  operations as data and never writes. Opening an archive as a folder is the engine's.
- **`commander-core`**: `Location` gains `within: Vec<ArchiveStep>` (empty for a plain folder; a step is the
  archive's path and the folder inside it), so an archive is a place inside its zone, not a zone of its own;
  `SecretId`, a handle to a password the engine holds in memory for the session. The dry run's log and every report
  carry the handle, never the password ([`../../restrictions/privacy.md`](../../restrictions/privacy.md)).
- **`commander-system`** detects an archive by its magic bytes, then its extension; **`commander-macos`** gives the
  quarantine flag and extended attributes.

### A disk image as an archive

- Enter on a disk image (ISO, DMG, CDR, a sparse image; detected by `hdiutil imageinfo`) attaches it through macOS's
  own `hdiutil attach -readonly -nobrowse -noautoopen -mountrandom <temporary folder>`: macOS reads every file system
  an image may hold (ISO 9660, UDF, HFS+, APFS), no dependency is added, and the image never appears in the Finder.
  `commander-macos` runs the command behind a port, faked in tests.
- The panel shows the image as a place like an archive (`ArchiveStep` of kind image, the folder inside its mount);
  `..` at its root returns to the folder holding it, the cursor on the image. Copy out, view, Space and the sizes work
  as inside an archive.
- Read only: an action that writes is refused with a plain message. The image is detached when no panel or tab shows
  it any more and when the app quits; a detach that fails is retried and reported, never forced.
- An encrypted image asks for its password through the question with a secret field and passes it to `hdiutil` on
  standard input, never on the command line.

### An archive as a folder

- Enter on a recognised archive enters it; ⌘O opens it with its default app (Launch Services). The index is read once
  on a worker, cancellable, and kept while the archive's fingerprint holds; a changed archive is read again.
- An archive inside an archive opens read only, read into memory up to 256 MB; a bigger one is offered to extract.
- `__MACOSX/` and `._` entries are hidden in the listing and applied as extended attributes on extract.
- **Name encodings**: a ZIP name without the UTF-8 flag is decoded by a guess over all its names (`chardetng`), else
  the old DOS code page 437; the user may pick another (IBM866, Windows-1251, Shift_JIS, …) for that archive, and a
  setting gives the default. Every archive we write has UTF-8 names, flagged.

### Extracting, safely

- The plan of plan 005 first: the entries, their declared sizes, the conflicts, the free space; then the confirmation.
- Refused and reported, never written: an absolute path, a `..` that leaves the target folder, a link whose target
  leaves it, a device or a pipe, a hard link to outside the archive's entries. The setuid and setgid bits are dropped.
- Each entry is written to a temporary name and renamed into place; an entry that inflates past its declared size is
  stopped and reported broken (a bomb cannot fill the disk), the space checked as it goes.
- The archive's quarantine flag is passed to what is extracted, as the Mac does, so Gatekeeper still checks it.
- Several archives: each into its own folder of the archive's name, one operation, one report.

### Compressing and writing inside

- Formats: `Zip`, `Tar`, `TarGz`, `Gz` (one file), `SevenZ`. `Level`: `Store | Fastest | Normal | Maximum`, mapped per
  format; Normal by default. The macOS metadata (extended attributes, `.DS_Store`) is left out unless "Keep macOS
  metadata" is on. Links are packed as links, never followed.
- The dialog (plan 006's question with fields: a name, a choice, a secret, a check box) proposes the selection's
  name, ZIP, Normal, no password, no volumes.
- **Writing inside** rewrites the archive: the new one is written to a temporary file beside it, tested, then renamed
  over the old one; a failure or a cancel leaves the old archive untouched. A name inside that exists asks plan 006's
  conflict question.
- **Delete inside** is confirmed with the entries' names and says plainly that entries removed from an archive do not
  go to the Trash. **Move out** extracts, verifies, then deletes inside; **move in** adds, tests, then moves the
  sources to the Trash.

### Passwords and volumes

- AES-256 for ZIP (the common AES extension) and 7Z, with 7Z's encrypted names as an option; ZIP's legacy cipher read
  always, written only when the user picks "Compatible (weak)", which says it is weak.
- The password is asked by a question with a secret field when an encrypted archive is entered, extracted or tested;
  held in memory for the session, for that archive only; "Remember in the Keychain" appears with plan 022.
- Volumes: `.7z.001, .002, …` written by splitting the stream; ZIP volumes (`.z01 … .zip`) by our own spanning layer
  over the ZIP writer. A volume set is read from its first part, the others found beside it; a missing part is named.

### RAR

RAR is read only. The reader is chosen by this plan's sixth plan: a pure Rust reader, or libarchive (BSD-2-Clause), built from
source with its binding in `commander-macos::ffi` (the only `unsafe`). The proprietary unpacker's licence is not in
rule 7's list of [`../../rules.md`](../../rules.md), so its code is never taken; a reader that fails our RAR4 and
RAR5 fixtures leaves RAR out and says so in [`../../known-issues/`](../../known-issues/README.md).

### Testing

Negatives first: every refused path above, a wrong and a missing password, a truncated archive, a CRC error, a size
that lies, a missing volume, a cancelled extract and a cancelled repack (the old archive byte-identical), a full disk
(the fake), a nested archive over the limit. Then: round-trips of every format, level and volume size; names in
legacy encodings; metadata kept on request; listing large archives. Archives are built by the tests; only those no
writer can make (a `../` entry, a RAR) are small files in `fixtures/archives/`, each with how it was made. The case
file `fixtures/sandboxes/archives.toml` with its golden report; e2e: enter, view, extract, compress, delete inside,
keyboard only. [`../../dependencies.md`](../../dependencies.md) lists every new crate with its licence.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **The first formats**: ZIP, TAR, GZ, TGZ and 7Z read and written; RAR read only; the rest later, one at a time.
2. **RAR only by a reader under an allowed licence** (a pure Rust one or libarchive); never the proprietary
   unpacker's code; without one, RAR stays out.
3. **Dependencies, not our own format code**: `zip`, `tar`, `flate2`, `sevenz-rust2`; our own code only for the
   spanning of ZIP volumes and the splitting of 7Z volumes.
4. **A module for the actions** (`commander-module-archives`) and a crate for the formats (`commander-archive`);
   opening an archive as a folder is the engine's.
5. **An archive is a place inside its zone** (`Location::within`), not a zone of its own as the idea proposed.
6. **Writing inside** rewrites to a temporary archive, tests it and swaps it in; delete inside is permanent and says
   so.
7. **The context menu** comes with plan 021; until then the actions live in the keys and the menu bar.
8. **Passwords** live in memory for the session; the Keychain with plan 022.
9. **Copy out is extract** (the user, 2026-12-08): inside an archive, the copy to the other panel takes the
   selection or the entry under the cursor and extracts it there; it is the same operation as Extract… with the other
   panel as the target, so the safety checks of "Extracting, safely" apply to it unchanged.
10. **An archive's folder is a folder** (the user, 2026-12-08): every panel action of plans 007, 009 and 010 works
    on the entries inside; a folder's size inside an archive is summed from the index, without unpacking anything.

## Agent's calls (to check)

1. ⌥F5 Compress…, ⌥F9 Extract…, Enter enters an archive and ⌘O opens it in its app; the final keys are plan 021's.
2. Nested archives read into memory up to 256 MB.
3. The quarantine flag passed on; `__MACOSX` and `._` turned into extended attributes; the macOS metadata left out
   of new archives by default.
4. ZIP names without the flag guessed, else code page 437 (a table of our own: `encoding_rs` has none).
5. Test archive runs as an operation, for its progress and report, though it writes nothing.
6. A size inside an archive is the unpacked size the index declares, shown as declared (an archive can lie); the
   packed size is shown beside it in the summary.
7. Disk images go through `hdiutil` attached read only and hidden from the Finder, not through a reader of our own;
   writing into an image is left out.
