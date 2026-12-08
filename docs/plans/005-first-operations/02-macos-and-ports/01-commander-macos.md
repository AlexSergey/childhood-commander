# 005/02/01 — `commander-macos` and its `ffi`

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** macos, docs

The crate `commander-macos` is created with what `rustix` does not give: `fpathconf` (a volume's name length, case
sensitivity and file size bits), the ACL copy (`fcopyfile` with `COPYFILE_ACL`), the creation date (`fsetattrlist`),
the flags (`fchflags`) and the ACL's text (`acl_get_fd_np`, `acl_to_text`). Every `unsafe` block lives in its private
module `ffi`, one operation per block, each with its `// SAFETY:`; the crate's API is the safe functions of
`volume.rs` and `metadata.rs`. `libc` becomes a direct dependency (already in `Cargo.lock` through Tauri). Nothing
calls the crate yet: steps 03 and 04 do.

The design: [`../00-design.md`](../00-design.md), "Implementation" ("`commander-macos`", the macos tests); agent's call
8; [this plan's](./readme.md) calls 1 and 3.

## Consumes

Plan 001: the workspace lints (`unsafe_code = "deny"`, `multiple_unsafe_ops_per_block`, `undocumented_unsafe_blocks`),
the crate guard's `UNSAFE_CRATE` exception and its `TABLE` row `commander-macos → [commander-core]`. Plan 002:
`Timestamp`. `commander-testing`'s `FixtureTree` (dev).

## Files

- `Cargo.toml` — `libc = "=0.2.191"` in `[workspace.dependencies]` (members already take `crates/*`).
- `crates/macos/Cargo.toml` (new) — `commander-macos`, the workspace's `edition`, `rust-version`, `license`,
  `publish`, `[lints] workspace = true`; dependencies `commander-core`, `libc`; dev-dependency `commander-testing`.
- `crates/macos/src/lib.rs` (new) — `#![deny(unsafe_code)]`, `#![warn(missing_docs)]`, `#[expect(unsafe_code, reason =
  "the only module that calls the system's C functions")] mod ffi;`, `mod metadata; mod volume;`, the exports.
- `crates/macos/src/ffi.rs` (new) — the system calls, private to the crate.
- `crates/macos/src/volume.rs` (new) — `PathLimits`, `path_limits`.
- `crates/macos/src/metadata.rs` (new) — `copy_acl`, `set_created`, `set_flags`, `acl_text`, `acl_text_of`,
  `UF_IMMUTABLE`, `is_locked`, `effective_uid`.
- `docs/dependencies.md` — the `libc` row; the package count unchanged (already in the tree).
- `docs/architecture/README.md` — the `commander-macos` row: built (what it holds now).
- `docs/quality.md` — the `unsafe` paragraph: `commander-macos` exists, its `ffi` module is the one place.
- `docs/known-issues/system-free-space-purgeable.md` — "Options left": `commander-macos` now exists.

## Produces

```rust
// ffi.rs — pub(crate); each function is safe to call and holds one `unsafe` operation per block
pub(crate) enum PathConf { NameMax, CaseSensitive, FileSizeBits }    // _PC_NAME_MAX, _PC_CASE_SENSITIVE, _PC_FILESIZEBITS
pub(crate) fn fpathconf(fd: BorrowedFd<'_>, name: PathConf) -> io::Result<Option<i64>>;  // -1 with errno 0 → None
pub(crate) fn fcopyfile_acl(from: BorrowedFd<'_>, to: BorrowedFd<'_>) -> io::Result<()>;  // COPYFILE_ACL, null state
pub(crate) fn fsetattrlist_crtime(fd: BorrowedFd<'_>, secs: i64, nanos: i64) -> io::Result<()>;  // ATTR_CMN_CRTIME
pub(crate) fn fchflags(fd: BorrowedFd<'_>, flags: u32) -> io::Result<()>;
pub(crate) fn acl_text(fd: BorrowedFd<'_>) -> io::Result<Option<String>>;  // acl_get_fd_np(ACL_TYPE_EXTENDED),
                                                                           // acl_to_text, acl_free twice; declared in
                                                                           // an `unsafe extern "C"` block (libc lacks them)
// volume.rs — the crate's API
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathLimits { pub name_max: Option<u32>, pub case_sensitive: Option<bool>, pub file_size_bits: Option<u32> }
/// Opens the folder `path` (`O_RDONLY | O_DIRECTORY | O_NOFOLLOW`) and reads its three `pathconf` values.
pub fn path_limits(path: &Path) -> io::Result<PathLimits>;
// metadata.rs — the crate's API
pub fn copy_acl(from: BorrowedFd<'_>, to: BorrowedFd<'_>) -> io::Result<()>;
pub fn set_created(fd: BorrowedFd<'_>, at: Timestamp) -> io::Result<()>;
pub fn set_flags(fd: BorrowedFd<'_>, flags: u32) -> io::Result<()>;
pub fn acl_text(fd: BorrowedFd<'_>) -> io::Result<Option<String>>;   // `None`: no extended ACL (ENOENT from acl_get_fd_np)
/// Opens `path` without following a link (`O_RDONLY | O_SYMLINK | O_NONBLOCK`, so a link's own ACL is read and a FIFO
/// never blocks) and reads its ACL's text.
pub fn acl_text_of(path: &Path) -> io::Result<Option<String>>;
/// The locked flag (`uchg`), `libc::UF_IMMUTABLE`.
pub const UF_IMMUTABLE: u32;
/// `UF_IMMUTABLE` or `SF_IMMUTABLE` set: the one test of "locked" (the deletion point, the conflicts, the sandbox).
pub fn is_locked(flags: u32) -> bool;
/// The process's effective user id (`geteuid`, which cannot fail): whose items the user may change or own.
pub fn effective_uid() -> u32;
// ffi.rs adds: pub(crate) fn geteuid() -> u32;
```

- `fpathconf`: `errno` cleared before the call (`libc::__error()` written in its own block); `-1` with `errno` still 0
  is `Ok(None)` (no limit), with `EINVAL` is `Ok(None)` (not supported), any other errno an error. A value that does
  not fit `u32` is `None` in `PathLimits`. `case_sensitive` is `value != 0`.
- Each `unsafe` block carries `// SAFETY:` naming its invariant: the descriptor is borrowed for the call, the pointer
  comes from the system and is freed once, the buffer outlives the call.
- No function of the crate deletes, renames or follows a link.

## Tests

On fixture trees (`FixtureTree`); no test opens the real home or the Trash.

- negative: `a_missing_file_has_no_metadata` (`path_limits` and `acl_text_of` of a missing path are `NotFound`),
  `a_file_without_an_acl_has_none` (`acl_text_of` → `Ok(None)`), `path_limits_of_a_file_is_refused` (a file is not a
  folder: `NotADirectory`), `the_hidden_flag_is_not_locked` (`is_locked(UF_HIDDEN)` is false).
- positive: `pathconf_reads_the_name_max_of_a_temporary_folder` (APFS: `name_max` `Some(255)`, `case_sensitive`
  `Some(_)` (the default volume is insensitive, a developer's may not be), `file_size_bits` `Some(56)`, what APFS
  answers, as `getconf FILESIZEBITS` shows),
  `copy_acl_keeps_an_access_rule` (an ACL added by `/bin/chmod +a "everyone deny delete"` on a fixture file is the
  copy's after `copy_acl`), `set_created_reads_back` (set to `Timestamp::from_secs(86_400)`;
  `std::os::macos::fs::MetadataExt::st_birthtime` is 86 400), `set_flags_sets_the_hidden_flag` (`UF_HIDDEN` read back
  from `st_flags`), `either_immutable_flag_is_locked` (`UF_IMMUTABLE`, `SF_IMMUTABLE`),
  `the_effective_uid_owns_a_new_file` (a fixture file's `st_uid` equals `effective_uid()`).

## Checks

- `cargo nextest run -p commander-macos`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps` (the root has no `#![forbid(unsafe_code)]`, the one exception; its only edge is the core)
- `npm run check:machete`, `npm run check:deny`

## Docs

`docs/dependencies.md` (`libc`, MIT OR Apache-2.0, used by macos), `docs/architecture/README.md` (the crate's row),
`docs/quality.md` (the `unsafe` paragraph), `docs/known-issues/system-free-space-purgeable.md` (its option), as listed
under Files. The design's "`commander-macos`" already lists `copy_acl`, `acl_text_of`, `path_limits`, `is_locked` and
`file_url` as step 02's ([this plan's](./readme.md) calls 1, 3 and 16).

## Commit

`feat(macos): the crate with its ffi: pathconf, the ACL, the creation date and the flags`
