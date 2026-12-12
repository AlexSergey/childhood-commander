# 007/01 — The order

**Status:** 🔨 in progress · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** core, engine, testing, e2e, docs

The order itself, below the interface: names compared as byte keys computed once, the four sorts in the core, the engine
sorting off its lock and keeping each panel's sort, the setting that mixes folders with files. Nothing on screen changes
but the order of names. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The order", "The engine",
"Settings and the stored form", "Measured"); decisions 2–8; agent's calls 3–6 and 10.

**Depends on:** nothing of this global plan; plans 008 (settings) and 009 (folder sizes) are built.

## Steps

| #   | Step                                                                            | Status      | Consumes     |
| --- | ------------------------------------------------------------------------------- | ----------- | ------------ |
| 01  | [Names in order](./01-names-in-order.md)                                        | ✔️ done     | —            |
| 02  | [The four sorts](./02-the-four-sorts.md)                                        | ✔️ done     | 01/01        |
| 03  | [The engine sorts off its lock](./03-the-engine-sorts-off-its-lock.md)          | ✔️ done     | 01/02        |
| 04  | [The sort remembered, folders mixed](./04-the-sort-remembered-folders-mixed.md) | ✔️ done     | 01/02, 01/03 |

The steps run in the order of the table.

## Agent's calls (to check)

None beyond the design's.

## Conclusions

The steps are built; the rest is written after the user's look.

- **01/01, sorting by name** 100 000 generated names (release, best of five, two runs): the old `sort_for_panel`, which
  lowercased both names in every comparison, 117.07 and 117.11 ms; on the byte keys 27.14 and 27.32 ms.

- **01/03, the time under the lock** for 100 000 rows (release, best of five, two runs): the old `listed`, which sorted
  by name, 30.6 and 31.5 ms; `listed` with a listing already sorted 10.8 and 10.1 ms; `arrange` 5.9 and 6.7 ms. The old
  `listed` was measured after 01/01, so with the faster names. The times cover those two methods alone, `listed` on a
  fresh panel. They leave out the rest of what the lock holds: `prepare_sort` (the number, the keys' `Arc`, the known
  folder sizes), the view built for the event, and freeing the rows and keys a new listing replaces, about 4 ms per 100
  000 in a separate measurement (2.4 ms the rows, 1.6 ms the keys).
- **01/03, the design changed**: `SortedListing::order`, `Panel::start_sort` and `Panel::end_sort` were added to its
  block, since `listing.rs` and `sorting.rs` cannot read the private fields.
- **01/04, the design changed**: `Panel::is_sorting` was added, so that `run_sorts` passes over a sort already overtaken
  before it compares; `SettingChanged` comes before the panel its own press sorts, while a listing or a sizing that ends
  during the save may show the new order first. An open or a refresh that fails after it cancelled a sizing sorts the
  rows it leaves, so the header stays true.
- **After the final review, the design changed**: a listing ends in one function under the lock, `end_listing`, which
  says what is still to be compared; a failed open queues its panel and `OpenFailed` together. `SortJob::is_newest_of`
  and `SortJob::places` were added for it.
