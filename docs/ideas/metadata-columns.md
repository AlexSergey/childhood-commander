# Columns and search by a file's own metadata

**Since:** 2026-12-07

## Problem

Photos carry their date taken and camera, music its artist and album, documents their author and page count. A file
list could show and sort by them, and a search could find by them.

## Direction

- Extra columns from the file's content (photo metadata, audio tags, document properties), read by the core off the
  UI's thread, page by page, cached by the file's size and date; the columns of plan
  [018](../plans/018-properties-and-columns/00-design.md) and the search of plan
  [012](../plans/012-search/00-design.md) use them.
- Spotlight's own metadata as a fast source where it has indexed the file.
- Open: which kinds first (photos and music are likely); editing the tags (an operation through
  `commander-operations`), or showing them only.
