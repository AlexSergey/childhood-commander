# The sandbox's program guard and the program's start leave a window

**Status:** parked · **Updated:** 2026-12-10

## Symptom

In a development build's sandbox, a user command's program, its folder or a path argument could be replaced by a link
(or the link's target changed) between the moment `GuardedPrograms` admits it and the moment `SystemPrograms` starts
the program, which then follows that link out of the sandbox's `home`.

## Cause

The guard (`crates/operations/src/guarded_programs.rs`: the reach's `admit` and `stays_home`, not a link itself and
resolved strictly inside `home`) checks paths, and `std::process::Command` then opens them again by path: `exec` of
the program, `chdir` to the folder, and the program itself opening its arguments. `std::process` cannot start a
program from an opened descriptor, so the check and the use cannot be one step.

## What was tried

- Plan 021's review of step 04/02: the guard refuses a program, a folder or a path argument that is a link or resolves
  outside `home`, which closes every escape that exists when the guard runs; the race window is what is left.
- Closing the window needs `fexecve`, or `posix_spawn` with the program opened by descriptor and the folder by
  `fchdir`: `unsafe` FFI, which only `commander-macos`'s `ffi` may hold, for a guard that exists only in a debug
  build. Not done.

## Options left

- Leave it parked: the guard runs only in a development build (a sandbox or a dry run; a release build runs the
  user's own program as it is), the only party that can race it is the developer's own process, and a program inside
  `home` can already write anywhere it likes. The guard limits what the app hands to a program, not what the program
  does.
- Start the program through `commander-macos`'s `ffi` from opened descriptors (`fexecve`, `fchdir`), if the sandbox
  ever has to contain programs that are not the developer's own.
