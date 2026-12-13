# 023/02/01 — The datasets

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, mtp, macos, docs

The rest of what the protocol says in bytes, with no IO: property values and lists, the rules of names and
dates, the fixtures still missing, and the fuzzing of every decoder. Two functions of the
Mac that the rules need come with it, in `commander-macos`, injected through `HostRules`. The design:
[`../00-design.md`](../00-design.md), "The protocol", "Phones as zones" (`HostRules`, "Names", "Dates"), "Test doubles
and fixtures"; agent's calls 14, 15 and 17.

## Consumes

01/01: `Handle`, `Decoder`, `Encoder`, `Container`, `DeviceInfo`, `StorageInfo`, `ObjectInfo`, `MtpError::Malformed`,
`FORMAT_FOLDER`, `MORE`, `hex_fixture`, `parse_hex` and the fixtures it wrote, `proptest` among the crate's
dev-dependencies. 01/02: `Property` with its codes. 01/03: `NewObject`, which writes an `ObjectInfo`. The core as built:
`Timestamp` (`crates/core/src/size.rs`), `EntryKind`, `DestinationLimits`, `NameUnits`, `CaseRule`, `CharacterRule`
(`volume.rs`), `NameSet`, `free_name` (`names.rs`). The private module `ffi` of `commander-macos`.

`NewObject` stays as 01/03 made it, its date the protocol's text (`Option<&str>`): the probe sends forms the app never
does, and the app gives it `written_date(..).as_deref()`. Nothing of it changes here.

## Files

- `crates/core/src/local_time.rs` (new) — `LocalTime`; `crates/core/src/lib.rs` — `mod local_time;` and its export.
- `crates/macos/src/ffi.rs` — `mktime`, `localtime_r`, `precomposedStringWithCanonicalMapping`, each wrapped.
- `crates/macos/src/host.rs` (new) — `local_time_to_utc`, `composed`; `crates/macos/src/lib.rs` — their exports and the
  crate's first comment.
- `crates/mtp/src/host.rs` (new) — `HostRules`, exported from `crates/mtp/src/lib.rs`.
- `crates/mtp/src/properties.rs` — `Property::of`, `Value`, `PropertyEntry` and their decoders.
- `crates/mtp/src/names.rs`, `crates/mtp/src/dates.rs` (new).
- `crates/mtp/src/fuzz.rs` (new, `#[cfg(test)]`) — the strategies and the property tests over every decoder.
- `crates/mtp/src/lib.rs` — the modules, each with its `expect(dead_code)` line ([`readme.md`](./readme.md)).
- `fixtures/mtp/*.hex` (the table below).
- `docs/testing.md`, `docs/dependencies.md`, `docs/architecture/README.md`.

## Produces

```rust
// crates/core/src/local_time.rs (new); pure, no clock, no time zone
/// A date and a time of day without a time zone, as a phone says them. Always a real day: 30 February cannot be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocalTime { year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8 }
impl LocalTime {
    /// `None` for a year before 1601 or after 9999, a day the month does not have, or a time past 23:59:59.
    pub fn new(year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Option<Self>;
    pub fn year(self) -> u16;   pub fn month(self) -> u8;    pub fn day(self) -> u8;
    pub fn hour(self) -> u8;    pub fn minute(self) -> u8;   pub fn second(self) -> u8;
    /// This date and time read as UTC; `None` before 1970.
    pub fn as_utc(self) -> Option<Timestamp>;
    /// `at` in UTC; `None` after the year 9999.
    pub fn utc_of(at: Timestamp) -> Option<Self>;
}

// crates/macos/src/host.rs (new), safe over `ffi`
/// `local` in this Mac's time zone as a moment, by the rules of its date (summer time included). `None` before 1970 and
/// for a time the clocks jumped over (`mktime` answers another one, seen by reading its answer back).
pub fn local_time_to_utc(local: LocalTime) -> Option<Timestamp>;
/// `name` in its canonical composed form (NFC), by `NSString`.
pub fn composed(name: &str) -> String;

// crates/mtp/src/host.rs (new): what the crate needs of the Mac, injected; no `unsafe` and no clock here
#[derive(Clone, Copy, Debug)]
pub struct HostRules {
    /// A name in its composed form (NFC).
    pub composed: fn(&str) -> String,
    /// Local time of this Mac as a moment; `None` when there is no such time.
    pub utc_of: fn(LocalTime) -> Option<Timestamp>,
    /// Waits for a phone's event for at most the limit. The app's is `UsbEvents::next`; a test's takes the event that is
    /// there, or none, and never waits (`events.next(Duration::ZERO)`). 02/04 reads it.
    pub wait_event: fn(&mut dyn UsbEvents, Duration) -> Result<Option<Vec<u8>>, UsbError>,
}
```

