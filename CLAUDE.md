# Project Guidelines

Childhood Commander: a two-panel file manager for macOS only, with a Rust core and a Tauri 2 shell (React + TypeScript
UI). It copies, moves, renames and deletes real files, and does nothing destructive without the user's explicit
action. Read [`docs/goal.md`](./docs/goal.md) for the goal.

## Read first

Before planning or implementing anything, read:

- [`docs/workflow.md`](./docs/workflow.md) — how work is done: branches, merges, subagents, cleanup.
- **[`docs/rules.md`](./docs/rules.md) — the project rules. Every plan and change is checked against them before it is
  built.** A plan or change that breaks them is not built.
- [`docs/goal.md`](./docs/goal.md) — what the product is and what it must achieve.
- [`docs/restrictions/`](./docs/restrictions/README.md) — hard constraints (deletion safety, privacy, dependencies,
  repository), each with its reason and where it is enforced.
- [`docs/dependencies.md`](./docs/dependencies.md) — every dependency and tool with its version and licence. A change
  that adds, removes or updates a dependency updates it in the same change.
- [`docs/architecture/`](./docs/architecture/README.md) — crates, layers and data flow.
- [`docs/deferred/`](./docs/deferred/README.md) — agreed work postponed for later. Before starting a new stage, check
  whether something there is due and remind the user.
- [`docs/known-issues/`](./docs/known-issues/README.md) — defects we live with, with what was tried.
- [`docs/ideas/`](./docs/ideas/README.md) — the user's ideas, not planned yet. When designing a stage an idea touches,
  mention it to the user; a new idea from the user gets its file and a row there.

## Repository map

| Folder       | What                                                                 | Stack                   |
| ------------ | -------------------------------------------------------------------- | ----------------------- |
| `crates/`    | the Rust core: domain, engine, OS adapters, store, test helpers      | Rust (Cargo workspace)  |
| `modules/`   | the feature modules: one crate each (`commander-module-<id>`)        | Rust (Cargo workspace)  |
| `app/tauri/` | the Tauri 2 shell: thin commands that call the core                  | Rust                    |
| `app/ui/`    | the user interface                                                   | TypeScript, React, Vite |
| `fixtures/`  | golden files and fixture data used by tests                          | —                       |
| `scripts/`   | repository guards run by the git hooks                               | TypeScript (Node)       |
| `docs/`      | ALL documentation: goal, rules, architecture, plans                  | Markdown                |
| `sandbox/`   | sandboxes made by `npm run sandbox`; ignored by git, never committed | —                       |
| `NO_COMMIT/` | local experiments and scratch work; ignored by git, never committed  | anything                |

The layout is created by plan [001](./docs/plans/001-repository-setup/readme.md) and filled by plan
[002](./docs/plans/002-base-architecture/readme.md) and the plans after it: `crates/` holds core, content, markdown,
html, engine, control, operations, macos, mtp, sandbox, store, system, testing and e2e, `modules/` the demo and
file-operations modules ([`docs/architecture/`](./docs/architecture/README.md)).

## Language

- English only in every file, comment, identifier, commit message, plan and doc.
- When the user's words (answers, decisions) are recorded in the repository, they are translated into English.
- Chat language is the user's.

## Clean Room

- Never copy implementations from other projects: no code, no ported algorithms line by line, whatever their licence.
- Study other projects for their ideas only, then design our own solution and bring it to the ideal: simpler, safer
  and better tested than what inspired it.
- Never name other products or projects in the repository (code, docs, plans, commit messages), not even the one
  that inspired the idea; write down the idea, not its source. Our own dependencies and macOS may be named.
- Research notes with names stay in chat or in `NO_COMMIT/` (ignored by git). Details:
  [`docs/restrictions/repository.md`](./docs/restrictions/repository.md), "Clean room".

## Important

- Write production-ready code
- Prefer small focused files
- Add comments only when necessary
- Prefer explicitness over magic
- Preserve existing architecture and conventions
- Follow existing project patterns before introducing new ones
- Prefer extending existing code over introducing new abstractions
- Reuse existing utilities before creating new ones
- Do not refactor unrelated code unless explicitly requested
- Split overly complex files into smaller modules
- Prefer minimal diffs
- Avoid reformatting unrelated code
- Prefer readable and maintainable code
- Prefer simplicity over clever abstractions
- Avoid unnecessary abstractions

---

## Safety Rules (the product changes user files)

- Nothing destructive (delete, overwrite, replace) happens without the user's explicit action on exactly the items
  shown, with a confirmation that names them
- Move to the Trash by default; a permanent delete is a separate, explicit choice
- Only one place in the code deletes a file: the single deletion point (enforced by `clippy.toml`); never follow a
  symlink out of an operation unless the user asked (see
  [`docs/restrictions/deletion-safety.md`](./docs/restrictions/deletion-safety.md))
- Tests never touch the real home folder: every root is injected and tests run on temporary fixture trees

---

## Rust Rules

- Cargo workspace: one concern per crate; every crate's `Cargo.toml` has `[lints] workspace = true` and takes
  `edition`, `rust-version`, `license` and `publish` from the workspace
