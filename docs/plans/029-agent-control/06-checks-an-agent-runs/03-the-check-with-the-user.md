# 029/06/03 — The check with the user

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-16 · **Modules:** docs

The last step of the global plan: a release build, the bridge in the agent's configuration, the user's two switches
turned on, and `docs/test-cases/volumes.md` run by the agent through the tools, the user answering at each stop in the
chat and each destructive question in the window. Then the conclusions of plans 029 and 022 and the user's look. The
design: [`../00-design.md`](../00-design.md), "How a hand check is written so an agent can run it", "Risks" (the
bundle, the temporary folder, long runs); decision 8.

## Who does what, and where the agent stops

**This step is the controller's, with the user at the Mac. It is never given to an implementer.** An implementer's
agent never starts the app, connects to it, attaches an image or touches a disk.

- The stops S1 to S4 of `volumes.md` are asked in the chat, and the controller **waits for a yes in the user's own
  words** at each; a yes to one is not a yes to the next, nor to another disk.
- Every destructive answer (a Replace, a Resume, the Confirm of a delete to the Trash, a permanent delete, the protected
  question's yes) is the user's, clicked in the window: the controller says in the chat which act waits for it. The
  agent never tries an answer whose `agentMay` is false.
- **The SSD**: nothing writes to it before S2's yes, which includes the user's word that a fresh backup is made; its
  cable is never pulled; `VO-16` is on an image, never on it.
- No label, serial number, maker, model or file name of the user's goes to the repository, a commit or a report.

## Consumes

Every step before it; `docs/test-cases/volumes.md` (06/01); the docs checked (06/02).

## Files

- `docs/plans/029-agent-control/readme.md` and each plan's `readme.md` — the conclusions, the statuses;
  `docs/plans/README.md` — the row, once the user has looked.
- `docs/plans/022-volumes/readme.md`, `docs/plans/022-volumes/06-cases-and-docs/readme.md` — the results of 022's acts
  run here, beside those run by hand; 022's status stays as the user decides (its acts 26 to 28 are the user's, by
  hand, outside this step).
- `docs/test-cases/README.md` — the first column of "Results" (`0.1.0`).
- `docs/known-issues/`, `docs/deferred/` — what was found and is lived with or postponed.
- `crates/…`, `app/…` — only a defect found, fixed in a commit of its own before this one, with a test on a fake that
  fails first; the list goes on from the first act the fix touches.

## Produces

### 1. Before the acts (no yes needed)

- `npm run pre-push` on the branch's last commit; `npm run build`.
- The bundle: `Contents/MacOS/commander-control-bridge` is there and signed with the app (`codesign -dv --verbose=2`
  of both, the same identity; `codesign --verify --deep --strict` of the app). If Tauri did not put it there, the way
  round of the design's "Risks" (`bundle.macOS.files`) is a fix of its own, as above.
- The app started from the built bundle. Its socket is in the user's temporary folder only once the user turns the
  switch on; the bridge started with the switch off ends with its line and exit code 2 (seen once, by the shell).
- The agent's configuration names the bundle's bridge (the line of `docs/testing.md`); it is read by a new session of
  the agent, which runs the rest of this step. If the agent's temporary folder is not the app's, the bridge's line
  names the path it looked at, and `--socket` is the way round (design, "Risks").
- `volumes.md`'s "Setup": the act folder, its manifest, the images; the user's two switches; `read_window()` and
  `read_trace()` as it says.

### 2. The acts

`volumes.md` in its order: on the images, then the FAT stick after S1, then the SSD after S2, then the speeds. Each
row's "Read and expect" is held against what the tools read; "The user looks" is asked in the chat. **Anything else
stops the list**: it is written beside what was expected, and the controller decides with the user. **An old or a
source file that is not whole stops the check for good**: nothing more is written to a disk until the user and the
controller have decided.

Beside the acts, written as they come: how the session went (the mark and the list of the window, as the user saw
them; a refusal of `needs-the-user` the agent met; a wait that ended by its limit; a command that answered `running`),
and what the journal showed that the report did not.

### 3. The end

After S4: the `Commander` folders go (the user deletes them, or the app's delete runs and the user clicks its
permanent-delete question: the agent never answers it), the images are detached and removed, the act folder goes; each
disk is ejected by `run_command(R, "eject-zone")` as its last act, only after the user's yes at S4; no cable is pulled
while a disk is listed. The user turns the
switches off, or quits; no socket is left in the temporary folder (`ls`).

In the global plan's `readme.md`, "Conclusions": what was built, in how many commits; what the agent could and could
not do by the tools in a real check; the acts' results, the speeds; the journal's cost (05/02); what was **not** tried;
what the user has still to look at. In each plan's `readme.md` its own. In 022's readme the results of its acts run
here. The plan is ✔️ done only when the user has looked; until then its row stays 🔨 in progress.

## Tests

None new, but one per defect found.

## Checks

- "Before the acts" above; after the last change `npm run pre-push` again, on the branch's last commit
- `git diff main` read once for a label, a file name of the user's, a maker, a model, a serial number, a product's name:
  none
- `hdiutil info` names none of the check's images; nothing of the check is left on either disk; no socket in the
  temporary folder's `childhood-commander`

## Docs

Every file above.

## Commit

`docs(docs): plan 029 — the check run by the agent with the user, and the conclusions`
