# Release workflow

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when the first release is prepared

## What is postponed

A documented release process (`docs/release.md`) and a GitHub Actions workflow that builds a release from a tagged
commit on `main`: versions, tags, a changelog, a draft release with its assets and checksums that a person checks and
publishes. The repository has CI (`.github/workflows/ci.yml`), the weekly advisories check and CodeQL; it has no
release workflow.

## Why

There is nothing to release yet; a release process designed before the first build that people use would be guessed.

## What doing it needs

1. A plan for the release: the version scheme (semantic versioning, 0.x for testers), what a release holds, where it is
   published (the repository's GitHub Releases), who publishes (a person, never CI alone).
2. A workflow triggered by a version tag: locked dependencies, no build caches, the checks of CI, the bundle built,
   SHA-256 checksums and a build provenance attestation, a draft release.
3. The [version check](./version-check.md), the [signing and notarization](./signing-and-notarization.md) and the
   [licence notices](./licence-notices.md) in place first, or in the same plan.
4. The test cases by hand ([`../test-cases/`](../test-cases/README.md)) run before each release.

How the reference project solved it, in general terms: a person-published draft built by a tag-triggered workflow, a
published release never replaced (a broken one is fixed by the next patch), a step-by-step release document.
