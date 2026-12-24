# A HEIF of several pictures may show its primary one smaller than it is

**Status:** open · **Updated:** 2026-12-22

## Symptom

A HEIF whose primary picture is not its first, and is longer than the first, is drawn no longer than the first one:
90 × 80 after a first picture of 60 × 40 is drawn as 60 × 54. It is the right picture, and the viewer says "Shown
smaller than it is" with its real size. Such files are rare: a camera's have their primary picture first.

## Cause

`CGImageSourceCreateThumbnailAtIndex` keeps the reduced picture of any frame of a HEIF within the longer side of
frame 0, whatever side is asked for (measured on macOS 27). A TIFF of several pages has no such bound.

## What was tried

Other options of the call: a larger side, no side, no transform. The answer is the same each time.
`CGImageSourceCreateImageAtIndex` gives the full picture in its true size.

## Options left

- For such a file alone, ask for the full picture and reduce and turn it ourselves: it is held whole in memory, and
  needs a drawing context of Core Graphics, one more feature of a dependency.
