# 023/05/01 — The cases

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** sandbox, e2e, ui, docs

The phones proved as every feature a person can try is (rules, 6): `fixtures/sandboxes/android.toml`, negatives first,
each case on simulated phones of its own, with its goldens and its checklist; `android` becomes a feature of the core.
A case file learns to hold phones and five steps more. The UI replays the cases it can and has a flow of its own. No
real phone is reached: a case composes `Usb::Simulated`. The design: [`../00-design.md`](../00-design.md), "The sandbox
cases", "What each feature does on a phone", "What can go wrong, and what is left".

## Consumes

- 02/02: `FakeUsbBus` (`with`, `plug`, `unplug`, `unlock`, `allow_access`, `hold`), `FakePhone` (`with_storage`,
  `with_twin`, `without`, `dropping_dates`, `ignoring_case`, `with_second_entry`, `locked`, `charging`, `fail`,
  `objects`, `content`, `assert_kept`), `Fault`, `Ability`, `PhoneOperation`, `PhoneObject`.
- 02/04: `PhoneZones`: zones named "<phone> — <storage>", one zone "<phone>" while it is not ready.
- 03/01: `CommandError::NotOnDisk`, a list of a phone's folder. 03/02: `Usb`, `Host.usb`, `Host.phone_rules`,
  `ZoneView.notice`, `SourceError::{Locked, Charging, Busy, Silent, Answered}`, `ZoneTabModel.notice`. 03/03: browsing.
- 04/04–04/10: every operation, its questions and lines (`core.question.delete-first.*`, `core.report.*`,
  `core.operation.refused.*`).
- As built: `Case`, `Step`, `Expect`, `CaseFileError` (`crates/sandbox/src/case_file.rs`), `check` (`case_checks.rs`),
  `layout_lines`, `step_line`, `expected_line` (`checklist.rs`); `run_case`, `UiCase`, `UiStep`, `UiListing`, `End`,
  `Player`, `step_words`, `step_side` (`crates/e2e/tests/it/sandboxes/run.rs`); `event_line`
  (`crates/e2e/tests/it/lines/mod.rs`); `TESTED`, `CORE_FEATURES` (`crates/e2e/tests/it/sandboxes.rs`); `SandboxStep`,
  `CORE_ONLY_STEPS`, `caseSnapshot`, `caseAnswers`, `rowsView` (`app/ui/e2e/sandbox-cases.ts`), `play`
  (`app/ui/e2e/sandboxes.spec.ts`).

## Files

- `crates/sandbox/src/phone_spec.rs` (new) — the phones of a case; `case_file.rs` — `Case.phones`, the five steps,
  `Expect.phone`, the errors; `phone_checks.rs` (new) — their checks; `checklist.rs` — their words; `lib.rs` — the
  exports.
- `crates/e2e/tests/it/sandboxes/phones.rs` (new) — `CasePhones`: a case's phones built, acted on, compared, checked.
- `crates/e2e/tests/it/sandboxes/run.rs` — the composition with the case's bus, the steps, `End`, the order of lines,
  the zones in the JSON; `crates/e2e/tests/it/lines/mod.rs` — the zone of a `panel-changed`, the `zones-changed` line.
- `crates/e2e/tests/it/sandboxes.rs` — `"android"` first in `TESTED` and `CORE_FEATURES`; `the_android_cases_hold`.
- `fixtures/sandboxes/android.toml` (new); `fixtures/sandboxes/golden/android.{txt,json}` (new, by `UPDATE_GOLDEN=1`).
- `app/ui/e2e/sandbox-cases.ts`, `sandboxes.spec.ts` — the zones, `open-zone`; `app/ui/e2e/phones.spec.ts` (new),
  `app/ui/e2e/fixtures/browse.ts` — a snapshot with two phones.
- `docs/testing.md`.

## Produces

