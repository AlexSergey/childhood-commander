# 010/07/02 — The list and its file

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, store, testing, docs

The user's list as a pure type of the core, every change a method that refuses with a `FavouriteProblem` and leaves the
list as it was; its file `favourites.json`, kept apart from the session so that one file never costs the other; a
broken file kept aside before the next save, a newer one read-only. Nothing shows the list yet: 07/03 loads it. The
design: [`../00-design.md`](../00-design.md), "Favourites" (`favourites.rs`), "The store" (`favourites.json`), "Limits"
(a favourite's name), "Test doubles and fixtures"; decision 8; agent's calls 6, 7 and 9.

**After this step** the store reads and writes `favourites.json`; the app behaves as before.

## Consumes

- 06/01: `KeptFolder`, `NavigationStore`, `FileNavigationStore`, `SESSION_FILE`, `kept_to_json`, `kept_from_json`,
  `MemoryNavigation`, `aside::{keep_aside, free_aside}` (`crates/store/src/aside.rs`).
- 07/01: `KeptFolder::{same_volume, inner_path}`.
- As built: `StoreError`, `read_file`, `write_atomic`, `read_versioned`, `write_versioned`, `DataFolder::file`,
  `DELETION_POINT_ALLOWLIST` (`scripts/check-crate-deps.ts`), unchanged here.

## Files

- `crates/core/src/favourites.rs` (new), `crates/core/src/kept.rs` (the trait's two methods), `crates/core/src/lib.rs`.
- `crates/store/src/favourites_file.rs` (new), `crates/store/src/lib.rs`.
- `crates/testing/src/memory_navigation.rs`.
- `docs/architecture/README.md`.

## Produces

```rust
// crates/core/src/favourites.rs
/// The longest name of a favourite or a group, in characters.
pub const FAVOURITE_NAME_LIMIT: usize = 255;

/// A favourite's or a group's id, kept in the file: one more than the highest ever given, never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "number")]
pub struct FavouriteId(u32);
impl FavouriteId { pub fn new(id: u32) -> Self; pub fn get(self) -> u32; }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favourite { pub id: FavouriteId, pub name: String, pub letter: Option<char>, pub place: FavouritePlace }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FavouritePlace { One(KeptFolder), Both { left: KeptFolder, right: KeptFolder } }

/// A group holds folders only: one level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FavouriteItem {
    Folder(Favourite),
    Group { id: FavouriteId, name: String, letter: Option<char>, items: Vec<Favourite> },
}

/// The user's list; every change is a pure method, refused with `FavouriteProblem` leaving the list as it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Favourites { items: Vec<FavouriteItem>, next: u32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FavouriteProblem { EmptyName, NameTooLong, LineBreak, LetterTaken { letter: char }, Unknown, GroupInGroup }

impl Favourites {
    /// A list read back: refused (`Unknown`) when two items share an id or an id is not below `next`, `GroupInGroup`
    /// never (the type holds folders alone in a group), and with each name's and letter's problem as `add` would say.
    pub fn from_kept(items: Vec<FavouriteItem>, next: u32) -> Result<Favourites, FavouriteProblem>;
    pub fn items(&self) -> &[FavouriteItem];
    /// The id the next item gets.
    pub fn next(&self) -> u32;
    /// The folder favourite `id`, at the top level or in a group.
    pub fn favourite(&self, id: FavouriteId) -> Option<&Favourite>;
    /// The name of the favourite or the group `id`.
    pub fn name_of(&self, id: FavouriteId) -> Option<&str>;
    /// Whether `id` is a group.
    pub fn is_group(&self, id: FavouriteId) -> bool;
    /// Added at the end of the top level (`into`: of that group; `Unknown` unless it names a group); its letter the
    /// first free letter of its name at that level, else none. Names: trimmed, not empty, at most
    /// `FAVOURITE_NAME_LIMIT` characters, one line; two may be equal.
    pub fn add(&mut self, name: &str, place: FavouritePlace, into: Option<FavouriteId>)
        -> Result<FavouriteId, FavouriteProblem>;
    pub fn rename(&mut self, id: FavouriteId, name: &str) -> Result<(), FavouriteProblem>;
    /// `LetterTaken` when another item of the same level has it.
    pub fn set_letter(&mut self, id: FavouriteId, letter: Option<char>) -> Result<(), FavouriteProblem>;
    /// To `index` (clamped) of the top level or of `group`; a group never into a group (`GroupInGroup`). A letter taken
    /// at the new level is dropped.
    pub fn move_to(&mut self, id: FavouriteId, group: Option<FavouriteId>, index: u32) -> Result<(), FavouriteProblem>;
    /// An empty group at the end of the top level.
    pub fn group(&mut self, name: &str) -> Result<FavouriteId, FavouriteProblem>;
    /// A group with its items.
    pub fn remove(&mut self, id: FavouriteId) -> Result<(), FavouriteProblem>;
    /// A folder moved by the app: every favourite at `from` or below it now at the same place under `to`.
    pub fn moved(&mut self, from: &KeptFolder, to: &KeptFolder) -> bool;
    /// Every favourite at `gone` or below it removed (either half of a both-panels one); their names, in order. A group
    /// left empty stays.
    pub fn gone(&mut self, gone: &KeptFolder) -> Vec<String>;
}

// crates/core/src/kept.rs, NavigationStore gains
    /// The favourites; a missing file is the empty list. `Broken` for a file that does not read, `NewerVersion` for a
    /// newer one.
    fn load_favourites(&self) -> Result<Favourites, StoreError>;
    /// Writes the list; a newer file is never written over (`NewerVersion`); a broken one is kept aside first.
    fn save_favourites(&self, favourites: &Favourites) -> Result<(), StoreError>;

// crates/store/src/favourites_file.rs
pub const FAVOURITES_FILE: &str = "favourites.json";
// impl of the two methods on `FileNavigationStore` (06/01's struct).

// crates/testing/src/memory_navigation.rs, MemoryNavigation gains
    pub fn with_favourites(self, favourites: Favourites) -> Self;
    /// `load_favourites` answers `error` until the first save.
    pub fn answering_favourites(self, error: StoreError) -> Self;
    /// Every `save_favourites` fails with `error` and keeps nothing.
    pub fn failing_favourites(self, error: StoreError) -> Self;
    /// Every list saved, in order.
    pub fn favourites_saves(&self) -> Vec<Favourites>;
```

- **"At or below"** (`moved`, `gone`): a half `h` is at or below `place` when `place.same_volume(h)` and
  `h.inner_path().starts_with(place.inner_path())`. `moved` puts `to.zone`, `to.volume` and
  `to.path.join(rest)` (`rest`: `h.inner_path()` below `from.inner_path()`) in its place.
- **A letter** is one character that is neither whitespace nor a control, kept lower-case (`char::to_lowercase` when
  it gives one character). A level is the top level, or one group's items; a group's letter is of the top level.
- **A name** is trimmed first; `\n` or `\r` in it → `LineBreak`; empty → `EmptyName`; more than
  `FAVOURITE_NAME_LIMIT` characters → `NameTooLong`.
- **Ids**: `next` starts at 1; each new item takes `next`, then `next` grows by one; a removed id is never given again
  (the file keeps `next`). `next` at `u32::MAX` refuses `add` and `group` with `Unknown` (never reached by hand).

**`favourites.json`**, verbatim from the design, the user's own list, never mixed with what the app records:

```json
{ "format": "favourites", "version": 1, "next": 5,
  "items": [
    { "id": 1, "kind": "folder", "name": "Projects", "letter": "p", "folder": { "zone": "/", "path": "/p" } },
    { "id": 2, "kind": "both", "name": "Compare", "letter": null, "left": { … }, "right": { … } },
    { "id": 3, "kind": "group", "name": "Work", "letter": "w", "items": [ { "id": 4, "kind": "folder", … } ] } ] }
```

- Kept folders through 06/01's `kept_to_json` / `kept_from_json`. A favourite with a half whose path is not valid
  UTF-8 is left out of the file (it stays in memory for this launch).
- **Read**: a missing file → the empty list. Anything but the form above (a `kind` not of the three, a group inside a
  group, a `letter` that is not one character or `null`, a missing key) or a refusal of `from_kept` → `Broken`. Other
  keys are ignored.
- **Save**: a newer file → `NewerVersion`, nothing written. A broken file is kept aside first, by 06/01's
  `keep_aside` at `free_aside(folder, "favourites")` (`favourites.broken.json`, then `-2` … `-9`); none free →
  `Io { kind: AlreadyExists }`, nothing written. Then `write_versioned` and `write_atomic`.
- `session.json` and `favourites.json` are read and written apart: one failing never stops the other.

## Tests

`crates/core/src/favourites.rs`, `mod negative`:

- `an_empty_name_is_refused` (also blank after the trim), `a_name_past_255_characters_is_refused`,
  `a_line_break_is_refused`
- `a_taken_letter_is_refused` (same level; the same letter in a group is free)
- `a_group_never_enters_a_group` (`move_to` of a group into a group)
- `an_unknown_id_is_refused` (each method), `adding_into_a_folder_is_refused`
- `gone_removes_both_halves`
- `a_refused_change_leaves_the_list_as_it_was`
- `from_kept_refuses_two_items_of_one_id`, `from_kept_refuses_an_id_not_below_next`
- `a_folder_of_another_volume_is_not_carried` (`moved` with another UUID at the same mount point)

`mod positive`: `moved_carries_the_folders_below`, `ids_are_never_reused`,
`a_new_favourite_takes_the_first_free_letter_of_its_name`, `move_to_reorders_and_regroups`,
`removing_a_group_removes_its_items`, `gone_returns_the_names_in_order`.

`crates/store/src/favourites_file.rs`, negative: `a_broken_file_is_kept_aside_before_the_next_save`,
`a_second_broken_file_is_kept_aside_beside_the_first`, `a_newer_file_is_read_only` (load `NewerVersion`, save refused,
the bytes unchanged), `each_malformed_item_is_broken` (a table), `a_broken_session_never_costs_the_favourites`;
positive: `the_list_round_trips`, `the_file_is_the_documented_json`, `a_missing_file_is_the_empty_list`.

`crates/testing/src/memory_navigation.rs`: negative `a_failing_favourites_store_keeps_nothing`; positive
`favourites_load_the_start_then_the_last_save`.

## Checks

- `cargo nextest run -p commander-core -p commander-store -p commander-testing`
- `npm run check:crate-deps` (the allowlist unchanged)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npm run test:e2e:core` (every golden unchanged)

## Docs

- `docs/architecture/README.md`: the row of `commander-store` names `favourites.json`; the paragraph of the data
  folder's files gains it, with its form and the broken copies kept aside.

## Commit

`feat(store): the favourites and their file`

## Pre-flight

- `aside.rs` is 06/01's (ruling C1): this step calls `keep_aside` and `free_aside`, adds no rename and no allowlist row.
- `favourites.json` is the user's own list: a broken one is never written over, a newer one never written, and an `Io`
  at the load makes the list read-only for the launch (07/03). `session.json` and `favourites.json` never cost each
  other.
