# 023/05/03 — Both phones by hand

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** mtp, docs

The last step of the global plan: the second phone measured as the first was, then both phones in the two panels of a
**release build**, every operation on copies of files made for it, the cable pulled in the middle of a copy, the speeds,
the long fuzzing, the conclusions, the full checks, the user's look. The design: [`../00-design.md`](../00-design.md),
"Measured first", "Testing" ("By hand"), decisions 7 to 12; "Acceptance" of [the global plan](../readme.md).

**The step stops twice for the user's go-ahead**: before the writing probe runs on the second phone, and before the
release build writes to either. A yes to one phone or one part is not a yes to the other. The implementer never opens a
phone by itself: the controller asks, the user plugs in, unlocks and watches.

## Consumes

01/02: `probe::reads_the_phone`, its moments. 01/03: `probe::writes_in_its_own_folder`, its parts and its rules. 02/01,
02/03: the ignored long runs of the fuzzing. 05/01, 05/02: the cases pass, the docs are checked. The release mode of
`compose` (`ZoneRule::All`), the `File operations` of plan 04.

## Files

- `docs/plans/023-android-devices/00-design.md` — the second phone's column of "Measured first", the speed bar.
- `docs/plans/023-android-devices/{01-on-the-phones,…,05-cases-and-docs}/readme.md` and `readme.md` — the conclusions,
  the statuses. `docs/plans/README.md` — the row, once the user has looked.
- `docs/testing.md` — the numbers of tests at the end of the plan, the coverage; `docs/known-issues/`, `docs/deferred/`
  — what was found and is lived with.
- `crates/mtp/src/…` — only a constant the measurements set (the link's transfer, a read's block) or a rule of "Finding
  a phone" the second phone needs, with its test; a defect is fixed in a commit of its own before this one.

## Produces

### 1. The second phone, measured

The reading probe at every moment of 01/02, then, after the go-ahead and in a folder the user made on that phone, the
writing probe's `basics`, `cancel`, `speed`, `locked`, `unplug`, `replug` (`large` if it has the space). `basics` may
leave its folder where another case of a name replaced a file; it says now what each folder still lists, which the first
phone's run did not. The answers fill the second phone's column: the first phone's were taken on 2026-12-12. The major
version of the Android of **both** is asked of the user, as the first one's was not looked up. **Not measured on the
first one, asked of both by act 6**: is an empty file read without an error? Our `open` asks it for one byte (04/02); a
phone that refuses that read for a true empty file would let none be copied or moved from it, said as an error, nothing
lost. Then the step stops and the controller decides. Where the two phones differ, the design's fallback is checked to
be the one built; where it is not, the step stops and the controller decides with the user.

### 2. Both phones in the app

**Before it**: `npm run build`; the user makes, on each phone, the folder `Commander` at the root of the internal
storage, and on the Mac a folder of copies made for this: `a.txt`; `photo.jpg`, a copy; a tree of three levels with an
empty folder and an empty file; names with an accent, a long name, a name with `:`; one file of 2 GB and 1 000 of 100
kB, generated. **Nothing is done outside `Commander` and that folder of the Mac's**, but act 10, at a
storage's root. The user does each act, or says it may be done; the screen is compared with "what must be seen".

