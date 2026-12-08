# 016 — Archives

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, archive, operations,
system, macos, modules, app, ui, testing, sandbox, e2e, docs

## Goal

An archive opens as a folder: its entries are listed, viewed, copied out, searched, and later written to. Compress,
extract (some entries or all, one archive or many), test, add to an existing archive, delete inside it and copy
between archives, with a level, volumes and a password. ZIP, TAR, GZ/TGZ and 7Z are read and written; RAR is read
only, when a reader under an allowed licence passes our tests; disk images (ISO, DMG) open like an archive, read only. The design: [`00-design.md`](./00-design.md).

## Plans

1. **Reading**: the crate `commander-archive`, ZIP, TAR, GZ/TGZ and 7Z listed and read; an archive as a folder in the
   panel; its files in the viewer; name encodings.
2. **Extracting**: some entries or all, one archive or many, in place or to the other panel; the safety checks; test.
3. **Compressing**: the formats, the level, the macOS metadata, the module's actions and the dialog.
4. **Writing inside**: copy in, add to an existing archive, delete inside, copy between archives, move in and out.
5. **Passwords and volumes**: AES in ZIP and 7Z, the question for a password, volumes written and read.
6. **RAR, read only**: a reader under an allowed licence checked against our fixtures, or RAR stays out.
7. **Disk images**: ISO, DMG and the other images macOS attaches, entered like an archive, read only.

## Acceptance

- Every case passes in the sandbox, negatives first: an entry that leaves the target folder, a wrong password, a
  truncated archive, a size that lies, a cancelled extract; none leaves a file under a real name half written.
- An archive changed inside is replaced atomically, only after the new one tests clean; an entry deleted inside an
  archive is confirmed by name, as permanent.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
