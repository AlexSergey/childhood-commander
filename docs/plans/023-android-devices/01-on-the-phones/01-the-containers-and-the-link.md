# 023/01/01 — The containers and the link

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, mtp, testing, deny, scripts,
docs

The new crate `commander-mtp` with the bytes of the protocol (codes, a decoder that trusts no count, the container
header, the three datasets every session starts with), the USB ports in the core, and `NusbBus`, which lists the phones,
claims one interface and moves bytes. Pure code is tested on byte fixtures written from the specification; nothing in
this step opens a device. The design: [`../00-design.md`](../00-design.md), "Implementation" ("Where the code lives",
"Dependencies and guards", "The core: USB", "Finding a phone", "The protocol", "Containers").

## Consumes

Nothing of the plan. As built: `[workspace.dependencies]` and `[workspace.lints]` (`Cargo.toml`), `TABLE` of
`scripts/check-crate-deps.ts`, `[bans]` of `deny.toml`, `scope-enum` of `.commitlintrc.cjs`, the exports of
`crates/testing/src/lib.rs`, the crate manifest pattern of `crates/store/Cargo.toml`.

## Files

- `crates/core/src/usb.rs` (new) — the USB ports below; unit tests. `crates/core/src/lib.rs` — `mod usb;`, its exports.
- `crates/mtp/Cargo.toml` (new) — `commander-mtp`, "The client of the phones' file protocol (MTP) over USB.";
  `[lints] workspace = true`, the workspace's `version`, `edition`, `rust-version`, `publish`, `license`;
  dependencies `commander-core`, `nusb`, `thiserror`; dev-dependencies `commander-testing`, `proptest`.