`ffi` holds `local_time_to_utc` (one `mktime` with `tm_isdst = -1`, one `localtime_r` of its answer) and `composed` (in
an `autoreleasepool`), one `unsafe` operation per block with its `// SAFETY:`. The comparison of the two `tm`s is a safe
function of `host.rs`, so a skipped hour is tested without changing the time zone of the test process.

```rust
// crates/mtp/src/properties.rs; `Property { Format, Size, Name, Modified }` and its `code` are 01/02's
impl Property { pub(crate) fn of(code: u16) -> Option<Self>; }
/// A property's value by its data type. Arrays, 128-bit numbers and signed ones are read past and kept as `Other`.
pub(crate) enum Value { Number(u64), Text(String), Other }
pub(crate) struct PropertyEntry { pub(crate) handle: Handle, pub(crate) property: Property, pub(crate) value: Value }

impl Decoder<'_> {
    /// The value of type `data_type`; `Malformed` for a type the specification does not know (its length is unknown).
    pub(crate) fn value(&mut self, data_type: u16) -> Result<Value, MtpError>;
}
/// `GetObjectPropList`'s answer. An element of a property we did not ask, or whose handle can be none, is left out.
pub(crate) fn decode_property_list(bytes: &[u8]) -> Result<Vec<PropertyEntry>, MtpError>;
/// `GetObjectPropValue`'s answer, which carries no type: the property decides it.
pub(crate) fn decode_property(property: Property, bytes: &[u8]) -> Result<Value, MtpError>;
/// The data of `SetObjectPropValue` on the name.
pub(crate) fn encode_name(name: &str) -> Result<Vec<u8>, MtpError>;
```

- Data types: `0x0001`–`0x000A` (signed and unsigned of 1, 2, 4, 8 and 16 bytes, odd codes signed), `0x4001`–`0x400A`
  (arrays of them: a `u32` count, then the elements), `0xFFFF` a string. Unsigned up to 64 bits are `Number`.
- **No count is trusted**: a count is compared with the bytes left divided by the smallest element (8 bytes and the
  smallest value for a property list) before anything is reserved; more is `Malformed`.
- Strings are `Decoder::string`'s and `Encoder::string`'s; `encode_name` refuses (`Malformed`) over 254 UTF-16 units,
  which the limits below keep from happening.

```rust
// crates/mtp/src/names.rs (new)
/// What a panel lists for a name: itself, or `Object <handle>` (decimal) for one that is empty, `.`, `..` or holds `/`
/// or NUL: a phone never names a path on the Mac.
pub(crate) fn shown_name(raw: &str, handle: Handle) -> String;
/// The shown names of one folder, in the order given: of objects with exactly one shown name the lowest handle keeps it,
/// the others, by handle, get `free_name`'s number against every name of the folder; past 9999 `Object <handle>`. An
/// object in `given` keeps the name it was listed under before, whatever came or went; a newcomer is numbered around it.
pub(crate) fn distinct_names(objects: &[(Handle, &str, EntryKind)], given: &BTreeMap<Handle, String>) -> Vec<String>;
/// Whether two names are one on a phone: without the characters of `Default_Ignorable_Code_Point`, then composed,
/// lower, composed, upper, lower, composed, they are the same.
pub(crate) fn same_name(one: &str, other: &str, host: &HostRules) -> bool;
/// 254 bytes of UTF-8, case ignored, the Windows characters refused, no size limit.
pub(crate) fn phone_limits() -> DestinationLimits;

// crates/mtp/src/dates.rs (new)
/// `YYYYMMDDThhmmss[.s][Z|±hhmm]`: with `Z` or an offset that moment, without one this Mac's local time. `None` for an
/// empty text, any other shape, a day that does not exist, and before 1970.
pub(crate) fn read_date(text: &str, host: &HostRules) -> Option<Timestamp>;
/// `at` as UTC with `Z`, whole seconds; `None` after the year 9999 (then no date is sent).
pub(crate) fn written_date(at: Timestamp) -> Option<String>;
/// Whether the phone kept `sent`: `read` is equal within 2 s, or off by whole quarter-hours, up to 14 h, within 2 s.
/// A phone that says the moment of writing in its place looks so by chance for a file changed shortly before, so the
/// caller asks it for every file and believes the first `false` (04/05).
pub(crate) fn kept(sent: Timestamp, read: Option<Timestamp>) -> bool;
```

