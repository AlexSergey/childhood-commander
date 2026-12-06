# Viewing images: browse the folder, zoom

**Since:** 2026-12-06

## Problem

When the [viewer](./viewer.md) shows a picture, the user wants to go through the other pictures of the same folder
without closing it, and to zoom in and out (the user, 2026-12-06).

## Direction

- **Browse the folder**: next and previous image (arrows, Space and Backspace, the mouse wheel when not zoomed). The
  list is the panel's own: its order and its filter, images only, and wrapping at the ends is a setting. Closing the
  viewer leaves the panel's cursor on the last picture shown.
- **Zoom**: fit to the window (default), actual size (1:1), zoom in and out by keys (`+`, `-`, ⌘ and the wheel,
  a pinch on the trackpad) around the pointer, and pan by dragging or the arrows when zoomed. Zoom is kept or reset
  when moving to the next picture (a setting).
- **Also**: rotate the view (the file stays unchanged), show the size, dimensions and position in the folder
  ("12 / 340"); the next picture is decoded in advance so browsing feels instant.
- **Formats**: what WebKit decodes (JPEG, PNG, GIF, WebP, HEIC, AVIF, SVG, TIFF…), and RAW and the rest through
  macOS's own image decoding in the core. SVG is shown as an image, never as a live page.
- Open: a slideshow; a strip of thumbnails (shared with the tiles of [view modes](./view-modes.md)); marking a
  picture for the panel's selection ([selection](./selection.md)) while browsing.
