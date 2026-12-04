# Version check across manifests

**Agreed:** 2026-12-04, by the user (the product-specific parts of the reference project's setup are deferred until
needed) · **Due at:** when the first release is prepared

## What is postponed

A check (`npm run check:version`) that the version is the same in every manifest — the workspace `Cargo.toml`, the root
and `app/ui` `package.json`, `app/tauri/tauri.conf.json` and the lock files — and a command that writes a new version
into all of them at once.

## Why

Before the first release the version does not change, so it cannot drift.

## What doing it needs

1. A script with a `check` mode and a `write <X.Y.Z>` mode, and its tests.
2. `check:version` in the pre-push hook and CI; the write mode used by the [release workflow](./release-workflow.md)'s
   steps.

How the reference project solved it, in general terms: one script that reads every manifest, fails on any difference,
and rewrites them together for a new version.
