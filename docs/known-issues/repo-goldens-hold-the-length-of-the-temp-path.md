# Some goldens hold the length of the machine's temp path

**Status:** open · **Updated:** 2026-12-13

## Symptom

On a machine whose temporary folder has a path of another length, the sandbox cases of `android`, `file-operations`,
`hotkeys` and `selection` fail, though nothing is wrong. Tried on 2026-12-13 with `TMPDIR` set to a path 18 characters
longer: the four fail, the five other features pass. A path of another place but of the same length passes.

## Cause

The JSON goldens (`fixtures/sandboxes/golden/<feature>.json`) hold the fields of each question. The one of a destination
has its path as the value, and the place of the cursor in it, `selection` with a `start` and an `end` at the end of the
path. The runner writes the sandbox's path as `/sandbox` in the value, but leaves the two numbers, which were counted in
the real path. So `"/sandbox/home/n4/dst"` stands beside `"start": 87`. There are 23 such fields, and nothing else in
the goldens changed in that try.

By default the temporary folder of every macOS user has a path of the same length, so the tests pass on most Macs.

## What was tried

Nothing: a fix writes the goldens of four features anew, and the UI's tests play them.

## Options left

- The runner counts the two numbers again in the path as it is written, when it puts `/sandbox` in.
- Until then: run the cases, and write goldens, with the default `TMPDIR` alone.
