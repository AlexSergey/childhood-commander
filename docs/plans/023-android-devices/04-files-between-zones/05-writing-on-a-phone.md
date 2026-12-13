# 023/04/05 — Writing on a phone

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** core, mtp, testing, docs

What a copy to a phone needs below it: the core's questions and words (an answer left out, the old one deleted first),
and `PhoneFiles`' two writes, a new file and a folder, with what a stopped send leaves and when that may be deleted. The
design: [`../00-design.md`](../00-design.md), "The protocol" ("Writing"), "Phones as zones", "The operations" ("What can
go wrong"); decision 8; agent's calls 3, 14 and 51.

**What the first phone did** (01/03) and this step is built for: it keeps no date, each file sent comes back with the
moment of writing; a send onto another case of a name empties the file there in silence; a send cut by the cable was
gone when the phone came back, seen once, so `Leftover::Unknown` stays as it is and a part is still named.

**After this step** nothing new is seen: no operation writes to a phone yet.

## Consumes

- 04/02: `PhoneFiles`, `same_object`, `names`, `acts`, `remove`. 02/01: `NewObject`, `written_date`, `kept`,
  `same_name`, `phone_limits`; 02/03: `Turn::write` (`SourceEnded` without a reason: the reader is wrapped here and its
  error kept), the recovery, `SessionEnd::Stuck`; 02/04: `Shared::refresh_storages`; 02/02: `FakePhone`'s faults,
  abilities and `when`.
- As built: `RunPolicies`, `ConflictAnswer`, `conflict_question`, `run_answers`, `run_for_all`,
  `QuestionBody::Conflict`, `Confirmation::Conflict` in `ALWAYS_ASKED`, `TransferFacts.notes`.

## Files

- `crates/mtp/src/files/writing.rs` (new) — `write_new`, `make_folder`, what a stopped send leaves; `files.rs` — the two
  calls, the handles announced in this run and the check `remove` has for them.
- `crates/mtp/src/tree.rs` — whether a storage keeps dates, in its tree; `crates/mtp/tests/it/files/writing.rs` and
  `writing/left.rs` (new).
- `crates/core/src/run_policies.rs`, `conflict.rs`, `question.rs` and their tests, `texts.rs`, `locales/en.json`,
  `lib.rs`.

## Produces

### The core

```rust
// crates/core/src/run_policies.rs
impl RunPolicies {
    /// As `conflict`, the answers of `without` not offered. A stored answer that is among them skips the item.
    pub fn conflict_without(&mut self, pair: &ConflictPair, without: &[ConflictAnswer], more: bool,
        questions: &dyn Questions) -> Result<ConflictDecision, Unanswered>;         // `conflict` is it with none
    /// Whether the old item may be deleted before the new one is written. Only its own "for all" is reused: no answer
    /// to a conflict or to a protected item ever decides it.
    pub fn delete_first(&mut self, pair: &ConflictPair, zone: &str, more: bool, questions: &dyn Questions)
        -> Result<DeleteFirstDecision, Unanswered>;
}
pub enum DeleteFirstDecision { DeleteOld, KeepBoth, Skip }

// crates/core/src/conflict.rs
/// As `conflict_question`, the answers of `without` left out.
pub fn conflict_question_without(pair: &ConflictPair, without: &[ConflictAnswer], for_all: bool) -> Question;
/// Before an item is deleted to make room for the one that replaces it, on a zone that cannot rename.
pub fn delete_first_question(pair: &ConflictPair, zone: &str, for_all: bool) -> Question;

// crates/core/src/question.rs: the transfer's notes
pub fn zone_note(zone: &str) -> Text;   pub fn only_content_note(zone: &str) -> Text;
pub fn no_dates_note(zone: &str) -> Text;
```

`delete_first_question`: the body `QuestionBody::Conflict` with the two items, so it is `Confirmation::Conflict`, which
no setting skips, and the window draws it as it is; the title and the message below; the answers Delete the old one
(`AnswerKey::Replace`, danger, letter D), Keep both, Skip, Cancel; the default **Skip**; "for all" when `for_all`.

| Constant                                             | Key                                   | English                                                                                                                                                    |
| ---------------------------------------------------- | ------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `OPERATION_REFUSED_READ_ONLY_ZONE`                   | `core.operation.refused.read-only-zone` | {zone} is read only; nothing was done.                                                                                                                   |
| `QUESTION_TRANSFER_ZONE`                             | `core.question.transfer.zone`         | To {zone}.                                                                                                                                                 |
| `QUESTION_TRANSFER_ONLY_CONTENT`                     | `core.question.transfer.only-content` | {zone} keeps the name and the content, not tags, permissions or other marks.                                                                     |
| `QUESTION_TRANSFER_NO_DATES`                         | `core.question.transfer.no-dates`     | {zone} keeps the name and the content of files, not their dates or other marks.                                                                                                                   |
| `QUESTION_DELETE_FIRST_TITLE`                        | `core.question.delete-first.title`    | “{name}” has to be deleted first                                                                                                                           |
| `QUESTION_DELETE_FIRST_MESSAGE`                      | `core.question.delete-first.message`  | {zone} cannot rename, so the old “{name}” is deleted before the new one is written. If the copy stops, the only copy left is the one you are copying from. |
| `ANSWER_DELETE_FIRST_LABEL`, `ANSWER_DELETE_FIRST_KEY` | `core.answer.delete-first.label`, `.key` | Delete the old one, D                                                                                                                                  |
| `REPORT_SKIPPED_ONE_FILE`                            | `core.report.skipped.one-file`        | “{name}” was not replaced: on {zone} it may be one file with “{other}”.                                                                                    |
| `REPORT_SKIPPED_TWIN`                                | `core.report.skipped.twin`            | “{name}” was not replaced: {zone} has another item of exactly that name, listed as “{other}”.                                                              |
| `REPORT_LEFT_UNFINISHED`                             | `core.report.left-unfinished`         | A part of “{name}” may be left on {zone} as “{left}”.                                                                                                      |
| `REPORT_LEFT_REPLACING`                              | `core.report.left-replacing`          | “{name}” was not replaced on {zone}: the old one is “{old}”, the new one “{new}”.                                                                          |

### Writing on the phone (`PhoneFiles`)

`write_new(path, new, bytes, cancel, written)`, in **one** turn:

| # | Request                                                                                                          | If not                                                        |
| - | ---------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------- |
| 1 | the folder of `path`, walked from the root (a folder already walked is asked again: `GetObjectHandles`)          | `NotFound`                                                    |
| 2 | `GetStorageInfo`: the free space holds `new.size`, its true value                                                 | `NoSpace`                                                     |
| 3 | `same_object(folder)` unless the root: the same handle, name and parent, a folder; `names(folder)` (04/02): the handles, and every name read from the phone in this run: none is `same_name` as this one | `Changed`; `Exists` |
| 4 | **`SendObjectInfo`** (the storage; the parent, `0xFFFF_FFFF` at the root; `NewObject` with the date)              | its error; what is left: below                                |
| 4a | the answer: the storage asked for; the parent asked for (at the root `0`, as Android's source says, or `0xFFFF_FFFF`); a handle that is one and was not listed in 3 | no `SendObject`; `GetStorageInfo` in its place, so that the phone takes no bytes for it; `Failed { kind: "put-elsewhere" }`, `Leftover::Unknown`: an entry may stay there |
| 5 | **`SendObject`**, exactly `new.size` bytes, the token looked at before each block                                  | "What is left" below                                          |
| 6 | `GetObjectInfo(new)`, over 4 GiB the property `0xDC04`: the name, the parent and the size are what was sent; `Tree::put` | `Failed { kind: "not-as-sent" }`, `Leftover::Item`            |
| 7 | the date that came with 6 compared (`kept`), for every file sent with one: the first that differs sets `keeps_dates = Some(false)`, and nothing sets it back for this storage in this session; after the turn `Shared::refresh_storages`, for the space shown         | no failure                                                    |

- Steps 1 to 4 send nothing that changes the phone but 4, right after 3. `SendObject` (5) names no target: 4a is the
  last moment to see that the phone puts the bytes elsewhere. An empty file sends an empty data phase.
- Two phones: `bytes` reads the other phone inside this turn. A reader of **this** phone would wait for itself: the
  executor never streams between two zones of one `device` (04/09), and `write_new` is never given one.
- `make_folder(path)`: 1, 3, **`SendObjectInfo`** as a folder (no `SendObject` follows), 4a, then 6 without a size.
  Refused by `0x2002`, it may have left an entry that stands for an old folder of another case: `Unknown`, and never
  deleted.

**An announcement is an entry.** From the answer to 4 on the phone may list the new object, without a file, and its name
is taken, though `SendObject` never came (by Android's source, the fake phone plays it). And on a storage that ignores
case, an entry that came onto another case of a name stands for the **old** file there: a delete by its handle takes
that file. 3 makes this rare, not impossible: an app may have made or renamed a file since. So what we began ourselves
is cleaned up by one rule.

**What is left** of a send that stopped at 4a or later, found before `write_new` returns, with a token of its own that
is never set. The handle that counts is the one 4 answered and 4a found right:

| Where it stopped | Answer |
| ---------------- | ------ |
| 4 refused, `ActError::NotDone` | `Nothing`: no entry was made |
| 4 without an answer, or refused in any other way, `0x2002` too: a folder that could not be made may be listed (02/03) | `Unknown`; a file or a folder alike, never looked for by its name |
| 4a, put elsewhere: the handle may be anybody's | `Unknown`; never deleted |
| after 4a, the session alive: a cancel, `bytes` that failed or ended early, also before the first byte, or `SendObject` refused (02/03 has recovered it) | in the same turn `GetObjectInfo(new)`: there, under the name and the parent sent → `Item`. No such handle: `GetObjectHandles(folder)`, not in it → `Nothing`, listed on → `Unknown`. No answer → `Unknown` |
| 6, not as sent | `Item` |
| the session is over: `Stuck` (it did not come back from the cancel), `Silent`, `Gone` | `Unknown`, at once: the handle is worth nothing in the next session and a name is no proof. `write_new` does not wait for it |

**What proves an entry ours** (ruled while it was built; it stands above each `Item` of the tables):
`Leftover::Item` is answered only when the phone, asked for the object anew, says of it all that was sent: the name, the
parent and the kind; its handle was nobody's in this session before; its size is no more than the bytes handed over;
**and** its first bytes, at most 64 KiB, are the ones we sent. A folder only when it is listed empty. Else `Unknown`:
left and named. The item is built from that answer, never from the one to `SendObjectInfo`.

**What is not surely ours is never looked for by name nor deleted**; the report names it.

**When our own entry may be deleted.** `PhoneFiles` knows the handles it announced in this run. Its `remove` (04/02) of
one of them has one check more, right before `DeleteObject`, in the same turn: **a new reading of every name of the
folder**, whatever was read before; another entry that is `same_name` with it → `Failed { kind: "not-ours-alone" }`,
nothing sent. It holds for a hidden name and for a real one (a phone that cannot rename) alike, at step L, whatever made
the item fail: the entry is then left and named in the report. An entry of the user's is not asked so: that delete has
its question and its note.

## Tests

- `crates/core/src/run_policies/tests.rs`, negative: `a_conflicts_for_all_never_deletes_first`,
  `a_protected_for_all_never_deletes_first`, `cancel_on_delete_first_cancels`, `an_answer_left_out_is_not_offered`,
  `a_stored_answer_left_out_skips`; positive: `delete_first_for_all_is_reused`, `conflict_is_conflict_without_nothing`.
- `crates/core/src/question/tests.rs`: `every_builder` holds `delete_first_question` with and without "for all";
  negative `delete_first_defaults_to_skip_and_has_no_setting`; positive `delete_first_names_the_item_and_the_zone`.
- `crates/mtp/tests/it/files/writing.rs`, on `FakePhone`, negative: `a_taken_name_sends_nothing` (the same, another
  case, another form of its accents; the file there keeps its bytes), `no_room_sends_nothing`,
  `a_gone_folder_sends_nothing`, `a_folder_that_is_another_by_now_gets_nothing` (renamed, moved, a file),
  `no_bytes_follow_an_answer_that_names_another_place` (`PutsElsewhere`: the storage, the parent, a handle listed
  before, `0`, `0xFFFF_FFFF`; for a file and a folder; no `SendObject` in `calls()`, the next question answered),
  `a_twin_of_the_name_sends_nothing` (`with_twin`, the first one gone), `a_broken_list_of_the_folder_sends_nothing`
  (`TrailingBytes`, of the handles and of the names),
  `a_name_taken_on_the_phone_since_the_panel_listed_it_sends_nothing` (`rename_on_phone` to another case, its event
  held, and never sent: `Exists`, the file there keeps its bytes); each of these also for `make_folder`,
  `a_source_that_ends_early_leaves_nothing`, `a_source_that_fails_keeps_its_own_error`,
  `a_phone_that_keeps_a_part_hands_it_back` (`KeepsPartial`), `a_lost_answer_to_the_info_is_unknown`,
  `a_phone_that_does_not_come_back_leaves_unknown_and_sends_no_more` (`NoCancel`),
  `an_announcement_without_its_send_is_handed_back` (`cancel_at(SendObject, 0)`, a reader that fails at once, `Refuse`
  of `SendObject`: `Item`; `UnplugAfter` 0 bytes: `Unknown`; `PutsElsewhere`: `Unknown`, no `DeleteObject`),
  `our_own_entry_beside_another_case_is_never_deleted` (`ignoring_case`; `add_on_phone` and `rename_on_phone` of another
  case inside `when(SendObjectInfo, 1)`, the event never sent; a hidden and a real name: `remove` is refused, no
  `DeleteObject`, the old file keeps its bytes), `our_own_entry_is_deleted_after_a_new_reading_of_the_names` (alone: the
  list of the names is the request right before `DeleteObject`), `a_read_only_storage_sends_nothing`; positive:
  `the_order_of_a_send`, after a `look` into the folder: the `GetObjectHandles` of the walk, `GetStorageInfo`,
  `GetObjectInfo(folder)`, `GetObjectHandles(folder)`, `GetObjectPropList(folder, the names)`, `SendObjectInfo`,
  `SendObject`, `GetObjectInfo(new)`, and for a second file in the same run the same without the list of the names;
  `an_empty_file_sends_an_empty_phase`, `a_size_that_divides_by_the_packet_ends_with_an_empty_one`,
  `over_4_gib_the_info_says_so_and_the_property_is_read_back` (a sparse source), `the_date_is_sent_as_utc`,
  `each_date_tells_whether_dates_are_kept` (kept, another time zone; dropped at the second file, after one that looked
  kept by chance: `Some(false)`, and a third that looks kept does not set it back), `a_folder_is_made_at_the_root`.

## Checks

- `cargo nextest run -p commander-core -p commander-mtp`
- `npm run test:e2e:core` (every golden unchanged)
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` → no change
- `npm run lint:rust`, `npm run check:crate-deps`

## Docs

- `docs/restrictions/deletion-safety.md`, "On a phone": a part of ours is deleted only by its handle, in the same
  session, and only when the names read again hold no other of its name.

## Notes from the implementation

Two commits: the core's questions and words (`feat(core): the questions and words of a copy to a phone`), then the
writes of a phone. Where it differs from the text, or the text left it open:

The core:

- **Skip is never left out** of a conflict's question, whatever `without` says: it is the default. An answer that was
  left out and comes all the same ends the run as Cancel does, and is not stored. A stored one that is left out skips
  the item alone and stays stored.

The writes:

- **The rule of what is ours** (above) is `handed_back` in `files/writing.rs`, the one place that answers `Item`. An
  entry that says 0 bytes is asked for one: a byte, and it is not ours; a refusal, and it has no file, as an
  announcement alone leaves it. "Handed over" counts a block once it went to the link, so of a cancel, or a source that
  ended, not the block that was only read.
- **A handle this session knows already is refused at 4a**, not only one listed in 3: one ever listed in any storage, or
  given to an earlier announcement of the run. No byte is sent after it.
- **A whole file that cannot be found** under its handle after the phone called it done is `Unknown`, never `Nothing`:
  it may have another handle by now.
- **The errors.** A refusal keeps its own words beside `Unknown`; a lost answer is `Unconfirmed`, or `Gone` of a phone
  that left, never `Silent`. `make_folder` has no `Leftover`, so there a refusal that may have left an entry is
  `Unconfirmed` too. A source that ends early is `Changed`, as on the Mac and in `MemoryZoneFiles`.
- **After the bytes no token is looked at**: what is there is asked under one that nobody has (`Turn::with_token`), also
  when the cancel came with the last byte; then the file is whole and is said so.
- **The order of a delete of ours**: of a file the item, then the names; of a folder the item, the names, then its own
  list, as what is in it would go with it. What an event names meanwhile is asked again, within the rounds of 04/02.
- A phone without `DeleteObject` is written nothing (`Unsupported`), as `facts` calls it read only; so is a name that is
  none. A size past what the phone can say is `TooLarge`, before anything is asked.
- `make_folder` does not ask for the storage (the table has no 2 for it): a read only one is refused by the phone.
- **Whether dates are kept** is known for each storage, in its `Tree`, which lives as long as the session: a card may
  keep what the phone's own storage does not, or the other way round.
- **A reader of this phone** given to `write_new` fails at once, also the one that reads a file whole in a thread of its
  own, which would wait for the turn of the write it feeds. One of another `PhoneFiles` that had begun before would have
  the write wait for its turn until the cancel: the executor never streams between two zones of one `device` (04/09).
- The two requests are in `acts.rs` (`announce`, `send_object`), banned as the three acts are: only `files/writing.rs`
  calls them.

After the review:

- **What the folder lists without a name is company of our own entry**: a number whose info is refused or names another
  folder, one that is no handle, an empty name. It may be another case of the name, so the delete is `not-ours-alone`.
  When an event named such a number while the names were read, the folder is listed once more, as it may only be gone.
  The check before `SendObjectInfo` passes over such entries (ruled): one dead entry would stop every write into its
  folder.
- A reader of this phone says `read-in-a-turn` in both ways of reading, never `Silent`.

`FakePhone`: `with_read_only` (what the specification says, not seen) and `rewrite_on_phone` (an app's file of exactly a
listed name, under the same handle: a guess, the harder one). Zeros that are sent are counted, not kept, so a file past
4 GiB can be sent.

## Commit

`feat(mtp): write files and folders on a phone`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- **The hold** (04/02): a write is one turn, which nothing of ours cuts. The hold is for what comes around it: the look
  before, the info and the date after, and the delete of what a stopped send left, which is allowed only in the same
  session. A cancel that ends `Stuck` ends the session under the hold, at once, as the table says: `Unknown`.
- Ruled: nothing is looked for or deleted by name after a new session. `Leftover::Unknown` is named in the report and
  left for the user.
- Ruled: "for all" in the conflict's question never answers the delete-first one, nor the other way round; each has its
  own. The delete-first question is always asked, after the Replace, with Skip by default.
- `the_order_of_a_send` compares the calls up to `GetObjectInfo(new)`: the storages asked by `commander-phones` come
  after the turn.
