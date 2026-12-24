# Remote images on request

**Agreed:** 2026-12-22, by the user (design [013](../plans/013-viewer/00-design.md), decision 14) · **Due at:** plan
[028](../plans/028-servers/00-design.md)

## What is postponed

A button beside "{count} images on the web are not loaded", over a Markdown document and an HTML page, that loads those
images for the file shown. It is asked for each time and never remembered (decisions 4 and 7), and it loads images
alone, never a style sheet.

## Why

Nothing guards the network yet: the app has no crate that connects, and the web view is held by policies alone. Until
the guard of plan 028 is there, what a shown file names on the web stays unloaded
([`../restrictions/privacy.md`](../restrictions/privacy.md)).

## What doing it needs

1. The network guard of plan 028, and its decision on who loads the image: the core or the web view.
2. The addresses kept by the viewer's session: today those of a document are counted alone, and `make_safe` drops those
   of a page.
3. A policy of the answer that names exactly these addresses, for that one page and only after the press.
4. The tests of the barriers again with it (`app/ui/e2e/barriers.spec.ts`): what was not asked for still stays out.
