# 013/09/02 — The docs

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** docs

The docs read against the code of the whole plan, and the two pages only its end can write: the restriction "A shown
file is untrusted", begun by 02/01 and 07/02 and finished here, and the checks by hand. Then `npm run pre-push`. The
design: [`../00-design.md`](../00-design.md), "Docs changed by the plan", "The view channel", "Risks".

**After this step** `docs/` says how the viewer is built, what keeps a hostile file harmless and which test holds each
part, and what a person must still look at in a real window.

## Consumes

Every step of 01 to 08 and 09/01, as committed. Each wrote its own lines ("Docs"); this step reads them together against
the code, writes what lies across plans, and adds no second account of the same thing.

## Files

- `docs/architecture/README.md`, `docs/restrictions/{README.md,privacy.md}`, `docs/dependencies.md`, `docs/testing.md`.
- `docs/restrictions/shown-files.md` (begun by 02/01), `docs/test-cases/viewer.md` (new), `docs/test-cases/README.md`.
- `docs/deferred/README.md` (`remote-images.md` came with 07/02), `docs/ideas/README.md`, `docs/known-issues/`.
- `CLAUDE.md`: only its list of crates in "Repository map".

## Produces

### The architecture

Checked, name by name, by a search of the code before it is written (`rg -n '<name>' crates modules app`):

- "Crates": `commander-content`, `commander-markdown`, `commander-html`; what changed in core, engine, system, macos,
  testing.
- The viewer: the request and the view, a session and its worker, the way a file is read in parts with its stamp, the
  modes, the index and the search, the quick view, what ends a session, a disk that does not answer.
- The view channel: the address, the token, what each kind of session serves, the two policies, the hook.
- "Events and commands": `viewer`, `read_viewer_text` (**the count of commands, 63, in two places**), `viewer-changed`,
  `quick-view-changed`, `Snapshot`'s `viewer`, `quickView`, `viewerKeymap`; the two contexts of the keymap.
- The threads' table: `commander-viewer`, `commander-viewer-index`, `commander-viewer-find`, `commander-quick-view`,
  `commander-view`, each with who starts it, what ends it and how many there may be.
- "UI": `kit.Viewer`, its bodies, the frame's slot, `PanelProps.cover`, the logic's hooks. "Settings": the section
  Viewer.

### `docs/restrictions/shown-files.md`: "A shown file is untrusted"

In the folder's form (Rule, Why, Enforced by), one entry each, **with the test's own name found in the code**:

| Entry                                   | Rule                                                                                                                                                                                                                           | Held by                                                                       |
| --------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------- |
| The viewer only reads                   | it writes, renames and deletes nothing, runs nothing and downloads nothing unasked                                                                                                                                             | the port's four reads are all it has; `viewer.toml` leaves the tree unchanged |
| No script of a file runs                | three barriers, each enough alone: `make_safe`, the policy, the sandboxed frame                                                                                                                                                | 07/01's and 07/02's tests of each alone                                       |
| Nothing is asked of the network         | no picture, style, font or address of a file is loaded; what CSS asks for is stopped by the policy alone, and `make_safe` alone drops the links that look a name up or connect ahead; a link is opened only after its question | the policy's test, `hostile.html`, 06/03's question                           |
| The channel serves the shown file's own | a token per session, what its kind allows, no `..`, no link out                                                                                                                                                                | 02/01's refusals                                                              |
| The channel is not a way into the app   | the scheme is a local origin of the shell, so no script may run in it and no capability names it; `frame-src view:` holds a frame before the hook is asked, and lint rules keep the UI from navigating the window                                                                                           | `tests/config.rs`, 02/01's table of the hook, 02/01's two tests of the IPC    |
| Every reader is bounded                 | a limit on bytes, depth, nodes, pixels and time; each names its constant                                                                                                                                                       | the limit's test of each                                                      |
| Content stays in the window             | no agent, journal, log or error                                                                                                                                                                                                | 09/01's canary                                                                |

What is **not** held is said too: a fault in a decoder of macOS works in our own process (the idea
`decode-in-a-helper.md`); the Quick Look panel and the system's thumbnail follow macOS's rules, not ours.

The README gets its line. An entry whose test is not found is not written as enforced: the test is written first, in a
`test` commit of its own.

### `docs/restrictions/privacy.md`

- "Local data only": the viewer reads the file shown and those its page names below its own folder; it keeps no copy and
  no list of what was seen; its settings are four and hold no path.
- "The network only for what the user set up": the viewer asks nothing; an address of a file goes to the user's browser
  after a question that shows it whole.
- The clipboard: written only by the user's own Copy in the viewer, never read.

### `docs/test-cases/viewer.md`

**Collected from the steps**: every line under "For 09/02's `viewer.md`" in 01/04 to 08/02 is in one of the cases below;
a line that fits none gets a case. `rg -n "For 09/02's" docs/plans/013-viewer` lists them.

