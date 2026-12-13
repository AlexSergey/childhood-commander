# 023/01/02 — The reading probe

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** mtp, docs

What a real phone answers when it is only read: who holds its interface at a plug, what it shows when locked or only
charging, which operations it offers, how long a folder takes by each way of listing, how fast it is read. The probe is
an `#[ignore]`d test run by hand. **It changes nothing on the phone and prints no serial number, no name and no file
name**, and both are held by the code, not by care. The answers fill the table "Measured first" of
[`../00-design.md`](../00-design.md) for the first phone. It also builds the first piece of the session, the single
transaction (`Turn`), which 02/03 extends.

## Consumes

01/01: `UsbBus`, `UsbLink`, `UsbEvents`, `UsbError`, `UsbPhone`, `PhoneInterface` (`commander-core`); `NusbBus`; `Op`,
`Decoder`, `Container`, `Payload`, `HEADER`, `Handle`, `DeviceInfo`, `StorageInfo`, `ObjectInfo`, `MtpError`, `MORE`;
`hex_fixture`.

## Files

- `crates/mtp/src/session.rs` (new) — the modules below, `Flow`; 02/03 puts the session itself here.
  `crates/mtp/src/session/turn.rs` (new) — `Turn`; `session/limits.rs` (new) — `Limits`; `session/recovery.rs` (new).
- `crates/mtp/src/session/scripted_link.rs` (new, `#[cfg(test)]`) — `ScriptedLink`, for this step's tests and plan 02's.
- `crates/mtp/src/error.rs` — three variants more.
- `crates/mtp/src/codes.rs` — `OK`, `SESSION_ALREADY_OPEN`; `crates/mtp/src/properties.rs` (new) — `Property`, its codes
  alone (02/01 adds the values and the lists).
- `crates/mtp/src/probe.rs` (new, `#[cfg(test)]`) — what both probes share and the ignored test `reads_the_phone`;
  `crates/mtp/src/probe/report.rs`, `crates/mtp/src/probe/reading.rs`, `crates/mtp/src/probe/cleaning.rs` (new).
- `crates/mtp/src/lib.rs` — the modules; `session` and `properties` with the same `expect(dead_code)` as 01/01's.
- `fixtures/mtp/recorded-device-info.hex`, `recorded-storage-info.hex` (new) — from the run, cleaned.
- `docs/plans/023-android-devices/00-design.md` — the table "Measured first" and what it corrects; this plan's
  `readme.md`; `docs/testing.md`.

## Produces

```rust
// crates/mtp/src/error.rs
pub(crate) enum MtpError { Malformed, /// The phone's answer is not OK.
    Refused { code: u16 }, /// Stopped by the one who asked.
    Cancelled, Link(UsbError) }                                             // From<UsbError>

// crates/mtp/src/codes.rs
pub(crate) const OK: u16 = 0x2001;   pub(crate) const SESSION_ALREADY_OPEN: u16 = 0x201E;

// crates/mtp/src/properties.rs
pub(crate) enum Property { Format /* 0xDC02 */, Size /* 0xDC04 */, Name /* 0xDC07 */, Modified /* 0xDC09 */ }
impl Property { pub(crate) fn code(self) -> u16; }

// crates/mtp/src/session.rs
/// Whether a reader wants more.
pub(crate) type Flow = ControlFlow<()>;

// crates/mtp/src/session/limits.rs
/// The design's "Time limits" for one operation: until the first byte of its data, for each block, for its answer.
pub(crate) struct Limits { pub(crate) first: Duration, pub(crate) block: Duration, pub(crate) answer: Duration }
impl Limits { pub(crate) fn of(op: Op) -> Self; }

// crates/mtp/src/session/turn.rs
/// One transaction at a time on a link: 0 for `GetDeviceInfo` and `OpenSession`, then from 1, `0xFFFF_FFFF` skipped.
pub(crate) struct Turn<'a> { /* link: &'a mut dyn UsbLink, transaction: u32 */ }
impl<'a> Turn<'a> {
    pub(crate) fn new(link: &'a mut dyn UsbLink) -> Self;
    /// Opens the session; one left open by a program that died is closed first, once.
    pub(crate) fn open(&mut self) -> Result<(), MtpError>;
    pub(crate) fn close(&mut self) -> Result<(), MtpError>;
    /// An operation without data; the answer's parameters, those not sent as 0.
    pub(crate) fn ask(&mut self, op: Op, params: &[u32]) -> Result<[u32; 5], MtpError>;
    /// An operation whose data comes from the phone, handed on block by block; `Break` recovers and gives `Cancelled`.
    pub(crate) fn read(&mut self, op: Op, params: &[u32], data: &mut dyn FnMut(&[u8]) -> Flow)
        -> Result<[u32; 5], MtpError>;
    /// `read` into memory; more than `most` bytes is `Malformed`.
    pub(crate) fn read_all(&mut self, op: Op, params: &[u32], most: usize) -> Result<Vec<u8>, MtpError>;
}

// crates/mtp/src/session/recovery.rs
impl Turn<'_> {
    /// Cancels `transaction` and waits for the phone to be ready: at most twenty rounds of one status request (1 s) and
    /// one `receive` of 250 ms whose bytes are dropped, then the halts cleared. `Link(TimedOut)` when it is not back.
    pub(crate) fn recover(&mut self, transaction: u32) -> Result<(), MtpError>;
}
```

