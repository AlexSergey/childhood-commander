# 023/04/01 — The reach and the deletion point

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-13 · **Modules:** core, operations, testing,
scripts, docs

What may be changed off the disk, and the only code that does it. `ZoneReach` joins the disk's `Reach` with a rule for
the zones and hands out `ZoneAdmitted`, a token of one zone and one item; the deletion point gets its four functions on
such tokens; `clippy.toml` and the crate guard ban the same calls everywhere else. `MemoryZoneFiles` learns to write and
to fail on cue. The phone's own files are 04/02. The design: [`../00-design.md`](../00-design.md), "The core: zones",
"The operations" ("The reach", "The deletion point"), "Test doubles and fixtures".

**After this step** nothing new is seen: the app composes `NoZoneOperations` (03/01), and no phone has files yet.

## Consumes

- 03/01: `ZoneFiles` and its types, `ZoneError`, `ZonePlace`, `MemoryZoneFiles` (its reading half),
  `FakeZones::with_files`. 02/02: `LeftoverActs`.
- As built: `Reach`, `Admitted`, `ReachError`, `Role`, `plain` (`crates/operations/src/reach.rs`); `deletion.rs`;
  `DELETION_POINT_ALLOWLIST`, `findDeletionPointViolations` (`scripts/check-crate-deps.ts`).

## Files

- `crates/operations/src/zone_reach.rs` (new), `zone_reach/tests.rs` (new); `lib.rs` — the module, `pub use
  zone_reach::{ZoneReach, ZoneRule}`.
- `crates/operations/src/reach.rs` — `plain` becomes `pub(crate)`; nothing else.
- `crates/operations/src/deletion.rs` — the four functions; `deletion/zone_tests.rs` (new) — their tests.
- `crates/testing/src/memory_zone_files.rs` — the writes, the faults, the calls; `crates/testing/src/zone_acts.rs`
  (new).
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — one key.
- `clippy.toml`; `scripts/check-crate-deps.ts`, `scripts/check-crate-deps.test.ts`.

## Produces

### The reach

```rust
// crates/operations/src/zone_reach.rs
/// How far an operation may reach when a side of it is not on the disk.
#[derive(Clone, Debug)]
pub struct ZoneReach { disk: Reach, zones: ZoneRule }

#[derive(Clone)]
pub enum ZoneRule {
    /// No zone off the disk may be changed; reading it is allowed.
    ReadOnly,
    /// Only the zones the closure names: the tests' own phone.
    Only(Arc<dyn Fn(&ZoneKey) -> bool + Send + Sync>),
    /// Every zone. The variant exists only in a release build.
    #[cfg(not(debug_assertions))]
    All,
}                                                       // Debug: the variant's name alone

impl ZoneReach {
    pub fn new(disk: Reach, zones: ZoneRule) -> ZoneReach;
    pub(crate) fn disk(&self) -> &Reach;
    /// Whether anything on `side` may be changed at all: asked before a plan, so a refused run asks nothing.
    pub(crate) fn may_change(&self, side: &ZoneSide) -> Result<(), ZoneReachError>;
    /// `item`, there now, admitted for one act.
    pub(crate) fn admit_item(&self, side: &ZoneSide, item: &ZoneItem) -> Result<ZoneAdmitted, ZoneReachError>;
    /// `path`, a name to be made or taken, admitted for one act.
    pub(crate) fn admit_new(&self, side: &ZoneSide, path: &Path) -> Result<ZoneAdmitted, ZoneReachError>;
}

/// A zone of a run and its files, bound once: what is admitted for one zone never acts on another.
#[derive(Clone)]
pub(crate) struct ZoneSide { pub(crate) place: ZonePlace, pub(crate) files: Arc<dyn ZoneFiles> }

/// A zone and an item (or a new path) admitted for one act. Not `Clone`.
pub(crate) struct ZoneAdmitted { key: ZoneKey, files: Arc<dyn ZoneFiles>, target: Target }
enum Target { Item(ZoneItem), New(PathBuf) }
impl ZoneAdmitted { pub(crate) fn path(&self) -> &Path; }

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ZoneReachError {
    /// The disk's reach refused a path of the Mac's.
    #[error(transparent)]
    Disk(#[from] ReachError),
    /// The path is not plain, or it is the zone's root.
    #[error("{path} is not a plain path of a zone")]
    NotPlain { path: PathBuf },
    /// This build does not change the zone.
    #[error("this build does not change the zone {zone}")]
    Development { zone: String },
}
impl ZoneReachError { pub(crate) fn code(&self) -> &'static str; pub(crate) fn text(&self) -> Text; }
```