- `crates/mtp/src/lib.rs` (new) — `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, the modules, `pub use
  usb::NusbBus;`.
- `crates/mtp/src/{codes,codec,container,datasets,error}.rs` (new) — below, each with its tests.
- `crates/mtp/src/usb.rs` (new) — `NusbBus`, its link and events; `crates/mtp/src/usb/finding.rs` (new) — the pure
  rules: which interface is a phone's, which endpoints are its pipes, the errors' translation.
- `crates/testing/src/hex_fixture.rs` (new), `crates/testing/src/lib.rs` — the fixtures' reader.
- `fixtures/mtp/*.hex` (new) — below.
- `Cargo.toml` — `nusb = "=0.2.9"` in `[workspace.dependencies]`; `Cargo.lock` by cargo.
- `deny.toml` — `{ crate = "nusb", wrappers = ["commander-mtp"], reason = "only the phones' crate reaches USB
  (docs/architecture/README.md)" }` in `[bans]` `deny`.
- `scripts/check-crate-deps.ts` — `['commander-mtp', ['commander-core']]` in `TABLE`, after `commander-macos`;
  `scripts/check-crate-deps.test.ts`.
- `.commitlintrc.cjs` — the scope `mtp`, after `modules`.
- `docs/dependencies.md`, `docs/architecture/README.md`, `docs/testing.md`.

## Produces

```rust
// crates/core/src/usb.rs
/// A phone for as long as it stays plugged in; another plug gives another id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UsbId(u64);
impl UsbId { pub fn new(raw: u64) -> Self; pub fn get(self) -> u64; }
#[derive(Clone, PartialEq, Eq)]
pub struct UsbPhone { pub id: UsbId, pub vendor: u16, pub product: u16, pub serial: Option<String>,
    pub maker: Option<String>, pub model: Option<String>, pub shows: PhoneInterface }
impl fmt::Debug for UsbPhone { /* every field as derived, but `serial` as `[serial]` or `None` */ }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhoneInterface { Files { number: u8 }, Debugging }
pub trait UsbBus: Send + Sync {
    /// The phones plugged in now; nothing is opened.
    fn phones(&self) -> Vec<UsbPhone>;
    /// Claims the interface; never takes it from its holder (`Busy`).
    fn open(&self, phone: UsbId) -> Result<(Box<dyn UsbLink>, Box<dyn UsbEvents>), UsbError>;
}
pub trait UsbLink: Send {
    /* packet, send, receive, cancel, status, clear_halts: the design's, word for word; `receive` adds: */
    /// After `TimedOut` the transfer is still under way and no byte is lost: the next `receive`, with a buffer of the
    /// same length, takes it up.
}
pub trait UsbEvents: Send {
    /// The next event's bytes; `None` when none came within `limit`, and none is lost by that.
    fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, UsbError>;
}
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum UsbError { Busy, Gone, TimedOut, Stalled, Failed }
```

- `UsbBus::watch` is **not** here: it is born in 02/04 with the hot plug and `futures-core`, its one user (an unused
  dependency fails `cargo machete`). `blake3` joins the crate there too, with the zone's key.

```rust
// crates/mtp/src/error.rs; 01/02 adds `Refused { code }`, `Cancelled` and `Link`, 01/03 `SourceEnded`
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MtpError { #[error("the phone's answer is malformed")] Malformed }

// crates/mtp/src/codes.rs
/// The operations the client sends; `code()` is the protocol's number.
pub(crate) enum Op { GetDeviceInfo /* 0x1001 */, OpenSession /* 1002 */, CloseSession /* 1003 */, GetStorageIds /* 1004 */,
    GetStorageInfo /* 1005 */, GetObjectHandles /* 1007 */, GetObjectInfo /* 1008 */, GetObject /* 1009 */,
    DeleteObject /* 100B */, SendObjectInfo /* 100C */, SendObject /* 100D */, MoveObject /* 1019 */,
    GetObjectPropsSupported /* 9801 */, GetObjectPropValue /* 9803 */, SetObjectPropValue /* 9804 */,
    GetObjectPropList /* 9805 */, GetPartialObject64 /* 95C1 */, SendPartialObject /* 95C2 */, TruncateObject /* 95C3 */,
    BeginEditObject /* 95C4 */, EndEditObject /* 95C5 */ }
impl Op { pub(crate) const ALL: [Op; 21]; pub(crate) fn code(self) -> u16; }
/// Formats, the two the client meets by name; a folder is an association.
pub(crate) const FORMAT_UNDEFINED: u16 = 0x3000;  pub(crate) const FORMAT_FOLDER: u16 = 0x3001;
/// A `u32` that means "more than fits": a size, a phase's length.
pub(crate) const MORE: u32 = 0xFFFF_FFFF;

// crates/mtp/src/codec.rs
/// Reads little endian values; every read checks what is left, and nothing is allocated by a count alone.
pub(crate) struct Decoder<'a>;
impl<'a> Decoder<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self;
    pub(crate) fn u8(&mut self) -> Result<u8, MtpError>;      // and u16, u32, u64
    /// A count byte (the closing NUL included), then UTF-16; not valid UTF-16 gives `U+FFFD`; a count of 0 is "".
    pub(crate) fn string(&mut self) -> Result<String, MtpError>;
    /// A `u32` count, then the values; a count larger than the bytes left is `Malformed` before anything is allocated.
    pub(crate) fn u16s(&mut self) -> Result<Vec<u16>, MtpError>;   // and u32s
    pub(crate) fn rest(&self) -> &'a [u8];
}
/// Writes the same values; `finish` gives the bytes.
pub(crate) struct Encoder(Vec<u8>);
impl Encoder {
    pub(crate) fn new() -> Self;
    pub(crate) fn u8(&mut self, value: u8);                    // and u16, u32, u64
    /// `Malformed` for more than 254 UTF-16 units: the count byte, the NUL included, holds no more.
    pub(crate) fn string(&mut self, text: &str) -> Result<(), MtpError>;
    pub(crate) fn finish(self) -> Vec<u8>;
}

// crates/mtp/src/container.rs
pub(crate) const HEADER: usize = 12;
#[repr(u16)] pub(crate) enum ContainerKind { Command = 1, Data = 2, Response = 3, Event = 4 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Container { pub(crate) kind: ContainerKind, pub(crate) code: u16, pub(crate) transaction: u32 }
/// How long the payload after a header is.
pub(crate) enum Payload { Known(u64), /// Longer than a `u32` tells: it ends with a short packet.
    UntilShort }
impl Container {
    /// The header of a container with `payload` bytes after it; `MORE` when the whole does not fit a `u32`.
    pub(crate) fn header(self, payload: u64) -> [u8; HEADER];
    /// A whole command: the header and at most five parameters (a sixth is never written).
    pub(crate) fn command(op: Op, transaction: u32, params: &[u32]) -> Vec<u8>;
    /// The header at the start of `bytes`; a length under 12, an unknown kind or fewer than 12 bytes is `Malformed`.
    pub(crate) fn read(bytes: &[u8]) -> Result<(Container, Payload), MtpError>;
}