- **`Limits`**: opening, device and storage info 5 s; `GetObjectHandles`, `GetObjectPropList` 60 s to the first byte;
  the other questions 10 s; a block of data 15 s; the answer 10 s, after a send, a delete, a move or a rename 60 s.
- **A data phase**: the first receive asks one packet, to know the length; then never more than what is left, rounded up
  to whole packets, at most 512 KiB, so the answer is never swallowed with the data. The header may come alone or with
  the first bytes. An empty transfer between the data and the answer is read past once. An answer in place of the data
  is the answer (`Refused`). Another transaction's number, another operation's code in the data header, or a phase that
  ends short of its length is `Malformed`.
- **02/03 goes on from here**: it keeps the signatures of `ask`, `read`, `read_all`, puts the link and the number behind
  `Session::turn`, and adds the token, the slices of a wait and the rest of its rules to these files.

```rust
// crates/mtp/src/session/scripted_link.rs
/// A link with a script: what was sent is kept, what is received comes from the script or from `answer`.
pub(crate) struct ScriptedLink { pub(crate) sent: Vec<Vec<u8>>, /* packet, transfers left, answer */ }
pub(crate) enum Transfer { Bytes(Vec<u8>), Fails(UsbError) }
impl ScriptedLink {
    pub(crate) fn new(packet: usize, transfers: Vec<Transfer>) -> Self;
    /// Asks `answer(op, transaction, params)` for the transfers after each command.
    pub(crate) fn answering(packet: usize, answer: impl FnMut(u16, u32, &[u32]) -> Vec<Transfer> + Send + 'static)
        -> Self;
}

// crates/mtp/src/probe/report.rs
/// What a line may hold: no variant takes a `String`, so no text of a phone can be printed.
pub(crate) enum Value { Count(u64), Code(u16), Yes(bool), Millis(u64), BytesPerSecond(u64), Percent(u64),
    Word(&'static str) }
pub(crate) struct Report { /* lines */ }
impl Report {
    pub(crate) fn say(&mut self, label: &'static str, values: &[Value]);
    pub(crate) fn lines(&self) -> &[String];
}

// crates/mtp/src/probe.rs
/// What the person running it asked for, from the environment; `Err` says what is missing.
pub(crate) struct Asked { pub(crate) what: What, pub(crate) moment: Moment, pub(crate) folder: Option<String> }
/// The one phone that shows its files or its debugging interface, or why there is none to probe.
pub(crate) fn the_phone(bus: &dyn UsbBus, report: &mut Report) -> Option<UsbPhone>;

// crates/mtp/src/probe/reading.rs
/// The only operations the reading probe may send.
pub(crate) const READS: [Op; 12] = [GetDeviceInfo, OpenSession, CloseSession, GetStorageIds, GetStorageInfo,
    GetObjectHandles, GetObjectInfo, GetObject, GetObjectPropsSupported, GetObjectPropValue, GetObjectPropList,
    GetPartialObject64];
/// A `Turn` that refuses any other operation before a byte is sent.
pub(crate) struct Reading<'a>(Turn<'a>);
pub(crate) fn read_the_phone(link: &mut dyn UsbLink, events: &mut dyn UsbEvents, asked: &Asked,
    clock: &dyn Fn() -> Duration, report: &mut Report) -> Result<(), MtpError>;

// crates/mtp/src/probe/cleaning.rs
/// A dataset safe to commit: the maker, the model, the versions, the serial number, the storage's name and identifier
/// written as `x`s of the same length; the sizes as fixed ones. The operations and the layout stay.
pub(crate) fn cleaned_device_info(bytes: &[u8]) -> Result<Vec<u8>, MtpError>;
pub(crate) fn cleaned_storage_info(bytes: &[u8]) -> Result<Vec<u8>, MtpError>;
```

