# The quick view rests under the open viewer

**Agreed:** 2026-12-23, the final review of plan [013](../plans/013-viewer/00-design.md), carried by the plan's
controller · **Due at:** when the quick view or the walk through the pictures is next changed

## What is postponed

While the full viewer is open over the quick view, each step to the next picture moves the panel's cursor, so the quick
view under it reads and decodes the same picture again, where nobody sees it.

## Why

It costs time and memory, and nothing is shown wrong: the two decodes at once are bounded. A quick view that rests must
also wake on the right file, whichever way the viewer ends.

## What doing it needs

The quick view's worker takes no file while a full viewer is open, and the last file wanted once it closes; tests of
each way the viewer ends, of an eject and of a file changed meanwhile.