// crates/mtp/src/datasets.rs: what the client uses of each; the rest is read past
/// A handle of an object; `0` and `0xFFFF_FFFF`, which mean "everything" or "the root", can never be one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Handle(u32);
impl Handle { pub(crate) fn new(raw: u32) -> Option<Self>; pub(crate) fn get(self) -> u32; }
pub(crate) struct DeviceInfo { pub(crate) operations: Vec<u16>, pub(crate) maker: String, pub(crate) model: String }
pub(crate) enum Access { ReadWrite, ReadOnly, ReadOnlyWithDelete }
pub(crate) struct StorageInfo { pub(crate) access: Access, pub(crate) total: u64, pub(crate) free: u64, pub(crate) name: String }
pub(crate) struct ObjectInfo { pub(crate) storage: u32, pub(crate) format: u16, pub(crate) size: u32, pub(crate) parent: u32,
    pub(crate) name: String, /// As sent: `YYYYMMDDThhmmss`, a fraction and a zone perhaps; read by 02/01's `dates`.
    pub(crate) modified: String }
impl DeviceInfo { pub(crate) fn read(bytes: &[u8]) -> Result<Self, MtpError>; }   // StorageInfo, ObjectInfo alike
```

- `DeviceInfo::read` reads the serial number of the dataset past and never keeps it; `StorageInfo::read` the volume's
  identifier. An `Access` value that is none of the three is `ReadOnly`: what is not known is not written to.
- A dataset longer than its fields is accepted (a later version may add some), a shorter one is `Malformed`.
- **Nothing calls these modules yet but their tests.** In `lib.rs` each of `codes`, `codec`, `container`, `datasets`,
  `error` is declared with `#[cfg_attr(not(test), expect(dead_code, reason = "the session uses it (plan 023,
  02/03)"))]`. The expectation fails the build of the step that uses the last unused item, which then removes the line.

```rust
// crates/mtp/src/usb.rs
/// The Mac's USB through `nusb`.
#[derive(Debug, Default)]
pub struct NusbBus;
impl NusbBus { pub fn new() -> Self; }                                     // implements UsbBus

// crates/mtp/src/usb/finding.rs; plain values, no `nusb` type but in the two error functions
pub(crate) struct SeenInterface { number: u8, class: (u8, u8, u8), text: Option<String> }
pub(crate) fn shows(interfaces: &[SeenInterface]) -> Option<PhoneInterface>;
pub(crate) struct SeenEndpoint { address: u8, kind: PipeKind }
pub(crate) struct Pipes { bulk_in: u8, bulk_out: u8, interrupt: u8 }
/// The three pipes; `None` unless there is exactly one of each and nothing else.
pub(crate) fn pipes(endpoints: &[SeenEndpoint]) -> Option<Pipes>;
pub(crate) fn opening_error(kind: nusb::ErrorKind) -> UsbError;
pub(crate) fn transfer_error(error: nusb::transfer::TransferError) -> UsbError;
```

- **`shows`**: the first interface of class 6/1/1, or of the vendor class (255), whose text is exactly `MTP` →
  `Files { number }`; else one of class 255/66/1 → `Debugging`; else `None`. The endpoints are not known before the
  device is opened, so `phones()` judges by class and text and `open` checks the three endpoints after opening and
  before claiming (none such → `Failed`, nothing claimed).
- **`phones`** reads `nusb::list_devices()`, which opens nothing: the registry's cached strings only
  (`serial_number()`, `manufacturer_string()`, `product_string()`, `interface_string()`), never the `get_*` calls,
  which ask the device. `UsbId` is `registry_entry_id()`. A list that fails is an empty one. No `nusb` value is ever
  formatted with `Debug`: its `DeviceInfo` prints the serial number.
- **`open`** finds the id in a fresh list (`Gone` when it left), opens, checks the pipes, claims that one interface,
  takes its endpoints. Never `detach_*`, `set_configuration`, `set_alt_setting` or `reset`. `nusb` itself tries to
  open the device for exclusive access and goes on without it: nothing here asks for it. Other interfaces (a phone
  shows a serial pair beside its files) are never claimed.
