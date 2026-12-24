# The viewer

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-24 · **Modules:** docs

Plan [013](../plans/013-viewer/readme.md) on a real Mac, in the form of [testing](../testing.md), "Checks by hand": an
agent runs the acts it has a tool for, and the user does the rest in the window. An agent has no command for the keys,
the mouse, find, copy, zoom, a link or Quick Look (`not-exposed`), so most of the acts are the user's. The area's prefix
is `VW`. Nothing here names a folder, a file or an address of the user's: the check makes its own files, in a place the
user names. A photo of a camera, an office file, a phone's file and one in the cloud are shown only when the user names
them, and neither their names nor their content goes anywhere: not to the repository, a commit or a report.

`tool(…)` is a call of that tool; `L` and `R` are the panels `left` and `right`. "Shown" is `run_command(L, "view")` or
F3 on the row; `viewer` and `quickView` are those of `read_window()`. "The act folder" is `VW/` of the setup.

**Setup** (no yes needed):

1. `npm run build`; the app started from the built bundle; the bridge in the agent's configuration, the agent's session
   started after it. macOS's version is written down.
2. The user turns on "Let an agent control this window" and "Write a debug journal of operations" (Help menu).
   `read_window()`: `agent.place` `real-disk`, `viewer` and `quickView` null.
3. The user says how these are now, which is noted for the end: the settings of the section Viewer, the preset of the
   keys and the keys changed in it, **the confirmation of the Trash, which must be on**, and macOS's own that the acts
   change (the function keys, the appearance, "Increase contrast", "Reduce motion", the keyboard layout).
4. shell: the act folder, in a place the user names:
   - `text/`: one text in UTF-8, UTF-16 and Windows-1251; `line.txt`, one line of 5 MB; `big.log` of 2 GB with a known
     last line; `source.ts` of 2 MB; `CMakeLists.txt` that holds 4 000 digits in a row; a text whose name is of wide
     (Chinese or Japanese) letters;
   - `pictures/`: JPEG with an orientation, PNG with transparency, an animated GIF, WebP, BMP, SVG, HEIC, AVIF, a TIFF
     of several pages (by `sips` from a picture of our own where macOS can write it); one picture of 12 000 pixels a
     side; `script.svg` with a script and a picture on the web; `five.svg`, ten copies of ten in each other, five levels
     deep, and `six.svg`, one level deeper; `many/`, 200 photos made by copying;
   - `data/`: a CSV of 100 000 rows and 40 columns, a JSON of 5 MB, an XML with elements that hold only text;
   - `page/`: the repository's `hostile.html`; a page with a style sheet, a picture and a CSS background beside it, a
     link to a file, to `#part`, to an `https:` and a `mailto:` address; `dear.html`, the page of nine masks of the
     [known issue](../known-issues/ui-dear-drawing-stops-the-window.md);
   - `doc/`: a long Markdown text with each construct, a picture beside it, a link inside it, one to another file, one
     on the web and one whose host is in Cyrillic letters;
   - `system/`: a PDF, an audio file, a video, a font and an office file, each made by a tool of macOS or named by the
     user;
   - a link to one of the texts, an empty folder, and `thousand/`, a folder of 1 000 small texts.
5. shell: a disk image of our own beside it, `disk.dmg`, with a picture and a text in it, attached; two more of 50 MB
   formatted FAT and exFAT, each with `pictures/` copied to it.

**Stops**:

| Stop | Before | What is asked |
| --- | --- | --- |
| S1 | `VW-10 d` | our image is ejected, and later detached, while its file is shown; go? It covers `VW-10 d` and every act of `VW-11` |
| S2 | `VW-12 a` | a phone is plugged in, and the files the user names on it are read; go? |
| S3 | `VW-12 d` | the cloud's file named at `VW-12 c` is downloaded, and a small document of our own is put beside another such file, in a folder of the user's in the cloud, and removed again; go? |
| S4 | the end | may the act folder and the images be removed? |