- **A side on the disk** (`place.kind.is_on_disk()`): `disk.admit(path, Existing | New)`, its error wrapped. The rule of
  the zones never opens a path of the Mac's.
- **A side off the disk**, in this order: `may_change`; `plain(path)`, NUL refused too; a file name (the root is never
  an item to change). Nothing is asked of the zone: that the item is still itself is the adapter's check, inside the
  act.
- `may_change`: the disk → `Ok` (the disk's reach judges each path); `ReadOnly` → `Development`; `Only(named)` →
  `Development` unless `named(&key)`; `All` → `Ok`. A `disk` that is a dry run admits nothing: its own error.
- `code`: the disk's own codes, `not-plain`, `development`. `NotPlain` says `OPERATION_REFUSED_NOT_PLAIN`.

| Constant                        | Key                                  | English                                                       |
| ------------------------------- | ------------------------------------ | ------------------------------------------------------------- |
| `OPERATION_REFUSED_DEVELOPMENT` | `core.operation.refused.development` | A development build does not change {zone}; nothing was done. |

### The deletion point

```rust
// crates/operations/src/deletion.rs
/// Removes a file, or a folder the zone finds empty right before. Never a folder with something in it (`NotEmpty`).
pub(crate) fn remove_in_zone(item: &ZoneAdmitted) -> Result<(), ZoneError>;
/// `item` takes the free name `to`, in its own folder. Never replaces (`Exists`).
pub(crate) fn rename_in_zone(item: &ZoneAdmitted, to: &ZoneAdmitted) -> Result<ZoneItem, ZoneError>;
/// `item` goes into `folder`, landing on `to` under its own name. Never replaces.
pub(crate) fn move_in_zone(item: &ZoneAdmitted, folder: &ZoneItem, to: &ZoneAdmitted) -> Result<ZoneItem, ZoneError>;
/// `new` and `old` change places atomically (the disk alone); the old item is then at `new`'s path.
pub(crate) fn swap_in_zone(new: &ZoneAdmitted, old: &ZoneAdmitted) -> Result<(), ZoneError>;
```

Each checks its tokens before it calls, and answers `Failed { kind: "wrong-token" }`, calling nothing, when: two tokens
are of two zones; `item`, `new` or `old` is not an item, or `to` not a new path; `to` of a rename is in another folder;
`to` of a move is not `folder.path` joined with the item's name. Each has one `#[expect(clippy::disallowed_methods,
reason = "the single deletion point")]`. Nothing outside the tests calls them yet: `#[cfg_attr(not(test),
expect(dead_code, reason = "called from 04/04 on"))]`, on those the compiler names and no other; the step that calls the
last of them removes the line (an `expect` with nothing to expect fails the build).

### The bans

`clippy.toml`, each `only the single deletion point removes, replaces or renames
(docs/restrictions/deletion-safety.md)`: `commander_core::ZoneFiles::{remove, rename, move_to, swap}`.

Tried on 2026-12-12 with the pinned Clippy on a throw-away crate: a trait's method is refused on `dyn`, on `Arc<dyn>`,
on a concrete type and as `ZoneFiles::remove(..)`; a crate that does not see it is told nothing. So the list works as a
lint and no path needs a check in its place. In `scripts/check-crate-deps.ts`, `DELETION_POINT_ALLOWLIST`:
`crates/operations/src/deletion.rs` 4 → 8, then new `['crates/testing/src/zone_acts.rs', 4]`.

**The proof**, run by the implementer and written in this step's report, not committed: one line in
`crates/operations/src/guarded.rs` for each of the four calls on a `&dyn ZoneFiles`; Clippy refuses each by its name.
What stays in the repository is the guard's own test over `clippy.toml`.

### The doubles

```rust
// crates/testing/src/memory_zone_files.rs, beside 03/01's `new`, `held` and `reads`
pub enum MemoryNode { File { bytes: Vec<u8>, modified: Option<Timestamp>, protected: Option<Why> }, Folder }
pub enum ZoneCallKind { Facts, Look, Children, Open, WriteNew, MakeFolder, Rename, MoveTo, Remove, Swap, CopyWithin }
/// One call, with the paths it was given. `WriteNew` is recorded when it ends, with the bytes it took.
pub enum ZoneCall { Facts, Look(PathBuf), Children(PathBuf), Open(PathBuf), WriteNew { path: PathBuf, bytes: u64 },
    MakeFolder(PathBuf), Rename { from: PathBuf, to: PathBuf }, MoveTo { from: PathBuf, to: PathBuf }, Remove(PathBuf),
    Swap { new: PathBuf, old: PathBuf }, CopyWithin { from: PathBuf, to: PathBuf } }