**The fixtures** that are missing after 01/01, in its form (the first comment says where the bytes come from, one field
a line). With 01/01's `data-device-info`, `data-storage-info` and `data-object-info` they describe the phone
`FakePhone::new("My phone")` of 02/02 with one storage `Internal` holding `DCIM` (handle 1) and `DCIM/a.jpg` (handle 2),
so our decoder and the fake's own encoder are held to the same bytes:

| File                  | What                                                                                              |
| --------------------- | ------------------------------------------------------------------------------------------------- |
| `data-storage-ids`    | one storage, `0x00010001`                                                                         |
| `data-object-handles` | the handles 1 and 2                                                                               |
| `data-size`           | the property `0xDC04` alone, 5 GiB                                                                |
| `data-property-list`  | depth 1 of the folder 1, the name: its own entry first (`DCIM`), then handle 2 (`a.jpg`)          |
| `bad-property-type`   | a property list of one element whose data type the specification does not know                     |

01/03's recorded datasets (`recorded-object-info`, `-folder`, `recorded-handles`, `recorded-prop-list-name`, `-size`,
`-format`, `-date`) go through the same tests; in its lists the folder's own entry is the **last** one, in
`data-property-list` the first. `datasets::object_handles` (01/03) is the one reader of a handle list: a count that the
bytes do not match, bytes left over included, is `Malformed`.

**What the first phone did** (01/03): it keeps no date; each file sent comes back with the moment of writing.

## Tests

In `crates/core/src/local_time.rs`, negative: `a_day_the_month_lacks_is_refused`, `a_time_past_the_day_is_refused`,
`a_moment_before_1970_has_no_timestamp`; positive: `a_leap_day_is_a_day`, `known_moments_are_read_both_ways`,
`a_moment_becomes_a_date_and_back` (proptest).

In `crates/macos/src/host.rs`, negative: `an_hour_the_clocks_skip_is_no_moment` (the comparison alone, on two given
times), `a_time_before_1970_is_no_moment`; positive: `a_january_and_a_july_moment_come_back` (through `localtime_r`, in
whatever zone the test runs), `a_decomposed_accent_is_composed`, `a_plain_name_stays`.

In `crates/mtp/src/properties.rs`, negative: `a_count_larger_than_the_bytes_is_malformed`,
`an_unknown_data_type_is_malformed`, `a_cut_number_is_malformed`, `an_element_for_no_handle_is_left_out`,
`an_element_of_another_property_is_left_out`, `a_name_too_long_to_say_is_refused`; positive:
`the_property_list_fixture_is_read`, `an_array_is_read_past`, `a_size_over_4_gib_is_read`,
`a_name_is_encoded_as_the_specification_says`.