```rust
// crates/sandbox/src/phone_spec.rs; kebab-case, `deny_unknown_fields`, the derives of the other specs
/// A phone the runner simulates.
pub struct PhoneSpec {
    pub name: String,
    /// What it cannot do.
    #[serde(default)] pub without: Vec<PhoneAbility>,
    /// How it shows itself at the start; ready when left out.
    pub state: Option<PhoneState>,
    /// Without it a sent date is kept, as the specification promises; the first phone keeps none (01/03).
    #[serde(default)] pub drops_dates: bool,
    /// Its storage ignores case, its own check does not, as Android's.
    #[serde(default)] pub ignores_case: bool,
    /// What goes wrong, once.
    pub fail: Option<PhoneFail>,
    #[serde(default, rename = "storage")] pub storages: Vec<StorageSpec>,
}
pub enum PhoneAbility { Rename, Move, PartialReads, Edits, PropertyValues, PropertyList, Send, Delete }
pub enum PhoneState { Locked, Charging, Busy }
/// `fail = { unplug = { on = "send", after = 4096 } }`, `fail = { malformed = { on = "list" } }`
pub enum PhoneFail { Unplug { on: PhoneAct, #[serde(default)] after: u64 }, Malformed { on: PhoneAct } }
pub enum PhoneAct { List, Read, Send, Delete, Rename, Move }
pub struct StorageSpec { pub name: String, /// 1 000 000 000 when left out.
    pub free: Option<u64>, #[serde(default)] pub folders: Vec<String>, #[serde(default)] pub files: Vec<PhoneFileSpec>,
    #[serde(default)] pub second_entries: Vec<SecondEntrySpec> }
/// `name` beside `path`, in the same folder: a second entry of that one file, as another case of a name leaves it. The
/// case file is refused, naming the case, unless `path` is a file of the storage, `name` is plain and the same name by the
/// phone's plain case alone, written otherwise, no file of its own there, and the phone has `ignores-case`.
pub struct SecondEntrySpec { pub path: String, pub name: String }
/// The size of a file, in bytes the fake makes up. One path twice: two objects of one name.
pub struct PhoneFileSpec { pub path: String, pub size: u64 }
/// One expectation on a phone: exactly one of size, text, folder and absent.
pub struct PhoneExpected { pub zone: String, pub path: String, pub size: Option<u64>, pub text: Option<String>,
    pub folder: Option<bool>, pub absent: Option<bool> }

// crates/sandbox/src/case_file.rs
pub struct Case { /* … */ #[serde(default, rename = "phone")] pub phones: Vec<PhoneSpec> }
pub struct Expect { /* … */ #[serde(default)] pub phone: Vec<PhoneExpected> }
pub enum Step { /* … */
    /// Open the zone named `zone` (`open_zone`), as a click on its tab.
    OpenZone { panel: Side, zone: String },
    /// Pull the phone's cable out, put it back in. The access to its files is allowed on the phone: `unlock`, the
    /// storages come in the same session; `allow-access`, it leaves USB and comes back with them.
    Unplug { phone: String },  Plug { phone: String },  Unlock { phone: String },
    AllowAccess { phone: String },
}
pub enum CaseFileError { /* … */
    #[error("`{case}`: the phone `{phone}` is not valid: {reason}")] BadPhone { case: String, phone: String, reason: String },
    #[error("`{case}`: no phone is named `{phone}`")] UnknownPhone { case: String, phone: String },
    #[error("`{case}`: no phone has the zone `{zone}`")] UnknownZone { case: String, zone: String },
}
```

- **Checks**: phones of a case have different names; a storage too within its phone; a phone's path is relative, of
  plain names, not under a file; two files of one path are allowed, a file and a folder of one path are not; a phone
  `charging` has no storage; `after` goes with `unplug` alone; a step and an expectation name a phone or a zone of the
  case. A zone is `<phone> — <storage>`, or `<phone>` for one not ready at the start (both names hold for a locked one).
- `PhoneAct` is the operation on the wire: `list` `GetObjectHandles`, `read` `GetPartialObject64`, `send` `SendObject`,
  `delete` `DeleteObject`, `rename` `SetPropertyValue`, `move` `MoveObject`.
- **The design has three steps; `plug` is the fourth**: the case "after a replug nothing is deleted" needs the phone to
  come back, and one act for both would race the thread that watches the bus. `allow-access` is the fifth, one act: only
  its end is waited for and written, so the moment without the phone does not matter.

