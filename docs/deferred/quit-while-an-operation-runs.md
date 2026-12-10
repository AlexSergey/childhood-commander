# Quit while an operation runs

**Agreed:** 2026-12-10, the review of plan [021](../plans/021-commands/00-design.md)'s step 02/05 (quit), carried by
the plan's controller · **Due at:** when the first release is prepared

## What is postponed

Quitting (F10 and its question, or `⌘Q`, the system's Quit, which asks nothing) while an operation runs neither warns
nor refuses: the quit question does not say that a copy, a move or a delete is running, and Quit ends the app. The
engine's shutdown cancels the running operation and waits a bounded time for it, so a copy stops at its next
cancellation point with its half-written item under its hidden temporary name, never under a real one.

## Why

Plan 021 brings the quit question only; what a quit should do to a running operation (say it in the question, refuse
until it ends, or offer to wait) is a decision of its own, and `⌘Q` is the App menu's predefined item, which macOS
acts on without the app being asked.

## What doing it needs

1. The decision: the quit question names the running operation (its title and progress) and its default becomes
   Cancel, or Quit waits for the operation to end.
2. For `⌘Q`: the shell catches the run loop's `ExitRequested` while an operation runs, prevents it and asks the
   engine's quit question instead (`ask_quit`), so both ways ask the same question.
3. Its tests: the engine's quit question while an operation runs, the shell's prevented exit, and the UI's e2e of F10
   during a copy.
