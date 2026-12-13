# 023/02/03 — The session

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** mtp, docs

One session with one phone: who may speak now, how long each answer may take, what a cancel and a failure do to the
phone, and when the session is over. Everything a later step asks of a phone goes through `Session::turn`. The design:
[`../00-design.md`](../00-design.md), "The protocol" ("Containers", "Sizes over 4 GiB", "Reading", "Writing", "Epochs",
"Time limits", "Threads and locks"), "The abilities"; agent's call 12.

## Consumes

01/01: `UsbLink`, `UsbError`; `Op`, `Container`, `ContainerKind`, `Payload`, `Handle`, `Decoder`, `DeviceInfo`,
`StorageInfo`, `ObjectInfo`, `MORE`. 01/02 and 01/03, all in `crates/mtp/src/session/`: `Turn` (`new`, `open`, `close`,
`ask`, `read`, `read_all`, `write`, `recover`), `Limits`, `Flow`, `ScriptedLink`; the whole `MtpError`, `OK`,
`SESSION_ALREADY_OPEN`, the two probes. 02/01: `Property`, `decode_property`, the fixtures and the strategies of `fuzz`.
02/02: `FakePhone`, `FakeUsbBus`, `Fault`, `PhoneOperation`. The core: `CancelToken`; `commander-testing`: `Gate`.

It relies on 01/01's contract of the link: after `TimedOut` a `receive` is still pending and no byte is lost; the next
one, **of the same length**, takes it up; `clear_halts` and the drop of the link cancel it and drop its bytes.

**What changes of 01's `Turn`.** It was one caller with one link. Here the link, the buffer and the transaction's number
become a `Wire` that the session owns, and a `Turn` borrows it for one caller. `ask`, `read`, `read_all` and `write`
keep their signatures and the bytes they send; their waits become slices, they look at the token, and an error decides
what becomes of the session. `Turn::{new, open, close}` move into `Session::open` and `Session::close`. Both probes run
on a `Session`, in one turn; what they send and print stays, and so do their tests.

## Files

- `crates/mtp/src/session.rs` — `Session`, `Epoch`, `Epochs`, `SessionEnd`, `Notice`, the queue of turns.
- `crates/mtp/src/session/wire.rs` (new) — `Wire`: the link, the buffer, the length of a pending receive, the
  transaction's number, the slices.
- `crates/mtp/src/session/turn.rs` — the phases on a `Wire`, the token, the errors.
- `crates/mtp/src/session/limits.rs` — what a cancel may cut; 15 s for the first byte of a file's bytes.
- `crates/mtp/src/session/recovery.rs` — the recovery below in place of 01/02's count of rounds.
- `crates/mtp/src/session/questions.rs` (new) — the typed questions.
- `crates/mtp/src/session/fuzz.rs` (new, `#[cfg(test)]`).
- `crates/mtp/src/abilities.rs`, `crates/mtp/src/events.rs` (new).
- `crates/mtp/src/codes.rs` — `SESSION_NOT_OPEN` (`0x2003`), `DEVICE_BUSY` (`0x2019`), the events' codes.
- `crates/mtp/src/session/scripted_link.rs` — `ScriptedLink::counting()` (what is sent is counted, not kept), the
  longest buffer and the number of receives it was asked.
- `crates/mtp/src/probe.rs`, `probe/reading.rs`, `probe/writing.rs` — on a `Session`.
- `crates/mtp/src/lib.rs` — the modules; the `expect(dead_code)` lines that no longer hold.
- `docs/architecture/README.md`.

## Produces

