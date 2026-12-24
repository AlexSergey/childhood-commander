# Dependencies

Every dependency of the repository, its version and its licence: what the app ships, what only builds and checks it,
and the tools a machine needs. The rules they must follow are in
[`restrictions/dependencies.md`](./restrictions/dependencies.md); this page is the inventory.

A change that adds, removes or updates a dependency updates this page in the same change. Versions are exact
(`Cargo.toml`, `package.json`); the lock files hold the full trees. Checked against `Cargo.lock`, `package-lock.json`,
`node_modules` and `cargo metadata --locked` on 2026-12-04 (plan [002](./plans/002-base-architecture/readme.md)); the
Rust crates again on 2026-12-15 (plan [022](./plans/022-volumes/00-design.md)).

## Shipped with the app

### Rust crates

Direct dependencies of the workspace. All are taken from `[workspace.dependencies]` except the Tauri crates, which only
`commander-app` uses. "Used by" names our crates without the `commander-` prefix.

| Crate              | Version | Licence                                             | Used by                                                                                                   |
| ------------------ | ------- | --------------------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| `blake3`           | 1.8.9   | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception | operations (the verify's hash); mtp (the phones' keys); `default-features = false`, feature `std`                           |
| `block2`           | 0.6.2   | MIT                                                 | macos (the block that stops the run loop of the disks, the block that hears an unmount's answer); no features |
| `chardetng`        | 1.0.0   | Apache-2.0 OR MIT                                   | content (the encoding of a text without a byte order mark that is not UTF-8)                              |
| `csv`              | 1.4.0   | Unlicense/MIT                                       | content (a CSV or TSV file as a table)                                                                    |
| `encoding_rs`      | 0.8.44  | (Apache-2.0 OR MIT) AND BSD-3-Clause                | content (decoding a text)                                                                                 |
| `futures-core`     | 0.3.34  | MIT OR Apache-2.0                                   | mtp (the stream of `nusb`'s hot plug); `default-features = false`                                         |
| `html5ever`        | 0.40.1  | MIT OR Apache-2.0                                   | html (reads an HTML text, and measures its tree)                                                          |
| `icu_normalizer`   | 2.4.0   | Unicode-3.0                                         | core (the composed form of a name, for the texts that find one: `search_key`); `default-features = false`, feature `compiled_data` |
| `idna`             | 1.1.0   | MIT OR Apache-2.0                                   | core (the ASCII form of the host of a web address, `ascii_hosts`); `default-features = false`, features `alloc`, `compiled_data` |
| `libc`             | 0.2.191 | MIT OR Apache-2.0                                   | macos (the C functions `rustix` lacks, in its `ffi`; `mktime` and `localtime_r` for a local time; `getpwuid_r` and `getgrgid_r` for the names of an owner)                                                      |
| `memchr`           | 2.8.3   | Unlicense OR MIT                                    | content (the line ends)                                                                                   |
| `nusb`             | 0.2.9   | Apache-2.0 OR MIT                                   | mtp (the phones over USB, their hot plug too); no features                                                |
| `objc2`            | 0.6.5   | MIT                                                 | macos (the Trash, the defaults: `Retained`, the autorelease pool)                                            |
| `objc2-app-kit`    | 0.3.2   | Zlib OR Apache-2.0 OR MIT                           | macos (the clipboard, written by the user's own Copy; the browser, opened by the user's own Open; the window the Quick Look panel is opened over); `default-features = false`, features `std`, `NSApplication`, `NSPanel`, `NSPasteboard`, `NSResponder`, `NSWindow`, `NSWorkspace` |
| `objc2-core-foundation` | 0.3.2 | Zlib OR Apache-2.0 OR MIT                        | macos (the run loop and the values of a disk's description, the run loop's slices of a mount, what `ImageIO` takes and gives); features `std`, `CFArray`, `CFData` (the bytes of a picture), `CFDate` (`CFRunLoop::run_in_mode`), `CFDictionary`, `CFNumber`, `CFRunLoop`, `CFString`, `CFURL`, `CFUUID` (a volume's UUID), `block2` |
| `objc2-core-graphics` | 0.3.2 | Zlib OR Apache-2.0 OR MIT                          | macos (the image between `ImageIO`'s source and its PNG); features `std`, `CGImage`                          |
| `objc2-disk-arbitration` | 0.3.2 | Zlib OR Apache-2.0 OR MIT                       | macos (what the system says of the disks, that they come and go, and their mount); features `DADisk`, `DADissenter` (why a mount did not happen), `DASession`, `libc` (a dissenter's status) |
| `objc2-foundation` | 0.3.2   | MIT                                                 | macos (`NSFileManager`'s Trash and its unmount and eject of a volume, `NSURL` (the startup disk's name and the available space of a volume), `NSUserDefaults` for the function-key preference, `NSString`'s composed form of a name); features `std`, `block2` (the unmount's answer), `FoundationErrors` (its busy error), `NSDictionary` (the process that refused it), `NSError`, `NSFileManager`, `NSString`, `NSURL`, `NSUserDefaults`, `NSValue` (the number of the available space and of that process) |
| `objc2-image-io`   | 0.3.2   | Zlib OR Apache-2.0 OR MIT                           | macos (the pictures macOS decodes); features `std`, `CGImageDestination`, `CGImageProperties`, `CGImageSource`, `objc2-core-graphics` |
| `objc2-quick-look-thumbnailing` | 0.3.2 | Zlib OR Apache-2.0 OR MIT                 | macos (the system's thumbnail of a file, in the viewer's info); `default-features = false`, features `std`, `QLThumbnailGenerationRequest`, `QLThumbnailGenerator`, `QLThumbnailRepresentation`, `block2`, `objc2-core-foundation`, `objc2-core-graphics` |
| `objc2-quick-look-ui` | 0.3.2   | Zlib OR Apache-2.0 OR MIT                           | macos (the Quick Look panel of macOS, opened by the user's own Space or button on the file shown); `default-features = false`, features `std`, `QLPreviewItem`, `QLPreviewPanel`, `objc2-app-kit` |
| `pulldown-cmark`   | 0.13.6  | MIT                                                 | markdown (a Markdown text as events); `default-features = false`                                          |
| `quick-xml`        | 0.42.0  | MIT                                                 | content (an XML file as a tree), html (what an SVG copies)                                                 |
| `regex`            | 1.13.2  | MIT OR Apache-2.0                                   | content (what is searched for in a text)                                                                   |
| `regex-syntax`     | 0.8.12  | MIT OR Apache-2.0                                   | content (the parsed form of an expression: what it costs to search with, and its longest match)           |
| `rustix`           | 1.1.6   | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | system (`statfs`, for the free space), operations (the exclusive rename, the copier); testing (extended attributes); feature `fs` |
| `serde`            | 1.0.229 | MIT OR Apache-2.0                                   | core, store, sandbox, operations, control; content, e2e, app (tests)                                      |
| `serde_json`       | 1.0.157 | MIT OR Apache-2.0                                   | core, store, operations, control, testing; content, engine, markdown, e2e, app (tests)                    |
| `tauri`            | 2.12.5  | Apache-2.0 OR MIT                                   | app                                                                                                       |
| `tempfile`         | 3.27.0  | MIT OR Apache-2.0                                   | store; testing                                                                                            |
| `thiserror`        | 2.0.21  | MIT OR Apache-2.0                                   | core, content, html, engine, store, testing, sandbox, operations, mtp, control, app                                |
| `ts-rs`            | 12.0.1  | MIT                                                 | core; app (its bindings test); feature `no-serde-warnings`                                                |

The full tree is `Cargo.lock`: 491 packages for every platform, our own crates included. Every licence in it is on the
allowlist of `deny.toml`, or is a choice (`A OR B`) that includes an allowed one, except the MPL-2.0 crates that Tauri
needs: `cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext` and `selectors`, each an exception in `deny.toml`.
`cargo deny check` checks the whole tree, for the two macOS targets, on every push.

Plan 022 added `objc2-disk-arbitration` and made `objc2-core-foundation` and `block2`, in the tree already, direct
dependencies of `commander-macos`. It removed the crate of the folder watch, and with it the six crates that it alone
brought: its crate of types, `inotify`, `inotify-sys`, `kqueue`, `kqueue-sys` and `objc2-core-services`.

Plan 013 added `objc2-image-io` and made `objc2-core-graphics`, in the tree already (Tauri brings it), a direct
dependency of `commander-macos`. For the texts of the viewer it added `encoding_rs`, which brings `multiversion_no_op`
1.0.0 (Apache-2.0 OR MIT) and `simdutf8` 0.1.5 (MIT OR Apache-2.0), and `chardetng`, which brings nothing more, and made
`memchr`, `regex` and `regex-syntax`, in the tree already, direct dependencies of `commander-content`. `regex-syntax` is
the parser of `regex` itself: how large an expression is must be read as its engine reads it, and a reader of our own
was deceived. Its version is the one `regex` is locked with, and the two are updated together. For the table it added
`csv`, which brings `csv-core` 0.1.13 (Unlicense/MIT) and `ryu` 1.0.23 (Apache-2.0 OR BSL-1.0). For the XML tree it
made `quick-xml`, in the tree already (`plist` brings it), a direct dependency of `commander-content`, without a
feature; the version is the locked one, so there is no second copy. `commander-html` reads an SVG by it, to count what
its `use` elements copy. For Markdown it added `pulldown-cmark` to
`commander-markdown`, without its default features (a writer of HTML and a program); it uses `bitflags` 2.13.2 (MIT OR
Apache-2.0) and `memchr`, in the tree already, and brings `unicase` 2.10.0 (MIT OR Apache-2.0).
For HTML it made `html5ever` 0.40.1, in the lock file already for another platform, a direct dependency of
`commander-html`, which uses its tokenizer and its tree builder. So it is now compiled for macOS, with `markup5ever`
0.40.0, `tendril` 0.5.1, `web_atoms` 0.3.0 and `string_cache` 0.11.0 (each MIT OR Apache-2.0) and `phf` 0.14.0,
`precomputed-hash` 0.1.1 and `new_debug_unreachable` 1.0.6 (each MIT). The 0.39.0 beside it belongs to Tauri's macros
and does not ship. For the system's thumbnail of a file it added `objc2-quick-look-thumbnailing`, and for the system's
panel `objc2-quick-look-ui`; neither brings anything more.

Plan 010 made `icu_normalizer`, in the tree already (Tauri's `url` brings it), a direct dependency of `commander-core`.
Plan 013 did the same with `idna`, which Tauri's `url` brings too: the question before the browser says a host that is
not written in ASCII in ASCII.

The bundle holds a second program: `commander-control-bridge`, a binary of `commander-control` that an agent starts
(`crates/control/src/bin/bridge.rs`). It uses the standard library alone, adds no dependency, and is built by
`scripts/build-bridge.ts` (run by `npm run build`) and shipped in `Contents/MacOS` beside the app's binary.

`nusb` brings two crates nothing else here uses: `io-kit-sys` 0.5.0 (MIT OR Apache-2.0) and `mach2` 0.5.0 (BSD-2-Clause
OR MIT OR Apache-2.0), the macOS calls it makes. Only `commander-mtp` may depend on `nusb` (`deny.toml`).

### npm packages

The production dependencies of `app/ui`, bundled into the UI.

| Package                     | Version | Licence           |
| --------------------------- | ------- | ----------------- |
| `@codemirror/language`      | 6.13.1  | MIT               |
| `@codemirror/language-data` | 6.5.2   | MIT               |
| `@lezer/highlight`          | 1.2.5   | MIT               |
| `@tauri-apps/api`           | 2.12.4  | Apache-2.0 OR MIT |
| `react`                     | 19.3.1  | MIT               |
| `react-dom`                 | 19.3.1  | MIT               |

`react` and `react-dom` bring `scheduler` 0.28.0 (MIT) alone. The three packages that highlight a source text in the
viewer (plan 013) bring 47 more, each MIT:

`@codemirror/autocomplete` 6.20.4, `@codemirror/lang-angular` 0.1.4, `@codemirror/lang-cpp` 6.0.3,
`@codemirror/lang-css` 6.3.1, `@codemirror/lang-go` 6.0.1, `@codemirror/lang-html` 6.4.12, `@codemirror/lang-java`
6.0.3, `@codemirror/lang-javascript` 6.2.5, `@codemirror/lang-jinja` 6.0.1, `@codemirror/lang-json` 6.0.2,
`@codemirror/lang-less` 6.0.2, `@codemirror/lang-liquid` 6.3.4, `@codemirror/lang-markdown` 6.5.3,
`@codemirror/lang-php` 6.0.2, `@codemirror/lang-python` 6.2.1, `@codemirror/lang-rust` 6.0.2,
`@codemirror/lang-sass` 6.0.2, `@codemirror/lang-sql` 6.10.0, `@codemirror/lang-vue` 0.1.3, `@codemirror/lang-wast`
6.0.2, `@codemirror/lang-xml` 6.1.0, `@codemirror/lang-yaml` 6.1.4, `@codemirror/legacy-modes` 6.5.5,
`@codemirror/lint` 6.9.8, `@codemirror/state` 6.7.6, `@codemirror/streamparser` 6.0.0, `@codemirror/view` 6.44.4,
`@lezer/common` 1.5.7, `@lezer/cpp` 1.1.6, `@lezer/css` 1.3.9, `@lezer/go` 1.0.3, `@lezer/html` 1.3.14,
`@lezer/java` 1.2.4, `@lezer/javascript` 1.5.8, `@lezer/json` 1.0.3, `@lezer/lr` 1.4.14, `@lezer/markdown` 1.8.3,
`@lezer/php` 1.0.6, `@lezer/python` 1.1.22, `@lezer/rust` 1.0.3, `@lezer/sass` 1.1.0, `@lezer/xml` 1.0.7,
`@lezer/yaml` 1.1.0, `@marijn/find-cluster-break` 1.0.4, `crelt` 1.0.7, `style-mod` 4.1.5, `w3c-keyname` 2.2.8.

They run in a Web Worker of their own, started when a text of a language is shown, which loads the parser of that
language alone, a chunk of its own.

Not set up yet: the licence notices shipped with the app and their check ([`deferred/`](./deferred/)).

## Build and checks only

Never shipped: they build, test and check the code. `commander-e2e` and `commander-testing` are our own test crates,
dev dependencies only; `commander-sandbox` is our own development-only crate.

### Rust crates

| Crate         | Version | Licence           | Used by                                      |
| ------------- | ------- | ----------------- | -------------------------------------------- |
| `proptest`    | 1.12.0  | MIT OR Apache-2.0 | the tests of `core`, `mtp`, `content` and `engine` |
| `tauri-build` | 2.7.4   | Apache-2.0 OR MIT | the build script of `commander-app`          |
| `toml`        | 1.2.3   | MIT OR Apache-2.0 | `sandbox` (development only: the case files); the tests of `macos` |

### npm packages: the UI (`app/ui`)

| Package                     | Version | Licence    |
| --------------------------- | ------- | ---------- |
| `@playwright/test`          | 1.65.1  | Apache-2.0 |
| `@testing-library/dom`      | 10.4.2  | MIT        |
| `@testing-library/jest-dom` | 7.0.1   | MIT        |
| `@testing-library/react`    | 16.3.3  | MIT        |
| `@types/react`              | 19.3.0  | MIT        |
| `@types/react-dom`          | 19.3.0  | MIT        |
| `@vitejs/plugin-react`      | 6.3.0   | MIT        |
| `@vitest/coverage-v8`       | 5.1.0   | MIT        |
| `happy-dom`                 | 21.0.4  | MIT        |
| `typescript`                | 6.0.3   | Apache-2.0 |
| `vite`                      | 8.3.8   | MIT        |
| `vitest`                    | 5.1.0   | MIT        |

### npm packages: the repository (root)

| Package                           | Version | Licence           |
| --------------------------------- | ------- | ----------------- |
| `@commitlint/cli`                 | 21.2.4  | MIT               |
| `@commitlint/config-conventional` | 21.2.4  | MIT               |
| `@eslint-react/eslint-plugin`     | 5.30.2  | MIT               |
| `@eslint/js`                      | 10.0.1  | MIT               |
| `@eslint/json`                    | 2.1.1   | Apache-2.0        |
| `@tauri-apps/cli`                 | 2.12.4  | Apache-2.0 OR MIT |
| `@types/node`                     | 26.6.6  | MIT               |
| `@vitest/eslint-plugin`           | 1.6.28  | MIT               |
| `eslint`                          | 10.15.0 | MIT               |
| `eslint-config-flat-gitignore`    | 2.4.0   | MIT               |
| `eslint-config-prettier`          | 10.1.8  | MIT               |
| `eslint-plugin-check-file`        | 3.3.2   | Apache-2.0        |
| `eslint-plugin-import-lite`       | 0.6.0   | MIT               |
| `eslint-plugin-jsx-a11y-x`        | 0.2.0   | MIT               |
| `eslint-plugin-no-only-tests`     | 3.4.0   | MIT               |
| `eslint-plugin-package-json`      | 1.14.0  | MIT               |
| `eslint-plugin-perfectionist`     | 5.13.0  | MIT               |
| `eslint-plugin-playwright`        | 2.12.2  | MIT               |
| `eslint-plugin-prettier`          | 5.5.7   | MIT               |
| `eslint-plugin-regexp`            | 3.3.3   | MIT               |
| `eslint-plugin-sonarjs`           | 4.2.2   | LGPL-3.0-only     |
| `eslint-plugin-testing-library`   | 7.16.2  | MIT               |
| `eslint-plugin-unicorn`           | 79.0.0  | MIT               |
| `globals`                         | 17.14.0 | MIT               |
| `husky`                           | 9.1.7   | MIT               |
| `knip`                            | 6.45.1  | ISC               |
| `lint-staged`                     | 17.6.0  | MIT               |
| `prettier`                        | 3.10.1  | MIT               |
| `typescript`                      | 6.0.3   | Apache-2.0        |
| `typescript-eslint`               | 8.72.2  | MIT               |

The root `package.json` has an `overrides` entry that gives `@typescript-eslint/typescript-estree`,
`eslint-plugin-jsx-a11y-x` and `eslint-plugin-sonarjs` `minimatch` `^11.0.8`, the major `eslint` uses, because their own
range holds an advisory. Remove it when those plugins raise their `minimatch` range (checked with each dependency
update).

The repository's own scripts (`scripts/*.ts`, run by Node 24 with no package of their own beyond the above) include
`scripts/build-bridge.ts`, which builds the bridge with `cargo` and copies it to `app/tauri/binaries/` under the host's
triple, as Tauri's `externalBin` expects; it calls `rustc` and `cargo`, tools of the machine.

### Licences outside the allowlist, in development packages

`package-lock.json` holds 519 packages (the optional builds for other platforms included), mostly MIT, Apache-2.0, ISC
and BSD. These are not on the allowlist; none of them ships in the app, so they are allowed as development tools:

| Package                                                     | Licence       | Pulled in by                                |
| ----------------------------------------------------------- | ------------- | ------------------------------------------- |
| `eslint-plugin-sonarjs`                                     | LGPL-3.0-only | direct                                      |
| `@sonarsource/analyzer-commons-configurations`              | LGPL-3.0-only | `eslint-plugin-sonarjs`                     |
| `axe-core`                                                  | MPL-2.0       | `eslint-plugin-jsx-a11y-x`                  |
| `lightningcss` and its platform builds                      | MPL-2.0       | `vite` (CSS transforms at build)            |
| `minimatch`, `@isaacs/nonrecursive-glob-match`, `lru-cache` | BlueOak-1.0.0 | the lint tooling                            |
| `argparse`                                                  | Python-2.0    | `@commitlint/cli` (through `js-yaml`)       |
| `caniuse-lite`                                              | CC-BY-4.0     | the lint and build tooling (browser data)   |
| `spdx-exceptions`                                           | CC-BY-3.0     | `eslint-plugin-package-json` (licence data) |

## Tools on the machine

Installed once per machine ([`quality.md`](./quality.md), "Setting up a machine"); not part of any lock file. CI
installs the cargo tools, typos and actionlint at the same versions.

| Tool             | Version | Licence           | What for                                                    |
| ---------------- | ------- | ----------------- | ----------------------------------------------------------- |
| Rust toolchain   | 1.99.1  | MIT OR Apache-2.0 | `rust-toolchain.toml`, with `rustfmt`, `clippy`, llvm tools |
| Node             | 24.15.0 | MIT               | the UI and the repository scripts (`.nvmrc`)                |
| `cargo-deny`     | 0.20.2  | MIT OR Apache-2.0 | licences, advisories, bans, sources                         |
| `cargo-machete`  | 0.9.2   | MIT               | unused Rust dependencies                                    |
| `cargo-nextest`  | 0.9.149 | Apache-2.0 OR MIT | the Rust test runner                                        |
| `cargo-llvm-cov` | 0.9.1   | Apache-2.0 OR MIT | Rust coverage                                               |
| `gitleaks`       | 8.30.1  | MIT               | secrets in staged changes                                   |
| `typos-cli`      | 1.51.1  | Apache-2.0 OR MIT | spelling                                                    |
| `taplo`          | 0.10.0  | MIT               | TOML formatting                                             |
| `actionlint`     | 1.7.12  | MIT               | GitHub Actions workflows                                    |
| `shellcheck`     | 0.11.0  | GPL-3.0-or-later  | lint for shell scripts (`*.sh`); a tool, not linked         |

`gitleaks`, `taplo` and `shellcheck` run only in the git hooks, so CI does not pin them; the versions above are the ones
checked on 2026-12-04. The Playwright browsers (WebKit, Chromium) are installed by `playwright install` at the builds
`@playwright/test` 1.65.1 names.

## GitHub Actions

The actions the workflows run (`.github/workflows/`, `.github/actions/setup`), each pinned to a full commit SHA with
its version in a comment ([`quality.md`](./quality.md), "Layer 5"). They run on GitHub's runners; none is shipped.

| Action                    | Version | Licence           | What for                                       |
| ------------------------- | ------- | ----------------- | ---------------------------------------------- |
| `actions/checkout`        | 7.0.1   | MIT               | every job                                      |
| `actions/setup-node`      | 7.1.0   | MIT               | Node from `.nvmrc`, the npm cache              |
| `Swatinem/rust-cache`     | 2.9.3   | LGPL-3.0          | the cargo cache                                |
| `taiki-e/install-action`  | 2.90.5  | Apache-2.0 OR MIT | the cargo tools and typos, checked by checksum |
| `actions/upload-artifact` | 7.0.2   | MIT               | the coverage, JUnit and Playwright reports     |
| `github/codeql-action`    | 4.39.3  | MIT               | CodeQL                                         |
