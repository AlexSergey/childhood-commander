# UI component gallery and visual stories

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when needed

## What is postponed

A gallery of the UI's components, each in its states (a story per state), served in development and tested by the
UI's end-to-end runner: screenshots compared with approved ones, and an accessibility check of every story.

## Why

The UI has no components yet. A gallery pays off once there are several components and states to keep from drifting.

## What doing it needs

1. A page of the UI's development build that lists the stories, never part of the release bundle.
2. A story format kept next to each component.
3. Visual comparison and accessibility checks of every story in the UI's end-to-end tests, with the approved images
   committed under the size limit.

How the reference project solved it, in general terms: a development-only gallery page, stories next to the
components, and the end-to-end runner checking each story's look and accessibility.
