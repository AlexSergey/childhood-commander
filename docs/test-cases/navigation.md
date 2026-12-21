# Navigation

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-21 · **Modules:** docs

Plan [010](../plans/010-navigation/readme.md) on a real Mac, in the form of [testing](../testing.md), "Checks by hand":
an agent runs the acts through the tools, with the user at the Mac for what is the user's own (hidden files, the
favourites, the history's setting, quick search typed on the keyboard, the quits). The area's prefix is `NV`. Nothing
here names a folder, a disk or a favourite of the user's: the check makes its own, in a place the user names, and every
favourite it makes begins with `NV`.

`tool(…)` is a call of that tool; `L` and `R` are the panels `left` and `right`. Arguments follow the order of the
tool's schema. `<…>` is read from the window first (a question's `id`, a field's `id`, a tab's name). "The act folder"
is `NV/` of the setup. To show it, `run_command(L, "go-to-folder")` and `answer(<id>, "confirm", values { <the folder
field>: <its path> })`. The window's notice line is not read by a tool: what it says is for the user's eyes.

**Setup** (no yes needed):

1. `npm run build`; the app started from the built bundle; the bridge in the agent's configuration, the agent's session
   started after it.
2. The user turns on "Let an agent control this window" (Help menu). `read_window()`: `agent.place` `real-disk`.
3. The user says how "Show hidden files" and "Keep the history between launches" are set now (settings, Panels), which
   is noted for the end, and turns both on; the panels are not linked (`read_window()`: `linked` false).
4. shell: the act folder, in a place the user names: the folders `a/b/c/`, `same/x/`, `same/lone/`, `other/x/`,
   `fav/one/` and `fav/two/`; the files `.dot.txt`, `flagged.txt` (marked hidden: `chflags hidden`), `report.txt` and
   `notes.md`.
5. shell: two disk images of our own beside it, `first.dmg` and `second.dmg`, of 50 MB and of one volume name
   (`hdiutil create -size 50m -fs HFS+ -volname NVDISK`); the first attached, with the folder `inside/` made in it.
6. L and R show the act folder.

**Stops**:

| Stop | Before | What is asked |
| --- | --- | --- |
| S1 | `NV-08` | the app is quit and started again twice, by the user, and "Clear history" empties the user's own back, forward and recent folders; now? |
| S2 | `NV-10` | our two images are detached and attached again; go? It covers every act of `NV-10` |
| S3 | the end | may the act folder and the two images be removed? |

macOS may ask the user for the access to the Desktop, Documents or Downloads folder the first time `NV-05` opens it: the
user answers as they like, and a refusal is a folder that cannot be read, not a failed act.

**The acts**:

