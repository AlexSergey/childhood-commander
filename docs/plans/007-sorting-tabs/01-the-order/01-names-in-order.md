# 007/01/01 — Names in order

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, e2e, docs

Names compare by a byte key computed once per entry: case ignored, numbers by value, accents as their base letter in
either Unicode form, the exact bytes last. `sort_for_panel` sorts by it, so every panel lists `file 2` before `file 10`
from this commit on. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The order", "Names",
"Measured"); decision 2; agent's call 4.

## Consumes

`Entry` (`os_name`), `EntryKind`, `sort_for_panel` (`crates/core/src/entry.rs`), `fold_name` (`names.rs`), proptest
(already a dev-dependency of `commander-core`).

## Files

- `crates/core/src/order.rs` (new) — `name_key`, the private `tokens` and `base_letter`.
- `crates/core/src/order/tests.rs` (new) — the tests below, the measurement.
- `crates/core/src/entry.rs` — `sort_for_panel` by the key; `panel_order` removed.
- `crates/core/src/lib.rs` — `mod order;`.
- `fixtures/golden/`, `fixtures/sandboxes/golden/` — only if a name's place changes (read the diff).

## Produces

```rust
// crates/core/src/order.rs
/// A name as bytes whose plain comparison is the order of names: its tokens, `0`, then the exact name's bytes.
pub(crate) fn name_key(name: &str, exact: &OsStr) -> Box<[u8]>;
/// The tokens alone: case folded by `fold_name`, a run of digits by its value, an accented letter as its base letter.
fn tokens(text: &str) -> Vec<u8>;
/// The letter without its accents; itself for any other character.
fn base_letter(letter: char) -> char;

// crates/core/src/entry.rs: the signature stays
pub fn sort_for_panel(entries: &mut [Entry]);
```

- `tokens` walks `fold_name(text)`'s characters:
  - `0`–`9`: the whole run; leading zeros dropped; push `2`, the count left as `u32` big-endian (saturating), the
    digits.
  - U+0300–U+036F: skipped.
  - `и` followed by U+0306: the letter `й` (the mark consumed).
  - alphanumeric: push `3`, `base_letter(c)` in UTF-8.
  - anything else: push `1`, the character in UTF-8.
- `base_letter` is one `match`, lower case only (the text is folded):

| Letters                                          | Base                                         |
| ------------------------------------------------ | -------------------------------------------- |
| `àáâãäåāăąǎ` `ạảấầẩẫậắằẳẵặ`                      | `a`                                          |
| `çćĉċč` · `ď` · `ĝğġģ` · `ĥ` · `ĵ` · `ķ` · `ĺļľ` | `c` · `d` · `g` · `h` · `j` · `k` · `l`      |
| `èéêëēĕėęě` `ẹẻẽếềểễệ`                           | `e`                                          |
| `ìíîïĩīĭįǐ` `ỉị`                                 | `i`                                          |
| `ñńņň` · `ŕŗř` · `śŝşšș` · `ţťț` · `ŵ` · `źżž`   | `n` · `r` · `s` · `t` · `w` · `z`            |
| `òóôõöōŏőǒơ` `ọỏốồổỗộớờởỡợ`                      | `o`                                          |
| `ùúûüũūŭůűųǔư` `ụủứừửữự`                         | `u`                                          |
| `ýÿŷ` `ỳỵỷỹ`                                     | `y`                                          |
| `ά` · `έ` · `ή` · `ίϊΐ` · `ό` · `ύϋΰ` · `ώ`      | `α` · `ε` · `η` · `ι` · `ο` · `υ` · `ω`      |
| `ѐё` · `ѝ` · `ї` · `ў` · `ѓ` · `ќ`               | `е` · `и` · `і` · `у` · `г` · `к` (Cyrillic) |

- `sort_for_panel`: `entries.sort_by_cached_key(|entry| (entry.kind != EntryKind::Folder, name_key(&entry.name,
entry.os_name())))`.