| #   | Do                                                                                                | What must be seen                                                                                            |
| --- | ------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| 1 | Plug a phone in with its screen locked; unlock it; hover its tab, focus it by the keyboard, click it; allow the access to its files | nothing, or a tab with an exclamation mark, as the phone shows itself; its words on hover, on focus and, clicked, in the notice line; after the access a tab per storage with its space, and no error |
| 2   | Plug the second one in; a phone in each panel                                                     | both by name; each keeps its folder                                                                          |
| 3   | To the Trash, on a file of a phone                                                                | refused, saying Delete permanently is a separate command; the file there                                     |
| 4   | Delete permanently, then Cancel; a rename onto a taken name; a copy with the conflict skipped      | nothing changed on the phone                                                                                 |
| 5   | Copy the tree to each phone, with verify; look at it on the phone                                 | whole, the dates kept or said not to be; the names as they were; the name with `:` refused with its reason   |
| 6   | Copy it back to the Mac; compare the two with the panels' compare                                 | the same names and sizes, the empty file among them; the dates too on a phone that keeps them, else the moment of writing (the first phone) |
| 7   | Copy a file from one phone to the other                                                           | there, checked                                                                                               |
| 8   | Copy `photo.jpg` onto itself: Replace; then `PHOTO.JPG` beside it                                  | the new one under the name, no hidden file left on the phone; a conflict for the other case                  |
| 9   | Rename; new folder; new file; move between two folders; move to a new folder; copy under a new name | each as on the disk; the copy's date said to be lost                                                       |
| 10  | At the storage's **root**: copy a file made for it there, make a folder there, move a file there and back; then delete the two, each by its name | each done; nothing else at the root touched. What the phone answers for the root as a parent no probe could try: an answer that is not expected sends nothing and says so |
| 11  | Move a file and the empty one from the Mac to a phone and back; between a phone's two storages if it has a card       | the source gone only at the end                                                                              |
| 12  | Save a selection on the phone, load it; size a folder; open the breakdown; a user command         | as on the disk; the command refused, saying to copy first                                                    |
| 13  | Copy the 2 GB file to the phone and cancel in the middle                                          | the answer within 5 s; nothing left; the next act works                                                      |
| 14  | The same, and pull the cable in the middle; plug it in again                                      | the panel goes home; the report names what may be left; no file under the real name; the Mac's file whole     |
| 15  | Copy the 2 GB file from the phone and pull the cable                                              | nothing under the real name on the Mac, no temporary file left; the phone's file whole                       |
| 16  | Replace the 2 GB file on the phone and pull the cable                                             | the old one whole, under its name or the one the report says                                                 |
| 17 | With our phone open in a panel, open Image Capture beside; then plug the phone in with Image Capture open already, quit it and open the phone's tab; the same with Photos; a camera or a phone in photo mode beside, if there is one | first: ours goes on; then: busy, its words saying to close them; after the quit the tab answers and the storages come; theirs is never shown by us |
| 18  | Delete the tree permanently; leave `Commander` empty                                              | gone, and only that                                                                                          |
| 19  | Quit while a copy runs, then start again                                                          | the app ends within its limit; the phone answers at once                                                     |
| 20 | On each phone: lock its screen, then list a folder, copy a file from it and one to it, rename, delete | each as with the screen unlocked; the tabs unchanged, never a mark (decision 10) |
| 21 | On each phone: begin to copy the 2 GB file to it, then one from it, and lock its screen in the middle | both go on to their end, whole (01/03 locked the first phone's screen before the start only) |

After 14 and 16 whatever is left is looked at **on the phone**, not only in the panel, and removed by the user. An act
that shows anything else stops the list: the finding is fixed, with a test on the fake phone that fails first, and the
list goes on from the first act the fix touches.

**What the building left to look at**, on each phone, beside the acts above. None of it was measured; the code takes the
harder answer.

- Is any file left out of a list, a hidden one for example? It would go with an emptied folder. The first phone listed
  the hidden files of its camera.
- Does a phone ever list one folder twice? Then nothing can be written into it.
- Do our own acts raise events? The code takes it that they do not.
- Which size does a phone say of a file while it is being edited, and right after? If it stays the old one, every copy
  within the phone ends as failed.
- Is the size of a file over 4 GiB read right in the app? The probe read it, the app's decoder is stricter.
- Is a date the same text in a property list and in an object's info? If not, every act in a folder of 200 entries or
  more is refused as changed.
- A cancel in the middle of a read and of a send: the recovery is another one than the probe measured.
- The app killed in the middle of a large copy from the phone, then started again: does its tab open without a replug?
  The app sends a cancel and asks again; that this helps is not measured.
- How long until a phone that does not answer is said to be so? It may be up to about 20 s. Is that bearable, and does
  the other phone, plugged in meanwhile, come after it?
- On the Mac's side, a copy from a phone to an exFAT or a network volume, once one can be made: does the date of the
  written file stay the same after its sync?

### 3. The speeds

In the app, not by the probe: the 2 GB file and the 1 000 files, each way, on each phone, twice, by the operation's own
start and end; a folder of 1 000 entries listed. Beside the probe's numbers, so what the app adds is seen. The app is
held to the bar of "Measured first" (over USB 2.0: 33 MB/s to the phone and 26 from it for the 2 GB file, 4.5 and 7 for
the 1 000). The kind of cable and port is written with them; with a faster one a bar of its own is set. Blocks of 8 and
16 MiB are tried beside `READ_BLOCK`, and a partial send of 4 MiB (04/10); a larger block is taken only when it is a
tenth faster and a cancel still ends within 1 s.

### 4. The long fuzzing

The ignored runs of 02/01 and 02/03, 10 million cases, in release. A failing seed is committed with its fix.

### 5. The conclusions

In the global plan's `readme.md`: what was built, in how many commits; the two phones' table in words; the speeds; what
a phone does not keep; the assumptions that fell and what replaced them; the known issues; what the
user has still to look at. In each plan's `readme.md` its own. The phones are "the first" and "the second", with the
major version of their Android.

## Tests

None new, but one per defect found (a fake phone that does what the real one did).

## Checks

- Before the phones: `npm run pre-push`, `npm run test:e2e`, every golden and screenshot unchanged
- `cargo clippy --release --workspace --all-targets --locked -- -D warnings`; `cargo nextest run --release
  -p commander-app -p commander-mtp -p commander-operations` (what only a release build compiles)
- The probes, as 01/02 and 01/03 run them; the fuzzing, `cargo nextest run --release -p commander-mtp --run-ignored only
  -E 'test(fuzz)'`, whose filter never matches a probe
- `npm run build`, the app started from the built bundle
- After the last change: `npm run pre-push` again, on the branch's last commit
- `git diff main` read once for a serial number, a file name of the user's, a maker, a model: none

## Docs

Every file above. The plan is ✔️ done only when the user has looked; until then its row stays 🔨 in progress.

## Commit

`docs(docs): plan 023 — both phones tried by hand, the speeds and the conclusions`
