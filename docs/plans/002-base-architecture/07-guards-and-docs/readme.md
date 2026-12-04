# 002/07 — Guards and docs

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** repo, ui, docs

What keeps the architecture from drifting once it is built, and the docs that describe it: the crate table with the
`operations` row, the UI's import boundaries, the module template and checklist, the architecture docs rewritten for
what was built, and version 0.1.0. The design: [`../00-design.md`](../00-design.md), "Crates", "Themes: the kit",
"The module kit".

Depends on plans 01–06 (step 03 on the demo module, step 04 on everything).

## Steps

| #   | Step                                                            | Status      | Consumes           |
| --- | --------------------------------------------------------------- | ----------- | ------------------ |
| 01  | [The crate table](./01-crate-table.md)                          | ✔️ done | 06                 |
| 02  | [The UI's import boundaries](./02-ui-boundaries.md)             | ✔️ done | 05                 |
| 03  | [The module template and checklist](./03-module-template.md)    | ✔️ done | 06/01, 06/02       |
| 04  | [Architecture docs and version 0.1.0](./04-docs-and-version.md) | ✔️ done | 01–06, 07/01–07/03 |

## Agent's calls (to check)

1. **The `operations` row goes into the guard now**, with no crate behind it (the guard keeps rows of crates to come);
   the commit scope `operations` is added by plan 005 with the crate, as its design says.
2. **The UI's boundaries are ESLint `no-restricted-imports` configs per folder**, as plan 001's Tauri API boundary:
   no new plugin. `themes/*` may import `kit/`, `logic/`'s types and `i18n/`; `logic/` and `state/` never import a
   theme; `kit/` imports only `logic/`'s types; only `ipc/` imports `@tauri-apps/api`. Every folder may import the
   generated IPC types (`ipc/bindings.generated`) as types only (pre-flight ruling F1). The boundary test lints
   in-memory sources with typed linting off (F7).
3. **The template is proven by building a throwaway module from it** in a scratch copy of the workspace (never
   committed); the result is written in the step's notes.
4. **Version 0.1.0** is written by hand in the four manifests (`Cargo.toml`'s workspace version, the root and the UI's
   `package.json`, `tauri.conf.json`); the version check across manifests stays deferred.

## Conclusions

Built 2026-12-04: the guards that keep the architecture as built, the module template and the docs; version 0.1.0.

**Built**

- The crate table of the crate guard with the planned `operations` row; the ESLint boundaries between the UI's layers
  and themes, with their tests (made to fail on a parse error in the final review); the module template and checklist,
  proven by a throwaway module; the architecture docs as built; version 0.1.0 in every manifest.

**Measured**

- At step 04: 475 Rust tests with 96.5 % lines; 178 UI tests with 99.7 % lines; knip passes with the generated bindings'
  unused types ignored.