**The checklist** (`EXPECTED.md`) says of such a case, before its steps: "Proved by the runner on a simulated phone. By
hand it needs your own phone: a development build only reads it; changing it needs a release build." Steps: "In the left
panel, open the tab “My phone — Internal”.", "Pull out the cable of “My phone”.", "Plug “My phone” in again.", and for
`unlock` and `allow-access` alike: "On “My phone”, unlock the screen and allow access to its files.". `npm run sandbox
-- android` lays out the Mac's files alone.

### The runner

```rust
// crates/e2e/tests/it/sandboxes/phones.rs
/// The phones of one case on their bus.
pub(crate) struct CasePhones { /* bus: FakeUsbBus, phones: Vec<(PhoneSpec, FakePhone)>, before: Vec<String> */ }
impl CasePhones {
    pub(crate) fn of(case: &Case) -> Self;
    pub(crate) fn usb(&self) -> Usb;                            // `Usb::Simulated`; an empty bus for a case without phones
    /// Whether the zones say of every phone what it shows now: waited for before the first step, and at the end of one
    /// in which a phone went, came or failed.
    pub(crate) fn are_told_by(&self, zones: &[ZoneView]) -> bool;
    /// Whether the fault of a phone changed what it shows since this was asked last.
    pub(crate) fn have_failed(&mut self) -> bool;
    /// Plays `unplug`, `plug`, `unlock` or `allow-access`.
    pub(crate) fn play(&mut self, step: &Step) -> Result<(), String>;
    /// `judge` for the phones: a negative case leaves every object (path, size, date) as it was.
    pub(crate) fn judge(&self, kind: CaseKind) -> Result<String, String>;    // `phones unchanged`, or the lines `+`, `-`
    pub(crate) fn check(&self, expected: &PhoneExpected) -> Result<String, String>;
    /// `FakePhone::assert_kept` of every phone: a case fails when a rule was broken or its `fail` never happened.
    pub(crate) fn assert_kept(&self);
}
```

- **The start**: the runner waits until the snapshot lists every expected zone, then drops the events so far: no phone
  comes during a step unless the step says so. The zones of a case without phones are as today; no other golden changes.
- **Ends**: `open-zone` at the panel `Ready` in that zone, or its `open-failed` (a new `End::Entered { panel, zone }`:
  two roots have the same segments, so `End::Listed` cannot tell them apart). `unplug`: the `zones-changed` without the
  phone, then each panel that showed it `Ready` at home, and, when an operation runs, its `operation-finished`. `plug`,
  `unlock`, `allow-access`: the `zones-changed` that lists its zones, `Ready`.
- **A fixed order of lines.** The bus's thread and the operation's race, so the events of a step in which a phone goes
  or comes are gathered, then written: the question's close, the operation's lines, `zones-changed` (the last one
  alone), the left panel, the right one. The gathering is the one `listed_again` has for two panels.
