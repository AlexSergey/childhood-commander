# Untrusted files decoded in a separate process

**Since:** 2026-12-10

## Problem

The viewer (plan [013](../plans/013-viewer/00-design.md)) and the thumbnails (plan
[025](../plans/025-appearance/00-design.md)) read files the user did not make: downloads, archives, files from a
phone. A damaged or crafted image, PDF or font can crash a decoder or worse; inside the app's own process it takes
the whole window down, with any operation running. An exception of Objective-C inside `ImageIO` does it too: nothing in
the app catches one.

## Direction

- Decoding of untrusted formats (images, documents, media metadata, archives' listings where a parser is ours) runs in
  a helper process with no rights but reading the one file it is given and returning the result: an XPC service or a
  child process under the macOS sandbox.
- A helper that crashes or runs past a time limit is reported as "could not be shown" for that file; the app and its
  operations go on.
- Thumbnails from macOS's own thumbnail service already run outside the app; this covers what we decode ourselves.
- Open: XPC service or plain child process; one helper reused or one per file; the cost on start; how it is tested
  (a fixture of a deliberately broken file that must not take the app down).