impl MemoryZoneFiles {
    #[must_use] pub fn with_facts(self, change: impl FnOnce(&mut ZoneFacts)) -> Self;   // at first: R, not a device's
    #[must_use] pub fn with_node(self, path: &str, node: MemoryNode) -> Self;
    /// Two names that differ in case are one; a write or a rename onto the other case would lose it: the test fails.
    #[must_use] pub fn ignoring_case(self) -> Self;
    /// `other`, a name in the folder of `path`, is a second entry of that file, each in the other's `one_file_with`. A
    /// `remove`, a rename or a move of one takes the bytes; the other stays listed as it was, an entry without its
    /// file. Of a folder: both list the same files, each entry with ids of its own, and what goes through one is gone
    /// from both. The only way to have both with `ignoring_case`.
    #[must_use] pub fn with_second_entry(self, path: &str, other: &str) -> Self;
    /// An entry at `path` without its file, of the size and date of `node`: `look` and `children` give it as a file.
    /// With a node of 0 bytes it is the fake phone's `Leftover::Refused`: `open` asks it all the same.
    #[must_use] pub fn with_leftover(self, path: &str, node: MemoryNode) -> Self;
    /// What every entry without its file answers; `Refused` at first. `Refused`: `open`, `copy_within`, a rename and a
    /// move are `Failed`, nothing changes. `Done`: a read gives no byte, a rename and a move list it under its new
    /// path, still without a file, unless its file is what lies there (`changing_the_list_alone`). Either way its
    /// `remove` is `Ok` and it stays listed, as the fake phone's `StillListed`.
    #[must_use] pub fn with_leftover_acts(self, acts: LeftoverActs) -> Self;
    /// Another item of exactly the name of `path` on the zone, listed as `listed`, with `own_name: false`.
    #[must_use] pub fn with_twin(self, path: &str, listed: &str, node: MemoryNode) -> Self;
    /// As the builders, in the middle of a run (inside `watching`).
    pub fn add_second_entry(&self, path: &str, other: &str);
    pub fn add_twin(&self, path: &str, listed: &str, node: MemoryNode);
    /// The file of `path` goes, its entry stays, its size and date as before.
    pub fn lose_file(&self, path: &str);
    #[must_use] pub fn dropping_dates(self) -> Self;
    /// The next call of `kind` answers `error` and does nothing.
    #[must_use] pub fn failing(self, kind: ZoneCallKind, error: ZoneError) -> Self;
    /// Call number `nth` (from 1) of `kind` is done, its answer is lost (an act: `Unconfirmed`, a question: `Silent`); every later
    /// call is `Gone`.
    #[must_use] pub fn losing_the_answer(self, kind: ZoneCallKind, nth: usize) -> Self;
    /// Call number `nth` of `kind`, and every later call of any kind, is `Gone`: the cable is out.
    #[must_use] pub fn unplugged_at(self, kind: ZoneCallKind, nth: usize) -> Self;
    /// Call number `nth` of `kind` (`Rename`, `MoveTo`) is answered as done and changes the list alone: the item is
    /// listed at its new path, an entry without its file; the file, of a folder all in it, lies at the old path, listed
    /// nowhere. A write, a rename or a move that lands on that path replaces it in silence, and the `remove` of a
    /// folder above it takes it: what a real phone's disk would do.
    #[must_use] pub fn changing_the_list_alone(self, kind: ZoneCallKind, nth: usize) -> Self;
    /// `write_new` (or `copy_within`) stops after `bytes` with `error` and leaves `left`; `TheItem` after 0 bytes is an
    /// entry without its file, as an announcement whose send never came leaves.
    #[must_use] pub fn stopping_after(self, bytes: u64, error: ZoneError, left: LeftBehind) -> Self;
    /// `node` appears at `path` right before call number `nth` of `kind`: an app on the phone.
    #[must_use] pub fn adding_before(self, kind: ZoneCallKind, nth: usize, path: &str, node: MemoryNode) -> Self;
    /// `act` runs right before call number `nth` of `kind`, with no lock held: it looks at the other side then.
    #[must_use] pub fn watching(self, kind: ZoneCallKind, nth: usize, act: impl Fn() + Send + Sync + 'static) -> Self;
    /// Every id given before is of an earlier connection.
    pub fn replug(&self);
    pub fn calls(&self) -> Vec<ZoneCall>;
    /// Only the calls that change something, in order.
    pub fn acts(&self) -> Vec<ZoneCall>;
    /// What lies on the disk: no entry without its file, and a file whose move the list alone has, at its old path.
    pub fn files(&self) -> BTreeMap<PathBuf, MemoryNode>;
}
pub enum LeftBehind { Nothing, TheItem, Unknown }

