# 010/08/01 — The cases

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** sandbox, e2e, ui

The case file `navigation.toml` made whole: every behaviour of plans 01 to 07 that a sandbox can hold, negatives first,
written once by the runner and played again by an agent; and the navigation's screens on the mocked core, driven by the
keyboard alone, with their screenshots. Nothing of the engine changes here: a defect found is a `fix` commit of its
own, with its test, before this one. The design: [`../00-design.md`](../00-design.md), "Test doubles and fixtures",
"Tests by plan" 8; the user's decisions 5, 7, 9 to 11 and 13 to 15; agent's calls 4, 11, 14, 18.

**After this step** `the_navigation_cases_hold` holds every case below, the agent's run of the file gives its golden,
and the six Playwright specs pass with their screenshots looked at.

## Consumes

- 01/04: `fixtures/sandboxes/navigation.toml` and its first cases, the steps `filter` and `quick-search`,
  `the_navigation_cases_hold`, `navigation` in `CORE_FEATURES` and `TESTED`.
- The steps and lines the other plans made (each step whose event a golden records wrote its line in
  `crates/e2e/tests/it/lines/mod.rs`: `linked-changed` 03/02, `picker-changed` 05/03 and 07/04, `favourites-changed`
  07/03; `folder-completions` is in no golden; each step that added a command or a step kind wrote its arm of the
  replay in `app/ui/e2e/sandbox-cases.ts`):
  02/01 (`go-back`, `go-forward`, `core.history.gone`), 02/02 (`open-*`, `SandboxRoot::applications()`), 02/03
  (`show-recent`, `clear-history`), 03/01 and 03/02 (`swap-panels`, `mirror-panel`, `open-in-other`, `toggle-linked`,
  `linked-changed`), 04/01 and 04/02 (`go-to-folder` answered by `answer` with `folder`, `folder-completions`), 05/01
  to 05/03 (`picker-changed`, the step `pick { label, other }`), 07/03 to 07/05 (`favourites-changed`,
  `add-favourite`, the favourites picker, the removal by the app's delete), and the runner's `plug-disk` and
  `unplug-disk` (plan 022).
- As built: the sandbox's steps (`open`, `parent`, `cursor`, `key`, `command`, `answer`, `run`, `setting`,
  `open-zone`), `assert_feature`, `run_feature_with(.., Driver::Agent)`, `openBrowse`, `answering`, `pushEvent`.

## Files

- `fixtures/sandboxes/navigation.toml`, `fixtures/sandboxes/golden/navigation.{txt,json}`.
- `app/ui/e2e/{filters,history,go-to-folder,pickers,favourites,both-panels}.spec.ts` (new; the two that an earlier
  step wrote, if any, are completed), `app/ui/e2e/fixtures/navigation.ts` (new: snapshots with a filter, a picker,
  favourites, the link on), `app/ui/e2e/screenshots/…` (their images).
- `app/ui/e2e/sandbox-cases.ts`, `app/ui/e2e/sandboxes.spec.ts` only where a step kind of the case file is not yet
  replayed or listed as the runner's own.

## Produces

### The case file

The file keeps 01/04's cases and those the steps of 02 to 07 wrote; this step adds what is missing so that it holds at
least the cases below, each in its own `home/<case>/` tree. Names are as written; the kind is the block they sit in.

**Negative**, first:

| Case | What it holds |
| --- | --- |
| back at the start does nothing | `key [ command` on a fresh panel: no event but the step's |
| back skips a folder deleted meanwhile and forgets it | open `a`, `b`; up twice; `b` to the Trash by `run file-operations.trash` (`answer confirm`); `key [ command` lands on `a` |
| back with every folder gone says so and stays | `open-failed … reason=core.history.gone()`, the folder unchanged |
| a missing place fails as an open | `command open-downloads` with no `home/Downloads`: `open-failed` |
| go to folder refuses an empty text, another user's home, an address and a path outside every disk | `command go-to-folder`; `answer confirm` with `folder` `""`, `~root`, `smb://x`, `/nowhere`: each `refused invalid-fields folder=core.field.problem.go-to.*`; `answer cancel` |
| a path that names nothing asks again with its problem | `answer confirm` `folder = "~/<case>/nope"`: asked again with `core.field.problem.go-to.missing` |
| open in the other panel refuses a file | `cursor` on a file; `command open-in-other`: refused with the core's `NotAFolder` |
| linked navigation turns off where the other has no such folder | `command toggle-linked`; `open` a folder the other lacks: `linked-changed linked=false reason=core.linked.off(name=…)` |
| a pick without a list is refused | `pick` with no picker open: refused `no-picker` |
| a folder gone is shown missing and refused when picked | `command show-history`; the folder deleted; the item `missing`; `pick` it: refused `place-missing` |
| a favourite whose folder the app deletes is removed with a notice | `key t control,command` (`add-favourite`), `answer confirm`; the folder to the Trash: `favourites-changed … removed=core.favourites.removed(names=…)` |
| a favourite on a volume taken away stays greyed | a favourite of a disk zone; `unplug-disk`: its tab `available=false`; `plug-disk`: `available=true` |

**Positive**:

