# 007/01/02 — The four sorts

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, app, ui, docs

The core knows every order a panel can have: by name, extension, size or date, either way, folders first or mixed. It
is pure: keys computed once from the entries, then a list of places. `SortKey` grows on the wire, so the bindings are
written again; nothing sends the new values yet. The design: [`../00-design.md`](../00-design.md), "Implementation"
("The order", "The rows", "Reversing turns the key only"); decisions 3, 5 and 7; agent's call 3.

## Consumes

01/01: `name_key`, `tokens`. `Sort`, `SortKey`, `SortDirection` (`crates/core/src/panel.rs`), `extension_of`, `Entry`,
`ByteSize`, `Timestamp`.

## Files

- `crates/core/src/panel.rs` — the variants, the derives, `ALL`, `first_direction`, `reversed`, `pressed`, `stored`,
  `from_stored`; the comment "Only the name exists until plan 007" goes.
- `crates/core/src/order.rs` — `Order`, `RowKeys`, the private `RowKey`, `arranged`; `order/tests.rs` — their tests.
- `crates/core/src/lib.rs` — `pub use order::{Order, RowKeys, arranged};`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated, never edited.

## Produces

Exactly the design's "The order" block for `panel.rs` and `order.rs`, and:

```rust
struct RowKey {
    folder: bool,
    name: Box<[u8]>,                  // name_key
    extension: Option<Box<[u8]>>,     // tokens of extension_of
    size: Option<ByteSize>,           // None for a folder
    modified: Option<Timestamp>,
}
```

- `RowKeys::order`: the sizes are first laid out by place (each key's own, then `counted` over them; a place out of
  range is ignored), then the places `0..len` are sorted with `sort_by` (stable).
- The comparison of two rows: with `folders_first`, the folder first; then the key; then `name` ascending.
  - Name: `left.name.cmp(&right.name)`, reversed when descending.
  - Any other key: both known → compared, reversed when descending; one known → it comes first in **both** directions;
    none known → equal.
- `arranged`: the items are put into slots by place, then taken in the order of `places`. A place given twice or out of
  range yields nothing; `RowKeys::order` gives each place once, so no item is lost.
- `Sort::stored` joins the two wire words with `-`; `from_stored` accepts exactly the eight forms.

## Tests

`crates/core/src/panel.rs`, negative: `an_unknown_stored_sort_is_none` (`""`, `name`, `kind-ascending`,
`name-sideways`, `Name-ascending`). Positive: `the_default_sort_is_by_name_ascending` (kept),
`pressing_the_same_key_reverses_it`, `pressing_another_key_starts_in_its_first_direction` (Name and Extension ascending,
Size and Modified descending), `every_sort_comes_back_from_its_stored_form` (all eight),
`the_sort_keys_are_kebab_case` (`"modified"`).

`crates/core/src/order/tests.rs`, `mod negative`:

- `folders_never_follow_files_in_a_reversed_sort`
- `an_unsized_folder_is_last_among_folders_both_ways`
- `a_file_without_an_extension_is_last_both_ways`
- `an_unknown_date_is_last_both_ways`
- `equal_sizes_stay_in_name_order_when_reversed`
- `a_counted_place_out_of_range_is_ignored`
- `an_empty_listing_has_no_places`
- `a_link_never_sorts_among_the_folders`

`mod positive`:

- `the_default_order_is_sort_for_panels` (proptest: the same entries through both)
- `by_extension_then_by_name` (`a.jpg`, `b.JPG`, `c.jpg`: the case of an extension never splits them)
- `by_size_the_largest_first`
- `a_counted_folder_sorts_by_its_size`
- `by_date_folders_have_dates_too`
- `without_folders_first_they_mix_by_name`
- `by_name_descending_mirrors_each_group`
- `arranged_puts_each_item_in_its_place`
- proptest `the_places_hold_each_row_once` (any entries, any of the eight sorts, both values of `folders_first`)

## Pre-flight

- **The tie of two extensions** is `tokens` against `tokens`, with no end token: `z.JPG` and `a.jpg` are equal by
  extension and go by name. Two equal names cannot be in one folder, so nothing is left to the input's order.
- **`from_stored` is strict**: the eight exact forms, no trimming, no case folding. A refused form is the default order
  (01/04), never an error.
- **`Order::default` is written by hand**: `folders_first` is `true`, which a derive would make `false`.

## Checks

- `cargo nextest run -p commander-core`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app bindings`, then `cargo nextest run -p commander-app` (the diff
  of the bindings: `SortKey` only)
- `npm run lint:ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md`, "The panels": the four keys, the first directions, what reversing turns and what stays,
where missing values go.

## Commit

`feat(core): a panel's order by name, extension, size or date`