```rust
// crates/mtp/src/session.rs
/// The number of an opened session, never used again in the run; `Display` is the decimal number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Epoch(u64);
/// Counts them, from 1; one for the whole `PhoneZones`.
#[derive(Debug, Default)]
pub(crate) struct Epochs(AtomicU64);      impl Epochs { pub(crate) fn next(&self) -> Epoch; }
impl Epoch { pub(crate) fn get(self) -> u64; }

/// Why a session is over. A session that is over never comes back; a new one has a new epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionEnd {
    /// The phone was unplugged.
    Gone,
    /// It stopped answering within a limit, or answered what cannot be read.
    Silent,
    /// It answers, but did not come back from a cancel: the phone can be opened again.
    Stuck,
    /// We closed it.
    Closed,
}
pub(crate) enum Notice { /// Asked for by `turn_if_free`: the last turn ended and nobody waits.
    Idle, /// Told once.
    Ended(SessionEnd) }
pub(crate) type Notify = Box<dyn Fn(Notice) + Send + Sync>;

pub(crate) struct Session;                // `Debug`: the epoch, the end; never the serial number
impl Session {
    /// Reads the device info and opens the session on a link just claimed. `notify` is called with no lock held.
    pub(crate) fn open(link: Box<dyn UsbLink>, epoch: Epoch, stop: &CancelToken, notify: Notify)
        -> Result<Self, MtpError>;
    pub(crate) fn epoch(&self) -> Epoch;
    pub(crate) fn info(&self) -> &DeviceInfo;
    pub(crate) fn abilities(&self) -> Abilities;
    pub(crate) fn end(&self) -> Option<SessionEnd>;
    /// Waits for its turn, the token looked at every 250 ms: first come, first served.
    pub(crate) fn turn<T>(&self, cancel: &CancelToken, work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>)
        -> Result<T, MtpError>;
    /// `None` at once when somebody has the turn or waits for it; then `Notice::Idle` comes when it is free.
    /// `stop`: nobody will speak to the phone any more, so the session is over within a slice.
    pub(crate) fn turn_if_free<T>(&self, stop: &CancelToken, work: impl FnOnce(&mut Turn<'_>) -> Result<T, MtpError>)
        -> Option<Result<T, MtpError>>;
    /// Ends it with `Closed`; returns once the link is dropped, and within 3 s whatever happens.
    pub(crate) fn close(&self);
    /// Ends it with `Gone`, as the bus said; never waits, sends nothing.
    pub(crate) fn unplugged(&self);
}

// crates/mtp/src/session/turn.rs
/// The phone, for the time of one turn: one or more transactions that nobody comes between.
pub(crate) struct Turn<'a>;
impl Turn<'_> {
    /// An operation without data.
    pub(crate) fn ask(&mut self, op: Op, params: &[u32]) -> Result<[u32; 5], MtpError>;
    /// An operation with data for us, given in blocks of at most 512 KiB as they come.
    pub(crate) fn read(&mut self, op: Op, params: &[u32], data: &mut dyn FnMut(&[u8]) -> Flow)
        -> Result<[u32; 5], MtpError>;
    /// `read` into memory; more than `most` bytes is `Malformed`.
    pub(crate) fn read_all(&mut self, op: Op, params: &[u32], most: usize) -> Result<Vec<u8>, MtpError>;
    /// An operation with exactly `size` bytes of `data` for the phone; `written` gets each block's bytes once taken.
    pub(crate) fn write(&mut self, op: Op, params: &[u32], size: u64, data: &mut dyn Read,
        written: &mut dyn FnMut(u64)) -> Result<[u32; 5], MtpError>;
}

// crates/mtp/src/session/questions.rs (new)
impl Turn<'_> {
    /// The storages that are there: an id whose low 16 bits are 0 is a slot without a card and left out.
    pub(crate) fn storages(&mut self) -> Result<Vec<(u32, StorageInfo)>, MtpError>;
    /// The children of `parent`, of the root for `None`: every number the phone lists, also one that can be no handle, as
    /// a folder is empty only when there is none. Read by `datasets::object_handles`: a count the bytes do not match is
    /// `Malformed`, never an empty folder.
    pub(crate) fn handles(&mut self, storage: u32, parent: Option<Handle>) -> Result<Vec<u32>, MtpError>;
    pub(crate) fn object(&mut self, handle: Handle) -> Result<(ObjectInfo, ObjectSize), MtpError>;
    /// At most `most` bytes (up to `READ_BLOCK`) of `handle` from `offset`; how many came, 0 at the end. Never asked
    /// from past the end: there a phone may give zeros and call it done (02/02).
    pub(crate) fn block(&mut self, handle: Handle, offset: u64, most: u32, data: &mut dyn FnMut(&[u8]) -> Flow)
        -> Result<u64, MtpError>;
}
/// A read's block, 4 MiB: on the first phone 33 MB/s against 26 by 1 MiB and 40 for a whole file, over USB 2.0; a cancel
/// and the other panel wait for one block, about an eighth of a second. The one constant 04/02 and 04/10 use.
pub(crate) const READ_BLOCK: u32 = 4 * 1024 * 1024;
/// `TooLargeToSay` (4 GiB − 1 or more) when the info says `0xFFFF_FFFF` and the phone cannot give the property.
pub(crate) enum ObjectSize { Known(u64), TooLargeToSay }

// crates/mtp/src/abilities.rs (new)
/// What `GetDeviceInfo` says the phone supports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Abilities { pub(crate) renames: bool, pub(crate) moves: bool, pub(crate) partial_reads: bool,
    pub(crate) edits: bool, pub(crate) property_values: bool, pub(crate) property_list: bool,
    pub(crate) sends: bool, pub(crate) deletes: bool }
impl Abilities { pub(crate) fn of(info: &DeviceInfo) -> Self; }

// crates/mtp/src/events.rs (new)
pub(crate) enum PhoneEvent { Added(Handle), Removed(Handle), Changed(Handle), Storages, Other }
/// `None` for bytes that are no event: an event is a hint, a bad one never ends a session.
pub(crate) fn decode_event(bytes: &[u8]) -> Option<PhoneEvent>;
```

