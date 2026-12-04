# Dependencies

The rules every dependency follows. The list of the dependencies themselves, with their versions and licences, is
[`../dependencies.md`](../dependencies.md); a change that adds, removes or updates one updates it in the same change.

The rules below are carried over from the reference project's setup (plan 001), to be confirmed by the user.

## Permissive licences in the app

- **Rule:** third-party code that ships in the app — the Rust crates and the production npm dependencies of `app/ui` —
  only under MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, Unlicense, CC0-1.0. Anything else
  (MPL-2.0, LGPL, …) is asked about before it is added; GPL, AGPL, SSPL, non-commercial and unlicensed code are not
  taken. The whole Rust tree keeps this list, its build and test crates included.
- **Why:** the app may be distributed; copyleft or unclear licences would bind it.
- **Enforced by:** `cargo deny check` (`deny.toml` `[licenses]`) for the whole Rust tree; review for the npm
  production dependencies until the licence notices check exists
  ([`../deferred/licence-notices.md`](../deferred/licence-notices.md)).

## Any open-source licence for development tools

- **Rule:** an npm package or a machine tool that only builds, lints or tests the code may be under any open-source
  licence, copyleft included (LGPL, MPL-2.0, GPL), as long as it never ships in the app and no copy of it is kept in
  the repository. Non-commercial, source-available (SSPL, BUSL) and unlicensed tools are not taken. Every one is listed
  with its licence in [`../dependencies.md`](../dependencies.md).
- **Why:** a copyleft licence binds whoever distributes the licensed code. A tool run on a developer's machine or in CI
  is used, not distributed, and its output (a lint report, a test result) is not a work derived from it.
- **Enforced by:** review; a development package is checked by hand when it is added.

## MPL-2.0 for five crates of Tauri

- **Rule:** MPL-2.0 is allowed only for `cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext` and `selectors`,
  which Tauri 2 needs. Their source files are never modified; once licence notices ship with the app, every build
  names them. Any other MPL-2.0 crate is asked about first.
- **Why:** MPL-2.0 is a file-level copyleft: unmodified, these crates bind only their own files, not our code; the
  obligation is to name them and where their source is. There is no Tauri without them.
- **Enforced by:** `deny.toml` `[licenses] exceptions`, by crate name.

## Exact versions, locked builds

- **Rule:** exact versions in `package.json` (`save-exact=true`), `package-lock.json` and `Cargo.lock` committed;
  hooks and CI run cargo with `--locked` and npm with `npm ci`. The Rust toolchain is pinned in `rust-toolchain.toml`,
  Node in `.nvmrc`.
- **Why:** a minor update can break a build with no code change.
- **Enforced by:** `.npmrc`, the hooks' and CI's commands (plan 001).

## Locked sources

- **Rule:** every package of `package-lock.json` is resolved from `https://registry.npmjs.org/` with a `sha512`
  integrity, or is a workspace of the root; every crate of `Cargo.lock` comes from crates.io with a checksum, or is a
  workspace crate. The lock files' diffs are shown in review (`.gitattributes` marks them generated, which collapses
  them on GitHub but does not hide them).
- **Why:** `npm ci` installs from the `resolved` address it is given and trusts the `integrity` next to it, so an
  edited lock file could ship any code in the app's page; a reviewer must see the change.
- **Enforced by:** `scripts/check-locks.ts` (`npm run check:locks`, in the pre-push hook and CI); cargo-deny
  `[sources]` (unknown registries and git sources denied) for `Cargo.lock` as well.

## Few dependencies

- **Rule:** a new dependency is added only when it saves real work; a crate with a large tree for a small task is
  avoided. Unused dependencies are removed.
- **Why:** build time, binary size, supply-chain risk.
- **Enforced by:** cargo-machete and knip in the pre-push hook; cargo-deny `[bans]` (plan 001).
