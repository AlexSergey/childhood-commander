# 023/02/02 — The fake phone

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** testing, docs

A phone in memory that answers MTP on the wire, behind the USB ports of the core, with the abilities a test takes away
and the failures it asks for. It speaks bytes with a small encoder of its own and never our client's types, so a
mistake of ours is not repeated in the double. Every later step and every sandbox case runs on it. The design:
[`../00-design.md`](../00-design.md), "Test doubles and fixtures", "The core: USB", "Sizes over 4 GiB".

## Consumes

01/01: `UsbPhone`, `UsbId`, `PhoneInterface`, `UsbBus`, `UsbLink`, `UsbEvents`, `UsbError` (`crates/core/src/usb.rs`),
`hex_fixture` and its fixtures. 02/01: the fixtures it added. As built: `Node` (`crates/testing/src/fixture_tree.rs`),
`Gate` (`gate.rs`), `locked` (`lock.rs`), `CancelToken`.

## Files

- `crates/testing/src/fake_phone.rs` (new) — `FakePhone`, its builder, what a test reads.
- `crates/testing/src/fake_phone/wire.rs` (new) — its encoder and decoder of containers and datasets, its dates.
- `crates/testing/src/fake_phone/answers.rs` (new) — what each operation does to the tree.
- `crates/testing/src/fake_phone/fault.rs` (new) — `Fault`, `Ability`, `PhoneOperation`.
- `crates/testing/src/fake_phone/link.rs` (new) — the fake's `UsbLink` and `UsbEvents`.
- `crates/testing/src/fake_usb_bus.rs` (new) — `FakeUsbBus`.
- `crates/testing/src/lib.rs` — the modules, their exports, the crate's first comment.
- `docs/testing.md`.

No new dependency; `commander-testing` still depends on the core alone.

## Produces

