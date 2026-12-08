# 005/02/04 — The copier

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** core, operations, macos, testing,
e2e, app, ui, docs

The copy primitives the executor needs beyond plain IO, behind the core's `Copier` port: an instant APFS clone, the data
in cancellable 1 MiB blocks (created exclusively, or appended for a Resume), the metadata a copy keeps (the permissions,
the owner when it may be set, the ACL, each extended attribute with the Finder tags and the quarantine mark, the dates),
the flags set after the rename, the read-back that compares them, and a reader past the system's cache for the verify.
`DiskCopier` (`commander-operations`) does it with `rustix` and `commander-macos`, never following a link and never
opening a FIFO for data; `FakeCopier` wraps any copier to lose a kind of metadata, corrupt a byte, fail at a byte,
refuse to clone or answer a foreign owner, and records every call. The core compares what was kept (`Kept::of`) and
words a loss as one report line whose list of lost kinds is the UI's to join (`TextArg::List`, an IPC change done here
through the stack). Nothing copies a user's file yet: plan 03's executor calls these.

The design: [`../00-design.md`](../00-design.md), "Implementation" ("The executor's ports" (`Copier`, `CopyError`,
`Metadata`, `MetadataFacts`, `Kept`), the `DiskCopier` lines of "The executor", the `disk.rs` and testing tests,
"Dictionary keys" for `core.report.failed.*`, `core.report.kept-partly` and `core.metadata.*`); agent's calls 5, 6 and
8 of the design; [this plan's](./readme.md) calls 2, 3 and 11–14; review focus 8 (metadata lost on the way: each loss a
report line, the copy kept).

## Consumes

02/01: `commander_macos::{copy_acl, set_created, set_flags, acl_text_of, UF_IMMUTABLE, is_locked}`. 02/02:
`core.report.failed.failed`, `disk.rs`. 02/03: nothing but the order (the shared files). Plan 002: `CancelToken`,
`Timestamp`, `Text`, `TextArg`, `Dictionary`. Plan 001: the UI's `translate`.

## Files

- `crates/core/src/disk.rs` — `Copier`, `CopyError` (+ `text`), `Metadata` (+ `text`), `MetadataFacts`, `Kept` (+ `of`,
  `text`).
- `crates/core/src/text.rs` — `TextArg::List(Vec<Text>)`.
- `crates/core/src/lib.rs` — exports `Copier`, `CopyError`, `Kept`, `Metadata`, `MetadataFacts`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` —
  `core.report.failed.cancelled|exists|no-space|permission-denied`, `core.report.kept-partly`, `core.metadata.*`.
- `crates/operations/Cargo.toml` — `commander-macos = { path = "../macos" }`.
- `crates/operations/src/disk_copier.rs` (new), `crates/operations/src/lib.rs` — `DiskCopier`.
- `crates/testing/src/fake_copier.rs` (new), `crates/testing/src/lib.rs` — `FakeCopier`, `CopierCall`.
- `crates/testing/src/harness.rs` — `show_arg` and the module texts' check walk a list's texts.
- `crates/e2e/tests/lines/mod.rs` — a list argument printed as `[key(..), key(..)]`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated (`TextArg` gains `{ kind: 'list', value: Text[] }`).
- `app/ui/src/i18n/translate.ts` (+ `translate.test.ts`) — a list argument resolved item by item and joined with
  `Intl.ListFormat(locale, { type: 'conjunction' })`.
- `docs/dependencies.md` — `rustix` used by operations (02/02 added it) and `commander-macos` now used by operations
  and system: the "Used by" cells; no new crate.
- `docs/architecture/README.md` — the `commander-operations` row (`DiskCopier`), the core's ports.
- `docs/testing.md` — `FakeCopier` in the `commander-testing` list.

## Produces

```rust
// commander-core, disk.rs — as the design spells them
pub trait Copier: Send + Sync {
    fn clone_file(&self, from: &Path, to: &Path) -> Result<(), CopyError>;
    fn copy_data(&self, from: &Path, to: &Path, offset: u64, cancel: &CancelToken,
                 written: &mut dyn FnMut(u64)) -> Result<(), CopyError>;
    fn copy_metadata(&self, from: &Path, to: &Path, keep: &[Metadata]) -> Result<(), CopyError>;
    fn copy_flags(&self, from: &Path, to: &Path) -> Result<(), CopyError>;
    fn read_metadata(&self, path: &Path) -> Result<MetadataFacts, CopyError>;
    fn open_uncached(&self, path: &Path) -> Result<Box<dyn Read + Send>, CopyError>;
}
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CopyError { Cancelled, CloneUnsupported, Exists, NoSpace, PermissionDenied, Failed { kind: String } }
impl CopyError { pub fn text(&self, name: &str) -> Text; }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Metadata { Modified, Created, Permissions, Owner, Acl, ExtendedAttributes, Tags, Quarantine, Flags }
impl Metadata { pub const ALL: [Metadata; 9]; pub fn text(self) -> Text;   // core.metadata.<kebab>
                pub fn of_attribute(name: &str) -> Option<Metadata>; }   // None: SYSTEM_ATTRIBUTES (as built)
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetadataFacts { pub modified: Option<Timestamp>, pub created: Option<Timestamp>, pub mode: u32,
                           pub owner: (u32, u32), pub acl: Option<Acl>, pub xattrs: BTreeMap<String, Vec<u8>>,
                           pub flags: u32 }