- **Lines**: `zones-changed [<name>[:<notice key>] ..]`, only in a case with phones. A `panel-changed` gains `
  zone=<name>` after `panel=` when the panel's zone is not the startup disk. `open-zone right My phone — Internal`,
  `unplug My phone`, `plug My phone`, `unlock My phone`, `allow-access My phone`. After the tree's line: `phones
  unchanged` or `phones changed` with the lines, then `  phone My phone — Internal DCIM/a.jpg size 3: ok`.
- **The JSON**: a case with phones holds `zones` (the snapshot's `ZoneView`s at the start, each `id` its place in the
  list from 1, so it does not follow the session's numbers); a step, a listing and a key of `folders` off the startup
  disk have the zone: `folderZone: "My phone — Internal"` of a step, as `open-zone` has a `zone` of its own, `zone` of a
  listing, the folder's key `My phone — Internal:DCIM`. The fields are left out for the startup disk, so no other golden
  changes.
- A case fails when its report or its JSON holds `FAKE-` (a serial number of the fake) or `phone:` and 16
  hexadecimal digits (a zone's key; `My phone:core.source.locked` is none).

### The case file

Each case has a phone **`My phone`** with the storage `Internal`, "R" as written, "D" with `without = ["rename"]`; its
`DCIM/a.jpg` has 3 bytes unless said. `L`, `R`: the left and the right panel. "mac" is `open L <case>` (the Mac's
`home/<case>/`), "phone X" is `open-zone X "My phone — Internal"` then `open X DCIM`. A run ends with `answer confirm`
unless said.

| #   | Name                                                                    | Phone, and the Mac's tree                              | Steps, and what the golden shows                                                                 |
| --- | ----------------------------------------------------------------------- | ------------------------------------------------------ | ------------------------------------------------------------------------------------------------ |
| n1  | a phone whose files are not allowed yet says what to do on it           | `state = "locked"`                                     | `open-zone R "My phone"` → `open-failed core.source.locked`; the panel keeps its folder          |
| n2  | a phone that only charges says what to choose                           | `state = "charging"`                                   | the same, `core.source.charging`                                                                 |
| n3  | a phone another program holds is busy                                   | `state = "busy"`                                       | the same, `core.source.busy`                                                                     |
| n4  | a phone has no Trash                                                    |                                                        | phone R; cursor `a.jpg`; run `trash` → refused `core.operation.refused.no-trash`, no question     |
| n5  | a cancelled delete deletes nothing                                      |                                                        | phone R; cursor `a.jpg`; run `delete`; answer `cancel`                                           |
| n6  | a program gets no file of a phone                                       |                                                        | `save-command`; phone R; cursor `a.jpg`; `run-command R` → `refused not-on-disk`                 |
| n7  | a link is not copied to a phone                                         | `to-a` → `a.txt`                                       | mac L; phone R; cursor `to-a`; run `copy` → no question; done, 0 items, the line `core.report.refused.link` |
| n8  | a name the phone refuses is not copied                                  | `a:b.txt`                                              | mac L; phone R; cursor; run `copy` → no question; done, 0 items, `core.report.refused.invalid-character` |
| n9  | a phone pulled out while it is listed keeps the panel where it was      | `fail unplug on list`                                  | `open-zone R …` → `zones-changed` without it, `open-failed core.source.gone`; the panel keeps its folder |
| n10 | a phone pulled out while a file is sent has no file under its name      | `fail unplug on send after 4096`; `big.bin` 1 MiB      | mac L; phone R; run `copy` → failed `core.operation.zone-gone`, two lines: `core.report.left-unfinished` with the hidden name, `core.report.failed.gone`    |
| n11 | a file larger than the free space is not sent                           | `free = 1000`; `big.bin` 1 MiB                         | mac L; phone R; run `copy` → the question's space note (in the JSON: the report's line of a question holds no notes); `confirm` → the line `core.report.failed.no-space` |
| n12 | a skipped conflict keeps the phone's file                               | `a.jpg` 5 bytes                                        | mac L; phone R; run `copy`; `confirm`; `skip`                                                    |
| n13 | another case of a name is a conflict                                    | `ignores-case`; `A.JPG` 5 bytes                        | the same; the question names both, its title the phone's                                                                |
| n14 | a phone that cannot rename keeps the old file when asked to             | D; `a.jpg` 5 bytes                                     | `confirm` → the conflict, which offers no Rename the existing; `replace` → the delete-first question; Enter's answer `skip`                          |
| n15 | after the cable was out nothing is deleted                              |                                                        | phone R; run `delete`; `unplug` → the question closed, the run failed; `plug`; phone R           |
| n16 | an answer that cannot be read lists nothing                             | `fail malformed on list`                               | `open-zone R …` → `open-failed core.source.silent`; the phone's one zone `My phone` says so, its storage's zone is gone                             |
| n17 | a phone that cannot rename refuses a rename                             | D                                                      | phone R; cursor; run `rename` → refused before a question, `core.operation.refused.no-rename`                       |
| n18 | one of two entries of one file is never replaced                        | `ignores-case`; `second-entries` `DCIM/a.jpg`, `A.JPG`; `a.jpg` 5 bytes | mac L; phone R; run `copy`; `confirm`; `replace` → done, 0 items, the line `core.report.skipped.one-file`; both entries as they were |
| n19 | a delete of one of two entries of one file says so                      | the same                                               | phone R; cursor `a.jpg`; run `delete` → the question's note `core.question.one-file`; `cancel`   |
| p1  | both storages of a phone are places                                     | storages `Internal`, `Card`                            | `open-zone L …Internal`, `open-zone R …Card`, `open`, `parent`                                   |
| p2  | a phone whose files are allowed shows its storages                      | `state = "locked"`                                     | `unlock` → `zones-changed` with the storage; `open-zone R …`                                     |
| p3  | two files of one name are two rows, each copied as itself               | `a.jpg` 3 and 5 bytes                                  | phone L; `open R p3`; select `a.jpg`, `a (2).jpg`; run `copy` → 3 and 5 bytes on the Mac         |
| p4  | a folder is copied to a phone and checked                               | `trip/` with `1.jpg`, `sub/2.jpg`                      | mac L; phone R; run `copy`, `verify = true`                                                      |
| p5  | a folder is copied from a phone                                         | `DCIM/trip/…`                                          | phone L; `open R p5`; run `copy`                                                                 |
| p6  | a file goes from one phone to the other                                 | a second phone, `Other phone`                          | `open-zone L …`, `open-zone R "Other phone — Internal"`; run `copy`                              |
| p7  | a move to a phone removes the Mac's file last                           | `b.jpg`                                                | mac L; phone R; run `move`; the Mac's file absent                                                |
| p8  | a move from a phone removes the phone's file last                       |                                                        | phone L; `open R p8`; run `move`; the phone's file absent                                        |
| p9  | a move within a phone                                                   | a folder `Pictures`                                    | both panels on the phone, `open L DCIM`, `open R Pictures`; run `move`                           |
| p10 | a rename on a phone                                                     |                                                        | phone R; run `rename`, `name = "b.jpg"`                                                          |
| p11 | a copy under a new name on a phone loses the date and says so           |                                                        | phone R; run `copy-as`, `name = "b.jpg"` → `core.report.kept-partly…`                            |
| p12 | a new folder and a new empty file                                       |                                                        | phone R; run `make-folder`, then `make-file`                                                     |
| p13 | the selected files move into a new folder                               | `a.jpg`, `b.jpg`                                       | phone R; select both; run `move-to-new-folder`                                                   |
| p14 | a folder is deleted with what is in it                                  | `DCIM/trip/` with two files                            | phone R; cursor `trip`; run `delete`                                                             |
| p15 | a replacement on a phone that renames                                   | `a.jpg` 5 bytes                                        | mac L; phone R; `confirm`; `replace`; no hidden name left                                        |
| p16 | a replacement on a phone that cannot, accepted                          | D; `a.jpg` 5 bytes                                     | `confirm`; `replace`; the delete-first question; `replace`                                       |
| p17 | a phone that drops dates, as the first one does, says so                | `drops-dates`; `b.jpg`                                          | mac L; phone R; run `copy` → done, the line `core.report.kept-partly` about the date; the question has `only-content`, as no write showed it before                                       |
| p18 | a selection is saved on a phone and loaded again                        | `a.jpg`, `b.jpg`                                       | phone R; select `a.jpg`; commands `save-selection`, `confirm`, `unselect-all`, `load-selection`; run `copy` to the Mac → `a.jpg` alone is there |
| p19 | a phone's folder is sized                                               | `DCIM/trip/` 1000 and 24 bytes                         | phone R; cursor `trip`; command `count-entries` → `core.panel.counted`, 1024 bytes               |
| p20 | a phone that leaves and comes back as its files are allowed shows its storages | `state = "locked"` | `allow-access` → one `zones-changed` with the storage, no `open-failed`, the panels as they were, the phone opened twice (p2: once); `open-zone R …` |

- The Mac's file of a copy is `home/<case>/a.jpg`, 3 bytes, unless the table says otherwise. Actions are
  `file-operations.<name>`; every answer is written out in the file.
- The check of a case file's `second-entries` has a test for each refusal (`crates/sandbox`, negative:
  `a_second_entry_that_is_none_is_refused`).
- The exact keys and the place of a refusal (before or after a question) are those of plan 04's steps; where the table
  and a built step differ, the step is right and the table is corrected in this commit, never the golden alone.
- The question of a copy from the Mac to a phone says what is kept by one note, `core.question.transfer.only-content`,
  or `no-dates` once a write showed that dates are dropped; one between two phones says neither until then (p6).
- A negative case: the sandbox byte for byte, **and every phone's objects** as they were: by path, size and date, never
  by handle, as every plug after the first gives each object another one (n15, p20). A case never pulls the cable before
  the first byte of a send: the fake then keeps an entry without a file, as a phone may, which 04/05 and 04/07 test.
  n10's fake drops the cut file, as Android's source does; that a phone may keep it is tested in
  `crates/e2e/tests/it/phones/` (plan 04).
- The breakdown on a phone, two roots at once and the timeouts are not cases: 03/03 and 02/03 test them.

### The UI

- `SandboxStep` gains `open-zone` (`panel`, `zone`) and the core-only `plug`, `unplug`, `unlock`, `allow-access`: a
  person does those to the phone, not to the screen. The UI replays n1–n5, n7–n14, n16–n19, p1, p3–p17; n6 holds
  `save-command`, n15, p2 and p20 a cable or an access, p18 and p19 a `command`.
- `caseSnapshot` takes the case's `zones`; `rowsView` the zone's id. `open-zone` clicks the tab of that name in that
  panel, expects `open_zone` sent with that id, then the rows, or the notice line.
- `app/ui/e2e/phones.spec.ts`, by the keyboard alone, the core mocked. Negative:
  `a locked phone's tab says why and keeps the panel` (the description read by role),
  `Escape on the delete-first question sends cancel`, `Enter on the delete-first question skips`. Positive:
  `two phones stand in the two panels`, `a phone that goes away leaves the tabs and its panel goes home` (a pushed
  `zones-changed` and `panel-changed`).