**Measure first.** Write `measures_the_order_of_100_000_names` before changing `sort_for_panel` and note its time on the
old code, then on the new one: 100 000 entries named from their index (`Report 00042 (7).txt`, `Отчёт 42.pdf`,
`photo-42.jpg` in turn), shuffled by a fixed multiplier; best of five; printed. Both numbers go into this step's report
and the plan's conclusions.

## Tests

`crates/core/src/order/tests.rs`, `mod negative`:

- `a_very_long_run_of_digits_does_not_overflow` (400 digits `9` before `1` followed by 400 zeros)
- `leading_zeros_do_not_change_a_numbers_value` (`a01b`, `a1c`: `a01b` first; `a02`, `a2`: `a02` first, by the bytes)
- `a_run_of_zeros_is_the_smallest_number` (`a000` before `a1`)
- `two_lossy_names_are_never_equal` (`b"a\xff"`, `b"a\xfe"` through `Entry::from_os`)
- `the_two_forms_of_one_name_are_never_equal` (`é` composed and decomposed: the keys differ)
- `a_mark_without_a_letter_is_skipped` (a name that starts with U+0301: no panic, sorted by the rest)
- `a_letter_without_a_base_stays_after_z` (`ß`, `ø`, `ł` after `z`)
- `short_i_is_a_letter_of_its_own` (`и`, `й` in both forms, `к` in that order)

`mod positive`:

- `numbers_sort_by_value` (`file 2`, `file 10`)
- `case_is_ignored_then_breaks_the_tie` (`README`, `readme`, `Readme 2`)
- `an_accent_sorts_with_its_letter_in_either_form` (`eb`, `éc` composed, `éd` decomposed, `ee`)
- `punctuation_comes_before_digits_and_digits_before_letters` (`a b`, `a_b`, `a1`, `ab`)
- `a_shorter_name_comes_first` (`a`, `a.txt`)
- `every_letter_of_the_table_is_read_alike_in_both_forms`: pairs of a precomposed letter and its decomposed form written
  as escapes (`("\u{e1}", "a\u{301}")`), one per letter of the table, have equal `tokens`, and equal to the base's
- proptest `different_names_have_different_keys` (two names of `\\PC{0,12}`)
- proptest `numbers_sort_as_numbers` (two `u64`, each behind 0 to 3 zeros, between the same letters: unequal values
  compare as the numbers do)
- `#[ignore = "a measurement, run by hand in release"] measures_the_order_of_100_000_names`

`crates/core/src/entry.rs`: every test of `sort_for_panel` stays as it is, the property test
`gives_the_same_order_whatever_the_input_order` included.

## Pre-flight

- **Transitivity is not tested**: byte strings always compare transitively, so such a test could not fail. The property
  tests check what could be wrong: two names with one key, and a number out of its place.
- **The table is checked against Unicode, not against itself**: all 151 letters were compared with the Unicode data on
  2026-12-12 (each decomposes to its base and marks of U+0300–U+036F). The test's pairs are written from that data
  (`unicodedata.normalize("NFD", …)`), never from `base_letter`.
- **`tokens` carries no tail**: only `name_key` adds the end token and the exact bytes, so an extension compared by
  `tokens` (01/02) ties for `JPG` and `jpg` and leaves the order to the name.

## Checks

- `cargo nextest run -p commander-core`
- `cargo nextest run -p commander-core --release --run-ignored only --no-capture measures_the_order` (by hand, twice)
- `cargo nextest run -p commander-engine -p commander-testing -p commander-module-demo`, then
  `cargo nextest run -p commander-sandbox -p commander-app` (they read `tree_report`, which lists in the panel's order)
- `npm run test:e2e:core`; if a golden changed, read it, then `UPDATE_GOLDEN=1 npm run test:e2e:core`,
  and `npm run test:e2e:ui` when a sandbox `.json` changed (the UI replays it)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/architecture/README.md`, "The panels": how names compare (the key, numbers by value, accents as their base
  letter, the exact bytes last) and where it departs from Finder, from the design.
- `docs/testing.md`, "Property tests": `crates/core/src/order/tests.rs` holds that different names have different keys
  and that numbers sort as numbers.

## Commit

`feat(core): names sort by value and letter, as bytes computed once`
