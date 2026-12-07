# 004/01 — Case files and the generator

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, sandbox, scripts, repo, docs

One description of a feature's cases, and the folder made from it: the marker's format in the core (the contract the
generator writes and the reach of plan 02 reads), the case file with every check it must pass, the generator that
writes a sandbox and tops it up without ever removing or overwriting, the checklist of a run by hand, the binary
behind `npm run sandbox`, and the two case files of this plan, `panels` and `demo`. Nothing of the app changes. The
design: [`../00-design.md`](../00-design.md), "The case file", "The sandbox folder", "The generator", "Implementation"
("The crates", "The marker", "The case file", "The generator", "The case files of this plan", the core's and the
sandbox's tests, "Repository"); agent's calls 4–8, 21 and 22 of the design; review focus 2 (the generator's half: a
sandbox folder that is a link, a link on a written path, a case file's link that climbs out), 4, 5 and 8 (the
generator's half) of [the global plan](../readme.md).

**Depends on:** nothing of this global plan: it builds on `main` at `37cea31`. Plan 02 reads its marker; plan 04 runs
its case files.

## Steps

| #   | Step                                                               | Status      | Consumes     |
| --- | ------------------------------------------------------------------ | ----------- | ------------ |
| 01  | [The marker and the case file](./01-marker-and-case-file.md)       | ✔️ done     | plan 008     |
| 02  | [The generator and the checklist](./02-generator-and-checklist.md) | ✔️ done     | 01/01        |
| 03  | [The binary and the two case files](./03-binary-and-case-files.md) | ✔️ done     | 01/01, 01/02 |

The steps run in order: each reads what the one before produced. No step changes an IPC type.

## Agent's calls (to check)

1. **The core exports `is_feature_name`** beside the marker: the kebab-case rule of a feature's name is checked by the
   marker (`MarkerError::BadFeature`) and by the case file (`CaseFileError::BadFeature`), so it lives once, in the
   core, and `commander-sandbox` calls it (01/01). The design's export list names only the marker's items.
2. **`CaseFile::read` checks the feature's name before it builds a path from it**, so `../x` never becomes a file
   name; every other check runs in the order of `CaseFileError` (01/01).
3. **An expectation's `folder` and `absent` must be `true`**: `folder = false` or `absent = false` says nothing and is
   `ExpectationShape` (01/01).
4. **A written path that is already there is kept whatever it is** (a file, a folder, a different link), unless it is
   a link where the generator would write through it (`ThroughLink`); a folder on the way that is a file is
   `NotAFolder` (01/02).
5. **Every entry the generator writes gets a time**: its `now − age`, or `now` without an age, folders made
   implicitly, `home/`, `home/.Trash/`, `EXPECTED.md` and the marker included, so no listing of a fresh sandbox shows
   the wall clock; a link keeps its own time (setting a link's time needs a call outside the safe standard library)
   (01/02).
6. **The binary's logic is a library function** (`cli::run`, tested), and `src/main.rs` only reads the arguments,
   the working folder and the clock and prints; `test:cov:rust` ignores `crates/sandbox/src/main.rs` beside
   `app/tauri/src/main.rs` (01/03).
7. **`all` checks every case file before it writes anything**: one broken case file and nothing is written for any
   feature, with status 1 (01/03).
8. **A differing `EXPECTED.md` is found by the binary**, which compares the kept file with `checklist`; `Generated`
   does not carry it (01/03).

## Conclusions

Built in 3 steps, 4 commits (step 02 with its review's fix), on `feat/004-sandbox`.

- **Built**: the sandbox marker in the core (`SandboxMarker`, `SANDBOX_MARKER`, `SANDBOX_MARKER_LIMIT`,
  `is_feature_name`); the crate `commander-sandbox` with the case file and every check it must pass, the generator
  that writes a sandbox and tops it up without removing or overwriting, the checklist `EXPECTED.md`, the binary behind
  `npm run sandbox -- <feature|all>`; the case files `panels` (5 cases) and `demo` (2 cases); `sandbox/` git-ignored.
- **Decided** (the rulings of the step reviews, each cost named if wrong):
  - a case-insensitive clash (`home/A` written over an existing `home/a`) is reported as kept, not an error: it is the
    top-up's "keep what exists", nothing is replaced (the cost if wrong: one error kind);
  - a link already at a path the generator would make is kept, as anything else there is; `write_file` still refuses
    to write through a link;
  - the generator does not read its marker again before each write: it is a development tool that writes a fresh
    folder with `create_new`; checking right before acting is the reach's duty (plan 02);
  - the sandbox's folder names (`home`, `.Trash`, the marker, `EXPECTED.md`, `.commander-data`) live in one place.
- **Parked** (minors of the reviews, none a breach): the case file's tests use the path `/nonexistent` instead of a
  temporary folder; `Run::relative` falls back to an absolute path; the generator's list of links is searched in
  O(n²); the tests bind their guards that give a `0o000` folder's mode back after `generate()` returns; `make`
  follows a link at `EXPECTED.md` when it compares the checklist (read only) and reports a read error as "differs";
  the untouched checklist's negative side, a failed feature stopping the later ones under `all`, and the coupling of
  one test to an error's wording have no test of their own.
- **Left for later**: nothing deferred.