| # | Stop | Who | Do | Read and expect | The user looks |
| --- | --- | --- | --- | --- | --- |
| NV-01 a | — | agent | `read_window(L)` | `.dot.txt` and `flagged.txt` in the rows, `hidden` true; `filter.leftOut` 0 | none |
| NV-01 b | — | agent | `run_command(L, "toggle-hidden")` | refused `not-exposed`; the rows as before | none |
| NV-01 c | — | both | the user presses `⇧⌘.`; `read_window()` | both files gone from the rows of L and of R; `filter.leftOut` 2; the status says "2 not shown" | the check at View › Show hidden files goes |
| NV-01 d | — | both | the user chooses View › Show hidden files | as `a` | both files dimmer than the others |
| NV-02 a | — | both | `filter(L, "rep")` | L's rows: `..` and `report.txt`; `filter.quick` `rep`, `leftOut` 7; R as it was | the bar over L with the text and "7 not shown" |
| NV-02 b | — | agent | `open_parent(L)`; `run_command(L, "go-back")` | in the act folder again, `filter.quick` null: the quick text went when the folder was left | none |
| NV-02 c | — | both | `run_command(L, "filter-by-mask")`; `answer(<id>, "confirm", values { <the mask field>: "*.md" })`; `open(L, "a")`; `open_parent(L)` | the four folders and `notes.md`, `leftOut` 3; `filter.mask` `*.md` in `a` too | the mask's chip with its × |
| NV-02 d | — | agent | `run_command(L, "clear-filters")` | `filter`: `quick` null, `mask` null, `leftOut` 0 | none |
| NV-03 a | — | both | the user clicks a row of L and types `rep` on the keyboard, with no field open; `read_window(L)` | `cursor` on `report.txt`; every row still there | the text over the panel's foot, gone about a second after the last key |
| NV-03 b | — | both | the user types `zzz`; `read_window(L)` | `cursor` still on `report.txt` | "No name holds “zzz”" |
| NV-03 c | — | both | the user types `rep-`, then at once holds Backspace until the text is gone and a second longer; `read_window(L)` | L in the act folder still, no question open | "No name holds “rep-”", no dialog for a mask |
| NV-04 a | — | agent | `open(L, "a")`; `open(L, "b")`; `open(L, "c")`; `run_command(L, "go-back")` twice; `run_command(L, "go-forward")` | `b` with the cursor on `c`, then `a` with the cursor on `b`, then `b` | none |
| NV-04 b | — | both | `open(L, "c")`; `open_parent(L)`; shell: `rmdir` of `a/b/c`; `run_command(L, "show-history")`; `read_window()` | `picker.kind` `history`, `picker.panel` `left`; the item `c` with `state` `missing`, `b` with `current` true | the list in place of L's rows; `c` greyed, "Not there now" |
| NV-04 c | — | both | `pick("c")`; then the user presses Escape | refused `place-missing`, the list still open; after Escape `picker` null | "This folder is not there, or its disk is not connected." |
| NV-04 d | — | agent | `run_command(L, "go-back")` | in `a`: `c` was passed over | none |
| NV-04 e | — | both | `run_command(L, "show-history")`; the user presses `⌘⌫`, then `F8`; `read_window()`; the user presses Escape | `picker` still open, no question, `b` still in `a` | the list stays; no Trash dialog |
| NV-05 a | — | agent | in turn on L: `open-home`, `open-desktop`, `open-documents`, `open-downloads`, `open-applications`, `open-root`, each by `run_command` | the last name of `folder` after each is that folder's; after `open-root` the root of the Mac's disk | none |
| NV-05 b | — | both | `run_command(L, "show-places")`; `read_window()`; `pick("NVDISK")` | the zones in the tabs' order, then Home, Desktop, Documents, Downloads and Applications, each with its letter; after the pick L in the image's root, `inside` in it | the letters before the names |
| NV-06 a | — | agent | L in the act folder; `run_command(L, "go-to-folder")`; `answer(<id>, "confirm", values { <the folder field>: "a/b" })`; then the same with `~` | L in `b` of the act folder; then in the home folder | none |
| NV-06 b | — | agent | L in the act folder by its path; the dialog again with `report.txt` | the act folder, `cursor` on `report.txt` | none |
| NV-06 c | — | both | the dialog with `smb://nowhere`, then `nothing-here`, then `answer(<id>, "cancel")` | each time the question stays or is asked again with the text; its field's problem "Addresses of servers are not opened here yet.", then "No folder at this path."; after the cancel L as it was | both problems under the field, as Finder would refuse them |
| NV-06 d | — | user | `⇧⌘G`; the act folder's path typed with a `/` at its end, then `f`, then Tab; Escape | none | the folders under the field as it is typed; Tab writes `fav/` |
| NV-07 a | — | agent | L in `same`, R in `other`, by `go-to-folder`; `run_command(L, "swap-panels")` twice | L in `other` and R in `same`, then as before | none |
| NV-07 b | — | agent | `run_command(L, "mirror-panel")`; `run_command(R, "go-back")`; `put_cursor(L, "x")`; `run_command(L, "open-in-other")`; `run_command(R, "go-back")` | R in `same`; in `other`; in `same/x`, L still in `same`; in `other` | none |
| NV-07 c | — | both | `run_command(L, "toggle-linked")`; `open(L, "x")`; `open_parent(L)` | `linked` true; both panels in their `x`; both back, the cursors on `x` | "Linked" on both panels |
| NV-07 d | — | both | `open(L, "lone")` | L in `lone`, R still in `other`; `linked` false | "The panels are no longer linked: the other has no folder “lone”." |
| NV-08 a | S1 | both | L and R in the act folder, by `go-to-folder`; `open(L, "a")`; `open(L, "b")`; `open(R, "same")`; `activate_panel(R)`; the user quits and starts the app and turns the agent's switch on; `read_window()`; `run_command(L, "go-back")` | L in `b`, R in `same`, `active` `right`; after the back L in `a` | the panels where they were |
| NV-08 b | S1 | both | the user turns off "Keep the history between launches" (settings, Panels), quits and starts the app and turns the switch on; `read_window()`; `run_command(L, "go-back")`; `run_command(L, "show-recent")` | L in `a` and R in `same`, as before the quit; nothing moves; `picker.items` empty | "Nothing here" |
| NV-08 c | — | both | the user presses Escape and turns the setting on; `open(L, "b")`; `run_command(L, "go-back")`; `open(L, "b")`; `run_command(L, "show-history")`; the user chooses Go › Clear history; `read_window()`; `run_command(L, "go-back")` | the first back goes to `a`; after Clear history `picker` null and L stays in `b` | the list closes |
| NV-09 a | — | both | L in `fav/one`; the user clicks `+` at the right end of L's row of tabs and names it `NV one`; `read_window()` | `favourites` has `NV one`, `kind` `folder`, `available` true | the dialog with the folder's name selected; the new tab, marked as the one shown |
| NV-09 b | — | both | R in `fav/two`; the user chooses Go › Add both panels to favourites, named `NV both`; `run_command(L, "open-root")`; `run_command(R, "open-root")`; the user clicks the tab `NV both` | `kind` `both`; after the click L in `one`, R in `two` | none |
| NV-09 c | — | both | the user presses `⌘B`, then `⇧⌘N` for a group `NV group`, drags `NV one` onto it and gives the group a letter with `⌃⌘` and the letter; Escape; `run_command(L, "show-favourites")`; `pick("NV group")`; `read_window()`; `pick("NV one")` | the group with its letter; `picker.group` `NV group` with one item, `NV one`; after the pick L in `one` | the drag; the group's tab and its menu |
| NV-09 d | — | agent | L in `fav`; `put_cursor(L, "one")`; `run_command(L, "file-operations.rename")`; `answer(<id>, "confirm", values { <the name field>: "one-renamed" })`; `run_command(L, "show-favourites")`; `pick("NV group")`; `pick("NV one")` | L in `one-renamed` | none |
| NV-09 e | — | agent | L in `fav`, R in `other`; `put_cursor(L, "one-renamed")`; `run_command(L, "file-operations.move")`, confirmed; `wait_until("operation-ended")`; `NV one` picked as in `d` | L in `one-renamed` of `other` | none |
| NV-09 f | — | both | L in `other`; `put_cursor(L, "one-renamed")`; `run_command(L, "file-operations.trash")`; the user confirms in the window; `wait_until("operation-ended")`; `read_window()` | `NV both` gone from `favourites` (one of its two folders went); `NV group` still there, empty | "Removed from favourites, as the folder is gone:" with `NV one` and `NV both` |
| NV-10 a | S2 | both | L in `inside` of the image; the user adds it as `NV disk`; `run_command(L, "open-root")`; shell: `hdiutil detach` of the first image, by the mount point `hdiutil info` gives for `first.dmg`, never `-force` (a refusal ends the act); `read_window()`; the user clicks the tab | `available` true, then false; the click moves nothing | the tab greyed |
| NV-10 b | — | both | shell: `second.dmg` attached alone; `wait_until("zones-changed")`; `read_window()` until it shows the disk | a zone `NVDISK`; `NV disk` still in `favourites`, `available` false a few seconds later at most (once macOS has told the volume's UUID): the volume of the same name is another one | the tab still greyed, no notice |
| NV-10 c | — | both | shell: the second detached the same way, the first attached; `read_window()` until it shows the disk; `run_command(L, "show-favourites")`; `pick("NV disk")` | `available` true; L in `inside` | the tab as before |

**The end**: the user removes the favourites that begin with `NV` (a tab's right-click, Remove). After S3 the panels
leave the image and the act folder (`open-home`), shell: both images detached (as in `NV-10 a`) and removed, the act
folder removed, and what `NV-09 f` put in the Trash is the user's to empty. The two settings go back to what the setup
noted.
