# 004/03/04 — `npm run dev:sandbox` and the look at the app

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** scripts, repo, docs

One command starts the development build inside a sandbox: `npm run dev:sandbox -- <feature|path>`. A feature's name
tops its sandbox up with `npm run sandbox` first and opens `sandbox/<feature>`; a path must be a folder holding a
marker. The path is made absolute and canonical and given to the app in `COMMANDER_SANDBOX`. The README and the testing
guide name the command (01/03 named `npm run sandbox` and the `sandbox/` folder). The step ends with the plan's
checkpoint: the app run in a sandbox and in the dry run. The design: [`../00-design.md`](../00-design.md), "Sandbox mode
of the app", "Implementation" ("Scripts", "Repository"); agent's calls 11 and 14 of the design; agent's calls 7 and 8 of
[the plan](./readme.md); review focus 1, 3 and 6 of [the global plan](../readme.md).

## Consumes

Step 03/01: `COMMANDER_SANDBOX` read by a debug build, a refused sandbox stopping the app, the dry run as the default.
Step 03/03: the banner. Plan 01/03: `npm run sandbox` (`package.json`), the case files `fixtures/sandboxes/panels.toml`
and `demo.toml`, `/sandbox/` in `.gitignore`, `README.md`'s `npm run sandbox` line, `CLAUDE.md`'s `sandbox/` row and
the section "Sandboxes" of `docs/testing.md`. Plan 01/01: the marker's name `.commander-sandbox`. The scripts'
convention: `scripts/check-locks.ts` (the pure part exported, the run under `import.meta.main`), its test with
`node:test` (`npm run test:scripts`).

## Files

- `scripts/dev-sandbox.ts` (new) — `resolveSandbox` (pure) and the run.
- `scripts/dev-sandbox.test.ts` (new) — the tests below.
- `package.json` — `"dev:sandbox": "node scripts/dev-sandbox.ts"` (beside `"sandbox"` of plan 01/03).
- `README.md` — "Develop" gains `npm run dev:sandbox -- <feature|path>   # the app inside a sandbox` under 01/03's
  `npm run sandbox` line; one line under the block: a development build outside a sandbox runs a dry run (it writes
  nothing).
- `docs/testing.md`, `docs/architecture/README.md` — below.

## Produces

```ts
// scripts/dev-sandbox.ts
export const MARKER = '.commander-sandbox';
const FEATURE = /^[a-z0-9]+(-[a-z0-9]+)*$/u;

export type Probe = {
  readonly isFile: (path: string) => boolean;
  readonly isFolder: (path: string) => boolean;
};

export type Resolved =
  | { readonly feature: string; readonly folder: string; readonly kind: 'feature' }
  | { readonly folder: string; readonly kind: 'path' }
  | { readonly kind: 'refused'; readonly reason: string };

/**
 * What `npm run dev:sandbox -- <feature|path>` opens, from its arguments and the repository's root:
 * - not exactly one argument: refused, `usage: npm run dev:sandbox -- <feature|path>`;
 * - a kebab-case name with `fixtures/sandboxes/<name>.toml`: the feature, its folder `<root>/sandbox/<name>`;
 * - anything else is a path, resolved against `root` when relative: refused when it is not a folder
 *   (`<path> is neither a feature with a case file nor a folder`) or holds no `.commander-sandbox` file
 *   (`<path> holds no sandbox marker; make one with npm run sandbox`).
 */
export const resolveSandbox = (args: readonly string[], root: string, probe: Probe): Resolved;
```

The run (`if (import.meta.main)`): the root from `fileURLToPath(new URL('..', import.meta.url))`, as
`scripts/check-locks.ts` does; the arguments from
`process.argv.slice(2)`; the probe on `statSync(…, { throwIfNoEntry: false })`. A refusal is written to stderr with
`dev-sandbox: ` before it and exits 1. A feature runs `npm run sandbox -- <feature>` (`spawnSync`, `stdio: 'inherit'`,
`cwd: root`) and stops with its status when that is not 0. Then the folder is made canonical (`realpathSync`) and
`npm run dev` runs with `COMMANDER_SANDBOX=<canonical folder>` added to the environment; its exit status is the
script's. Nothing is written by the script itself.

## Tests

`scripts/dev-sandbox.test.ts`, a probe over a made-up set of paths (no disk), the root `/repo`:

- Negative:
  - `no_argument_is_refused` and `two_arguments_are_refused` (the usage);
  - `an_unknown_name_that_is_no_folder_is_refused` (`nothing`: neither a case file nor a folder);
  - `a_folder_without_a_marker_is_refused` (`/tmp/plain`);
  - `a_name_that_climbs_out_is_a_path_not_a_feature` (`../demo` with `/repo/fixtures/sandboxes/../demo.toml` present:
    kind `path`, refused as no folder).
- Positive:
  - `a_feature_opens_its_sandbox_folder` (`demo` with `/repo/fixtures/sandboxes/demo.toml`: kind `feature`,
    folder `/repo/sandbox/demo`);
  - `a_folder_with_a_marker_is_opened` (`/tmp/s` with `/tmp/s/.commander-sandbox`: kind `path`, folder `/tmp/s`);
  - `a_relative_path_is_resolved_against_the_root` (`sandbox/demo` with its marker: folder `/repo/sandbox/demo`).

## Checks

- `npm run test:scripts`
- `npm run lint:ts`, `npm run lint:code`, `npx knip` (the script is an entry by `scripts/*.ts`)
- `npm run pre-push` (the end of the plan)
- The checkpoint, by hand (none of it in a test): `npm run sandbox -- demo`, then `npm run dev:sandbox -- demo` — the
  banner "Sandbox · <repository>/sandbox/demo", both panels in its `home`, the demo's peek works; `rm` of the marker
  while the app runs is refused at the next act (review focus 1: there is no act yet that writes, so this is seen
  in plan 005; here the marker's absence is checked by 03/01's test); `npm run dev:sandbox -- nothing` refused;
  `COMMANDER_SANDBOX=/tmp npm run dev` stops with "the sandbox was refused"; `npm run dev` alone shows the dry
  run's banner; `cargo run -p commander-app` stops with "a development build may not run as the released app"
  (review focus 6). What was seen goes into this step's notes; the user's look follows, or is listed as pending
  (agent's call 8 of the plan).

## Docs

- `README.md` as above.
- `docs/architecture/README.md`, "Development builds and sandboxes" (owned by 03/01): the command
  `npm run dev:sandbox -- <feature|path>` and that it passes the canonical path.
- `docs/testing.md`, "Sandboxes" (owned by 01/03): trying a feature by hand with `npm run dev:sandbox -- <feature>`
  and its `EXPECTED.md`; "Commands" gains `npm run dev:sandbox -- <feature|path>`.

## Commit

`feat(repo): npm run dev:sandbox starts the app inside a sandbox`

## Notes from the implementation

- Seen by hand, without the window: `node scripts/dev-sandbox.ts` prints the usage and exits 1;
  `node scripts/dev-sandbox.ts nothing` is refused and exits 1.
- The checkpoint that needs the window was not run by the agent; the user looked on 2026-12-07 and found the
  sandbox's banner, the dry run's banner and the browsing as described ([the global plan](../readme.md),
  "Conclusions").