impl MetadataFacts { pub const USER_FLAGS: u32 = 0x0000_ff1f; }   // as built: no UF_COMPRESSED, TRACKED, DATAVAULT
pub enum Acl { Text(String), Unreadable }   // as built: an unreadable ACL is reported lost, never a failure
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept { All, Partly { lost: Vec<Metadata> } }
impl Kept {
    pub fn of(source: &MetadataFacts, copy: &MetadataFacts, owner_settable: bool) -> Kept;
    pub fn text(&self, name: &str) -> Option<Text>;   // core.report.kept-partly, `name`, `lost` (TextArg::List)
}

// text.rs
pub enum TextArg { Count(u64), Size(ByteSize), Date(Timestamp), Path(String), Text(String), List(Vec<Text>) }

// commander-operations, disk_copier.rs
#[derive(Clone, Copy, Debug, Default)] pub struct DiskCopier;
impl Copier for DiskCopier { … }

// commander-testing, fake_copier.rs
pub struct FakeCopier { … }   // Debug by hand (the inner copier is a trait object)
impl FakeCopier {
    pub fn new(inner: Arc<dyn Copier>) -> FakeCopier;
    /// `copy_metadata` passes `keep` without `metadata` (`Flags`: `copy_flags` does nothing).
    #[must_use] pub fn losing(self, metadata: Metadata) -> FakeCopier;
    /// After a successful `copy_data`, the byte at `offset` of `to` is inverted (when the file is that long).
    #[must_use] pub fn corrupting_byte(self, offset: u64) -> FakeCopier;
    /// `copy_data` writes the first `bytes` bytes to `to` itself (created new, `std::fs`) and answers `error`.
    #[must_use] pub fn failing_at(self, bytes: u64, error: CopyError) -> FakeCopier;
    /// `clone_file` answers `CloneUnsupported`.
    #[must_use] pub fn no_clones(self) -> FakeCopier;
    /// `read_metadata(path)` answers the inner facts with `owner.0 = uid` (a foreign owner without root).
    #[must_use] pub fn owned_by(self, path: &Path, uid: u32) -> FakeCopier;
    /// Every call made, in order (the paths as given).
    pub fn calls(&self) -> Vec<CopierCall>;
}
impl Copier for FakeCopier { … }
/// One call of the port, by its first path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopierCall { Clone(PathBuf), Data(PathBuf), Metadata(PathBuf), Flags(PathBuf), Read(PathBuf), Uncached(PathBuf) }
```

- **`Metadata` is not on the wire**: nothing of the IPC carries it (a loss is a `Text`), so it derives neither
  `Serialize` nor `TS` and the bindings do not list it.
- **`Kept::of`**, the lost kinds in `Metadata` order: `Modified` and `Created` when they differ (whole seconds);
  `Permissions` when `mode & 0o7777` differs; `Owner` only when `owner_settable` and `owner` differs; `Acl` when the
  texts differ; for each attribute of the source missing or different in the copy, its kind — `Tags` for
  `com.apple.metadata:_kMDItemUserTags`, `Quarantine` for `com.apple.quarantine`, `ExtendedAttributes` for any other
  (each kind once); an attribute only the copy has is no loss, and an attribute the system owns
  (`com.apple.provenance`, `of_attribute` → `None`) is never copied nor compared; `Flags` when the user-settable flags
  (`MetadataFacts::USER_FLAGS`, `0x0000_ff1f`: the kernel ignores setting `0xe0`) differ; `Acl::Unreadable` is
  always a loss. The access date is not in the facts (call 6 of the design).
- **`CopyError::text`** (argument `name`): `Cancelled` → `core.report.failed.cancelled`, `Exists` → `.exists`,
  `NoSpace` → `.no-space`, `PermissionDenied` → `.permission-denied`, `Failed { kind }` and `CloneUnsupported` →
  `core.report.failed.failed` (`kind`, `clone-unsupported` for the latter).
- **`DiskCopier`**, every call without following a link:
  - `clone_file`: the source opened `O_RDONLY | O_SYMLINK | O_NONBLOCK`; `fclonefileat(src, CWD, to,
    CloneFlags::NOFOLLOW)`; `ENOTSUP` and `EXDEV` → `CloneUnsupported`, `EEXIST` → `Exists`.
  - `copy_data`: the source opened `O_RDONLY | O_NOFOLLOW | O_NONBLOCK` and `fstat`ed: not a regular file →
    `Failed { kind: "special" }`; `offset == 0` → `to` opened `O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW`, mode `0o600`;
    else `O_WRONLY | O_APPEND | O_NOFOLLOW` and its length must equal `offset` (else `Failed { kind: "changed" }`), the
    source read from `offset`; blocks of 1 MiB, `cancel` checked before each block (`Cancelled`, the partial file left
    for the executor to remove through the deletion point), `written(n)` after each. `ENOSPC` and `EDQUOT` →
    `NoSpace`; `EACCES` and `EPERM` → `PermissionDenied`; `EEXIST` → `Exists`; others `Failed { kind }`.
  - `copy_metadata`: both opened `O_RDONLY | O_SYMLINK | O_NONBLOCK`; in this order, each only when `keep` names it:
    the extended attributes one by one (`flistxattr`, `fgetxattr`, `fsetxattr`), filtered by kind (`Tags`, `Quarantine`,
    `ExtendedAttributes`); the ACL (`copy_acl`); the owner (`fchown`; `EPERM` ignored: `Kept::of` says it); the
    permissions (`fchmod`, `mode & 0o7777`); the modification date (`futimens`, the access date left as the copy's own),
    then the creation date (`set_created`): as built, since setting the modification date lowers a later creation date
    to it.
  - `copy_flags`: the source's `st_flags & MetadataFacts::USER_FLAGS` set on `to` (`set_flags`).
  - `read_metadata`: `statat(CWD, path, SYMLINK_NOFOLLOW)` for the dates (`st_mtime`, `st_birthtime`), the mode, the
    owner and the flags; `llistxattr` and `lgetxattr`; `acl_text_of`.
  - `open_uncached`: `O_RDONLY | O_NOFOLLOW | O_NONBLOCK`, `fsync` (the written pages reach the disk before the cache
    is bypassed: the controller's ruling; only the verify calls this, so a copy without verify is never synced), then
    `fcntl_nocache(fd, true)`, a `File`.
- **Dictionary** (`en.json`, the catalog): `core.report.failed.cancelled` "“{name}” was not finished: the copy was
  cancelled.", `.exists` "“{name}” was not written: an item of that name appeared.", `.no-space` "“{name}” did not fit
  on the disk.", `.permission-denied` "“{name}” could not be written: permission denied.", `core.report.kept-partly`
  "“{name}” was copied without {lost}.", `core.metadata.modified` "its modification date", `.created` "its creation
  date", `.permissions` "its permissions", `.owner` "its owner", `.acl` "its access rules", `.extended-attributes`
  "its extended attributes", `.tags` "its Finder tags", `.quarantine` "its downloaded-file mark", `.flags` "its locked
  and hidden flags".

## Tests

- core `disk.rs`, negative: `a_lost_tag_is_reported`, `a_lost_quarantine_is_reported`,
  `a_foreign_owner_is_not_lost_when_unsettable`, `an_attribute_only_the_copy_has_is_no_loss`,
  `a_lost_flag_is_reported`; positive: `equal_facts_keep_all`, `kept_partly_lists_the_lost_kinds_in_order` (`lost`
  is a `TextArg::List` of `core.metadata.permissions` then `core.metadata.tags`), `every_copy_error_has_its_text`,
  `all_lists_each_metadata_once`.
- core `text.rs`, positive: `a_list_argument_serializes_kind_list` (`{"kind":"list","value":[{"key":…,"args":{}}]}`)
  and round-trips.
- operations `disk_copier.rs` (fixture trees only), negative: `copy_data_never_replaces` (an existing `to` → `Exists`,
  its content unchanged), `a_cancelled_copy_stops_between_blocks` (3 MiB, the token cancelled in the first `written`:
  `Cancelled`, 1 MiB written), `copy_data_refuses_a_fifo` (`FixtureTree::fifo`; `Failed { kind: "special" }`, returns at
  once), `resume_refuses_a_changed_length`, `clone_refuses_an_existing_target`, `read_metadata_never_follows_a_link` (a
  link to a file of mode `0o600`: the link's own facts); positive: `clones_a_file_on_apfs`, `copies_data_in_blocks` (2.5
  MiB: `written` 1 MiB, 1 MiB, 0.5 MiB), `resumes_from_an_offset`,
  `copy_metadata_keeps_dates_permissions_and_attributes` (an attribute and the tags set by `/usr/bin/xattr -w`, mode
  `0o640`, dates set by `File::set_times`: `Kept::of` is `All`),
  `copy_metadata_without_tags_keeps_the_other_attributes`, `copy_flags_locks_the_copy` (`commander_macos::UF_IMMUTABLE`
  read back, `is_locked` true; the test clears it with `set_flags(fd, 0)` in a drop guard before the tree is dropped),
  `the_access_date_is_never_compared` (facts read before and after reading the file's content keep `All`),
  `open_uncached_reads_the_whole_file`.
- testing `fake_copier.rs` (wrapping a small `std::fs` copier of the test module), negative:
  `losing_drops_one_kind_from_keep`, `failing_at_leaves_a_partial_file_and_its_error`, `no_clones_refuses_to_clone`;
  positive: `corrupting_byte_inverts_one_byte`, `an_untouched_fake_passes_every_call_through`,
  `owned_by_answers_the_given_owner_for_that_path_only`, `calls_are_recorded_in_order`.
- UI `i18n/translate.test.ts`, negative cases: `resolves an empty list to an empty string`; positive cases: `joins a
  list in the locale's words` (`en`: "its permissions and its Finder tags").

## Checks

- `cargo nextest run -p commander-core -p commander-operations -p commander-testing -p commander-e2e`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo check -p commander-operations --release`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps` (the new edge `commander-operations → commander-macos`), `npm run check:machete`
- `npx vitest run src/i18n` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`

## Docs

As listed under Files. The design already has `Metadata` without `Serialize` and `TS`, out of the bindings, and
`TextArg::List` in "The executor's ports".

## Commit

`feat(operations): the copier port, DiskCopier and FakeCopier; what a copy keeps`