```rust
// crates/testing/src/fake_usb_bus.rs (new)
/// The phones plugged into this Mac, in memory; implements `UsbBus` (its `watch` becomes the trait's in 02/04). Cheap
/// to clone, every clone is the same bus.
#[derive(Clone, Debug, Default)]
pub struct FakeUsbBus;
impl FakeUsbBus {
    pub fn new() -> Self;
    /// Starts with `phone` plugged in; the watcher is not called.
    #[must_use] pub fn with(self, phone: &FakePhone) -> Self;
    /// Plugs it in under a new `UsbId` and calls the watcher. A phone already plugged in changes nothing. One that was
    /// plugged in before has every handle moved on by one, however it left: an old handle means another file.
    pub fn plug(&self, phone: &FakePhone);
    /// It is no longer in `phones()`, its link and events answer `Gone` from now on, then the watcher is called. A
    /// test may call it in mid-transfer.
    pub fn unplug(&self, phone: &FakePhone);
    /// `unplug`, then `plug`.
    pub fn replug(&self, phone: &FakePhone);
    /// Shows its storages and sends `StoreAdded` (0x4004) for each; the bus changes nothing.
    pub fn unlock(&self, phone: &FakePhone);
    /// The access to the files of a phone `locked()` is allowed and it leaves USB for it: `unplug`, then `plug` with
    /// its storages, the watcher called at each. `unlock` is the other way: the storages come in the same session.
    pub fn allow_access(&self, phone: &FakePhone);
    /// Another program holds the interface: `open` answers `Busy` until `let_go`. The bus changes nothing.
    pub fn hold(&self, phone: &FakePhone);
    pub fn let_go(&self, phone: &FakePhone);
    /// Calls `changed` on every plug and unplug, with no lock held; a later one replaces it.
    pub fn watch(&self, changed: Box<dyn Fn() + Send + Sync>);
    /// How many times `open` was asked for this phone, refusals included.
    pub fn opened(&self, phone: &FakePhone) -> usize;
}

// crates/testing/src/fake_phone.rs (new)
/// One phone; cheap to clone, every clone is the same phone.
#[derive(Clone)]
pub struct FakePhone;                                    // `Debug` prints its name alone
impl FakePhone {
    /// Maker `Fake`, model `name`, serial `FAKE-<name>`, every ability, one interface `Files { number: 0 }`, packets of
    /// 512 bytes, no storage. It keeps dates and tells names apart by case: what the specification promises, not what
    /// the first phone did (`like_the_first`).
    pub fn new(name: &str) -> Self;
    /// The first storage is `0x0001_0001`, the next `0x0002_0001`. `nodes` in their order get handles from 1 on, across
    /// the storages; a missing parent folder is made first. A path may come twice: two objects of one name.
    /// `free` is what is free with the nodes there. Every node's date is 2026-01-02 03:04:05 UTC.
    #[must_use] pub fn with_storage(self, name: &str, free: u64, total: u64, nodes: &[Node<'_>]) -> Self;
    #[must_use] pub fn without(self, ability: Ability) -> Self;
    /// A sent date is dropped: a new file's is 2026-06-01 00:00:00 UTC.
    #[must_use] pub fn dropping_dates(self) -> Self;
    /// Dates are said in this offset from UTC, without a zone.
    #[must_use] pub fn in_time_zone(self, minutes: i32) -> Self;
    /// The storage ignores case and (a guess) the form of an accent, `ß` beside `ss` and the characters nobody sees, by
    /// a small table of the fake's own (what it leaves out: `names.rs`); the phone's check does not: a send, a rename
    /// or a move onto another case of a name replaces the file there, silently. Its old object stays listed under its
    /// name, and reading either gives the new bytes. A delete of one takes the file; the other is then as
    /// `with_leftover` says, `StillListed` at first.
    #[must_use] pub fn ignoring_case(self) -> Self;
    /// How an object without its file is said, still in its folder's handles.
    #[must_use] pub fn with_leftover(self, leftover: Leftover) -> Self;
    /// What a `StillListed` one answers to a read, a rename and a move: `LeftoverActs::Refused` at first. The first
    /// phone did not show it.
    #[must_use] pub fn with_leftover_acts(self, acts: LeftoverActs) -> Self;
    /// What the first phone was seen to do (01/02, 01/03): `dropping_dates`, `ignoring_case`, `showing_storages_late`,
    /// `leaving_as_failed`, and `0x2002` for a name with one of `" * : < > ? \ |`.
    #[must_use] pub fn like_the_first(self) -> Self;
    /// A second entry `name` in the folder of `path`, of the same file: what another case of a name leaves behind.
    #[must_use] pub fn with_second_entry(self, path: &str, name: &str) -> Self;
    /// From now on the info and the format of `path` say a file for a folder and a folder for a file.
    pub fn mistake_kind(&self, path: &str);
    /// A second object of the same name as `path` (the form `storage name/path`), 7 bytes long.
    #[must_use] pub fn with_twin(self, path: &str) -> Self;
    /// Gives `path` the name of these UTF-16 units, whatever they are.
    #[must_use] pub fn with_raw_name(self, path: &str, name: &[u16]) -> Self;
    /// The 12-byte header of a data phase comes alone in a short packet.
    #[must_use] pub fn splitting_headers(self) -> Self;
    /// A data phase that divides by the packet ends without its empty packet.
    #[must_use] pub fn without_empty_packets(self) -> Self;
    /// Shows an MTP interface without a storage until `FakeUsbBus::unlock` or `allow_access`.
    #[must_use] pub fn locked(self) -> Self;
    /// The first `GetStorageIDs` of each session answers none; then `StoreAdded` is queued and the storages are there.
    #[must_use] pub fn showing_storages_late(self) -> Self;
    /// After an unplug the first answer of its link and of its events is `Failed`, every later one `Gone`.
    #[must_use] pub fn leaving_as_failed(self) -> Self;
    /// Shows `PhoneInterface::Debugging` alone; `open` answers `Failed`.
    #[must_use] pub fn charging(self) -> Self;
    /// Another serial number, or none.
    #[must_use] pub fn with_serial(self, serial: Option<&str>) -> Self;
    #[must_use] pub fn with_packet(self, packet: usize) -> Self;
    /// To how many status requests after a cancel it says that it is busy; 1 at first, as on the first phone.
    #[must_use] pub fn busy_after_a_cancel(self, answers: u32) -> Self;

    /// The fault happens at the next matching operation, once; `KeepsPartial` and `NoCancel` hold from now on.
    pub fn fail(&self, fault: Fault);
    /// As `fail`, at the `nth` matching operation from now (1 is the next).
    pub fn fail_at(&self, nth: usize, fault: Fault);
    /// The answer to the next `operation` waits for the gate; the command was taken.
    pub fn hold_at(&self, operation: PhoneOperation) -> Arc<Gate>;
    /// Cancels `token` when `bytes` of the next `operation`'s data have passed (0: when its command came). When fewer
    /// come, or the data is that of a refused operation, it is not cancelled and the cue never happened.
    pub fn cancel_at(&self, operation: PhoneOperation, bytes: u64, token: &CancelToken);
    /// Runs `act` once, when the command of the `nth` `operation` from now came and before the phone acts on it, with
    /// no lock held: the test may change the phone it is given, cancel a token or unplug it there (`bus`). An act that
    /// holds a clone of this phone or of its bus keeps both alive: then only `unused_cues` tells that it never ran.
    pub fn when(&self, operation: PhoneOperation, nth: usize, act: impl FnOnce(&Self) + Send + 'static);
    /// The bus it is plugged into.
    pub fn bus(&self) -> Option<FakeUsbBus>;
    /// The next `operation` answers `TimedOut` to the first `polls` receives, then answers.
    pub fn slow_at(&self, operation: PhoneOperation, polls: u32);

    /// Every operation whose command came, in order.
    pub fn calls(&self) -> Vec<PhoneCall>;
    pub fn forget_calls(&self);
    /// Every cue (a fault, `when`, `hold_at`, `cancel_at`, `slow_at`, `keeping_handles`) that still waits, or that was
    /// spent without any effect. **The drop of the phone's last clone asks it too and fails the test**, but for a
    /// thread that panics already.
    pub fn unused_cues(&self) -> Vec<String>;
    /// The test means them so: nothing waits any more.
    pub fn forget_cues(&self);
    /// What a client did that the protocol forbids (see "Broken rules"); empty for a good one.
    pub fn broken_rules(&self) -> Vec<String>;
    /// The broken rules are what the test is about.
    pub fn forget_broken_rules(&self);
    /// Fails the test when a cue never happened or changed nothing, or a rule was broken, and names them. **Every test
    /// on the fake ends with it.**
    pub fn assert_kept(&self);
    /// Every object of the storage `name`: its path, its size (`None` for a folder), its date, by path then handle.
    pub fn objects(&self, storage: &str) -> Vec<PhoneObject>;
    /// All the bytes of the first object at `path` (`storage name/path`); over 64 MiB it is the test's mistake, said
    /// among the broken rules.
    pub fn content(&self, path: &str) -> Option<Vec<u8>>;
    /// Whether it is a file of exactly `length` bytes, each the one `byte` says for its offset; for a file of any size.
    pub fn holds(&self, path: &str, length: u64, byte: impl Fn(u64) -> u8) -> bool;
    /// An app on the phone makes or removes something: the tree changes and the object's event is queued.
    pub fn add_on_phone(&self, storage: &str, node: Node<'_>);
    pub fn remove_on_phone(&self, path: &str);
    /// As `with_second_entry` and `with_twin`, in the middle of a run (inside `when`).
    pub fn add_second_entry(&self, path: &str, name: &str);
    pub fn add_twin(&self, path: &str);
    /// After the next plug every handle keeps its number, so an old one means what has it then.
    pub fn keeping_handles(&self);
    /// An app on the phone renames `path`; its handle stays and `0x4007` is queued. Whether a real phone keeps the
    /// handle is not measured.
    pub fn rename_on_phone(&self, path: &str, name: &str);
    /// While held, no event is given; then all of them, in order: an event that comes late.
    pub fn hold_events(&self, held: bool);
    /// Queues no event from now on: an event may come late or never.
    pub fn without_events(&self);
}
/// `Refused`: `0x2002`, nothing changes. `Done`: `0x2001`; a read gives no byte, a rename and a move list the entry
/// under its new name or in its new folder, its info otherwise as before, still without a file.
pub enum LeftoverActs { Refused, Done }
/// All stay in their folder's handles. The first phone refused no delete of a second handle (01/03), so it is one of
/// the first two; which, is not known. The third is what Android's source may answer, never seen.
pub enum Leftover {
    /// Its info as before, its delete answered `0x2001`, and it is listed on; the rest by `LeftoverActs`.
    StillListed,
    /// Its info and every act on it `0x2009`.
    Unknown,
    /// Its info says 0 bytes; its content, a rename and a move `0x2002`, its delete `0x2012`.
    Refused,
}
pub struct PhoneCall { pub operation: PhoneOperation, pub parameters: Vec<u32>, pub transaction: u32 }
pub struct PhoneObject { pub path: String, pub handle: u32, pub size: Option<u64>, pub modified: Timestamp }
/// The byte at `offset` of the file made on the phone `phone` that got `handle` first: another file, phone, block or
/// offset gives other bytes.
pub fn phone_byte(phone: &str, handle: u32, offset: u64) -> u8;

// crates/testing/src/fake_phone/fault.rs (new)
/// What a phone can do, each one or more of the operations it says it supports.
pub enum Ability { Rename, Move, PartialReads, Edits, PropertyValues, PropertyList, Send, Delete }
pub enum PhoneOperation { GetDeviceInfo, OpenSession, CloseSession, GetStorageIds, GetStorageInfo, GetObjectHandles,
    GetObjectInfo, GetObject, DeleteObject, SendObjectInfo, SendObject, MoveObject, GetPropertiesSupported,
    GetPropertyValue, SetPropertyValue, GetPropertyList, GetPartialObject64, SendPartialObject, TruncateObject,
    BeginEditObject, EndEditObject, Other(u16) }
impl PhoneOperation { pub fn code(self) -> u16; }
pub enum Fault {
    UnplugAfter { operation: PhoneOperation, bytes: u64 },
    Silent { operation: PhoneOperation },
    Refuse { operation: PhoneOperation, code: u16 },
    Malformed { operation: PhoneOperation },
    Ends { operation: PhoneOperation, bytes: u64 },
    TrailingBytes { operation: PhoneOperation },
    PutsElsewhere { storage: Option<u32>, parent: Option<u32>, handle: Option<u32> },
    KeepsPartial,
    NoCancel,
}
```

All are `Debug`, `Clone`, `PartialEq` and `Eq` where they hold plain data; `Ability` and `PhoneOperation` are `Copy` and
`Ord`. `Ability` without its operation: `Rename` takes away `SetPropertyValue`; `PartialReads` `GetPartialObject64`;
`Edits` the four editing ones; `PropertyValues` `GetPropertyValue`; `Send` `SendObjectInfo` and `SendObject`.

### On the wire

1. **No time passes.** `receive` with nothing to give answers `TimedOut` at once, whatever its limit, and loses nothing:
   the next `receive` goes on. `send`, `cancel`, `status` and `clear_halts` answer at once. Only `UsbEvents::next` and a
   held `Gate` really wait: `next` on a `Condvar`, at most its limit (at once for zero), woken by an event, by `unplug`
   and **by the drop of the link**, which answers `Gone`; so a test never waits that second out.
2. **The host to the phone.** Each `send` is one USB transfer. A command is one container. A data phase goes on until a
   transfer that is empty or whose length does not divide by the packet. The phone then checks that the bytes after the
   header are what the header said (`0xFFFF_FFFF`: any number), else it answers `0x2007`. A header that says less than
   its own 12 bytes is the same.
3. **The phone to the host.** The answer is a row of packets. A `receive` that timed out is taken up by the next one,
   whose buffer has the same length unless `clear_halts` came between them; another length is `Failed` and a broken
   rule. `receive` gives whole packets until the buffer is full or a short packet (an empty one included) was given. An
   empty packet after a full buffer stays for the next `receive`. A buffer that is empty or no multiple of the packet is
   `Failed` and a broken rule.
4. **The order.** `OpenSession` is answered without a session, with transaction 0; a second one `0x201E`, and so is the
   first after a link was dropped without `CloseSession`: the phone keeps the old session until it is closed, unplugged
   or opened anew after a close. `GetDeviceInfo` is answered without a session; everything else `0x2003`. A transaction
   id that is not larger than the last is `0x2004`. An operation taken away or unknown is `0x2005`, after its data
   phase.
5. **A cancel** (class request 0x64 with the running transaction): the phone drops the phase both ways, undoes a send
   (point 8), answers `status` with `0x2019` once, then `0x2001`, and sends no response. A cancel for another
   transaction or with none running changes nothing; `status` is then `0x2001`. With `NoCancel` the phase goes on,
   `status` is `0x2019` for good, and `receive` gives `TimedOut`.
6. **A stall.** `Ends` on a send halts the pipe: `send` answers `Stalled` until `clear_halts`; then the response is
   there.
7. **The claim.** `open` is `Busy` while a link of this phone lives or while it is held, `Gone` for an unknown `UsbId`.
8. **Events** are containers of kind 4 with one parameter, transaction 0: `0x4002` added, `0x4003` removed, `0x4007`
   changed, `0x4004` and `0x4005` storage, `0x400C` storage info. The client's own acts queue none, as Android's do.

### What each operation does

- `GetStorageIDs`: none while locked. `GetStorageInfo`: removable RAM (`0x0004`), hierarchical, read and write, the
  total, the free bytes now, free objects `0xFFFF_FFFF`, the name, an empty volume label.
- `GetObjectHandles(storage, format, parent)`: `0xFFFF_FFFF` the root's children, `0` **every object** of the storage
  and a broken rule, else a folder's children, by handle; a format but 0 is `0x2014`, an unknown parent `0x201A`, an
  unknown storage `0x2008`.
- `GetObjectInfo`, `GetPropertyValue`, `GetPropertyList(handle, 0, property, 0, depth 0 or 1)`: as the fixtures; depth 1
  starts with the folder's own entry (`like_the_first`: ends with it); a size from 4 GiB − 1 on is `0xFFFF_FFFF` in the
  info and true in `0xDC04`.
- `GetObject`, `GetPartialObject64(handle, low, high, most)`: the bytes, made as they are asked (a file of 5 GiB costs
  no memory); the second answers how many as its first parameter, 0 at the end. From **past** the end come `most` zeros
  and "done": a guess from Android's source, where the length left runs over.
- `SendObjectInfo(storage, parent)`: `0x200C` when the size does not fit, `0x2002` when that exact name is there
  (`parent` `0xFFFF_FFFF` is the root); answers storage, parent and the new handle. A folder is made at once. A file is
  listed at once too, **without its file** (0 bytes, then as `Leftover` says), and has its name from then on; the file
  is there, empty, once `SendObject` starts. When `SendObject` never comes, or is refused, the entry stays: a guess from
  Android's source. On a storage that ignores case an entry announced onto another case of a file stands for that file:
  its delete takes it. A name that is empty, `.`, `..` or has a `/` is `0x2002`; one over 255 bytes is cut in silence, a
  guess too. **A folder that cannot be made leaves its entry** (`0x2002`): one whose name another has in another case,
  and one of characters the storage refuses. It says that it is an empty folder, takes nothing in, is not renamed or
  moved, and stands for what has its name: its delete takes the old folder with all in it. By Android's source; listed
  empty is a guess, the harder one.
- `SendObject`: must come next in the same session, else `0x2015`. It fails with `0x200C` when the bytes do not fit, and
  with `0x2007` and a broken rule when they are not as many as were announced (`0xFFFF_FFFF`: any number); then nothing
  is left, as after a cut send. A send cut by a cancel, an unplug or a fault leaves nothing, or with `KeepsPartial` what
  came so far.
- `DeleteObject`: **a folder with everything in it**; `0` or `0xFFFF_FFFF` is `0x2009`, nothing deleted, a broken rule.
- `SetPropertyValue` on the name, `MoveObject(handle, storage, parent)` (`0` is the root): `0x2002` when that exact name
  is there.
- `BeginEditObject`, `SendPartialObject(handle, low, high, size)`, `TruncateObject`, `EndEditObject`: without
  `BeginEditObject` `0x2002`; after `EndEditObject` the date is 2026-06-01 00:00:00 UTC. `SendPartialObject` answers how
  many bytes came, those in the header's packet not counted: a guess from Android's source, never to be relied on.

### The faults, exactly

| Fault                              | What happens                                                                                                                                                                                                        |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `UnplugAfter { operation, bytes }` | after `bytes` of its data phase, either way, everything answers `Gone` and the bus calls its watcher; with `0`, or without a data phase, when the command came: the act is not done                                   |
| `Silent { operation }`             | **the act is done**, nothing is answered; every later `send`, `receive`, `cancel` and `status` is `TimedOut`, until the next `plug`                                                                                |
| `Refuse { operation, code }`       | the data phase is taken, the act is not done, the response is `code`                                                                                                                                                |
| `Malformed { operation }`          | the act is done; with data for the host, its first count (or, without one, the header's length) says 4 more than comes; without data the response has the next transaction's number                                 |
| `Ends { operation, bytes }`        | to the host: the data phase ends with a short packet after `bytes`, then `0x2001`; to the phone: the pipe halts after `bytes`, then `0x2007`, the object as after a cut send                                         |
| `TrailingBytes { operation }`      | the act is done; the data for the host has 4 bytes more than its count says, its container's length right: a handle list that says 0 and then gives one                                                                |
| `PutsElsewhere { storage, parent, handle }` | at `SendObjectInfo`: the object is made as asked, the answer says these in place of the true ones (`None`: the true one)                                                                                      |
| `KeepsPartial`                     | a send cut short leaves its object, with the bytes that came                                                                                                                                                        |
| `NoCancel`                         | the cancel request is taken and nothing comes of it                                                                                                                                                                 |

### Broken rules

`broken_rules` names, in order: a send of another size than the announced one; a buffer of a wrong length, or of another
length than the one that timed out before it; a parent `0` asked of `GetObjectHandles`; a delete of `0` or
`0xFFFF_FFFF`; a container whose length is wrong; a command while another transaction runs; a missing empty packet; a
transaction id that is 0, `0xFFFF_FFFF` or not larger than the last. **Every test on the fake ends with
`assert_kept()`**, in its own thread: it asks for the broken rules and for the cues that never happened. The drop of the
phone's last clone asks for the cues too, as a net alone: it may come in a worker whose panic is caught or whose end
nobody looks at, or never, when an act holds its own phone.

## Tests

In `crates/testing/src/fake_phone/…` beside the code; the links are driven by hand with the bytes of the fixtures.

Negative: `a_buffer_that_is_no_multiple_of_the_packet_is_a_broken_rule`, `an_operation_without_a_session_is_refused`,
`an_operation_taken_away_is_refused`, `a_held_phone_is_busy`, `a_phone_with_a_living_link_is_busy`,
`a_charging_phone_cannot_be_opened`, `an_unplugged_phone_answers_gone`,
`unplugging_in_the_middle_of_a_send_leaves_nothing`, `a_phone_that_keeps_partials_leaves_the_bytes_that_came`,
`a_silent_phone_did_the_act_and_answers_nothing`, `a_refused_act_is_not_done`,
`a_malformed_answer_says_more_than_it_gives`, `a_send_that_ends_early_halts_the_pipe`,
`a_phone_that_ignores_a_cancel_stays_busy`, `a_command_in_the_middle_of_a_phase_is_a_broken_rule`,
`a_missing_empty_packet_leaves_the_phone_waiting`, `deleting_everything_is_refused_and_a_broken_rule`,
`a_file_larger_than_the_free_space_is_refused`, `a_name_that_is_there_is_refused`,
`another_case_is_replaced_and_its_old_handle_gives_the_new_bytes` (a send, a rename, a move),
`a_delete_of_one_of_two_handles_takes_the_file_of_both` (each `Leftover`), `a_locked_phone_shows_no_storage`,
`an_unplugged_phone_that_leaves_as_failed_is_not_listed_any_more`,
`an_old_handle_means_another_file_after_a_replug`, `a_session_left_open_is_found_open`.

Positive: `the_device_info_is_the_fixture`, `the_storage_is_the_fixture`, `the_handles_and_the_info_are_the_fixtures`,
`the_property_list_is_the_fixture`, `a_big_file_is_read_at_an_offset_without_its_bytes`,
`a_sent_file_is_there_with_its_date`, `a_dropped_date_is_the_phones`, `a_date_is_said_in_the_phones_time_zone`,
`a_deleted_folder_takes_everything_in_it`, `a_rename_and_a_move_keep_the_handle`, `an_edit_writes_at_its_offset`,
`a_split_header_comes_alone`, `an_empty_packet_waits_for_its_own_receive`, `a_cancel_brings_the_phone_back`,
`unlocking_sends_an_event_for_each_storage`, `late_storages_come_with_their_event`,
`allowing_access_plugs_it_in_anew_with_its_storages`, `dropping_the_link_wakes_the_events`,
`plugging_and_unplugging_call_the_watcher`, `the_calls_are_kept_in_order`, `a_held_answer_waits_for_its_gate`,
`an_act_of_the_test_comes_before_the_phones` (`when`), `a_phone_like_the_first_does_what_the_runs_showed`
(its delete of a second handle is answered as done, and the entry is listed still),
`a_rename_on_the_phone_keeps_the_handle_and_its_event_can_be_held`,
`an_entry_without_its_file_answers_a_read_a_rename_and_a_move_both_ways` (each `LeftoverActs`; `objects` lists it,
`content` is `None`), `a_replug_can_keep_the_handles`.

`like_the_first` is what the first phone did in 01/02 and 01/03: its storage came 1 to 11 ms after `OpenSession`; when
it left USB it was `Failed` first, by itself three times and once as the cable was pulled in the middle of a send; it
keeps no date; another case of a name replaces the file there. That cut send left nothing on it, once: `KeepsPartial`
stays a fault every step tests, as nothing is promised from one run. The plain `unplug` stays `Gone`, and the tests of
later steps run both ways. Whether it leaves when the access is allowed was seen once, its cause by the user's account:
both `unlock` and `allow_access` stay.

**The wait for late storages** (02/04) goes through `HostRules::wait_event`, whose test form asks the fake's `next` with
a limit of zero: it gives the event that is queued or `None`, at once. `showing_storages_late` queues its event with the
answer to `GetStorageIDs`, so it is there when asked. No test waits by the wall clock for it.

## Checks

- `cargo nextest run -p commander-testing`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run check:crate-deps`

## Docs

`docs/testing.md`, the list of `crates/testing`: `FakeUsbBus` and `FakePhone` with their builder, the faults, "no time
passes", `assert_kept`.

## Commit

`test(testing): a fake phone that answers MTP on the wire`

## Notes from the implementation

- Four files more than "Files": `content.rs` (a file's bytes, counted and not kept when a `Node` made them), `tree.rs`
  (the objects and, apart from them, their files), `state.rs` and `conversation.rs` (one transaction, packet by
  packet). `Gate::wait_while` in `gate.rs`, for this crate alone: a held answer also ends when the test let go of
  its gate or the phone is gone, so no thread is left behind.
- `like_the_first` says fixed memory (`0x0003`) and the date an object was made, as the recorded datasets do.
- What the step left open, the harder answer where no run showed one:
  - A send onto another case of a name empties the file there as it starts, so a cut one costs it and the old entry
    stays without its file. Not measured: the runs showed only whole sends, the second bytes behind both.
  - `open` is `Busy` while the link **or** its events live, as `UsbLink` promises.
  - The numbers of the transactions start anew with a new link, or the `CloseSession` of a session found open would be
    refused. `GetDeviceInfo` with the transaction 0 is answered in a session too.
  - With the link a phase ends, one that ignores its cancel too: the session is found open and can be closed.
  - `SendObjectInfo` at the root answers the parent `0`, as Android's source does; the parent `0` asked is `0x201A`.
  - Where a **folder** has the name in another case or form (accents, `ß`, unseen characters), a send, a rename and a
    move are `0x2002`. Not measured, and perhaps kinder than a phone: a folder renamed onto an empty one of another case
    may take its place in silence.
  - An edit that is cut stays as far as its bytes came.
  - An entry without its file stays over a plug too. Android's source makes its list anew there: the harder answer.
  - A fault that can not happen at its operation, and a path that is not there, are said in `broken_rules()`.
  - An event is queued only while a link lives to hear it.
- After the review the fake is harder: the announced size binds, every plug moves the handles on, names are folded by
  more than case, each file has bytes of its own, an announcement leaves an entry, a cue that did nothing fails its
  test. An offset in a sent date is ignored, as Android's source does: without `Z` a date is the phone's own time.
- Since 04/10 an object open for editing is said with the size it had before until its edit ends (a guess, the harder
  one; an app's rewrite of it is said at once), and a client that closes the session with an edit it never asked to end
  breaks a rule (ours, not the protocol's). `with_zeros` gives a file past 4 GiB that costs no memory.
- After a cancel nothing is left in the pipe here, so that a client reads it empty is proved on `ScriptedLink` alone.
