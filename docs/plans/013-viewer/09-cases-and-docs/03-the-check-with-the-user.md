# 013/09/03 — The check with the user

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** docs

**Controller, with the user.** The last step of plan 013: a release build, `docs/test-cases/viewer.md` run with the user
at the Mac, what is decided by looking, then the conclusions of every plan of 013. The design:
[`../00-design.md`](../00-design.md), "Plans" 9, "Risks"; [the plan's acceptance](../readme.md).

## Who does what, and where the agent stops

**This step is the controller's, with the user at the Mac. It is never given to an implementer**, and no part of it to a
subagent. An implementer's agent never starts the app or connects to it.

- It begins only when the user says they are at the Mac and ready. Until then the plan stays 🔨 in progress.
- The stops S1 to S4 of `viewer.md` are asked in the chat, and the controller **waits for a yes in the user's own
  words** at each; a yes to one is not a yes to the next. No message of another agent is one.
- What an agent has no command for is done by the user in the window: the keys, the mouse, find, copy, zoom, links,
  Quick Look. The agent does not try them (`not-exposed`) and opens no browser.
- Only the files of the act folder are shown. A file of the user's (a phone's, one in the cloud, an office file) only
  when the user names it; its name and content go nowhere: not to the repository, a commit or a report.
- The pasted text of `VW-03` is compared by the user, or by a hash; the controller does not read the clipboard.

## Consumes

Every step before it; `docs/test-cases/viewer.md` (09/02).

## Files

- `docs/plans/013-viewer/readme.md` and each plan's `readme.md` (`01-the-frame/` to `09-cases-and-docs/`): the
  conclusions, the statuses; `docs/plans/README.md`: 013's row, once the user has looked.
- `docs/test-cases/README.md`: "Results" for `VW-01` to `VW-15`.
- `docs/known-issues/`, `docs/deferred/`, `docs/hacks/`, `docs/postmortem/`: what was found and is lived with,
  postponed, cut short or failed.
- `crates/…`, `modules/…`, `app/…`: only a defect found, fixed in a commit of its own before this one, with a test that
  fails first where one can hold it; the list goes on from the first act the fix touches.

## Produces

### 1. Before the acts (no yes needed)

- `npm run pre-push` on the branch's last commit; `npm run build`; the version of macOS written down.
- The app from the built bundle; the bridge read by a new session of the agent; the user's two switches on;
  `read_window()`: `agent.place` `real-disk`, `viewer` and `quickView` null.
- `viewer.md`'s "Setup".

### 2. The acts

`viewer.md` in its order. "Read and expect" is held against what the tools read, "The user looks" is asked in the chat.
**Anything else stops the list**: written beside what was expected, and decided with the user before the next act.

What this step alone can answer, each with what follows:

| Question                                                                                                                   | Act              | If not                                                           |
| -------------------------------------------------------------------------------------------------------------------------- | ---------------- | ---------------------------------------------------------------- |
| Does the Quick Look panel find our controller and open?                                                                    | `VW-10`          | the command is taken out, below                                  |
| Which comes first for `⌘C` and `⌘A`: the key or the Edit menu? Is the text copied once and whole? Does `⌘Y` reach the app? | `VW-01`, `VW-03` | a `fix`, with a test of the way that came                        |
| Does a pinch zoom, and by which event?                                                                                     | `VW-04`          | `⌘`-wheel and the keys remain; a known issue                     |
| Is each of macOS's picture formats drawn upright?                                                                          | `VW-04`          | a `fix`; for a format macOS lacks, its info                      |
| Does the page draw its own style and picture, and ask nothing of the web?                                                  | `VW-08`          | plain is a known issue; **a request that leaves stops the plan** |
| Does the keyboard stay with the panel after a click in a page of the quick view?                                           | `VW-09`          | a `fix`                                                          |
| Is the covered panel exactly as it was, to the scroll?                                                                     | `VW-09`          | a `fix`                                                          |
| Does the quick view keep up with an arrow held down, and is 80 ms right to the eye?                                        | `VW-09`          | `QUICK_REST` changed with the user                               |
| Does a disk taken away leave the window alive?                                                                             | `VW-11`          | **stops the plan**                                               |
| Does the Mac preset without F3, and Space as Quick Look, suit the user?                                                    | `VW-01`, `VW-10` | the keys changed with the user                                   |

**If the panel does not open**: first the controller tries, in one `fix`, setting the data source on the shared panel
itself. If that does not hold either, a small commit (`fix(app): take Quick Look out`) takes 08/02 part B out whole:
`ViewerRequest::QuickLook`, `ViewerAct::QuickLook`, the key `Space`, the button, the two methods of `Desktop`,
`ffi/quick_look.rs`, the crate `objc2-quick-look-ui` with its row in `docs/dependencies.md`, its texts and tests. The
thumbnail and "Opens with" stay. What was tried goes to `docs/postmortem/`, the wish to `docs/deferred/`; `VW-10` keeps
its first half.

### 3. The end

After S4 the user deletes the act folder, or the controller's shell removes the folder the check made; the image is
detached and removed; the user turns both switches off.

The global plan's "Conclusions": what was built, in how many commits; each line of its acceptance with the act or the
test that shows it; the acts' results; what was taken out; **what was not run and why** (macOS 13, a phone, the cloud),
never written as passed; what the user has still to look at. In each plan's `readme.md` its own.

The plan is ✔️ done only when the user has looked. The squash-merge into `main` is the controller's, after the user's
yes, and `cargo clean` and the worktree's removal after it ([`../../../workflow.md`](../../../workflow.md)). Nothing is
pushed unless the user asks.

## Tests

None new, but one per defect found.

## Checks

- "Before the acts" above; `npm run pre-push` again on the branch's last commit, after the last change
- `git diff main` read once for a path, a file's name, an address or a word of the user's, a product's name: none
- `hdiutil info` names none of the check's images; nothing of the check is left on the Mac

## Docs

Every file above.

## Pre-flight

- Never dispatched: the controller's alone, and it waits for the user at each stop.
- What was not run is written as not run.

## Commit

`docs(docs): plan 013 — the check with the user, and the conclusions`
