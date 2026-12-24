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

**The agreed order next** (the user, 2026-12-07): 006 → 005 → 009 → 007 → 023; on 2026-12-09 the user put
026 before 009 and 027 after it: 005 → 026 → 009 → 027 → 007 → 023; on 2026-12-10, plan 026 done, the user put
plan 021 (commands and the menu) before 009, as its decision 6 of 2026-12-06 asks: 026 → 021 → 009 → 027 → 007 →
023. Plan 006 also does the deferred
test of the command arguments (its `answer_question` takes `for_all`);
plan 005 does the exact names (its step 01/02) and the deferred
operation outcome (done by 005/04/02). On 2026-12-11, plans 026, 021 and 009 built, the user moved 027 out of the
order (not a priority now) and put the volumes after 023, splitting plan 022: its volumes stay 022, its servers
became the draft 028: 007 → 023 → 022. The other drafts are ordered when 022 is reached. On 2026-12-16 the user put
the draft 029 (an agent drives the running app) next after 022.

| #   | Global plan                                                                              | Status         | Version | Modules                                                                    |
| --- | ---------------------------------------------------------------------------------------- | -------------- | ------- | -------------------------------------------------------------------------- |
| 001 | [Repository setup](./001-repository-setup/readme.md)                                     | ✔️ done        | 0.0.1   | repo, ci, core, testing, e2e, app, ui, docs                                |
| 002 | [Base architecture](./002-base-architecture/readme.md)                                   | ✔️ done        | 0.1.0   | core, engine, store, operations, modules, testing, e2e, app, ui, docs      |
| 003 | [The modern theme and the two-panel window](./003-base-ui/readme.md)                     | ✔️ done        | 0.1.0   | ui, app, core, engine, system, docs                                        |
| 008 | [The reference look and the settings screen](./008-depth-and-settings/readme.md)         | ✔️ done        | 0.2.0   | ui, core, engine, app, docs                                                |
| 004 | [Sandbox mode](./004-sandbox/readme.md)                                                  | ✔️ done        | 0.1.0   | testing, sandbox, operations, core, app, ui, scripts, e2e, docs            |
| 006 | [Dialogs: confirmations and conflicts](./006-dialogs/readme.md) | ✔️ done | 0.1.0 | core, engine, operations, modules, testing, sandbox, e2e, app, ui, docs |
| 005 | [The first operations: new folder, copy, move, delete](./005-first-operations/readme.md) | ✔️ done        | 0.1.0   | operations, core, engine, system, modules, testing, sandbox, app, ui, docs |
| 007 | [Sorting by the column tabs](./007-sorting-tabs/readme.md)                               | 🔨 in progress | 0.1.0   | core, engine, modules, testing, sandbox, e2e, app, ui, docs                |
| 023 | [Android phones as folders](./023-android-devices/readme.md) | 🔨 in progress | 0.1.0 | core, engine, mtp, operations, macos, testing, sandbox, e2e, app, ui, deny, scripts, docs |
| 022 | [Volumes: disks, memory cards and disk images](./022-volumes/readme.md) | 🔨 in progress | 0.1.0 | core, engine, system, macos, modules, operations, testing, sandbox, e2e, app, ui, scripts, docs |
| 029 | [An agent drives the running app](./029-agent-control/readme.md) | 🔨 in progress | 0.1.0 | core, engine, control, operations, store, testing, e2e, app, ui, scripts, docs |
| 009 | [Selection and folder sizes](./009-selection-and-folder-sizes/readme.md) | 🔨 in progress | 0.1.0 | core, engine, store, operations, system, testing, sandbox, e2e, app, ui, docs |
| 010 | [Navigation: favourites, history, go to folder, quick filter](./010-navigation/readme.md) | 🔨 in progress | 0.1.0 | core, engine, store, system, app, ui, testing, sandbox, docs |
| 011 | [Folder tabs in the panels](./011-folder-tabs/readme.md) | 📝 draft | 0.1.0 | core, engine, store, app, ui, testing, sandbox, docs |
| 012 | [Search](./012-search/readme.md) | 📝 draft | 0.1.0 | core, search, engine, system, macos, store, operations, app, ui, testing, sandbox, e2e, docs |
| 013 | [The viewer on F3 and quick view](./013-viewer/readme.md) | 🔨 in progress | 0.1.0 | core, content, markdown, html, engine, system, macos, modules, control, testing, sandbox, e2e, app, ui, scripts, docs |
| 014 | [The editor on F4 and comparing texts](./014-editor-and-text-compare/readme.md) | 📝 draft | 0.1.0 | core, engine, content, operations, system, macos, app, ui, testing, sandbox, e2e, docs |
| 015 | [Multi-rename](./015-multi-rename/readme.md) | 📝 draft | 0.1.0 | core, modules, operations, macos, engine, store, app, ui, testing, sandbox, e2e, docs |
| 016 | [Archives](./016-archives/readme.md) | 📝 draft | 0.1.0 | core, engine, archive, operations, system, macos, modules, app, ui, testing, sandbox, e2e, docs |
| 017 | [Comparing and synchronising folders, file tools](./017-compare-sync-and-file-tools/readme.md) | 📝 draft | 0.1.0 | core, compare, digest, engine, operations, system, modules, store, app, ui, testing, sandbox, e2e, docs |
| 018 | [Properties, permissions, tags and columns](./018-properties-and-columns/readme.md) | 📝 draft | 0.1.0 | core, engine, operations, macos, system, store, modules, testing, sandbox, app, ui, docs |
| 019 | [Clipboard and macOS integration](./019-clipboard-and-macos-integration/readme.md) | 📝 draft | 0.1.0 | core, engine, operations, macos, system, modules, testing, sandbox, app, ui, docs |
| 020 | [Background operations, queue and journal](./020-background-operations/readme.md) | 📝 draft | 0.1.0 | core, engine, operations, store, macos, testing, sandbox, e2e, app, ui, docs |
| 021 | [Commands: hotkeys, menu bar, button bar, user commands](./021-commands/readme.md) | 🔨 in progress | 0.1.0 | core, engine, macos, system, store, modules, testing, sandbox, app, ui, docs |
| 024 | [The terminal and the command line](./024-terminal/readme.md) | 📝 draft | 0.1.0 | core, engine, system, store, app, ui, testing, e2e, docs |
| 025 | [Appearance: themes, colour schemes, file colours, view modes](./025-appearance/readme.md) | 📝 draft | 0.1.0 | core, engine, store, macos, system, app, ui, testing, sandbox, docs |
| 026 | [Select by mask](./026-select-by-mask/readme.md) | 🔨 in progress | 0.1.0 | core, engine, operations, modules, testing, sandbox, e2e, app, ui, docs |
| 027 | [Copy and move in the background](./027-background-copy/readme.md) | 📝 draft | 0.1.0 | core, engine, operations, testing, sandbox, e2e, app, ui, docs |
| 028 | [Servers: FTP, SFTP, SMB and WebDAV](./028-servers/readme.md) | 📝 draft | 0.1.0 | core, engine, system, macos, remote, store, operations, testing, sandbox, e2e, app, ui, deny, scripts, docs |