**What an act changes it sets back in the same row**, before the next one: a setting, a key, a layout, a mark, the quick
view. Files of the user's own come later in the list, and no panel stands on them with the confirmation of the Trash
off.

**The acts**:

| # | Stop | Who | Do | Read and expect | The user looks |
| --- | --- | --- | --- | --- | --- |
| VW-01 a | — | user | on a text of L: F3, with "Use F1, F2, etc. keys as standard function keys" of macOS on, then off (then `fn`+F3); Escape after each; the switch as it was | none | the viewer opens over both panels; after Escape the cursor is on the same row, the scroll as it was, the arrows move at once; no blue ring stays round the window |
| VW-01 b | — | user | `⌘Y`, `⌘Y`; `1`, `2`, `3`, `4` on a Markdown text; F3 again; the same in the Mac preset, which has no F3; the preset as it was | none | `⌘Y` opens once and closes once: the native bar does not run it a second time; each digit its mode |
| VW-01 c | — | both | L in `text/` of the act folder, and R in the act folder, until the end of this row; in the viewer: `⌘⌫`, F8, F5, `⌥⌘⌫`; the user turns the confirmation of the Trash off (settings); a file of `text/` shown again, `⌘⌫` held for two seconds and let go; `read_window()`; Escape; **the user turns the confirmation on again, before anything else, also when the act went wrong** | L and R in the act folder before it is turned off; no question, no operation, every file still there | nothing moves behind the viewer; **the switch of the confirmation is seen on** at the end of the row |
| VW-01 d | — | user | a Cyrillic layout: `R`, `N`, `W`, `O`, `2` in the viewer, by the letters' places; `⌘F`, `⌘C`, `⌘A`; then `⌘[` after a link; over the panels `⌃⌘` and the letter of a favourite; the layout as it was | none | the letters and `⌘` work as in the Latin layout; `⌘[` is looked for by what it types alone, so it may do nothing: the button Back does; the same may be so for `⌃⌘` and a letter: write down what happens |
| VW-01 e | — | user | in the search field: `⌘↑`, `⌘↓`, `⌘←`, `⌘⌫`, Space; Escape | none | they edit the field and nothing else happens |
| VW-01 f | — | user | F3 on `..`, on the empty folder, on a folder, on the link; `⌘Q` with the viewer open, the app started again, the agent's switch on | none | nothing on `..`; the folder's info with its size counted; the link's file with a note; the quit is as without the viewer |
| VW-02 a | — | both | shell: the app's memory in Activity Monitor or by `ps`; `put_cursor(L, "big.log")`, shown; End; the scroll bar dragged to the middle and let go; Home | `viewer.mode` `text` | the first rows at once; the known last line; the thumb where it was let go; the memory about as before |
| VW-02 b | — | user | `⌘F`, a word that is near the end; Escape while it searches; again to its end; `⌘G`, `⇧⌘G`, and the Edit menu's items where it has them; then an expression such as `[0-9]+x` with "expression" on | none | the progress goes, Escape stops it at once, the word is found and marked; the window answers meanwhile; one step of a hard expression may take half a second |
| VW-02 c | — | user | a flick of the trackpad through `big.log`; one up into the first row; the scroll bar dragged fast; the same on the slowest disk at hand | none | no stop and no jump where the rows slide; an empty sheet for a moment under a very fast scroll is known, rows that never come are not |
| VW-02 d | — | user | `⌘L`: a line's number, a percent, an offset in hex, a number too large | none | the line at the top, marked; a refusal in words under the field |
| VW-03 a | — | user | the three encodings shown; `E` and another encoding from the system's own list, by the mouse and by the keys; `W` twice | none | each text readable at once; the list opens and the choice counts; `W` wraps and does not |
| VW-03 b | — | user | words selected by the mouse, `⌘C`, pasted once in another app; the same with Edit ▸ Copy; `⌘A` and Edit ▸ Select All, each copied and pasted; the text compared by the user or by its hash | none | the text whole, pasted once and not twice, by the key and by the menu |
| VW-03 c | — | user | the same `⌘A` and `⌘C` in the search field; a drag past the lower edge of the window, and one let go outside it; Shift and the arrows | none | in the field they are the field's; the selection goes on while the pointer is past the edge and ends where it was let go |
| VW-03 d | — | user | `source.ts` and `line.txt` scrolled; `CMakeLists.txt` shown and closed at once; the text with the name of wide letters | none | colours come in the built app; no stall; the viewer closes at once; the name does not cover the tabs; the strip at the foot is not an empty bar where a mode says nothing in it |
| VW-04 a | — | user | each file of `pictures/` in turn | none | each drawn and upright; the GIF moves; the PNG and the SVG on their background; the first page of the TIFF; no script of `script.svg`, no picture of the web |
| VW-04 b | — | user | a pinch, `⌘` and the wheel, a scroll by two fingers, a drag; `R`, `⇧R`, `⌘0`, `⌘9`, `+`, `-`; a press with `⌃` | none | the zoom goes about the pointer; the picture never leaves the window; no menu of the web view, which could copy the picture's address |
| VW-04 c | — | user | a HEIC and a RAW of a real camera, which the user names; a RAW of about 50 MB, and Escape while it loads | none | upright; the note "Shown smaller than it is" only where it is true; the seconds written down; Escape closes at once |
| VW-04 d | — | both | `six.svg` shown; then `five.svg`, and Escape while it is drawn | `six.svg`: `viewer.mode` `text` and a note | `five.svg` drawn after about three seconds; whether the window stands still meanwhile and Escape counts then: write it down |
| VW-04 e | — | user | `pictures/` on the FAT and on the exFAT image: a picture shown, the next, the viewer closed | none | as on the Mac's disk; no `._` file among the pictures |
| VW-05 a | — | both | in `many/`: a photo shown; `run_command(L, "viewer-next")`, `run_command(L, "viewer-mark")`, `run_command(L, "viewer-previous")`; `read_window()` | `viewer.at` and `viewer.of` 200; the marked row selected in L | none |
| VW-05 b | — | user | `→` held through the 200 photos, let go; two quick presses; an arrow while a large picture still loads; Escape | none | it keeps up and stops with the key; no flash and no blank moment between two pictures; after Escape the cursor on the last one shown, the marked ones selected |
| VW-05 c | — | user | `S`; the window hidden for a minute (`⌘H`), then minimised, then the display asleep; any key; Escape, and the marks of `VW-05` taken off | none | the slideshow does not run on behind a hidden window or a sleeping display; a key ends it |
| VW-06 a | — | user | the CSV scrolled by the trackpad both ways, a column sorted by its head, twice, a cell copied; found by `⌘F` | none | the head stays; no stall |
| VW-06 b | — | user | the JSON and the XML: scrolled by the trackpad, opened and closed by `→` and `←`, by a click, all of a level; copied | none | the root of a JSON is a row without a name; an element that holds only text shows `<title> (1)` and its text after a press; a text that begins with a line end begins with `␊`. Do these read well? |
| VW-07 a | — | user | the document scrolled by the trackpad; `O` and an item of the outline; the picture beside it; a selection by `⌘C` and by Edit ▸ Copy, pasted | none | code in colours, tables, notes at the foot; the copied text as it reads |
| VW-07 b | — | user | the link inside it, the link to another file, `⌘[` twice; the link on the web: Cancel, then again and Open; the one with the Cyrillic host | none | the place in the document again after `⌘[`; the question shows the whole address, the Cyrillic host in ASCII too; the default browser opens it once |
| VW-07 c | — | user | the question of an address with VoiceOver on: Open pressed by `⌃⌥Space`, once right after Space was held; VoiceOver off | none | the question is read with its address; Open answers. One press ignored right after a held Space is known |
| VW-08 a | — | user | **first of all** on the page: words selected by the mouse, `⌘C`, pasted; `⌘A`, `⌘C`, pasted; Escape right after | none | the text whole; Escape closes. If nothing is copied, it is a known issue to write |
| VW-08 b | — | user | Edit ▸ Copy by the mouse after such a selection; Tab into the page, the arrows, a selection, `⌘C`, a press in the page, Escape | none | the menu's Copy is not expected to copy; after Tab Escape does nothing until Tab has left the page |
| VW-08 c | — | user | the page's style, picture and background; a click on `#part`, on the file, on the `https:` and the `mailto:` address (Cancel, then Open), Return on a link reached by Tab, `⌘` and a click; `⌘[` | none | drawn with all three; every address on the web asks first and shows itself whole; no window of its own opens |
| VW-08 d | — | user | the web view's own menu on a link, a picture, a selection and an empty place; its Open Link, Copy Link, Reload where it has them | none | Open Link asks as a click does; Copy Link gives a number, not the address; Reload shows the page again, or the whole window anew: write down which |
| VW-08 e | — | both | `hostile.html` shown, then the page, for a minute each; shell meanwhile: `lsof -a -i -p` with the app's own process and its web view's | no connection to the web | nothing moves, no window, no sound. **A request that leaves stops the plan** |
| VW-08 f | — | user | `dear.html` shown; Escape; if the window does not answer, a minute's wait | none | whether the window comes back and Escape closes the page: write it into the known issue |
| VW-09 a | — | both | L in `thousand/`, R in `pictures/many/`, scrolled to its middle with the cursor there; the user presses `⌃⌘V`; `read_window()`; the user holds `↓` through the folder and lets it go; then holds `⌃⌘V` for two seconds, and turns the view on if it is off | `quickView.name` is the row under the cursor | the view keeps up and rests a moment after the key: is that moment right to the eye? The held `⌃⌘V` acts once |
| VW-09 b | — | both | the quick view ended by `⌃⌘V`, then by `⇧F3` (Classic), then by Tab into it and Escape, then by `run_command(L, "quick-view")`, turned on again before each | `quickView` null after each | R as it was: its folder, cursor and scroll |
| VW-09 c | — | user | with a page in the quick view: a click in it, then `↓`; the wheel over it; a right click | none | the keyboard stays the panel's; the wheel scrolls the page; no menu of the web view |
| VW-09 d | — | both | with it on: a folder opened in L; F3 and Escape; one small text copied to R by F5, the user's own answer; `read_window(R)`; the quick view off | the file in R's folder; at the end `quickView` null | the quick view goes on after each |
| VW-10 a | — | both | each file of `system/` shown; then the same by the quick view, walking fast up and down; the quick view off | `viewer.mode` `info` | each with its thumbnail and "Opens with" the app Finder names; none late by more than about five seconds, none missing after the fast walk; the window never stands still |
| VW-10 b | — | user | Space on the PDF; Space; Space; Escape; then `↓` or `4`; Space held for two seconds | none | the panel opens; each closes it and only it; the keyboard is the viewer's again. A held Space may close it at once: write it down. If it says that Quick Look did not open, the step 09/03 says what is tried |
| VW-10 c | — | user | the viewer closed with the panel open; **another file shown and Space**; then the panel left open while the next picture is shown | none | the panel goes with the viewer; the second time it shows the new file and is not empty |
| VW-10 d | S1 | user | a file of our image shown, the panel in full screen; the image ejected from the app; then the panel on another file of ours and `⌘Q`, the app started again, the agent's switch on; shell: the image attached again | none | the panel leaves the full screen and closes, the eject goes through; the quit takes about four seconds at most |
| VW-11 a | S1 | both | a text of our image shown; the image ejected from the app by the user; attached again; the same in the quick view; attached again, the quick view off | `viewer` null or its body says why; the zone gone | the eject is not held up; the window answers |
| VW-11 b | S1 | both | its picture shown, shell: `hdiutil detach` of our image by the mount point `hdiutil info` gives for its file, never `-force` (a refusal is written down, and the act goes on with an eject in Finder); an arrow, `⌘R`, Escape | none | the window lives and says that the file is not there. **A window that hangs stops the plan** |
| VW-11 c | — | user | only when a network share is at hand that the user names: a picture of it shown, the network turned off, another file of the act folder shown, `⌘Q`; the network on again, the app started, the agent's switch on | none | the Mac's file is shown within about a second or says that the disk does not answer; the quit ends in about five seconds |
| VW-12 a | S2 | user | a picture and a text of the phone shown; one above 64 MB; the picture's next | none | both shown; the large one says why it is not |
| VW-12 b | S2 | user | the quick view over the phone's folder, with a file above 8 MB under the cursor; the quick view off | none | the large one is not read and says that F3 shows it |
| VW-12 c | — | user | the user names a file in the cloud that is not on this Mac; the quick view on it; the quick view off | none | it says that the file is not on this Mac; in Finder its cloud sign stays: nothing was downloaded |
| VW-12 d | S3 | user | F3 on it; then a document of our own, `VW.md`, put beside another such file, which it names, and shown; the user removes `VW.md` | none | F3 downloads and shows it; the file beside the document is left out and keeps its cloud sign |
| VW-13 a | — | user | a text, a table, a document and a picture in the light and the dark appearance, in the narrowest window, with "Increase contrast" and "Reduce motion" of macOS on; all three as they were | none | everything readable, nothing cut off, the tabs reachable |
| VW-13 b | — | user | VoiceOver on: F3, the tabs, the info's facts, a row of the text, a tree's row, the slideshow's button; VoiceOver off | none | the name and the mode are said, each tab with its state, each fact with its value |
| VW-14 a | — | agent | `run_command(L, "view")` on the document; `viewer-text`, `viewer-hex`, `viewer-info`, `viewer-rendered`, `viewer-reload`, `viewer-close`; `run_command(L, "quick-view")` twice; `run_command(L, "viewer-copy")` | the mode each time; null after the close; the last refused `not-exposed` | none |
| VW-14 b | — | agent | `read_window()` while each kind is shown, `read_trace()`, `read_log()`; a word that only the files hold looked for in what came back | the word nowhere; the names and the modes alone | none |
| VW-14 c | — | user | L in `text/`, R in a folder of the act folder that holds three of the names already: a copy of six files from L to R; at the first question the letter or Enter of its answer held down for two seconds; then `R` held at a conflict | none | one press answers one question: the next one waits. The Enter that closes the outcome and is still held may open the folder under the cursor ([known](../known-issues/ui-held-enter-goes-on-from-the-outcome.md)) |
| VW-14 d | — | user | one key of the viewer changed in the settings; the app quit; an older build started on the same data folder, only if the user has one and agrees; then this build again; the key as it was | none | the older build ignores **all** changed keys, not only the viewer's, and shows the preset's; this build has them again |
| VW-15 | — | both | a Mac with macOS 13, when one is at hand: `VW-03 d`, `VW-04`, `VW-08` and `VW-10` again | as there | as there; else "not run" |

A development run (`npm run dev`), once: the app starts and starts again after a change of the code with a file
shown; a dead address of a picture shows nothing, and the web view's console names no file; in its inspector an answer
of `view:` has its policy and `no-store`; a picture shown and closed twenty times fast leaves none that never comes.

What is known and no failure: whole words in a search follow the letters of Unicode, so in Chinese, Japanese or Thai a
word inside a run of letters is not found as a whole one.

**The end**: after S4 the viewer and the quick view are closed and the panels leave the act folder and the images
(`open-home`); shell: our images detached by the mount points `hdiutil info` gives for their files, and removed, and the
act folder removed; `VW.md` of `VW-12 d` is seen gone. The user looks that everything noted in setup step 3 is as it
was, the confirmation of the Trash first, and removes from the Trash the items of the act folder alone, if there are
any.