In `crates/mtp/src/names.rs`, negative: `a_name_that_is_no_name_is_shown_as_its_object` (empty, `.`, `..`, `a/b`, NUL),
`another_case_is_the_same_name`, `another_accent_form_is_the_same_name`, `a_sharp_s_is_the_same_name_as_ss`,
`a_letter_with_two_accents_is_the_same_name_as_its_capital`, `a_character_that_is_not_seen_makes_no_other_name`,
`every_character_is_the_same_name_as_its_other_cases`, `a_windows_character_is_refused`,
`a_name_of_255_bytes_is_refused`, `a_newcomer_never_takes_a_name_given_before`;
positive: `two_names_are_two_names`, `a_name_of_nothing_seen_is_the_same_only_as_another_such_name`,
`a_name_given_before_stays_with_its_handle` (the first twin gone, the second keeps
its number),
`the_lowest_handle_keeps_the_name_of_twins`, `a_numbered_twin_never_takes_a_name_of_the_folder`,
`twins_are_numbered_the_same_whatever_their_order` (proptest).

In `crates/mtp/src/dates.rs`, negative: `a_text_that_is_no_date_is_none`, `a_day_that_does_not_exist_is_none`,
`a_date_an_hour_and_a_minute_off_is_not_kept`, `a_date_15_hours_off_is_not_kept`, `no_date_is_not_kept`,
`the_moment_of_writing_in_place_of_an_old_date_is_not_kept`; positive:
`a_date_with_z_is_utc`, `a_date_with_an_offset_is_that_moment`, `a_date_without_a_zone_is_this_macs`,
`tenths_of_a_second_are_dropped`, `a_written_date_is_read_back` (proptest), `two_seconds_off_is_kept`,
`another_time_zone_is_kept`.

In `crates/mtp/src/fuzz.rs` (every one through every decoder of `container`, `datasets`, `properties`), negative:
`any_bytes_end_without_a_panic`, `a_fixture_with_flipped_cut_repeated_or_raised_bytes_ends_without_a_panic`,
`no_decoder_keeps_more_than_the_bytes_given` (the capacity of what it returns against the length of the input);
positive: `what_is_encoded_is_decoded_the_same`; and, `#[ignore = "by hand, before plan 023 is done"]`,
`ten_million_cases_end_without_a_panic`. The HostRules of the crate's tests (`crate::host::testing::rules()`,
`#[cfg(test)]`) composes only the pairs its tests need and reads local time as UTC: a
test never depends on the Mac's zone.

## Checks

- `cargo nextest run -p commander-core -p commander-macos -p commander-mtp -p commander-testing`
  (`every_fixture_is_read`)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run check:crate-deps`,
  `npm run check:machete`
- Once, by hand: `cargo nextest run --release -p commander-mtp --run-ignored only ten_million`

## Docs

`docs/testing.md`: the kind "Property-based" names the fuzzing of `commander-mtp`, and its ignored long run stands under
"Measurements". `docs/architecture/README.md`: `commander-macos`'s row gains the two functions. `docs/dependencies.md`:
what `libc` and `objc2-foundation` are used for gains the two. No dependency is added.

## Commit

`feat(mtp): the datasets, names and dates of a phone, fuzzed`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- `distinct_names` takes the names given before: 03/03's tree keeps an equal name's number with its handle for the
  session, so moving or deleting the first of two never renames the second under the user's selection.
- The recorded fixtures of 01/02 and 01/03 are there since 2026-12-12; their dates are replaced.

## Notes from the implementation

- Beyond "Produces": `FreeNames` in the core (`free_name` for many names of one folder, each number tried once) and
  `Decoder::bytes` and `Decoder::count_of` in the codec: the one place a count is read, and compared with the bytes
  left.
- The rule of equal names was widened after the review: the upper case and then the lower one missed `ẞ` beside `ß`, and
  `ΐ` beside its capital. The characters not seen are dropped first, as one between a letter and its accent would keep
  the two from being composed.
- `properties::elements` is the one reader of a property list, the writing probe's too.
- A property list whose count and bytes disagree, bytes left over included, is `Malformed`, as a list of handles is; so
  is a single value with bytes after it (`decode_property`).
- `distinct_names` never gives one name twice, whatever the phone says: a file really called `Object 3`, or one name in
  `given` for two handles, is numbered too.
- `fuzz::any_bytes` and `fuzz::changed_fixture` are the strategies 02/03 takes. Ten million cases ran in 12 s without a
  panic (2026-12-12).
