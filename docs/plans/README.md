# Plans

Every plan of the repository lives here. Before writing a plan, read [goal.md](../goal.md), [rules.md](../rules.md),
[architecture/](../architecture/README.md) and [restrictions/](../restrictions/README.md).

## Format

- A **global plan** is a numbered folder `NNN-<name>/` with `readme.md` (header, goal, its plans in order,
  conclusions) and `00-design.md` (the design it argues from).
- Inside it, each **plan** is a folder `NN-<name>/` with `readme.md` (header, its steps in order, conclusions) and one
  file per **step**: `NN-<name>.md`.
- Every global plan, plan and step opens with the same header:

  ```
  **Status:** <status> · **Version:** <target version> · **Date:** YYYY-MM-DD · **Modules:** <what it touches>
  ```

- Statuses: 📝 draft · ✅ approved · 🔨 in progress · ⏸ hold · ✔️ done · 🔒 closed (stopped, with the reason) ·
  ❌ failed (tried, did not work; linked to `../postmortem/`).
- A step is small enough for one session and one commit: the files, the interfaces it produces for later steps, the
  checks that prove it is done.
- Every global plan runs in one branch `feat/NNN-<name>` and is squash-merged into `main` once, when it is done
  ([`../workflow.md`](../workflow.md)).

## Design

`00-design.md` covers the intent (the user's task, translated into English), goals, non-goals, the design itself, and
ends with:

- **Open questions** — what cannot be decided without the user.
- **Decisions** — the user's answers, dated. Not revisited.
- **Agent's calls (to check)** — choices made without the user, each waiting for a confirm or an overrule.

Only ✅ approved plans are implemented. A plan is ✔️ done when its **Conclusions** section is written (what was
measured, decided, learned) and the user has looked at its result.

## Priority list

Rows are in priority order: the order they are implemented in. The 📝 drafts below them are listed by number; their
order is set when they are approved.

| #   | Global plan                                                                              | Status         | Version | Modules                                                                    |
| --- | ---------------------------------------------------------------------------------------- | -------------- | ------- | -------------------------------------------------------------------------- |
| 001 | [Repository setup](./001-repository-setup/readme.md)                                     | ✔️ done        | 0.0.1   | repo, ci, core, testing, e2e, app, ui, docs                                |
| 002 | [Base architecture](./002-base-architecture/readme.md)                                   | ✔️ done        | 0.1.0   | core, engine, store, operations, modules, testing, e2e, app, ui, docs      |
| 003 | [The modern theme and the two-panel window](./003-base-ui/readme.md)                     | ✔️ done        | 0.1.0   | ui, app, core, engine, system, docs                                        |
| 008 | [The reference look and the settings screen](./008-depth-and-settings/readme.md)         | ✔️ done        | 0.2.0   | ui, core, engine, app, docs                                                |
| 004 | [Sandbox mode](./004-sandbox/readme.md)                                                  | ✔️ done        | 0.1.0   | testing, sandbox, operations, core, app, ui, scripts, e2e, docs            |
| 006 | [Dialogs: confirmations and conflicts](./006-dialogs/readme.md)                          | ✅ approved    | 0.1.0   | core, engine, ui, testing, docs                                            |
| 005 | [The first operations: new folder, copy, move, delete](./005-first-operations/readme.md) | ✅ approved    | 0.1.0   | operations, core, engine, system, modules, testing, sandbox, app, ui, docs |
| 007 | [Sorting by the column tabs](./007-sorting-tabs/readme.md)                               | ✅ approved    | 0.1.0   | core, engine, ui, store, docs                                              |