**What the environment says.** `COMMANDER_PROBE=read`, else the test fails with how to run it and opens nothing.
`COMMANDER_PROBE_MOMENT` is the moment's name in the table below, for the first line of the output.
`COMMANDER_PROBE_FOLDER` (optional) is a folder from the storage's root, such as a camera folder, for the listing;
without it the probe takes, of the root's folders and theirs, the one with the most entries. It is never printed, nor is
an error that would hold it.

**What it measures, in order**, one line each:

1. The interface shown (files, with its class; debugging alone), its number of endpoints and the packet's size.
2. The claim: the time, or `busy`, tried five times one second apart (the wait is the event pipe's limit or a channel
   nobody sends on, never a sleep).
3. The device info: whether the first packet held the header alone; each operation of `Op::ALL` offered or not; the
   number of others. The cleaned bytes, as hex.
4. The storages: how many, the access of each, how full in percent. The first one's info, cleaned, as hex.
5. With no storage: it waits for the phone's events for at most 60 s (the person unlocks the phone or turns on File
   transfer), says each event's code and time, then the number of storages again.
6. The listing of the chosen folder, the number of entries said: the handles; one `GetObjectInfo` per entry (at most 1
   000 of them); the property lists of name, size, format and date (one request each, depth 1), their number of elements
   compared with the handles; each way twice, in the order A B B A, as the phone warms up.
7. The properties offered for an ordinary file: name, size and date, each yes or no.
8. Reading the folder's largest file, its bytes thrown away: at most 256 MiB by `GetPartialObject64` in blocks of 1 MiB,
   then 4 MiB; then at most one hundred of the smallest files, each by `GetObject`.
9. A read of that largest file stopped after 8 MiB: the time until the phone is ready, and whether the next question is
   answered in the same session. (The cancel changes nothing on the phone.)
10. The session closed, and whether the next open succeeds. Whatever ends the run earlier, the session is closed before
   the probe returns.

**The moments**, each a run of its own:

| Moment          | What the user does first                                              | What it answers                                  |
| --------------- | --------------------------------------------------------------------- | ------------------------------------------------ |
| `unlocked`      | the phone unlocked, File transfer chosen, plugged in for a minute      | 1–10                                             |
| `fresh-plug`    | unplugs it, plugs it in, the probe started within five seconds         | who holds the interface at a plug                |
| `locked`        | locks it, unplugs it, plugs it in, leaves it locked; unlocks it when told | what locked looks like, the events of an unlock |
| `charging`      | chooses charging only in the USB notification; File transfer when told | what charging only looks like                    |
| `camera-opened` | opens the Mac's photo import app, sees the phone or not, then the probe | whether that service holds it                    |

