# 010/08/03 — The check with the user

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** docs

**Controller, with the user.** The last step of plan 010: a release build, `docs/test-cases/navigation.md` run by the
agent through the tools with the user at the Mac, the user's own look at the navigation, then the conclusions of every
plan of 010. The design: [`../00-design.md`](../00-design.md), "Plans" 8, "Risks"; the user's decisions 1 to 15.

## Who does what, and where the agent stops

**This step is the controller's, with the user at the Mac. It is never given to an implementer.** An implementer's
agent never starts the app, connects to it, attaches an image or touches a disk.

- The stops S1 to S3 of `navigation.md` are asked in the chat, and the controller **waits for a yes in the user's own
  words** at each; a yes to one is not a yes to the next.
- What only the user may do is done by the user in the window: "Show hidden files", adding, renaming and removing a
  favourite, "Clear history", the history setting, the quit and the restart, quick search typed on the keyboard. The
  agent never tries them (`not-exposed`).
- Nothing is written outside the act folder the check makes and its disk image; no folder of the user's is renamed,
  moved or deleted to test a favourite: the check's own folders are.
- No path, volume name, UUID or favourite's name of the user's goes to the repository, a commit or a report.

## Consumes

Every step before it; `docs/test-cases/navigation.md` and the docs checked (08/02); the cases and the screens (08/01).

## Files

- `docs/plans/010-navigation/readme.md` and each plan's `readme.md` (`01-what-the-panel-lists/` to
  `08-cases-and-docs/`): the conclusions, the statuses; `docs/plans/README.md`: 010's row, once the user has looked.
- `docs/test-cases/README.md`: the column of "Results" for `NV-01` to `NV-10`.
- `docs/known-issues/`, `docs/deferred/`, `docs/hacks/`, `docs/postmortem/`: what was found and is lived with,
  postponed, cut short or failed.
- `crates/…`, `modules/…`, `app/…`: only a defect found, fixed in a commit of its own before this one, with a test on a
  fake that fails first; the list goes on from the first act the fix touches.

## Produces

### 1. Before the acts (no yes needed)

- `npm run pre-push` on the branch's last commit; `npm run build`.
- The app started from the built bundle; the bridge in the agent's configuration, read by a new session of the agent;
  the user turns on "Let an agent control this window"; `read_window()` says `agent.place` `real-disk`.
- `navigation.md`'s "Setup": the act folder and the disk image of our own.
- **The cost of keeping the session** (design, "Risks"; agent's call 17): 1 000 quick opens in a row, measured on the
  release build by the agent (`open` and `open_parent` in turn on the act folder), the time of the run and the writes
  of `session.json` read from the file's change times (`stat`): written in 06/02's conclusions if that step did not.

### 2. The acts

`navigation.md` in its order, `NV-01` to `NV-10`. Each row's "Read and expect" is held against what the tools read;
"The user looks" is asked in the chat: the filter bar, the quick search over the panel's foot, the pickers, the Go to
folder dialog and its completion list, the favourite tabs and their `+`, a greyed tab, the linked panels' mark, in the
light and the dark appearance of macOS. **Anything else stops the list**: written beside what was expected, decided
with the user before the next act.

Beside the acts: the keys pressed by the user on the real keyboard (`⇧⌘.`, `⌘F`, `⌘[`, `⌘]`, `⇧⌘G`, `⌘B`, `⌃⌘T`,
`⌘\`, `⌘U`, `⌥⌘↓`, `⌥⌘→`, `⌃⌘L`, `⌥↓`), each written as it reached the app or not, in both presets (the classic one's
`⌥F1` and `⌥F2` too); and Finder's parity where the user asks it (Go to folder's refusals and its words).

### 3. The end

After S3: the act folder goes (the user deletes it, or the shell of the controller removes the folder the check made),
the image is detached and removed; the user turns the switch off.

In the global plan's `readme.md`, "Conclusions": what was built, in how many commits; what the agent could and could
not do by the tools; the acts' results; the measured cost of `session.json`; what was **not** tried; what the user has
still to look at. In each plan's `readme.md` its own. The plan is ✔️ done only when the user has looked; until then its
row stays 🔨 in progress. The branch's squash-merge into `main` is the controller's, after the user's yes
([`../../../workflow.md`](../../../workflow.md)).

## Tests

None new, but one per defect found.

## Checks

- "Before the acts" above; after the last change `npm run pre-push` again, on the branch's last commit
- `git diff main` read once for a path, a volume's name, a UUID, a favourite's name of the user's, a product's name:
  none
- `hdiutil info` names none of the check's images; nothing of the check is left on the Mac

## Docs

Every file above.

## Commit

`docs(docs): plan 010 — the check with the user, and the conclusions`

## Pre-flight

- Listed in the SDD task list as the controller's (never dispatched to an implementer).
- The measurement of `session.json`'s cost falls here only if 06/02 could not make it without the app (ruling C12).
- 07/01's check of a stick's UUID against `diskutil info` is made here too, with the user's yes, if it was not made at
  07/01.
- The disk image of `NV-10` is the check's own (`hdiutil create`), confirmed with the user before the acts start.
