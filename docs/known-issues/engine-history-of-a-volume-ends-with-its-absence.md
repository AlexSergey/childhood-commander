# A volume's folders leave the history when it is away

**Status:** open · **Updated:** 2026-12-21

## Symptom

The history and the recent folders hold folders of a stick. After one start without the stick they are gone from
`session.json`, also when the stick is back at the next start. When the stick is ejected and put in again while the app
runs, its old entries stay "its disk is not connected" in the lists though it is connected, Back forgets them, and the
next save of the session drops them.

The favourites are not touched: they are kept by the volume's UUID and wait for it.

## Cause

In memory a folder of the history names its zone by the session's `ZoneId`, and a volume that comes back gets a new one.
What is kept is made from the zones of the moment (`kept_of`, `crates/engine/src/navigation/kept.rs`): a start restores
only the folders it finds (`restore_history`), and a save leaves out those whose zone is not listed.

## What was tried

Chosen when plan 010 was split into steps; read in the code again by its final review, which asked for it to be written
down.

## Options left

- The way round today: a favourite for a folder of the stick that is used often.
- Keep the kept form (`KeptFolder`) of each entry beside its location, and find it anew when a zone comes.