## Tests

- `crates/sandbox/src/case_file.rs`, negative: `rejects_two_phones_of_one_name`,
  `rejects_a_phones_path_that_climbs_out`, `rejects_a_file_and_a_folder_of_one_path_on_a_phone`,
  `rejects_a_charging_phone_with_a_storage`, `rejects_a_step_that_names_no_phone`, `rejects_a_zone_no_phone_has`,
  `rejects_a_phones_expectation_that_says_two_things`, `rejects_an_unknown_ability`. Positive:
  `reads_a_phone_with_its_storages_and_its_fault`, `two_files_of_one_path_are_two_objects`,
  `every_case_file_of_the_repository_is_valid` (with `android`).
- `crates/sandbox/src/checklist.rs`, positive: `a_phones_case_says_what_it_needs_by_hand`.
- `crates/e2e/tests/it/sandboxes.rs`, negative: `a_change_on_a_phone_in_a_negative_case_fails`,
  `a_phones_expectation_that_does_not_hold_is_reported`, `a_serial_number_that_reaches_a_golden_fails_the_case`.
  Positive: `the_android_cases_hold`, `every_case_file_has_its_test`, `every_registered_module_has_a_case_file`.
- `app/ui/e2e/sandboxes.spec.ts` (the cases above), `phones.spec.ts`.