- Code must pass `cargo fmt` and `cargo clippy --workspace --all-targets -- -D warnings`
- Silence a lint only with `#[expect(lint, reason = "...")]`, never a bare `#[allow]`
- No `unwrap()` / `expect()` / `panic!` / `todo!` / `dbg!` / `println!` outside tests
- Typed errors in library crates (`thiserror`); `anyhow` only at the binary edge
- `unsafe_code = "deny"` in the workspace; `#![forbid(unsafe_code)]` at the root of every crate but `commander-macos`,
  checked by the crate guard; in `commander-macos` only the module `ffi` may use `unsafe`, one operation per block,
  each with a `// SAFETY:` comment stating the invariant
- Prefer enums over flags and stringly-typed values
- Prefer `&Path` / `PathBuf` over strings for paths; never build paths by string concatenation
- Keep file operations allocation-light and parallel where it helps; never block the UI thread
- Public items of a crate are the crate's API: keep them few, explicit and documented

---

## TypeScript / React Rules

- TypeScript strict mode; avoid `any`
- Prefer explicit types for public APIs
- Prefer `type` over `interface`
- Use discriminated unions when appropriate
- Prefer readonly where possible
- Avoid unnecessary generics
- Components are small and presentational; the core does the work, the UI renders it
- Every call to the Rust core goes through one typed IPC module; components never call `invoke` directly
- No business logic in the UI: what is listed, its order and its descriptions come from the core

---

## Testing Rules

- Tests must be deterministic: no wall clock, no network, no real home folder
- Keep tests readable and explicit
- Avoid duplicated setup logic
- Use descriptive test names
- Mock external dependencies when appropriate (the Trash, the clock, external commands)
- Keep unit and integration tests isolated

### Test Structure

- Negative test cases must go first
- Positive test cases must go after negative cases
- Negative and positive cases must be placed in separate blocks
- Keep test structure consistent across the project

Rust:

```rust
#[cfg(test)]
mod tests {
    mod negative {
        #[test]
        fn rejects_a_path_outside_the_root() {}
    }

    mod positive {
        #[test]
        fn lists_folders_before_files() {}
    }
}
```

TypeScript:

```ts
describe('Panel', () => {
  describe('negative cases', () => {
    it('shows an empty folder as empty', () => {});
  });

  describe('positive cases', () => {
    it('marks the selected entry', () => {});
  });
});
```

Kinds of tests, bars and where they live: [`docs/testing.md`](./docs/testing.md).

---

## Code Quality

- Git hooks check every commit and push: see [`docs/quality.md`](./docs/quality.md)
- Commit messages follow Conventional Commits: `type(scope): subject`
- Never bypass the hooks (`--no-verify`); fix what they report

## Git Commit Policy

- Never add `Co-Authored-By` or any other Claude/AI attribution to commits or pull requests (the user's policy, carried
  over from the reference project's setup)
- Commit messages describe only the actual changes
- The `commit-msg` hook rejects messages with AI attribution trailers

## Workflow

**Read [`docs/workflow.md`](./docs/workflow.md) and follow it.** In short:

- One branch per global plan (`feat/NNN-<name>`), one squash-merge into `main` when the global plan is done; small
  changes outside any plan go straight to `main`
- Push only when the user asks
- Work in parallel with subagents whenever the work allows it
- `cargo clean` only when a global plan is done

---

## Ignore Rules

Do not analyze or modify generated/dependency files.

Ignore:

- node_modules
- dist
- target
- coverage
- app/tauri/gen
- \*.generated.ts
- package-lock.json
- Cargo.lock

Never edit generated code manually.

---

## Cost Saving Rules

- Run only affected tests when possible (`cargo nextest run -p <crate>`, `npx vitest run <file>`)
- Do not run the entire test suite for small isolated changes
- If only one test file was modified, run only that test file
- Read only files relevant to the current task
- Avoid scanning the entire repository unless necessary

---

## Documentation

- Every document lives under `docs/`; nothing outside it except code, its configs, the root `README.md` and this file;
  the community files in `.github/` (CONTRIBUTING, SECURITY, the issue forms) are allowed, see
  [`docs/restrictions/repository.md`](./docs/restrictions/repository.md)
- When a change affects the goal, architecture, restrictions or developer workflow, update the relevant doc
  in the same change; do not defer doc updates to a follow-up
- Do not update docs for internal refactors with no observable effect

## Planning

- Before writing a new plan, read `docs/goal.md`, `docs/rules.md`, `docs/architecture/` and `docs/restrictions/`
- Plans follow [`docs/plans/README.md`](./docs/plans/README.md): a global plan (`NNN-<name>/` with `readme.md` and
  `00-design.md`), plans inside it, one file per step; every level carries status, version, date and modules
- The design ends with open questions, the user's decisions and the agent's calls to check; implement only approved
  plans
- A plan is done when its conclusions are written and the user has looked at its result
- Shortcuts go to `docs/hacks/`, known defects to `docs/known-issues/`, postponed work to `docs/deferred/`, failed
  attempts to `docs/postmortem/`
