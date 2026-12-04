# Repository

## English only

- **Rule:** every file, comment, identifier, commit message, plan and doc is in English. The user's words recorded in
  the repository (answers, decisions) are translated into English. Chat is in the user's language.
- **Why:** the user's decision (2026-12-04).
- **Enforced by:** review; `typos` catches some non-English words.

## Clean room

- **Rule:** no other product or project is named in the repository — no names, links or star counts of other file
  managers or of any project this one learned from, in code, docs, plans or commit messages, with no exception: the
  product that inspired the idea is not named either, not even in the goal. Their implementations are never copied —
  no code, no algorithm ported line by line, whatever the licence; we study ideas only and design our own solution.
  Our own dependencies (crates, packages, tools) and macOS itself are named where needed.
- **Why:** the user's decision (2026-12-04): the project stands on its own ideas.
- **Enforced by:** review.

## Documentation lives in `docs/`

- **Rule:** every document lives under `docs/`. The exceptions are the files a tool looks for in a fixed place:
  `README.md` at the root, `.github/CONTRIBUTING.md`, `.github/SECURITY.md`, the issue templates in
  `.github/ISSUE_TEMPLATE/`, and `CLAUDE.md`. They stay short and point into `docs/`.
- **Why:** one place for documentation; GitHub and the coding agent read those files only where they look for them.
- **Enforced by:** review.

## Licence

- **Rule:** the project is free and open source under MIT OR Apache-2.0, at the user's option (`LICENSE-MIT`,
  `LICENSE-APACHE`, `NOTICE`). Every crate and package declares `MIT OR Apache-2.0`; a contribution is accepted under
  the same terms.
- **Why:** carried over from the reference project's setup (plan 001), to be confirmed by the user: the standard of
  the Rust ecosystem — Apache-2.0's patent grant, MIT's wide compatibility.
- **Enforced by:** `license` in `Cargo.toml` (`[workspace.package]`) and in every `package.json`; review.

## Commit messages

- **Rule:** Conventional Commits, `type(scope): subject`, with a scope from the list in `.commitlintrc.cjs`; no AI
  attribution trailers.
- **Why:** a readable history and a changelog that can be generated from it; carried over from the reference
  project's setup (plan 001), to be confirmed by the user.
- **Enforced by:** `.husky/commit-msg` (the trailer check, then commitlint) (plan 001).

## Generated and protected files

- **Rule:** generated files are never edited by hand: `Cargo.lock`, `package-lock.json`, `app/tauri/gen/` and
  `*.generated.ts` (such as `app/ui/src/ipc/bindings.generated.ts`, the IPC types generated from the core's Rust
  types). The golden files under `fixtures/golden/` are rewritten only by their tests with `UPDATE_GOLDEN=1` (for
  example `UPDATE_GOLDEN=1 cargo nextest run -p commander-e2e`), and the diff is reviewed before it is committed. No
  file over 1 MiB, no database, no `.env`, no signing key or certificate and no personal IDE folder is committed.
- **Why:** generated files are rewritten by their tools, and a hand edit is lost or hides a wrong generator; a golden
  file edited by hand stops proving anything; large or secret files do not belong in git.
- **Enforced by:** `.gitignore`; the staged-files guard (`scripts/check-staged.ts`, its one size exception in
  [`../hacks/README.md`](../hacks/README.md)) and gitleaks in the pre-commit hook (plan 001).

## Hooks are never bypassed

- **Rule:** no `--no-verify`; what a hook reports is fixed.
- **Why:** the hooks are the quality gate.
- **Enforced by:** CI runs the same checks (plan 001).