Two things complete the design's sketch: `read` gives the response's parameters (the 64-bit partial read answers its
length there), and `turn_if_free` with `Notify` exists for 02/04's thread. `SourceEnded` carries no reason: a caller
that needs its reader's error wraps the reader and keeps it (04/05).

### Turns

The queue is a `Mutex` with a `Condvar`, held only for a moment, **never during a transfer**: it holds the next ticket,
the ticket served, the tickets given up, the thread that has the turn, the end, and the link while nobody has it.

1. `turn` looks at the end (over → its error, below) and at the token, then takes a ticket.
2. It waits while another ticket is served, at most 250 ms at a time, looking at the token and the end each time.
   Cancelled, the ticket is given up (the queue skips it) and the answer is `Cancelled`; nothing was sent.
3. Served, it takes the link out of the queue, unlocks, runs `work`, and gives the link back by a guard, so also after
   a panic. A link that comes back in the middle of a transaction (a panic) ends the session `Silent`.
4. Giving back serves the next ticket that was not given up. With none left and `turn_if_free` refused since the last
   time, `Notice::Idle` is told, after the unlock.

A turn asked by the thread that has it already would wait for itself: it is refused at once with
`Link(UsbError::Failed)`, the session untouched. A thread may hold the turns of **two** phones, the reading one inside
the writing one's.

### The states

```text
            turn                    command sent                 data done            response read
  Idle ───────────────▶ Held ────────────────────▶ Data ───────────────▶ Response ───────────────▶ Held
   ▲                     │                          │                        │
   └──── work returned ──┘            cancel, source ended, halt        limit, malformed, Failed
                                                    ▼                        ▼
                         Held ◀──── it is back ── Recovering ── 5 s ──▶ Over(Stuck | Silent)      Over(Gone) from any
```

What an event in a transaction does; "over" drops the link, wakes every waiting caller and tells `Notice::Ended` once:

| What                                                           | The session                                                                        | The caller gets                                |
| -------------------------------------------------------------- | ---------------------------------------------------------------------------------- | ---------------------------------------------- |
| the token cancelled before the command                         | stays                                                                              | `Cancelled`                                    |
| the token cancelled in a phase that may be cut (below)         | recovering, then stays, or over `Stuck`                                            | `Cancelled`, either way                        |
| the closure of `read` says `Break`                             | as a cancel; an operation that may not be cut is read to its end, unseen           | `Cancelled`                                    |
| `write`'s reader fails, or ends before `size`                  | recovering, then stays, or over `Stuck`                                            | `SourceEnded`                                  |
| a response that is not `0x2001`                                | stays; `0x2003` (no session there) is over `Silent`                                | `Refused { code }`                             |
| `Stalled` in a phase                                           | halts cleared, the response awaited 5 s: there → stays; not → over `Silent`        | `Refused { code }`, else `Link(Stalled)`       |
| a limit passed                                                 | over `Silent`, nothing more sent                                                   | `Link(TimedOut)`                               |
| an answer that cannot be read, another transaction's number    | over `Silent`                                                                      | `Malformed`                                    |
| `Link(Failed)`                                                 | over `Silent`                                                                      | `Link(Failed)`                                 |
| `Link(Gone)`, or `unplugged()`                                 | over `Gone`                                                                        | `Link(Gone)`                                   |
| `close()` while it runs                                        | over `Closed`, no recovery                                                         | `Link(Gone)`                                   |

