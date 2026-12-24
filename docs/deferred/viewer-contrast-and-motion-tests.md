# The viewer tested with more contrast and less motion

**Agreed:** 2026-12-23, the reviews of plan [013](../plans/013-viewer/00-design.md), carried by the plan's
controller · **Due at:** when the browser tests of the viewer are next changed, or before the first release

## What is postponed

Browser tests that show the viewer and the quick view with macOS's "Increase contrast" and "Reduce motion". The colours
of the theme are checked for contrast already, and the user looks at both in `VW-13 a`
([`viewer.md`](../test-cases/viewer.md)).

## Why

The styles follow the theme's own tokens, which hold both, so a defect there would be the theme's and not the viewer's.

## What doing it needs

The two media features emulated in Playwright for one text, one table and one picture, with their screenshots.
