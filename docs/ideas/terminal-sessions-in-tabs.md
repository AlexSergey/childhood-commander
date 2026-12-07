# Several terminal sessions, scrollback in the viewer

**Since:** 2026-12-07

## Problem

Plan [024](../plans/024-terminal/00-design.md) gives the window one terminal session under the panels. A long build in
one shell and work in another need two; a long output is easier to read and search in the viewer.

## Direction

- Terminal sessions as tabs under the panels, one tied to the active panel at a time.
- The scrollback opened in the viewer of plan [013](../plans/013-viewer/00-design.md) as a text, searchable.
- Open: how the ties to the panels choose a session.