When the first phone left USB it was `Failed` before the bus missed it: by itself (01/02) and, once, as the cable was
pulled in the middle of a send (01/03), 2 ms after the last block was taken. The session cannot tell a failed link from
a phone that left and ends `Silent`; 02/04 asks the bus whether the phone is still there. The phone's screen is not
known here either: a session and its transactions go on when it locks (the user's decision 10), and nothing in this step
ends one for it.

A turn asked of a session that is over, or waiting when it ends: `Gone` and `Closed` → `Link(Gone)`, `Silent` →
`Link(TimedOut)`, `Stuck` → `Link(Failed)`.

**What an error of an act means.** For the operations that change the phone (`SendObjectInfo`, `SendObject`,
`DeleteObject`, `MoveObject`, `SetObjectPropValue`, the editing ones): not done is `Refused` **by a code that says that
nothing began** (the table), and `Cancelled` before the command was sent; **anything else is unknown**, a refusal too:
to be looked up, in a new session when this one is over, never assumed. Once a byte of `SendObject` or
`SendPartialObject` was handed over, every refusal of it is unknown. `Turn::act` and `act_with` are the only way to send
an act from outside `session/` (`Op::changes` says which they are, and `read`, `read_all` and `read_as` refuse them
unsent), and say it by `ActError::{NotDone, Unknown}`.

| Code that means "not done"                                                        | Why nothing began                                               |
| --------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| `0x2004`, `0x2005`, `0x2006`, `0x2008`, `0x2009`, `0x200B`, `0x201A`, `0x201D`, `0x2020` | what was asked cannot be: the number, the operation, a parameter, the storage, the object, the format, the parent, the destination |
| `0x2003`                                                                          | there is no session to act in                                   |
| `0x200E`, `0x200F`                                                                | the storage is read only, the access is denied                  |
| `0x200D`, but not of `DeleteObject`                                               | the object is protected; in a delete it may be one of many      |
| `0x2015`, `0x2019`                                                                | no file was announced; the phone is busy with something else    |
| `0xA801`, `0xA803`, `0xA809`, `0xA80A`                                            | the property or its value is not taken; the file is too large   |
| `0x200C` of `SendObjectInfo` alone                                                | no room: told before anything is made                           |
| `0x2002` of `SetObjectPropValue` alone                                            | no reason said; on the first phone nothing had changed, and by Android's source a rename that fails is put back |

Every other code is unknown: `0x2012` deleted a part, `0x2007` took a part, `0x2013` lost the storage, perhaps on the
way, `0x201F` was cut, `0x2002` of a delete or a move says nothing at all. `0x2002` of `SendObjectInfo` may have left an
entry: by Android's source a folder is listed before it is made, and stays listed when it cannot be made; on a storage
that ignores case it then stands for the old folder. For a file nothing was made, but `act_with` does not know the kind.
The answer to `SendObjectInfo` names the storage, the parent and the new handle: whoever sends checks them before
`SendObject` (04/05). When they are not the ones asked for, any question in its place makes the phone take no bytes for
it (the specification, D.2.12); the entry it made for the announcement may stay listed, without a file. After a
`SendObject` that failed in any way, a refusal included, or never came, a part or an entry without a file may be left on
the phone: look.

### A transaction, byte by byte

1. Ids count from 1 in a session, skipping `0` and `0xFFFF_FFFF`; `GetDeviceInfo` and `OpenSession` before it carry 0.
2. **The command**: one container of 12 + 4 × parameters bytes, one `send`.
3. **Data for the phone**: blocks of 512 KiB, the header in the first; the length is `size + 12`, or `0xFFFF_FFFF` when
   that does not fit below it. Each block is filled from the reader before it is sent (`Interrupted` is tried again), so
   only the last is short. A total that divides by the packet ends with an empty `send`. `written` is told after each
   block its payload bytes (the header not counted), not the sum, as `Copier::copy_data` does. The reader is never read
   past `size`.
4. **Data for us**: the first `receive` asks one packet, to know the length; then at most what is still to come, rounded
   up to the packet and at most 512 KiB, so a phone that leaves out the empty packet never gets its response mixed into
   the data. With the length `0xFFFF_FFFF`, whole buffers until a short packet. A header alone in the first packet is
   accepted; another operation's code in it is `Malformed`, as are fewer or more bytes than it says. A response in place
   of the data is the answer.
5. **The response**: one packet. One empty packet before it is skipped, a second is `Malformed`. Its transaction must be
   ours; the response of the transaction cancelled **just before** may still come, once, and is dropped.

One buffer of 512 KiB is kept with the link and used both ways; `read_all` grows only with the bytes that came.

### The limits

Nobody reads a clock. Every wait of `receive` is cut into slices of 250 ms; a slice that ended `TimedOut` counts 250 ms.
Between two slices the token is looked at (where it may cut) and the closing.

**Every question ends.** A wait has its limit of the table, and all waits of one question have one together, which no
byte sets back: the larger of its limits for the first byte and for the answer, and the time of the bytes asked for at a
floor of **128 KiB a second**. A small question has 10 s in all, a folder's list 60 s, a block of 4 MiB 15 s + 32 s. The
floor is about an eighth of the slowest USB a phone speaks (12 Mb/s), so a slow but honest phone passes it; the first
one gave 33 MB/s. `storages` is one question however many there are (10 s, each send counted as the second it may take),
asks about 8 at most and takes 4 KiB from each. An answer longer than it may be is `Malformed` as soon as that is seen,
the session over, nothing more read or sent.

| Limit | First byte of the answer of                                                                                                        | May a cancel cut it                                    |
| ----- | ---------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| 5 s   | `GetDeviceInfo`, `OpenSession`, `CloseSession`, `GetStorageIDs`, `GetStorageInfo`                                                  | no (only `stop` while opening)                         |
| 10 s  | `GetObjectInfo`, `GetObjectPropValue`, `GetObjectPropsSupported`                                                                   | no: the next question looks at the token               |
| 60 s  | `GetObjectHandles`, `GetObjectPropList`                                                                                            | yes                                                    |
| 15 s  | `GetPartialObject64`, `GetObject`                                                                                                  | the first once 250 ms pass without a transfer, the second yes |
| 60 s  | `SendObject` (its response), `SendObjectInfo`, `DeleteObject`, `MoveObject`, `SetObjectPropValue`, the editing ones                | `SendObject` until its last block was sent; the rest no |

Within a data phase 15 s for one transfer of at most 512 KiB is the limit, and 15 s for one `send` (5 s for the
operations of the first row).

### Recovery

After a cancel, a source that ended or a `Break`, for at most 5 s counted as above and at most 16 MiB read:

1. `cancel(transaction, 1 s)` once.
2. `receive` one slice and drop what comes (what was on its way; in a send, nothing): of the pending receive's length
   when there is one, else of the whole buffer.
3. `status(1 s)`: `0x2001` → step 4; `0x2019`, or `TimedOut` (counted as its 1 s) → back to 2; `Stalled` →
   `clear_halts`, back to 2; any other code → step 4.
4. `receive` one slice more, dropping what comes (a response of the cancelled transaction, perhaps); then `clear_halts`,
   which also drops the pending receive, so nothing of it meets the next answer. It is back.

The first phone was back 1.3 s after a stopped read and a stopped send alike, in the same session (01/02, 01/03); the
part sent was gone.

`Gone` at any point is over `Gone`. Past the 5 s or the 16 MiB: over `Stuck`, and 02/04 opens a new session.

### Opening and closing

`open`: `GetDeviceInfo`, then `OpenSession(1)`, both with transaction 0. `0x201E` (a program that died left one open):
`CloseSession`, then `OpenSession` again, once. An answer that cannot be read or another transaction's (bytes left from
such a program): recovery with transaction 0, then everything once more; a second failure is the error. `stop` cancels
between slices, those of that recovery too, answering `Cancelled` with no recovery of its own. A failed `open` drops the
link.

