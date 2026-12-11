# Workflow

How work is done in this repository: branches, merges, agents, cleanup. Carried over from the reference project's
setup with plan [001](./plans/001-repository-setup/readme.md) (the user's decision of 2026-12-04: the reference project
is the standard for the setup).

## Branches and merges

- **One branch per global plan**: `feat/NNN-<name>` (for example `feat/002-base-architecture`), from `main`. Every plan
  and step inside the global plan (`NNN/NN`) is committed to that branch, each commit through the git hooks.
- **One squash-merge per global plan**: when the global plan is done (its conclusions written, the user has looked at
  the result), the branch is squash-merged into `main` as ONE Conventional Commit naming the plan.
- Before the squash-merge, the full pre-push checks pass on the branch's last commit (`npm run pre-push`); the hook
  itself runs only the tests the changes can break (`npm run pre-push:affected`, [`quality.md`](./quality.md)).
- **No pull requests for local development**: the squash-merge is done locally with `git merge --squash`; a pull
  request is opened only when the user asks for one.
- **Small changes outside any plan** (an idea, the README, a rule, a doc fix) are committed **straight to `main`**, one
  commit through the hooks, no branch.
- The merged branch is kept for two weeks, then deleted.

## Worktrees

- A global plan's branch may be worked in a sibling worktree, so `main` stays free for small changes while the plan
  is built: `npm run worktree -- add NNN <name>` makes the branch `feat/NNN-<name>` and the worktree
  `../childhood-commander-NNN`, links `node_modules` and installs the hooks there (what the next two points ask), and
  prints the `CARGO_TARGET_DIR` line below; `npm run worktree -- remove NNN` unlocks the sandboxes' locked copies and
  removes it, keeping the branch ([`scripts/worktree.ts`](../scripts/worktree.ts)).
- The git hooks run the Node tools, so a new worktree needs `node_modules`: run `npm ci` in it, or link the main
  checkout's folder (`ln -s ../childhood-commander/node_modules node_modules`; the link is ignored by git).
- The hooks themselves live in the git-ignored `.husky/_`, which a new worktree lacks: run `npx husky` in it once, or
  git runs no hooks there and says nothing.
- A worktree builds into the main checkout's `target/` only while nothing else builds there
  (`CARGO_TARGET_DIR=../childhood-commander/target`, an absolute path in agents' briefs): two checkouts building into
  one `target/` at the same time overwrite each other's crates. Otherwise the worktree uses its own `target/`, removed
  with the worktree.
- A plan's worktree is removed right after its squash-merge (`npm run worktree -- remove NNN`); only the branch is
  kept (the user's decision of 2026-12-06).

## Pushing

- Push only when the user asks. Committing and merging locally is part of doing the work.
- Never bypass the hooks (`--no-verify`); fix what they report.

## Agents

- **Work in parallel with subagents whenever the work allows it**: independent steps, independent research, reviews,
  separate files or crates. Each subagent gets a clear brief (goal, files, what is already decided, what to return).
- Work that depends on another result stays sequential; two agents never edit the same files at once.
- The main session keeps the decisions, reviews what the subagents return and verifies it before reporting.
- **Planning is scaled to the plan** (the user, 2026-12-11): a small plan (one or two plans, up to about eight steps)
  is split into its steps by one writer and checked by one cross-check; a large one gets the full round: one agent
  writes the design's "Implementation", several writers split its plans in parallel, each with its list of contract
  gaps, and one cross-check applies the rulings and checks every step's inputs against the steps that produce them.

## End of work

- **`cargo clean` only when a global plan is done**: `target/` grows by gigabytes, but cleaning it after every step
  makes every next check a cold build of the whole workspace.
- Before ending a session, the memory is prepared for the next one: the state of the work and the next steps.

## Decisions and docs

- The user's decisions are recorded in the docs in the same change, translated into English and dated
  ([`../CLAUDE.md`](../CLAUDE.md), "Language").
- An open question is asked with clear options and a recommendation; a trade-off is explained briefly and plainly.
- Plans follow [`plans/README.md`](./plans/README.md); only approved plans are built.