**Who holds it** is read beside `fresh-plug` and `camera-opened`, by the system's own registry tool, which opens
nothing: `ioreg -r -c IOUSBHostInterface -l -w 0 | grep -o '"UsbExclusiveOwner" = .*'` (the output names a process,
never the phone). The claim was `busy` only with Image Capture open, and closing that program freed the phone, so the
service was not ended: "not measured", and not to be tried any more (the user's decision 12).

## Tests

All run without a phone, on `ScriptedLink`.

- `crates/mtp/src/session/turn.rs` and `recovery.rs`, negative: `an_answer_of_another_transaction_is_malformed`,
  `a_data_phase_that_ends_early_is_malformed`, `a_refusal_in_place_of_the_data_is_its_code`,
  `a_transfer_that_times_out_is_the_links_error`, `more_than_the_most_is_malformed_and_not_kept`,
  `a_phone_that_stays_busy_ends_the_recovery` (twenty rounds, then `TimedOut`). Positive:
  `a_question_gives_its_five_parameters`, `a_header_alone_is_accepted`,
  `a_phase_that_fills_its_packets_reads_past_the_empty_one` (and the same without the empty one),
  `a_receive_never_asks_past_the_phase`, `a_session_left_open_is_closed_and_opened_again`,
  `a_stopped_read_sends_the_cancel_with_its_transaction_and_the_next_question_is_answered`,
  `each_operation_has_its_limits`.
- `crates/mtp/src/probe/reading.rs`, negative: `an_operation_that_changes_is_refused_and_nothing_is_sent` (every `Op`
  outside `READS`), `the_whole_run_sends_only_reading_operations` (the commands of `ScriptedLink::sent` after a full run
  against an answering script), `the_output_holds_no_text_of_the_phone` (a script whose serial, maker, model, storage
  and file names hold `CANARY`, the folder asked for too: no line holds it), `a_phone_without_storages_is_not_listed`.
  Positive: `the_run_says_each_measurement_once` (the labels, with a clock the test moves).
- `crates/mtp/src/probe.rs`, negative: `without_its_word_the_probe_opens_nothing`, `two_phones_are_said_and_not_opened`.
- `crates/mtp/src/probe/cleaning.rs`, negative: `a_cleaned_dataset_holds_no_text_of_the_phone` (`CANARY` in each
  string). Positive: `a_cleaned_dataset_is_read_as_before` (operations and layout).
- `crates/mtp/src/properties.rs`, positive: `each_property_has_its_code`.
- `crates/mtp/src/datasets.rs`, positive: `the_recorded_datasets_are_read` (the two recorded fixtures).

`reads_the_phone` is `#[ignore = "opens the phone plugged in; run by hand (plan 023, 01/02)"]`.

## Checks

- `cargo nextest run -p commander-mtp` (no phone is opened: `reads_the_phone` is listed as skipped)
- `cargo nextest run -p commander-mtp --run-ignored only` without the environment: fails with how to run it, opens
  nothing
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

**Stop here: report "ready, nothing was run", with the moments and the command.** The checks above are the
implementer's; nothing has opened a phone yet. The controller asks the user to plug in and unlock the phone, and asks
again before each moment.

After the controller's word, per moment:

- `COMMANDER_PROBE=read COMMANDER_PROBE_MOMENT=unlocked cargo nextest run --release -p commander-mtp --run-ignored only
  --no-capture -E 'test(=probe::reads_the_phone)'`
- The two recorded fixtures read by eye, the text column too (`xxd -r -p | strings`), before they are staged
- `git diff --cached` read once for a model, a maker or a serial number: none

## Docs

- `00-design.md`, "Measured first": a column "First phone (2026-12-…)" with the number or "not measured: why"; the
  second phone "in 05/03". Every sentence of the design an answer contradicts is corrected in the same commit ("Finding
  a phone", "The abilities", "The listing", "Phones as zones") and listed in this plan's conclusions. Step 03/04 is
  closed, and the notice's text says how to free the phone by hand.
- This plan's `readme.md`, "Conclusions": the numbers, by the moments; "measured on the first phone only".
- `docs/testing.md`, "Measurements": the reading probe, its command, that it stops without its word.
- No model, maker, carrier or Android build in any of them: "the first phone", and its Android's major version.

When a decision of the user's no longer holds (decisions 5, 7 to 9), the step stops after the runs and the controller
asks the user before 02/01 goes on.

## Commit

`test(mtp): a probe that reads a phone, and what the first one answered`

## Notes from the implementation

- Run on the first phone on 2026-12-12, at every moment of the table; the answers are in the design's "Measured first"
  and in this plan's [conclusions](./readme.md). Runs were added: the screen locked while in use, the folder with the
  most entries, and one after the moments `locked` and `charging`, which found the phone back.
- Only `unlocked` lists folders and reads files; the other moments ask who holds the phone and what it shows.
- The whole run has ten minutes and the search for the fullest folder one, so a phone that answers slowly ends by the
  normal close. After a failed run the second session is opened only once the phone answered a closing by its number.
- `recover` waits for a ready status **and** a receive of 250 ms that brings nothing, so a measured recovery holds that.
- The photo service held the phone while Image Capture was open. Nobody ended the service: closing the program was
  enough, and 03/04 was closed by the user's decision 12.
- A recorded text keeps its length: the maker's, the model's and the serial number's number of letters can be read from
  `recorded-device-info.hex`, nothing else of them.

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- The implementer stops where "Checks" says. If the phone is not at hand, the step is committed with its code and tests,
  "not measured" in the design's table, no recorded fixture (nor its test `the_recorded_datasets_are_read`), the status
  ⏸ hold; 01/03 and plan 02 go on.
- Nobody ends the photo service: closing the program that uses it is enough, and 03/04 is closed.
- The numbers are the first phone's alone; each place that states one says so. The second is measured in 05/03.
- 02/03 puts `Turn` on a `Wire` and moves this probe onto a `Session`; what the probe sends and prints stays.