- **The limit of an opening**: `nusb`'s open and claim block without one, so `open` runs them on a thread of its own
  (`commander-usb-open`) and waits for its answer on a channel for at most 5 s, then `Failed`. What the thread opens
  later is dropped there, which releases the claim; a panic in it closes the channel and is `Failed` too.
- **Errors**: opening `Busy` → `Busy`; `Disconnected`, `NotFound` → `Gone`; the rest `Failed`. A transfer: `Cancelled` →
  `TimedOut`; `Stall` → `Stalled`; `Disconnected` → `Gone`; the rest `Failed`.
- **`receive`**: one transfer; `into` not a whole number of packets, or empty, is `Failed` and nothing is asked. On a
  time limit it answers `TimedOut` and the transfer stays pending: the next `receive` of the same length waits for it
  again, one of another length is `Failed`. So a caller waits in slices and looks at its token between them.
- **`send`**: one transfer; an empty one is a zero-length packet. On a time limit it is cancelled and awaited for at
  most 1 s more, then `TimedOut` (`nusb`'s own `transfer_blocking` waits without an end for a cancelled transfer, so it
  is not used); one that does not come back makes the link answer `Failed` from then on.
- **`cancel`**: class request `0x64` to the interface (host to device): value 0, index the interface, six bytes:
  `0x4001` as `u16`, the transaction as `u32`. **`status`**: class request `0x67` (device to host), up to 32 bytes: a
  `u16` length, then the `u16` code, which is the answer; fewer than four bytes is `Failed`. **`clear_halts`**: both
  bulk pipes, a pending `receive` cancelled and awaited first, at most 1 s: what it held is dropped.
- **`events`**: one interrupt transfer is kept pending between two calls, so a time limit loses no event.
- The link and the events hold the claimed interface together; it is released when both are dropped.

```rust
// crates/testing/src/hex_fixture.rs
/// The bytes of `fixtures/mtp/<name>.hex`.
pub fn hex_fixture(name: &str) -> Result<Vec<u8>, FixtureError>;
/// Pairs of hexadecimal digits with any white space between them; `#` starts a comment up to the line's end.
pub fn parse_hex(text: &str) -> Option<Vec<u8>>;
```

`FixtureError` gains `Hex { path: PathBuf }` (not pairs of digits) and `Read { path: PathBuf, source: io::Error }`.

**A `.hex` file**: pairs of hexadecimal digits separated by spaces and line breaks; `#` starts a comment to the end of
its line; the first line says where it comes from (`# written from the specification` or `# recorded, cleaned`).
All of this step's are written from the specification, with invented names:

| Fixture                                            | What                                                                                            |
| -------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| `command-open-session`                             | the command `0x1002`, transaction 0, the parameter 1                                            |
| `data-header-long`                                 | a data header of length `0xFFFFFFFF`                                                            |
| `response-ok`, `response-five-params`              | `0x2001` for transaction 1, without and with five parameters                                    |
| `event-storage-added`                              | the event `0x4004` with the storage `0x00010001`                                                |
| `data-device-info`                                 | maker `Fake`, model `My phone`, version `1.0`, serial `FAKE-My phone`, every operation of `Op::ALL` |
| `data-storage-info`                                | `Internal`, 1 000 000 bytes, 999 997 free                                                       |
| `data-object-info`, `data-object-info-folder`, `data-object-info-over-4-gib` | `a.jpg`, parent 1, 3 bytes, `20260102T030405`; a folder; a file of size `0xFFFFFFFF` |
| `bad-length`, `bad-count`, `bad-string`            | a container of length 3; an array counting 4 294 967 295; a string without its end              |

Plan 02 adds to these and keeps their names.

## Tests

- `crates/core/src/usb.rs`, negative: `a_phones_debug_never_holds_its_serial_number`. Positive:
  `a_phones_debug_says_whether_it_has_a_serial_number`.
- `crates/mtp/src/codec.rs`, negative: `a_value_past_the_end_is_malformed`,
  `a_count_larger_than_the_bytes_left_is_malformed` (a count of `0xFFFFFFFF` with four bytes left),
  `a_string_without_its_end_is_malformed` (fewer characters than its count; no closing NUL),
  `a_string_of_255_units_is_not_written`, `a_string_that_is_not_utf_16_has_replacement_characters`. Positive:
  `values_are_read_little_endian`, `an_empty_string_is_one_zero_byte`, `arrays_are_read_with_their_count`,
  `what_is_written_is_read_back` (proptest).