`close`: marks the closing, so a running transaction stops at its next slice; with the link at hand it sends
`CloseSession` (250 ms, one second more to get a late send back, one slice for its answer, which is ignored) and drops
it; it waits for a holder at most 1.5 s on the `Condvar`, so **`close` takes at most 3 s in all**, and a holder that
comes later drops the link itself. After an end of `Gone`, `Silent` or `Stuck` there is nothing to send.

### Locks

The session's turn is the first of the crate's locks (turn, tree, list and, since 03/03, the hold). Nothing of this step
takes another one; `notify` is called with neither the turn nor the queue's mutex held. A poisoned mutex is taken as it
is.

## Tests

In `crates/mtp/src/session/…`, on `FakePhone` through `FakeUsbBus::open`, each ending with `assert_kept()`
(02/02); on `ScriptedLink` where said.

Negative (`session/turn.rs`, `session/recovery.rs`, `session.rs`):

- `a_cancel_before_the_turn_sends_nothing`, `a_waiting_caller_cancelled_gives_up_its_place` (another one holds the turn
  at a gate; a third still gets its turn), `a_turn_within_a_turn_is_refused`, `a_panic_in_a_turn_ends_the_session`,
  `a_turn_of_a_session_that_is_over_is_refused_at_once`.
- `a_refusal_keeps_the_session`, `a_lost_session_ends_silent`, `a_malformed_answer_ends_the_session`,
  `an_answer_to_another_transaction_ends_the_session`, `a_data_phase_cut_short_is_malformed`,
  `two_empty_packets_are_malformed` (scripted), `a_silent_phone_ends_the_session`,
  `sixty_seconds_for_a_folder_are_waited_and_no_more` (`slow_at` with 239 polls answers, with 240 is `TimedOut`),
  `ten_seconds_for_a_small_question_are_waited_and_no_more`, `bytes_start_the_limit_again`.
