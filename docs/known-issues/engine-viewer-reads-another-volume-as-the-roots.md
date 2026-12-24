# A volume mounted below the shown file's folder is read as a part of that folder's disk

**Status:** open · **Updated:** 2026-12-24

## Symptom

A document or a page may name a picture below its own folder, and that picture may lie on another volume mounted there.
While it is read, an eject of that other volume neither waits for the read nor stops it, so the system may say that the
volume is in use; the eject can be pressed again. Nothing is written, and no read goes on for long: each has a limit.

## Cause

The view channel counts its reads as readers of the zone of the folder the shown file is in. The volume of what is named
below it is not looked up.

## What was tried

Nothing. Read in the code by two reviews of plan [013](../plans/013-viewer/00-design.md).

## Options left

- Ask `zone_at` for the resolved path and count the read with that zone.
- Refuse what lies on another volume than the folder, as the walks of the operations do.
