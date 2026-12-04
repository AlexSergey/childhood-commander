# Website and Homebrew tap

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when needed

## What is postponed

A website for the project (static pages built from the docs and the latest release, uploaded by a workflow of its own)
and a Homebrew tap with a cask that installs the released disk image, checked against its checksum and updated by a
workflow after each release.

## Why

Both need a release to point at. Until then the repository is the project's only page.

## What doing it needs

1. The [release workflow](./release-workflow.md) and the [signed disk image](./signing-and-notarization.md) first.
2. For the website: a decision on its address and hosting, static pages with no third-party script unless the user
   decides otherwise, the hosting's access only in the repository's secrets, and no other product named on it
   ([`../restrictions/repository.md`](../restrictions/repository.md), "Clean room").
3. For Homebrew: a tap repository, a cask generated from the release's asset and checksum, a workflow that updates it.
4. The privacy rules unchanged: the app itself makes no network request
   ([`../restrictions/privacy.md`](../restrictions/privacy.md)).

How the reference project solved it, in general terms: a static site built by a script and uploaded by its own
workflow, and a cask in the project's own tap updated from each release's disk image.
