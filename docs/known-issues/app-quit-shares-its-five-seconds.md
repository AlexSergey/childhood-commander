# A viewer that hangs may use up the time a quit has for the phones and the disks

**Status:** open · **Updated:** 2026-12-24

## Symptom

A quit has five seconds for the engine, the phones and the disks together. While a picture is decoded that takes longer,
or a file is read from a disk that does not answer, the engine may use them all. The phone is then left without a
goodbye, and the next connection to it may take a little longer. The app does quit.

## Cause

`shut_down` (`app/tauri/src/compose.rs`) gives what is left of `QUIT` to each in turn, the engine first, as a phone may
be needed to undo what a cancelled operation began. A decoder of macOS and a read of a dead disk cannot be stopped.

## What was tried

Nothing: the one limit is meant, so that no quit takes longer than five seconds.

## Options left

- Wait for the engine's operations first, and for the viewers' threads with what is left at the end.