## Checks

- `cargo nextest run -p commander-sandbox`
- `npm run test:e2e:core` (fails only for the missing goldens), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the two goldens
  read against the table, `git status` shows **no other golden changed**, then `npm run test:e2e:core` again
- `for i in $(seq 20); do cargo nextest run -p commander-e2e the_android_cases_hold || break; done`: twenty times the
  same (the bus has a thread of its own)
- `npm run test:e2e:ui`, every screenshot unchanged
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `taplo fmt --check`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run sandbox -- android` once: `EXPECTED.md` lists the thirty-nine cases

The app is not started: a development build would open the phone that is plugged in.

## Docs

`docs/testing.md`, "Sandboxes": `[[case.phone]]` with its keys, the five steps and their ends, `expect.phone`, the fixed
order of lines, the zone in the lines and the JSON; `android.toml`, 19 negative and 20 positive cases, which of them the
UI replays; `CORE_FEATURES` with `android`; `phones.spec.ts`.

## Commit

`test(sandbox): the phones' cases`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- Checked against 04/04–04/10: n4 and n17 end `refused` before a question; n7 and n8 ask nothing and end `done` with a
  `refused` line, as the disk's copy does; n11 asks with the space note and ends `done` with the line
  `core.report.failed.no-space`; n10 and n15 end `failed` with `core.operation.zone-gone`.
