# A page or a drawing that is dear to draw stops the window while it is shown

**Status:** open · **Updated:** 2026-12-24

## Symptom

A web page or an SVG made to do harm, shown in the viewer, may take the browser seconds or longer to draw, and the
window does not answer meanwhile. Nothing is run, loaded or sent, and no file is touched. Measured with files that the
app's own checks let through, in Playwright's browsers, not in the app:

| File                                                                       | WebKit               | Chromium          |
| -------------------------------------------------------------------------- | -------------------- | ----------------- |
| 5 to 7 KB: four levels of `use` over a line of 100 points with a marker    | 3 s                  | not measured      |
| 56 KB: the same over a line of 1 000 points                                | no answer in 10 s    | not measured      |
| about 20 KB: 1 000 points, a marker of 1 000 circles, no `use`             | 1.2 to 1.7 s         | not measured      |
| 55 to 70 KB: 10 000 points, a marker of many circles, no `use`             | no answer in 10 s    | not measured      |
| a page: eight markers in each other, set by its `<style>`                  | no answer in 20 s    | not measured      |
| 443 KB, a page: 899 selectors of many parts over 20 000 elements           | no answer in 20 s    | no answer in 20 s |
| 5 KB, a page: 120 filter steps over five squares of 2 000 px               | still for 1.8 s      | 0.2 s             |
| 5 KB, a page: nine masks, ten shapes in each masked by the next            | 0.2 s                | not drawn in 19 s |
| 5 KB, a page: nine patterns, ten shapes in each filled by the next         | 0.2 s                | still for 3.2 s   |

An SVG of ten copies of ten in each other, five levels deep, is within the limit and takes about 2.7 s.

What happens to the app's own window, and whether `Escape` closes the viewer then, was not seen: `VW-04 d` and `VW-08 f`
of [`viewer.md`](../test-cases/viewer.md) look at it.

## Cause

The page's frame and a picture have no process of their own, so they and the window share one thread. What a drawing
costs depends on how a browser draws, not on how many elements there are.

**Bounded now** ([`shown-files.md`](../restrictions/shown-files.md), "A drawing is counted before a browser draws it"):

- in an SVG, a file or one in an address `data:`: what `use` copies, and markers in markers however they are set. Where
  a name that matters may come from elsewhere, the file is refused and opens as its text;
- in a page: how deep it is, how many attributes a tag has, what `use` copies, and markers in markers that an attribute,
  a `style`, inheritance or a `use` sets.

**Still not bounded:**

1. the points of a line times the shapes of its marker, copied by `use` too, in a file and in a page;
2. markers in markers that the style sheet of a page sets, a `<style>` or a `.css`;
3. selectors of many parts times the elements;
4. filters;
5. patterns and masks, dear in Chromium alone; the app's web view is WebKit, where they took 0.2 s at most;
6. several files beside a page: each `.svg` and each `.css` is counted by itself, up to the whole limit each.

## What was tried

- Counting the elements a browser makes stops what grows by copies, and does nothing for the six above.
- Counting markers by what sets them: held for a file. A page is written while it is read, so its sheet cannot be asked
  about a marker that stands before it.

## Options left

- Count the points of a line that has a marker, times what the marker holds.
- Count patterns and masks that name each other as `use` is counted, and leave out filters above a number of steps.
- Bound the selectors times the elements. An ordinary page with a large style sheet must stay whole.
- Show a page and an SVG in a web view of their own, which may be closed when it does not answer.
