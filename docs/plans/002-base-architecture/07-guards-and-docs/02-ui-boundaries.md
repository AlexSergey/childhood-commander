# 002/07/02 — The UI's import boundaries

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, repo

ESLint keeps the UI's layers apart, so a theme can only draw and the logic never depends on a theme. The design:
[`../00-design.md`](../00-design.md), "Themes: the kit" ("ESLint boundaries"); agent's call 2 of this plan.

## Consumes

Plan 05's folders: `ipc/`, `i18n/`, `state/`, `logic/`, `kit/`, `themes/modern/`, `app/`, `test/`.

## Files

- `eslint.config.ts` — the single `tauriApiBoundary` config becomes one config per folder, each with its whole list
  (a later config with the same rule replaces an earlier one):

  | Files                     | May not import                                                                  |
  | ------------------------- | ------------------------------------------------------------------------------- |
  | all of `src/` but `ipc/`  | `@tauri-apps/api` (the setup file excepted, as today)                           |
  | `themes/**`               | `ipc/`, `state/`, `app/`, another theme; `logic/` only with `import type`       |
  | `kit/**`                  | `ipc/`, `state/`, `app/`, `themes/`; `logic/` only with `import type`           |
  | `logic/**`, `state/**`    | `themes/`, `app/`                                                               |
  | `i18n/**`                 | `ipc/`, `state/`, `logic/`, `kit/`, `themes/`, `app/`                           |

  A type-only import is allowed with `allowTypeImports: true` on the `logic/` patterns of `themes/` and `kit/`.

  **The generated IPC types are allowed everywhere as types**: `i18n/` needs `Text`, `TextArg`, `Dictionary`,
  `Locale`; `kit/` needs `Tone`; the themes need `EntryKind`, `ZoneKind`, `Tone` — all in `ipc/bindings.generated.ts`.
  So in every restricted folder the `ipc/` pattern excludes `ipc/bindings.generated`, and a separate pattern for
  `**/ipc/bindings.generated` carries `allowTypeImports: true`: its types may be imported, a value never; the rest of
  `ipc/` (the command functions) stays forbidden.
- `scripts/eslint-boundaries.test.ts` (run by `npm run test:scripts`): lints small in-memory sources with
  `ESLint.lintText` under each folder's path. Typed linting cannot see a file that is not on disk (`projectService`
  answers with a parsing error), so the `ESLint` instance is built with an `overrideConfig` that sets
  `parserOptions.projectService: false` and turns the type-aware rules off (keeping
  `@typescript-eslint/no-restricted-imports`). Each case asserts on the rule id of the messages
  (`@typescript-eslint/no-restricted-imports` present or absent), never on "has errors".

## Produces

The boundaries every later UI plan (003's modern kit, the classic themes) is held to.

## Tests

- Negative: `a theme importing ipc is refused`, `a theme importing state is refused`, `a theme importing another theme
  is refused`, `a theme importing a logic hook's value is refused`, `logic importing a theme is refused`,
  `i18n importing state is refused`, `a theme importing an ipc command function is refused`,
  `a theme importing a generated type as a value is refused`.
- Positive: `a theme importing kit, i18n and logic types is allowed`, `i18n importing a generated type is allowed`,
  `a theme importing a generated type is allowed`, `app importing a theme is allowed`,
  `the source as built passes` (`npm run lint:code`).

## Checks

- `npm run test:scripts`, `npm run lint:code`, `npm run lint:ts`

## Docs

- [`../../../quality.md`](../../../quality.md), "TypeScript": the UI's import boundaries.

## Commit

`chore(ui): ESLint boundaries between the UI's layers and themes`

## Notes from the implementation

- `test/` is not restricted (the plain kit and helpers import the kit, the state and the IPC types). A nested folder
  inside a theme would be flagged when it imports a sibling (no nested folders today).
- The final review made every case fail on a parse error: a snippet that does not parse has no boundary message, so a
  positive case could pass vacuously.
