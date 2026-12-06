# Archives: open as folders, compress, extract

**Since:** 2026-12-06

## Problem

Working with archives is missing: looking inside a zip without extracting it, compressing the selected files and
extracting an archive in place (the user, 2026-12-06, from the survey of the menus: [the menu bar](./app-menu.md)).

## Direction

- **An archive opens as a folder** (Enter on it): a zone of its own (plan
  [002](../plans/002-base-architecture/00-design.md), zones), where viewing, copying out and searching
  ([search](./search.md)) work as in a folder; writing into it later.
- **Compress…**: the selected entries into zip first (then tar, tar.gz, 7z), with a name, a level and an optional
  password (from the [secure storage](./secure-storage.md) if the user saves it).
- **Extract…**: to the other panel or in place, into a folder of the archive's name; conflicts through the dialogs of
  plan [006](../plans/006-dialogs/readme.md); a path in the archive that leaves the target folder (`../`, absolute,
  a symlink out) is refused.
- **Test archive**: reads every entry and reports the broken ones.
- **Many at once** (the user, 2026-12-06): one archive or several selected, Extract… from the context menu (right
  click) or the menu bar; each goes to its own folder, in one operation with one progress and one report.
- **Compress the selection** (the user, 2026-12-06): one file or many, from the context menu too.
- **Volumes** (the user, 2026-12-06): a volume size when compressing, where the format supports it (zip, 7z), and
  reading a multi-volume archive from its first part.
- **Formats** (the user, 2026-12-06): from 7z to RAR. Reading is wanted for all of them; creating RAR needs RAR's
  own proprietary tool, so most likely RAR is read-only, and the free unpacker's licence must be checked against
  rule 7 of [`../rules.md`](../rules.md).
- **A password** (the user, 2026-12-06): set when compressing (AES where the format has it, never zip's weak legacy
  cipher by default), and asked for when an encrypted archive is opened or extracted.
- Open: a context menu does not exist yet, it needs its own design; which formats by our own code and which by a dependency, and its licence
  ([`../dependencies.md`](../dependencies.md)); whether it is a module.