- `crates/mtp/src/container.rs`, negative: `a_header_cut_short_is_malformed`, `a_length_under_the_header_is_malformed`,
  `an_unknown_kind_is_malformed`, `a_sixth_parameter_is_never_written`. Positive: `a_command_is_the_fixtures_bytes`,
  `a_payload_past_a_u32_is_written_and_read_as_until_short` (the sizes `u32::MAX - 12`, `- 11` and 5 GiB),
  `every_header_written_is_read_back` (proptest).
- `crates/mtp/src/codes.rs`, positive: `every_operation_has_the_code_of_the_specification` (the whole table, `ALL`
  without a repeated code).
- `crates/mtp/src/datasets.rs`, negative: `zero_and_all_ones_are_no_handles`, `a_dataset_cut_anywhere_is_malformed`
  (each fixture cut after every byte before its last field's end: never a panic, always `Malformed`),
  `an_unknown_access_is_read_only`, `no_dataset_keeps_the_serial_number` (the `Debug` of the read `data-device-info`
  does not hold it). Positive: `the_device_info_lists_its_operations`, `the_storage_info_has_its_space_and_name`,
  `an_object_info_has_its_name_size_parent_and_date`, `a_longer_dataset_is_accepted`.
- `crates/mtp/src/usb/finding.rs`, negative: `a_still_image_interface_without_the_text_is_no_phone`,
  `a_vendor_interface_with_another_text_is_no_phone`, `a_device_without_such_interfaces_is_no_phone`,
  `an_interface_with_two_or_four_endpoints_has_no_pipes`, `two_bulk_endpoints_of_one_direction_are_no_pipes`. Positive:
  `the_still_image_interface_named_mtp_shows_files` (beside a serial pair, as on the first phone),
  `a_vendor_interface_named_mtp_shows_files`, `files_win_over_debugging`, `the_debugging_interface_alone_is_charging`,
  `each_usb_error_has_its_word` (both tables).
- `crates/testing/src/hex_fixture.rs`, negative: `half_a_byte_is_refused`, `a_fixture_that_is_not_there_is_an_error`.
  Positive: `comments_and_line_breaks_are_skipped`, `every_fixture_is_read`.
- `scripts/check-crate-deps.test.ts`, negative: `refuses mtp depending on system`; positive: `allows mtp on core`.

No test calls `NusbBus::phones` or `open`: a test run by a hook never reaches the Mac's USB. `NusbBus` is read in
review and run by 01/02.

## Checks

- `cargo nextest run -p commander-core -p commander-mtp -p commander-testing`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `taplo fmt --check`
- `npm run check:crate-deps`, `npm run check:deny`, `npm run check:machete`, `npm run check:locks`,
  `npm run test:scripts`
- `git diff main -- Cargo.lock | grep '^+name'`: exactly `commander-mtp`, `io-kit-sys`, `mach2`, `nusb`; any other name
  is reported before the commit
- `npm run lint:ts`, `npm run lint:code`
- `git grep -nE "detach_|set_configuration|\.reset\(|transfer_blocking|get_serial" -- crates/mtp` is empty

## Docs

- `docs/dependencies.md`: `nusb` 0.2.9 (Apache-2.0 OR MIT, used by mtp, no features) in "Shipped with the app"; that
  `io-kit-sys` 0.5.0 and `mach2` come with it, with their licences; `thiserror`'s and `proptest`'s "Used by"; the lock's
  package count; the date of the check.
- `docs/architecture/README.md`, "Crates": the row `commander-mtp`, `crates/mtp`, "in progress (plan 023)", may depend
  on core; the core's row gains the USB ports. The rule that only this crate reaches USB (`deny.toml`).
- `docs/testing.md`: `fixtures/mtp/` and `hex_fixture`; that no test opens a USB device.

## Commit

`feat(mtp): the containers of the phones' protocol and the USB link`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- The claim has the design's 5 s inside `NusbBus::open`, as `UsbBus::open` takes no limit. Only reading and 01/02's runs
  prove it: no test opens a device.
- After a time limit `receive` keeps its transfer and loses no byte: the rule is in the design too ("The core: USB"),
  and 02/02's fake and 02/03's slices rely on it.
- `UsbBus::watch` and `futures-core` are 02/04's. This step adds neither.