- n9: only a panel that shows a gone zone goes home (03/02), so this open just fails. n15 is the case whose panel goes
  home.
- p11 and p17 end with `core.report.kept-partly`, its `lost` the modification date.
- The hidden name in n10's line is `.big.bin.ccpart-1-1`: the run's number starts at 1 in each composed app, so the
  golden is stable.
- The runner's phones are on `Usb::Simulated`; a case never starts the app and never asks `Host::system`.

## Notes from the implementation

The step is built in two parts, one commit each:

| Part | What                                                                                                              |
| ---- | ----------------------------------------------------------------------------------------------------------------- |
| A    | the case file's phones, the runner, the UI's replay and flow, the documents, and every case but those of part B   |
| B    | the cases that need a move or a copy within a phone: p7, p8, p9, p11 and p13; after 04/10                         |

Part A, where the code differs from the text, or the text left it open.

- **`android.toml` held 34 cases after part A**, 19 negative and 15 positive; with part B it holds 39.
- **The checks are in `phone_checks.rs`**, not in `case_checks.rs`. Refused too: a folder named twice (the fake would
  make two), a phone that is ready without a storage (nothing would be waited for), a name that is not plain, a second
  entry that is taken. An expectation names a storage's zone, never the phone's own.
- **`CasePhones::are_told_by` stands for `expected_zones`**: what is waited for is not only the names but that no
  storage has a notice, or that a phone has one.
- **How much is free is no line.** It is asked of a phone after a write whenever its thread gets its turn, then a
  `zones-changed` and a `panel-changed` come that say nothing else. They are left out of the report and the JSON and end
  no wait; a wait for a count would else end at one.
- **The lines of a step are put in order after it**, not gathered before: `in_order` in `sandboxes/phones.rs`. Of a
  panel that went home only what it said from then on is kept, as the operation may have listed the gone folder again
  first. `open-failed` goes with its panel. A `fail` of `malformed` is such a step too: the zone's notice and the
  `open-failed` race.
- **Such a step ends by the snapshot**: the zones, no operation, no question, both panels `Ready`; then the barrier.
  Each wait in it ends with the runner's guard.
- **Two waits of the runner could end at the wrong event**, seen with twelve runs at once: the load of a list ended at
  `core.panel.list.reading`, and the answer of a save took in the panel's new list before it waited for it. Both are of
  the runner, not of the app.
- **`Player`'s zones are in `sandboxes/run/zones.rs`**, so that `run.rs` does not grow more.
- **A case that failed forgets its phones' cues**: the drop of a phone would else hide why it failed.
- **The UI's replay looks at more of each question**, for every feature: its message, its notes, the two names of a
  conflict. A case whose folder the golden does not hold fails now, where an empty list was compared before.
- `sandboxes.spec.ts` waits for the question's own dialog to go where the operation's end comes in a dialog (n10, n11).
- `phones.spec.ts` takes the delete-first question from the golden of n14, so it is the one the core asks.

Part B, the same.

- **`android.toml` holds the 39 cases**, 19 negative and 20 positive. The UI replays 33, p7, p8, p9, p11 and p13 among
  them.
- **The order of the acts is not in a golden**: p7 and p8 show that the source is gone and its copy whole, not that the
  source went last. That is proved by the table of every request (`crates/e2e/tests/it/phones/moves.rs`).
- **p11 names the file that was copied**, `a.jpg`, in its `core.report.kept-partly`. The lost date is seen in the
  report: the new file has the phone's "now". The JSON writes every date after the sandbox's "now" as that one.
- **p13 has a third file**, `c.jpg`, which is not selected and stays.
- **p18 copies what the loaded list selected** to the Mac: the count of selected rows did not say which row it was.
- **p20 is told from p2 by a line of its own**, `phone My phone opened=2`, after `plug`, `unlock` and `allow-access`:
  how many times the app opened the phone. Between its leaving and its coming back no event is sure to come, so the
  zones cannot say it.
- **The app is gone before the tree and the phones are looked at** (`run_with`), not only before `assert_kept`.