- `a_cancelled_folder_question_brings_the_phone_back`,
  `a_cancel_in_the_middle_of_a_send_leaves_nothing_and_the_session`,
  `a_cancel_after_the_last_block_waits_for_the_answer`, `an_act_is_never_cut_by_a_cancel` (`EndEditObject`),
  `a_source_that_ends_early_is_a_cancel`, `a_source_that_fails_is_a_cancel`,
  `a_phone_that_ignores_the_cancel_ends_stuck`, `a_late_response_of_a_cancelled_transaction_is_dropped` (scripted),
  `a_halted_pipe_gives_the_phones_refusal`, `an_endless_phase_after_a_cancel_ends_stuck` (scripted).
- `an_unplug_in_the_middle_of_a_read_ends_gone`, `an_unplug_wakes_those_who_wait`, `the_end_is_told_once`,
  `closing_stops_a_running_transaction`, `opening_stops_when_asked`, `a_silent_phone_cannot_be_opened`,
  `a_second_malformed_opening_fails`.
- In `questions.rs`: `a_slot_without_a_card_is_no_storage`, `a_big_size_without_the_property_is_unknown`,
  `the_whole_storage_is_never_asked_for_its_handles`,
  `a_handle_list_with_more_or_fewer_bytes_than_its_count_is_malformed` (`TrailingBytes`, `Malformed`),
  `a_number_that_is_no_handle_is_still_listed`. In `events.rs`: `a_bad_event_is_none`.
- `session/fuzz.rs` (proptest, scripted): `any_answers_end_the_turn_without_a_panic` — any bytes, and every fixture
  damaged as in 02/01, given in packets of any length to `open`, `ask`, `read_all` and `storages`: it always ends, at
  most 4 × the script's packets + 1 000 receives, no buffer over 1 MiB. Its ignored long run as in 02/01.

Positive:

- `callers_are_served_in_the_order_they_came` (gates), `a_turn_keeps_its_transactions_together`,
  `a_free_turn_is_taken_at_once`, `a_refused_free_turn_is_told_when_idle`, `two_phones_are_held_by_one_thread`.
