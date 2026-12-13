# 023/03/03 — The listing

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** mtp, engine, core, testing, e2e,
docs

A storage opens: from here a phone is browsed. `tree.rs` keeps, per storage, which handle each listed path means;
`PhoneFolders` is the `FolderSource` that walks a path, asks a folder's handles anew, then the facts of the handles it
does not know, one by one, the token looked at between objects. Two objects of one name get two paths, a name that is no
name never becomes a path of the Mac. The engine, the IPC and the UI do not change. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("Phones as zones": "Paths and handles", "Names", "Dates", "The
listing", "The abilities"); agent's calls 14, 15 and 17.

**After this step** a phone's folders open in either panel, two phones or two storages side by side: going in and up,
sorting, masks, selecting, folder sizes, counting, the breakdown and comparing the panels work; the free space follows
each listing of the root. Copy, move, delete, rename, new folder, new file and saving a list are refused with "This
operation is not available yet."; loading a list from the phone says it could not be read (04/02 reads it); a user
command says to copy to the Mac first. No file's content is read.

## Consumes

03/02: the source of a ready storage (answers `Failed` until here), the composition,
`crates/e2e/tests/it/phones/support.rs`. 03/01: `run_on`, `ZoneError`. 02/01: `Property`, `decode_property`,
`decode_property_list`, `names::{shown_name, distinct_names}`, `dates::read_date`. 01/01: `Handle`, `ObjectInfo`,
`FORMAT_FOLDER`, `MORE`. 02/03: `Session::{turn, epoch, abilities}`, `Turn::{handles, object, storages, read_all}`,
`ObjectSize`, `MtpError`, `PhoneEvent::{Added, Removed, Changed}`. 02/04: `PhoneZones`' list and its locks. 02/02:
`FakePhone` (`with_twin`, `with_raw_name`, `without`, `in_time_zone`, `calls`), `Fault`. 01/02: what it measured, for
the property lists: on 219 entries they took 0.19 and 0.52 s, one info per entry 1.33 and 1.73 s.

## Files

- `crates/mtp/src/tree.rs` (new) — `Tree` and its tests.
- `crates/mtp/src/folders.rs` (new) — `PhoneFolders`, the two ways to read a folder, the errors' words; tests.
- `crates/mtp/src/zones.rs`, `zones/keeper.rs`, `zones/opening.rs` — `source` gives `PhoneFolders` for a ready storage;
  the events of objects reach the tree; the space after the root.
- `crates/mtp/src/lib.rs` — the modules; the `expect(dead_code)` lines of what is used from here go.
- `crates/e2e/tests/it/phones/browsing.rs` (new, declared in `phones/mod.rs`) — browsing and the refusals, on the app's
  composition.

## Produces

```rust
// crates/mtp/src/tree.rs
/// What a listing learned of one object. A parent is `None` for the storage's root, as in `Turn::handles`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Object { pub(crate) handle: Handle,
    /// As the phone says it: what an act compares (04/02).
    pub(crate) raw: String,
    /// As the panel lists it, unique in its folder: what a path is made of.
    pub(crate) listed: String,
    pub(crate) kind: EntryKind, pub(crate) size: ObjectSize, pub(crate) modified: Option<Timestamp> }
/// The count of the objects' events when a listing began.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark(u64);
/// The objects seen in one session's storage. Never trusted for an act, its names least of all: a run reads every name of
/// a folder from the phone again before it writes there (04/02).
pub(crate) struct Tree { /* the epoch; each folder's children by listed name; the events since a listing began */ }
impl Tree {
    pub(crate) fn new(epoch: Epoch) -> Self;
    pub(crate) fn child(&self, parent: Option<Handle>, listed: &str) -> Option<&Object>;
    /// The known objects of `parent` by handle.
    pub(crate) fn known(&self, parent: Option<Handle>) -> BTreeMap<Handle, Object>;
    /// Replaces what `parent` holds; an object an event named since `at` was taken is left out, so it is asked again.
    pub(crate) fn fill(&mut self, parent: Option<Handle>, at: Mark, children: Vec<Object>);
    pub(crate) fn mark(&self) -> Mark;
    /// A removed or changed object: forgotten, with all below it.
    pub(crate) fn forget(&mut self, handle: Handle);
    /// The raw and the listed name `handle` was last listed with. Kept for the whole session, through `fill` and
    /// `forget`, until the object is listed with another raw name: an equal name's number stays with its handle.
    pub(crate) fn given(&self, handle: Handle) -> Option<(&str, &str)>;
}
// crates/mtp/src/folders.rs
/// One storage of a phone as folders.
pub(crate) struct PhoneFolders { /* the phone, the storage, the host's rules */ }
impl FolderSource for PhoneFolders { /* capabilities, list */ }
/// Folders with at least so many unknown objects are read by the property lists.
const LIST_BY_PROPERTIES_FROM: usize = 200;
/// Entries per page.
const PAGE: usize = 64;
```

**`list(folder, cancel, sink)`**

1. The phone is not ready (the state now): its refusal, as 03/02. A tree of an earlier epoch is dropped whole.
2. The path is walked from the root by whole components; a component the tree does not know lists its folder first
   (without the sink). Not there is `NotFound`, a file on the way or at the end `NotAFolder`. A component that is not
   UTF-8, `..` or not plain is `NotFound`: nothing is sent for it.
3. `Turn::handles` of the folder in this storage, always, even for a folder listed a moment ago. `0` is never a
   parent here: it means every object of the storage. Handles that are none (`0`, `0xFFFF_FFFF`), twice in the answer
   or the folder's own are dropped. They are taken in ascending order, whatever the phone's.
4. Each handle the tree does not know is asked by `GetObjectInfo`, one transaction each, so the other panel gets its
   turn between two (`Turn::object`, which asks a size of 4 GiB or more by its property); `TooLargeToSay` is listed as
   `0xFFFF_FFFF` bytes. An object that answers "no such handle" meanwhile was deleted: left out, not a failure. An
   object whose parent is another folder is left out.
5. The names are settled over the whole folder (`distinct_names` with the names `given` before to handles whose raw name
   is still the same: a number must be free among all of them), then the
   entries go to the sink in pages of `PAGE`, the token looked at before each. The tree is filled only by a listing that
   came to its end; a cancelled or failed one gives no page and leaves it as it was.

**By property lists** (4 to 5 times faster on the first phone's folder of 1 000 entries, 0.33 and 0.37 s against 1.55
and 1.69; 3 to 7 times on 219): for a folder that is not the root, with `LIST_BY_PROPERTIES_FROM` unknown handles or
more and the ability, four requests of depth 1 (name `0xDC07`, size `0xDC04`, format `0xDC02`, date modified `0xDC09`),
joined by handle. Each list of the first phone has one element more than the folder has handles, the folder's own entry,
the last one there (01/03): an element is dropped by its handle (the folder's own, or one `GetObjectHandles` did not
give), never by its place or by the count; a handle missing from any of the four is asked by its info (4). A refused
list falls back to 4 for the whole folder. The two ways give the same entries for the same folder, by a test.

**Entries.** `Entry::new(name, kind, size)` with the date: an association (`0x3001`) is a folder of size 0, anything
else a file; a phone has no links. Hidden by the leading dot, as everywhere. **Names**: by the design's table, in
ascending handle order by `distinct_names`: the lowest handle keeps the name, the next ones are numbered as Keep both
numbers; so a first listing of one set of objects always gives one set of names. **From then on a name stays with its
handle for the session**: when the first of two is moved or deleted, the second is still `a (2).jpg`, and what the user
selected still means the same file. Only names that are the same byte for byte are numbered: `A.jpg` beside `a.jpg` are
two paths already. On a storage that ignores case they are **one file with two handles**, left by a program that sent,
renamed or moved onto the other case: both are listed, as the phone says, each with the size it says, and a panel does
not guess. Once the file is gone an entry of it may stay listed, for a time nobody measured: one that answers `0x2009`
is left out (4), one that still answers is listed, and opening it fails in its own words.

**A name may be old.** A file renamed on the phone, its handle staying and its event late or never sent, is listed under
its old name until the event comes: a listing asks only about handles it does not know, to be quick. A listing may say
it; an act may not rely on it (04/02).

**The errors' words**, one function:

| What the session says                                                      | `SourceError`      |
| -------------------------------------------------------------------------- | ------------------ |
| `Cancelled`                                                                | `Cancelled`        |
| `Link(Gone)`                                                               | `Gone`             |
| `Link(Failed)` of a phone the bus no longer lists (02/04's `is_there`)     | `Gone`             |
| any other `Link(_)`, `Malformed`                                           | `Silent`           |
| `Refused`: invalid handle `0x2009`, invalid parent `0x201A`                | `NotFound`         |
| `Refused`: access denied `0x200F`                                          | `PermissionDenied` |
| `Refused`: store not available `0x2013`, invalid storage `0x2008`          | asked, see below   |
| any other                                                                  | `Failed`           |

**A storage that is refused** is no proof that the access is gone, and a screen that locks must never turn a phone that
worked into `Locked` (decision 10). So the storages are asked again in the same turn: none at all is `Locked`, and
`Shared::refresh_storages` lets `commander-phones` say it on the tab; this one missing among others is `NotFound`; still
listed is `Failed`, the zone stays `Ready` and its session goes on. With its screen locked the first phone answered
every read and every write (01/02, 01/03).

**The space.** After a listing of the root, `GetStorageInfo` is asked and the storage's space is stored **before `list`
returns**: the engine reads `Zones::list` right after every listing, so the new space goes out with the panel and the
watcher is not called. A failure there keeps the old space; the listing stands.

**`capabilities`**, from the abilities of the session: `Rename` and `PartialWrites` with the file name settable,
`KeepsDates` only once a write was read back (never before 04/05), never `Trash`.

**Locks.** A turn is never held while the sink is called or the tree or the list is locked for longer than the copy in
or out; the order is the design's (turn, tree, list), and `Zones::list` and `source` still take the list's alone.

## Tests

`crates/mtp/src/tree.rs`, negative: `an_unknown_path_has_no_node`, `a_changed_object_is_forgotten_with_all_below_it`,
`an_object_an_event_named_while_listing_is_not_kept`, `another_epochs_tree_knows_nothing`,
`a_given_name_outlives_a_forgotten_object`; positive:
`a_filled_folder_finds_its_children`, `a_refill_drops_what_is_no_longer_there`.

`crates/mtp/src/folders.rs` (over `FakePhone`), negative:
- `a_missing_folder_is_not_found`, `a_file_is_not_a_folder`, `a_path_that_climbs_is_not_found_and_asks_nothing`
- `unplugged_while_listing_is_gone`, `a_phone_that_stops_answering_is_silent`, `a_malformed_answer_is_silent`,
  `a_phone_whose_storages_are_all_gone_while_listing_is_locked`,
  `a_refused_storage_that_is_still_listed_fails_and_the_phone_stays_ready`,
  `unplugged_as_failed_while_listing_is_gone`
- `a_cancel_stops_between_two_objects_and_keeps_nothing` (`cancel_at` a `GetObjectInfo`; `calls()` holds no object after
  it)
- `an_object_deleted_while_listing_is_left_out`, `a_handle_whose_file_is_gone_is_left_out` (`ignoring_case`,
  `Leftover::Unknown`; `StillListed` and `Refused`: listed, and opening it fails)
- `a_file_renamed_on_the_phone_is_listed_anew_once_its_event_came` (`rename_on_phone`, `hold_events`: the old name until
  then)
- `a_broken_handle_list_is_silent_and_never_an_empty_folder` (`TrailingBytes`; the panel keeps what it had)
- `a_name_with_a_slash_never_names_a_path`, `an_empty_name_and_two_dots_are_objects_by_number`
- `zero_is_never_asked_as_a_parent` (over every call of every test tree)
- `a_replug_forgets_every_handle`
- `listing_writes_nothing_and_reads_no_content` (`calls()` holds only session, info, handle and property operations)

positive: `lists_a_storage_root_and_a_folder_below`, `two_handles_of_one_file_are_both_listed`,
`a_phone_like_the_first_is_listed_the_same_both_ways`, `two_storages_list_apart`,
`two_equal_names_get_two_paths_by_handle`, `the_numbers_do_not_depend_on_the_phones_order`,
`the_second_of_two_keeps_its_number_when_the_first_is_gone`,
`a_second_listing_asks_only_for_new_objects`, `a_size_over_4_gib_is_asked`, `without_properties_it_stays_4_gib`,
`a_date_is_this_macs_local_time`, `pages_of_64`, `another_listing_gets_its_turn_between_objects`,
`the_space_is_read_again_after_the_root`, `both_ways_list_the_same`,
`the_folders_own_entry_is_no_child`,
`a_handle_missing_from_a_list_is_asked_by_its_info`, `a_refused_list_falls_back`.

A proptest: any set of raw names and handles gives names that are unique, plain (one normal component) and the same
whatever the order.

`crates/e2e/tests/it/phones/browsing.rs` (the app's composition, a sandbox whose `home` has the phone's names too),
negative:
- `every_operation_on_a_phone_is_refused_as_not_available_and_changes_neither_side`: F5 both ways, F6, F8 and the
  permanent delete, a new folder, a new file, a rename, a move to a new folder, a saved list, each through the engine's
  commands → `core.operation.unavailable`, **never** a refusal of the sandbox's reach (`core.operation.refused.*`: that
  would mean the disk's guard was asked); `TreeSnapshot` of the sandbox and the phone's `calls()` show no write
- `a_list_on_the_phone_says_unreadable_and_the_macs_list_of_the_same_name_is_not_read`
- `a_user_command_on_the_phone_starts_nothing`
- `unplugged_while_shown_the_panel_goes_home`

positive: `a_phone_is_browsed_down_and_up`, `folder_sizes_and_the_breakdown_count_a_phones_tree`,
`two_phones_compare_side_by_side`.

An ignored measurement, `measures_the_listing_of_10_000_objects` (release, on `FakePhone`): our own cost per object
without the cable, printed, none asserted. The real phone's times are 01/02's and 05/03's.

## Checks

- `cargo nextest run -p commander-mtp`, `npm run test:e2e:core` (every golden unchanged)
- `cargo nextest run --release -p commander-mtp --run-ignored only --no-capture measures`; the numbers in the
  conclusions
- `npm run lint:rust`
- `git diff --stat` shows nothing under `crates/engine/src`, `crates/operations`, `app/`

## Docs

- `docs/architecture/README.md`: the row of `commander-mtp` (folders by handle, always asked anew) and "Zones" (a phone
  is browsed through its `FolderSource`, one listing per folder).
- `docs/testing.md`: the new measurement; `crates/e2e/tests/it/phones/`.
- `docs/known-issues/core-case-clash-without-normalisation.md`: names on a phone are listed as it gives them.

## Commit

`feat(mtp): browse a phone's storages`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- Ruled: the tree keeps an equal name's number with its handle for the session (`Tree::given`). 04/02 compares the raw
  name by it, and 04/10 moves two equal names one after the other.
- The space alone may be stored by the listing's thread, under the list's lock and only for the phone's current epoch;
  every other change of the list is `commander-phones`'. The design says so now.
- Ruled: the tree is dropped by the session's epoch, also when the list of zones stays equal. A replug heard as one
  wake, and a phone opened anew by itself, give the same zones, so no watcher is called, though every handle is new.
- Ruled: the tree is for showing. What a write must know of a folder's names is read again in the run (04/02).
- The property lists are built: 01/02 measured them on the first phone. A phone without them is listed by the infos.

## Notes from the implementation

- **A tree belongs to its session** (`Trees`, one `Tree` per storage, beside the `Session` in `zones::Open`), so
  `Tree::new(epoch)` is not needed: nothing can look a handle up in another session's tree. What
  `another_epochs_tree_knows_nothing` was to prove is proved where sessions change:
  `a_session_opened_anew_knows_no_handle_though_the_zones_stay_the_same` and
  `a_replug_heard_as_one_wake_leaves_no_handle_behind` (`keeper/tests.rs`).
- **The names are settled and the tree is filled in one hold of its lock**, before the first page goes out: both panels
  may list one folder at once, and a name must mean one object in both. So a cancel between two pages leaves a filled
  tree, of a listing that did come to its end at the phone.
- An `Added` event drops what it names too: an object may be listed while it is still being written.
- A folder the phone calls unknown is forgotten: one made again under its name is found at the next try.
- **The errors**: any failure of the link, not `Failed` alone, asks the bus whether the phone is there, twice and a
  slice apart, as `commander-phones` does. With both panels listing as the cable goes, the second one hears only of the
  session's end. A storage missing among others has the storages read again too, so that its tab goes.
- **The space**: what a listing read is kept beside the published list until `commander-phones` takes it into its own
  copy at its next change. Its own reading, later in the order of the turns, drops it; a reading of another epoch is not
  taken.
- The tests of `PhoneFolders` are in `crates/mtp/tests/it/folders.rs`, on `Watched`, as they need nothing of the inside;
  `another_listing_gets_its_turn_between_objects` needs the session and is in `keeper/tests.rs`.
- **The engine, in a commit of its own**, by the ruling after 03/01: a list read on a phone says so while it waits, a
  result that comes while the panel is listed anew waits for the end of that, and a read that panics says "unreadable".
  `OpenFailed` carries the notice, so the IPC and the UI stay as they are. **On the Mac this changed too**: a list that
  ends while its panel is listed anew is applied after that, or said as not used, where it was dropped; a read that
  panics says "unreadable", where the panel stayed as it was. Only "Reading the list..." is for other zones alone.

After the review (fix round 1):

- **A folder is whole or an error.** When the phone named something in a folder and nothing of it is left (no such
  handle, another parent or storage, numbers that can be no handle), the listing fails and nothing is kept. A folder
  answered as truly empty is empty. This corrects "left out, not a failure" above where nothing else is there.
- `ObjectInfo.storage` is compared: an object of another storage is not listed.
- **A session is not closed between two questions of a listing** (`zones/hold.rs`). A phone to be opened anew for its
  events lets no listing begin, and the end of the last one under way wakes `commander-phones`. The limit: 5 000
  questions of one listing (`PUT_OFF`), about 8 s on the first phone; then it may be cut. A listing cut so, or by a
  session `Stuck` in the other panel, waits for the new session (`Wake::Renewal`) and begins again, once; a second time
  it is `Failed`. The sub-plan 04 has work of many turns too: it needs such a hold.
- **On a phone that nobody hears** (the events failed, their thread did not start, or `0x4007` is not offered) every
  listing reads names, sizes and dates anew. The numbers of equal names stay, and so do the folders a path leads
  through: they are walked by what was listed last.
- The two ways of reading agree on an object moved away meanwhile: it is in no later list, so its info is asked and
  names the other folder. Tested at each of the four lists.
- A cancelled `GetObjectInfo` is waited for, at most 10 s, until its cancel is measured on a phone.

The last details:

- A listing cut by a `Stuck` session whose phone could not be opened again at once waits for the bus's looks, at most
  5 s, before it says `Silent`.
- An info that says no storage (0) is believed, as the handle was listed for this one; another storage's number is not.
- The crate has four locks: the session's turn, the tree, the list, the hold. The last is a leaf.
- Sub-plan 04's steps name the hold of a run, which has no limit (04/02).

**The look with the first phone** (2026-12-12, one Mac, a development build, by the user):

- The user's word: "everything works great". Said by the user: the folders open, the names and the sizes are right, a
  new photo was seen.
- The user was also asked about both panels on the phone, the locked screen, F5 and F8 refused and the cable pulled.
  They were not confirmed one by one.
- The camera folder shows hidden files of the phone's own camera. They are listed as hidden files are on the Mac; the
  setting to hide them is plan [010](../../010-navigation/readme.md)'s.
- Nothing was noted of a card, of a phone whose events fail, or of the times. The second phone is 05/03's.