// crates/testing/src/zone_acts.rs: the tests' own way to the banned calls, as `FixtureTree::rename` is for the disk
pub fn remove_item(files: &dyn ZoneFiles, item: &ZoneItem) -> Result<(), ZoneError>;
pub fn rename_item(files: &dyn ZoneFiles, item: &ZoneItem, name: &OsStr) -> Result<ZoneItem, ZoneError>;
pub fn move_item(files: &dyn ZoneFiles, item: &ZoneItem, folder: &ZoneItem) -> Result<ZoneItem, ZoneError>;
pub fn swap_items(files: &dyn ZoneFiles, new: &ZoneItem, old: &ZoneItem) -> Result<(), ZoneError>;
```

`MemoryZoneFiles` refuses what a zone must refuse (`Changed`, `Exists`, `NotEmpty`), so an executor that forgets a check
meets it, and never deletes a folder that lists something. Its `same_place` is the phone's rule, with plain case alone.
As `PhoneFiles` (04/05) it never removes what its own `write_new`, `make_folder` or `copy_within` made when another
entry has that name by then: `Failed { kind: "not-ours-alone" }`.

**On the fake phone** (02/02, built) there is no fault for a list changed alone: that one is played here only. A file
that goes while its entry stays is played there by `add_second_entry(path, other)`, then `remove_on_phone(other)`,
inside `when`.

## Tests

`crates/operations/src/zone_reach/tests.rs`, negative: `a_read_only_rule_refuses_every_act_off_the_disk`,
`only_refuses_a_zone_it_does_not_name`, `the_root_of_a_zone_is_never_admitted`,
`a_path_that_is_not_plain_is_refused_off_the_disk` (relative, `..`, `//`, NUL),
`no_rule_of_the_zones_opens_a_path_of_the_mac` (`Only(all)` with a disk path outside the sandbox),
`a_side_on_the_disk_outside_the_sandbox_is_refused`, `a_link_on_the_way_is_refused_on_the_disk`,
`a_dry_run_admits_nothing`; positive: `only_admits_the_zone_it_names`,
`a_side_on_the_disk_is_admitted_by_the_disks_reach`, `the_refusal_names_the_zone`.

`crates/operations/src/deletion/zone_tests.rs`, negative (each also asserts `acts()` empty):
`two_tokens_of_two_zones_do_nothing`, `a_rename_into_another_folder_does_nothing`,
`a_move_to_another_name_does_nothing`, `a_new_path_is_never_removed`, `a_folder_with_something_in_it_stays`;
positive: `removes_the_item_admitted`, `renames_in_the_items_own_folder`, `moves_into_the_folder`, `swaps_two_items`.

`crates/testing/src/memory_zone_files.rs`: 03/01's `every_write_is_unsupported` goes; negative:
`a_taken_name_is_never_written_over`, `a_folder_with_something_in_it_is_never_removed`,
`an_item_of_an_earlier_connection_is_changed`, `after_the_cable_is_out_every_call_is_gone`,
`what_it_made_and_has_company_is_not_removed`, `a_list_changed_alone_leaves_the_file_where_it_was` (a rename and a move,
of a file and of a folder; a write onto the old path and the removal of the folder above it take the file); positive:
`an_entry_without_its_file_answers_both_ways` (also one of 0 bytes), `two_entries_of_one_folder_list_the_same_files`,
`records_each_act_in_order`, `a_lost_answer_did_the_act`.

`scripts/check-crate-deps.test.ts`, negative: `refuses a ninth expect in the deletion point`, `refuses a lost ban` (the
real `clippy.toml` names all four).

## Checks

- `cargo nextest run -p commander-operations -p commander-testing -p commander-core`
- `npm run test:scripts`, `npm run check:crate-deps`, `npm run check:machete`
- `npm run lint:rust`; once with each line of "The proof", its refusals in the report

## Docs

- `docs/restrictions/deletion-safety.md`: "One single deletion point" — the four functions on `ZoneAdmitted`, the four
  bans, the allowlist's new rows; "A development build writes only inside a sandbox" — `ZoneReach`, and that no
  development build changes a phone.