The header, then in the form of [testing](../../../testing.md), "Checks by hand", as `navigation.md` is: the prefix
`VW`, the setup, the stops, one table (`#`, Stop, Who, Do, Read and expect, The user looks). It names no path, file or
address of the user's.

**Setup**: `npm run build`; the app from the built bundle; the bridge; the user's switches "Let an agent control this
window" and "Write a debug journal of operations" on. shell: the act folder `VW/`, in a place the user names: `text/`
(UTF-8, UTF-16, Windows-1251, one line of 5 MB, `big.log` of 2 GB with a known last line), `pictures/` (JPEG with an
orientation, PNG, GIF, WebP, SVG, HEIC, AVIF, TIFF; made by `sips` from a picture of our own where macOS can write it),
`data/` (CSV, JSON, XML), `page/` (the repository's `hostile.html`, a page with a style and a picture beside it, one
with addresses on the web), `doc/` (Markdown with each construct), `system/` (a PDF, an audio file, a video, a font, an
office file, each made by a tool of macOS or named by the user), a link to one of them, an empty folder, a folder of 1
000 small texts.

**Stops**: S1 before a disk image of our own is detached while its file is shown; S2 before a phone is plugged in and a
file the user names on it is read; S3 before a file the user names, in the cloud and not on the Mac, is downloaded; S4
the end: may the act folder and the image go?

| Case    | What only a real window shows                                                                                                                                                                                                                       |
| ------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `VW-01` | F3, `⌘Y`, `1` to `4`, Escape on the real keyboard, in both presets; the focus back in the panel, on the right row                                                                                                                                   |
| `VW-02` | 2 GB: shown at once, the end reached, the scroll bar dragged, find and its cancel, the memory in Activity Monitor before and after                                                                                                                  |
| `VW-03` | the encodings, wrap, the selection by mouse and keys, `⌘A` and `⌘C` **with the native Edit menu**, pasted elsewhere and compared                                                                                                                    |
| `VW-04` | each picture's format, upright; zoom by `⌘`-wheel and by pinch, pan, rotate; a very large one                                                                                                                                                       |
| `VW-05` | through the folder, mark, the slideshow, what is selected after the close                                                                                                                                                                           |
| `VW-06` | the table and the trees: 100 000 rows scrolled, a column sorted, folding                                                                                                                                                                            |
| `VW-07` | the document: highlighting, the outline, a picture beside it, a link inside it and back; a link on the web: its question, Cancel, then Open                                                                                                         |
| `VW-08` | the page drawn with its style and picture and the web's left out; `hostile.html`: nothing happens; **no connection of the app** in the shell's `nettop` or `lsof -i` while both are shown                                                           |
| `VW-09` | the quick view: an arrow held down over the 1 000 files, the panel given back with its folder, cursor and scroll by each way to end; the wheel; the keyboard after a click in a page; a folder's open while it is on; a copy to the folder below it |
| `VW-10` | the thumbnail and "Opens with" of each file of `system/`; the Quick Look panel by Space: it opens, Space and Escape close it, the keyboard is the viewer's again, it goes with the viewer                                                           |
| `VW-11` | S1: the image detached while its file is shown, in full and in the quick view: the window lives, an eject from the app is not held up                                                                                                               |
| `VW-12` | S2: a phone's picture and a large file; the quick view reads no large one. S3: the cloud's file: the quick view does not download it, F3 does                                                                                                       |
| `VW-13` | the light and the dark appearance, a narrow window, VoiceOver's words for the viewer and its tabs                                                                                                                                                   |
| `VW-14` | the agent: `view`, the modes, `next`, `quick-view`; `read_window` and `read_trace` hold no word of a file                                                                                                                                           |
| `VW-15` | macOS 13, when a Mac with it is at hand: `VW-04`, `VW-08`, `VW-10` again; else "not run"                                                                                                                                                            |

The README's "Files" and "Results" get their rows.

### What is left

Read `docs/deferred/`, `docs/ideas/`, `docs/known-issues/` and `docs/hacks/`: what the plan took up is gone from the
ideas; what it left has its file and its row.

## Tests

None new, but one that `shown-files.md` turns out to miss. A doc wrong against the code is fixed in the doc; code wrong
against the design is a `fix` commit of its own, with its test, before this one.

## Checks

- every name the docs give is found in the code; every link of the changed docs resolves
- `docs/dependencies.md` against `cargo metadata --locked` and `app/ui/package.json`: each dependency the plan added is
  there, with the version of the lock files; `npm run check:deny`, `npm run check:machete`, `npm run knip`
- `npm run pre-push` on the step's commit, with its coverage (Rust ≥ 90 % lines); a crate below it is a `test` commit
  first
- `git diff main -- docs` read once for a path, a name or a product that must not be there: none

## Docs

Every file above.

## Pre-flight

- The viewer has four settings, three of 02/04 and the wrap of 03/02: counted again in the code before it is written.
- This step begins no app and connects to none; the checks by hand are 09/03's.
- `viewer.md` names no path, file or address of the user's.

## Commit

`docs(docs): plan 013 — the viewer in the docs, its restriction and its checks by hand`
