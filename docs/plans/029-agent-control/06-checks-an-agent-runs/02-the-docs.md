# 029/06/02 — The docs

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** docs

Every doc the plan changes read again against the code as built, what a step left out written, and the whole branch
checked by the hooks' full run. The design: [`../00-design.md`](../00-design.md), "Docs changed by the plan".

**After this step** the branch is ready for the check with the user: every doc says what the code does, `npm run
pre-push` passes, and nothing names a product or a disk of the user's.

## Consumes

Every step of 01 to 05 and 06/01, as built: their "Docs" sections and the notes of their implementation; the code of
`crates/control`, `app/tauri/src/control`, `crates/store/src/journal`, `crates/core/src/{agent,trace}.rs`,
`crates/engine/src/agent.rs`; `scripts/check-crate-deps.ts`, `scripts/build-bridge.ts`, `clippy.toml`.

## Files

Each doc below is read whole and changed where it does not say what the code does; a doc already right is left as it
is.

- `docs/architecture/README.md` — the crate `commander-control` (its row, the layers, its rule: only the app and the
  e2e tests depend on it), the threads `commander-control` and `commander-agent`, the events `AgentConnected`,
  `AgentCommand`, `AgentDisconnected`, `Snapshot.agent`, the commands `set_agent_control`, `disconnect_agent`,
  `set_debug_journal`, the Help menu's two items, the socket's place, the bridge, the journal in the data folder, the
  `Trace` port in `DiskPorts`, `Engine::rows`, `answer_as` and the `Player` shared by the runner and the session.
- `docs/restrictions/deletion-safety.md` — "An agent's commands": the table of `agent_may_answer` (the design's, as
  built), "every question is asked while an agent is connected", what is not exposed, the report's "answered by the
  agent" line, rule 8 held by the user's switch, the mark and Disconnect (agent's call 36), and what enforces each
  (the test of each); "One single deletion point": the two rows of the allowlist (`app/tauri/src/control/socket.rs`,
  `crates/store/src/journal/rotate.rs`) and the journal's record of each call.
- `docs/restrictions/privacy.md` — a socket of the Mac's own file system is no network, as USB; no port, the
  `disallowed-types` of `clippy.toml`; the debug journal (05/04's section).
- `docs/restrictions/README.md` — the index's lines of what changed, if it lists them.
- `docs/dependencies.md` — the crate `commander-control` and its dependencies (all in the tree), the binary
  `commander-control-bridge` shipped in the bundle, `scripts/build-bridge.ts`; no new dependency.
- `docs/testing.md` — the player in `commander-control`, the agent's tests (`crates/e2e/tests/it/agent/`), the parity,
  the connection's tests, "Checks by hand" (06/01) and the line of an agent's configuration (03/03), the journal's
  fakes and its measurement; the numbers of tests if the doc keeps them.
- `docs/test-cases/README.md`, `docs/test-cases/volumes.md` — the tools' names and arguments, the words and the
  journal's acts of every row held against the code as built (the dictionary, 05/02's and 05/03's tables).
- `docs/quality.md` — the crate guard's new rule (who may depend on `commander-control`), the allowlist's new rows,
  `disallowed-types`.
- `docs/deferred/signing-and-notarization.md` — a second binary in the bundle, signed with the app.
- `docs/deferred/README.md`, `docs/known-issues/README.md`, `docs/ideas/README.md` — what the plan postponed, lives
  with or took up, each with its file (agent's call 33: a view of the journal waits for plan 013).
- `docs/plans/029-agent-control/00-design.md` — "Agent's calls (to check)" holds every contract decided while it was
  built; `readme.md` and each plan's `readme.md` — the statuses of the steps built.

## Produces

The docs above, true to the code. Where a doc and the code disagree and the code is right by the design, the doc
changes; where the code is wrong, the step stops and the defect is fixed in a commit of its own, with a test that
fails first, before this one.

## Tests

None new.

## Checks

- `npm run pre-push` (lint, the crate guard, the locks, knip, machete, deny, the scripts' tests, coverage at its bar)
- `npm run test:e2e:core`, and the UI's Playwright by the scratchpad's config on port 4391 (every screenshot unchanged
  but the agent's own), never `npm run test:e2e`, whose Playwright serves on 4173 (ruling C4)
- `cargo clippy --release --workspace --all-targets --locked -- -D warnings`
- `npx prettier --check docs`, `npm run check:typos`, `npm run check:repo`
- `git diff main -- . ':!Cargo.lock' ':!package-lock.json'` read once for a product's name (the protocol is named as
  "the Model Context Protocol (MCP)" once per doc, then "MCP"; JSON-RPC 2.0 may be named), a client of the protocol, a
  label, a serial number, a file name of the user's: none

## Docs

The files above.

## Commit

`docs(docs): plan 029 — the docs held against the code`