- `docs/architecture/README.md`: the crate table (`commander-operations`), `ZoneReach`.
- `docs/quality.md`: the bans' list. `docs/testing.md`: `MemoryZoneFiles`, `zone_acts`, the three layers of the plan's
  readme.

## Commit

`feat(operations): admit the files of a zone and remove them in one place`

## Pre-flight

Checked against the other steps, the design and the code; each ruling binds this step.

- **The hold** of a phone's session (04/02) is the adapter's: `ZoneReach`, its tokens and the deletion point know
  nothing of it, and `ZoneFiles` gets no call for it. `MemoryZoneFiles` has no session and no hold.
- The visibility of `reach::plain` is the ninth of the nine lines ruled; the other eight are 04/03's.

## Notes from the implementation

**The step lands as two commits.** A, `feat(testing): a zone in memory that writes, fails and forgets on cue`: the
double, `zone_acts`, the four bans with the guard's `refuses a lost ban`, and their documents. B, the step's own
subject: the reach, the four functions of the deletion point, its allowlist count, the key and the proof.

Part A, where it differs from the text or the text left it open:

- `MemoryZoneFiles` has `assert_kept()`, `unused_cues()` and `forget_cues()`, as the fake phone: a cue that never
  happened or changed nothing fails the test, and so does the drop of the zone. A fault of a call that was refused is
  such a cue: the refusal is answered, as nothing was done whose answer could be lost.
- "The test fails" of `ignoring_case` is for what a **test** puts there: a second case that is no second entry
  (`with_node`, `adding_before`). A write or a rename of the code under test onto another case is `Exists`, as both
  adapters answer and the table of 04/03 compares.
- The double is several files, `memory_zone_files/`. At first it is of no `device`.
- A zone that answered `Gone` stays gone until `replug`, also after `failing(.., Gone)` and `stopping_after(.., Gone,
  ..)`.
- `stopping_after` waits for the first write that is not refused. A write cut by its source or its token leaves its
  entry with the bytes that came, without its file when none came: a phone may drop the part, so this is the harder
  one.
- An app that writes over a file (`adding_before` on its path) keeps its entry and its id: only the size and the date
  tell.
- A rename, a move or a removal of one of two entries of a folder leaves the other with its whole list, each entry in
  it without its file and with a new id.
- A folder made where one lies that no list says takes it over, what is in it still unlisted; where such a file lies
  it is `Failed`.
- An unlisted file or folder is taken for that of any entry without its own that is listed at its path. The entry says
  its own size and date still, so only a read tells. `stopping_after(0, .., TheItem)` on such a path leaves an entry
  that stands for the unlisted file: its `remove` takes it.
- Each double has a number of its own in its ids: an item of another double is `Changed`, however equal the two are.
- `copy_within` takes an item of this zone alone. Two storages of one device, each a double, need a way to know each
  other: 04/10, the first step that copies between them.
- The date of `copy_within` is lost, as on a phone, and the source is looked at once more at its end.
- `findLostBans` is the guard's own function behind `refuses a lost ban`: `npm run check:crate-deps` fails on it too.

Part B, where it differs from the text or the text left it open:

- A dry run: `may_change` refuses every side with the disk's own `DryRun`, a side on the disk too, before any rule; and
  off the disk the rule is never asked then.
- A side on the disk is judged by the disk's reach and nothing more, NUL included: it lets a **new** name with NUL in a
  folder below `home` pass, as before, and the system refuses it inside the act.
- `two zones` means two `ZoneKey`s. `move_in_zone` takes its `folder` as a plain `ZoneItem`, so that it is of the same
  zone is held by the path of `to`, which was admitted, and by the zone's own check of the id.
- The four functions borrow their tokens, as the text has them, so the compiler does not stop a second use: the zone
  does, as the item is no longer itself (`a_token_used_again_changes_nothing_more`). One token, one act is a rule of the
  code that calls them.
- `a_folder_with_something_in_it_stays` is the one negative test whose `acts()` is not empty: the zone itself finds the
  folder full, so it holds that one refused `Remove`.
- More tests than named: a new path in the place of an item and the other way round, a taken name, a token used again,
  the rule's `Debug`, and `All`, which only a release build compiles.
- `#[cfg_attr(not(test), expect(dead_code, ..))]` is also on the methods of `ZoneReach`, `ZoneAdmitted::path` and the
  error's `code` and `text`, which the compiler names too.
- The proof: in `guarded.rs` each of the four calls on a `&dyn ZoneFiles` was refused by Clippy by its name.