| Case | What it holds |
| --- | --- |
| back and forward return with the cursor on the folder left | open `a`, `b`; `key [ command`, `key ] command` |
| recent folders list both panels' folders newest first | folders opened in both panels; `command show-recent`: the picker's items in that order |
| each place opens its folder and the root is the disk's root | `command open-home`, `open-desktop`, `open-documents`, `open-applications` (the fixture folder), `key \ command` |
| go to folder takes a tilde, a relative path and a file | `folder = "~/<case>/a"`; `folder = "b"`; `folder = "~/<case>/a/x.txt"`: the cursor on `x.txt` |
| swap, mirror and open in the other panel | `key u command`; `key ArrowDown option,command`; `key ArrowRight option,command` |
| linked panels walk in, up and to the root together | two trees of the same names; `toggle-linked`; `open`, `parent`, `key \ command` |
| places list the disks then the Mac's folders; a disk picked opens as its tab | `command show-places`; `pick` a disk zone (decision 11) |
| a favourite is added by its name, picked, and both panels set both | `key t control,command` (`add-favourite`), `answer confirm` with `name`; `command show-favourites`, `pick` by its label; `command add-favourite-both`, `answer confirm`, picked |
| a rename by the app carries the favourite | `run file-operations.rename` of the favourite's folder: the tab follows |
| the filters, quick search and hidden files | 01/04's positive cases |

The favourites' name dialog is the user's (`AskedBy::Favourites`): in the agent's run its `answer confirm` is left to
the user, as the runner leaves any answer the agent may not give (ruling C21), and the agent's run plays
`add-favourite`, `add-favourite-both`, `clear-history` and `toggle-hidden` as the user's (`not-exposed`). No case seeds
`favourites.json`: every favourite of the file is added by its case. Typing in a picker (a letter after a typed text)
has no sandbox step: it is held by 05/01's engine test and `pickers.spec.ts`.
History kept between launches has no case here: a sandbox has no restart; it is held by the engine's and the store's
tests of plan 06 and by `docs/test-cases/navigation.md` (08/02).

### The screens (Playwright, the mocked core, the keyboard alone)

Each spec in `describe('negative cases')` then `describe('positive cases')`, as the other specs; each screenshot looked
at before it is committed.

- `filters.spec.ts` — negative: "Escape in the quick filter clears it and gives the focus back", "a mask that does not
  parse stays in its dialog"; positive: "⌘F opens the bar with the focus and filters as typed" (screenshot
  `filter-bar`), "the mask's chip clears the mask", "quick search shows its text and says when nothing holds it"
  (screenshot `quick-search`).
- `history.spec.ts` — negative: "back at the start sends go_back and nothing moves", "the history's missing folder is
  greyed and said"; positive: "⌘[ and ⌘] send go_back and go_forward", "⌥↓ opens the panel's history" (screenshot
  `history-picker`).
- `go-to-folder.spec.ts` — negative: "a refused path stays in the dialog with its problem", "a completion for another
  text is dropped"; positive: "⇧⌘G asks with the folder proposed", "Tab takes the common start of the completions"
  (screenshot `go-to-folder`).
- `pickers.spec.ts` — negative: "a missing item is greyed and not picked", "Escape leaves a group, then closes";
  positive: "a letter picks", "⌘ with the letter picks for the other panel", "typing filters the places" (screenshot
  `places-picker`).
- `favourites.spec.ts` — negative: "a favourite whose volume is away is greyed and inert", "the name dialog refuses an
  empty name"; positive: "+ asks the name with the folder's name selected" (screenshot `favourite-add`), "a
  favourite tab opens its folder", "a group's tab opens its items" (screenshot `favourite-tabs`).
- `both-panels.spec.ts` — negative: "open in the other panel on a file is refused with its notice"; positive: "⌘U
  sends swap_panels", "⌥⌘↓ sends mirror_panel", "⌃⌘L marks both panels linked" (screenshot `linked`).

## Tests

The case file and the six specs above; `the_navigation_cases_hold` and
`every_sandbox_case_played_by_an_agent_gives_its_golden` over it. A defect found: its own `fix` commit first, with a
test that fails before the fix.

## Checks

- `npm run sandbox -- navigation` builds its tree in `sandbox/navigation` and nothing outside it
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the golden of `navigation` read whole (every other golden unchanged), then
  `npm run test:e2e:core`
- `npm run test:e2e:update --workspace app/ui`, every new image looked at; then `npm run test:e2e:ui`
- `npm run lint`, `npm run knip`

## Docs

None: 08/02 writes the testing doc's lines for the case file and the specs.

## Commit

`test(e2e): the navigation cases whole, played by an agent too, and its screens`

## Pre-flight

- Nothing of the engine, the runner's steps or the lines changes here (each was its own step's); a missing line or
  step found here is a `fix` commit of its own first.
- `every_sandbox_case_played_by_an_agent_gives_its_golden` holds with the steps left to the user listed in the agent's
  report (`left_to_user`), as for the other case files.
- No case touches `/Applications`, `/Volumes` or the real data folder: `open-applications` opens the sandbox's
  `home/Applications`, the disks are the runner's fakes (`plug-disk`, `unplug-disk`).