- `a_header_alone_is_accepted`, `a_phase_that_divides_by_the_packet_ends_with_an_empty_one` (both ways),
  `a_missing_empty_packet_is_forgiven`, `packets_of_64_512_and_1024_bytes_give_the_same`,
  `a_file_is_written_and_told_block_by_block`, `an_empty_file_is_a_header_alone`,
  `more_than_4_gib_is_sent_with_the_length_of_all_ones` (`ScriptedLink::counting`, 4 GiB + 10 bytes of
  `io::repeat`),
  `a_size_over_4_gib_is_read_by_the_property`, `a_block_is_read_past_4_gib`.
- The tests 01/02 and 01/03 wrote for `Turn` and `recover` pass, moved, with the new limits.
- `the_session_goes_on_after_a_cancel`, `a_session_left_open_is_closed_and_opened`,
  `bytes_left_from_another_program_are_drained`, `each_session_has_its_own_epoch`, `closing_says_so_to_the_phone`,
  `the_abilities_are_those_of_the_device_info`, `each_event_is_read`.

A test that needs two threads joins them and waits on gates and channels; none sleeps, and none waits a limit out
(`ScriptedLink` and the fake answer `TimedOut` at once).

## Checks

- `cargo nextest run -p commander-mtp -p commander-testing`; `cargo nextest run --release -p
  commander-mtp` and `cargo clippy --release -p commander-mtp --all-targets -- -D warnings` (the writing probe's own
  tests; nothing opens a phone)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md`, a section "Phones" under the core's adapters: one session a phone, the turns, the limits,
the recovery, the epochs, what an error of an act means, the lock order.

## Commit

`feat(mtp): the session with a phone, its turns, limits and recovery`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- No test here hands `Op::DeleteObject`, `Op::SetObjectPropValue` or `Op::MoveObject` by name to `ask`, `read` or
  `write`: from 04/02 the crate guard refuses that outside `acts.rs`. `EndEditObject` stands for an act that is never
  cut.
- `turn_if_free` with `Notice::Idle`, and `Stuck`, are in the design now. "What an error of an act means" binds plan 04.
- The writing probe moves onto a `Session` with no phone at hand: its release-only tests on `ScriptedLink` are the
  proof. Nobody runs it on a phone for this step.

## Notes from the implementation

- After the review (fix round 1) every question ends, a refusal is no longer "not done" by itself, and `ask` and `write`
  are closed to the rest of the crate: "What an error of an act means" and "The limits" above say it as it is built.
- More files than "Files": `session/queue.rs` (who has the turn), `session/opening.rs`, `session/act.rs`,
  `session/testing.rs` (what only a test build asks of a session), `probe/turn.rs`, and the tests in folders.
- **`Turn::act` and `act_with`** are `ask` and `write` for whoever is outside `session/`; `ask` and `write` are closed
  to it, but for two wrappers of a test build, for the probes. No `?` makes an `MtpError` of an `ActError`.
- `Turn::read_as` is `read_all` and a decoder: bytes that cannot be understood end the session too. A question added
  later goes by it.
- The recovery reads the pipe until a slice brings nothing, not one slice more: a phone that says it is ready and still
  sends would have its bytes taken for the next answer. A transfer that does not fill the buffer spends a slice of the 5
  s, so a phone that trickles comes to an end. A cancel request that fails means that the phone is not back, at once.
- A phone that left while it was brought back: `Link(Gone)` or `Link(Failed)` to the caller and over `Gone` or `Silent`,
  not `Cancelled`.
- After a `Break` where nothing is cut at once, the rest is read unseen while it comes: the first 250 ms without a
  transfer cut it, and so do 16 MiB.
- A cancel does not cut a block that comes: it is over in an eighth of a second, a recovery took 1.3 s.
- `block` compares the length in the phone's answer with the bytes that came: another one is `Malformed`, and 0 beside
  bytes is a phone that does not say.
- A halt followed by "done" is `Link(Stalled)`, the session goes on; for an act that is unknown.
- `object` takes a size of the property that is smaller than `0xFFFF_FFFF`, against its own info, for `TooLargeToSay`.
- `storages` leaves out a storage whose info is refused, as 02/04 has it.
- **The probes** run in one turn of a session that was not opened (`Session::unopened`), as they measure the opening
  themselves. `probe/turn.rs` goes on where the app's session is over, and a `Break` there always cuts: what they send
  is the same, byte for byte. They print one smaller number: the status requests after a cancel, as the recovery now
  empties the pipe first.
