# 013/01/01 — Reading a file in parts

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, system, macos, testing, engine
(tests), docs

The port `ContentSource` learns to say what a file is without reading it, to read any part of it, to tell that it is
another file by now, and to read a file below a folder without ever leaving that folder. The design:
[`../00-design.md`](../00-design.md), "The core", "Reading a file"; "Test doubles and fixtures".

**After this step** nothing the user sees changes: the reads have their adapter, their fake and their tests.

## Consumes

As built: `ContentSource::read_head`, `Head`, `ContentError` (`crates/core/src/content.rs`), `LocalContent` and its
`open_error` (`crates/system/src/content.rs`), `FakeContent` with its gate and `Gate`
(`crates/testing/src/fake_content.rs`, `gate.rs`), `EntryKind`, `Timestamp`.

## Files

- `crates/core/src/content.rs`, `crates/core/src/lib.rs` (the exports).
- `crates/system/src/content.rs`; new `crates/system/src/content/below.rs` (`read_below` alone), with its tests.
- `crates/macos/src/owners.rs` (new), `crates/macos/src/ffi/owners.rs` (new), `crates/macos/src/ffi.rs`,
  `crates/macos/src/metadata.rs`, `crates/macos/src/lib.rs`.
- `crates/testing/src/fake_content.rs`, `crates/testing/src/lib.rs`.
- `crates/engine/tests/it/lists.rs` (what `FakeContent::reads` answers).
- Docs, below.

## Produces

```rust
// crates/core/src/content.rs
/// What tells that a path is still the file that was opened. `Debug` prints no path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileStamp { pub device: u64, pub inode: u64, pub size: u64, pub modified_ns: i128 }

/// What the system says of a file or a folder, without reading it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFacts {
    pub kind: EntryKind,               // never `Parent`
    pub stamp: FileStamp,
    pub created: Option<Timestamp>,
    pub modified: Option<Timestamp>,
    pub mode: u32,                     // the twelve permission bits
    pub owner: String,                 // the names, else the numbers
    pub group: String,
    pub link_to: Option<PathBuf>,      // a link's own text
    pub in_the_cloud: bool,            // `SF_DATALESS`: reading it makes macOS download it
}

/// The bytes read; `grown` when the file is longer than its stamp says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk { pub bytes: Vec<u8>, pub grown: bool }

pub trait ContentSource: Send + Sync {
    fn read_head(&self, path: &Path, limit: u64) -> Result<Head, ContentError>;   // as today
    /// Never through a link.
    fn facts(&self, path: &Path) -> Result<FileFacts, ContentError>;
    /// The path with every link resolved; `NotFound` for a link to nothing.
    fn resolve(&self, path: &Path) -> Result<PathBuf, ContentError>;
    /// At most `len` bytes from `offset`; fewer only at the end. The file is opened for this read alone and its stamp
    /// compared: `Changed` for another device or inode, a smaller size, or the same size with another time.
    fn read_at(&self, path: &Path, stamp: &FileStamp, offset: u64, len: u32) -> Result<Chunk, ContentError>;
    /// The file `inside` below the folder `root`, whole. Each part is opened from the one above it with `openat` and
    /// `O_NOFOLLOW`: `Outside` for an absolute path, `..`, an empty part or a link anywhere; `TooLarge` above `limit`.
    fn read_below(&self, root: &Path, inside: &Path, limit: u64) -> Result<Vec<u8>, ContentError>;
}

pub enum ContentError { /* as today, then: */
    /// The file is not the one that was opened.
    #[error("the file changed")] Changed,
    /// The path leaves the folder, or a link is on it.
    #[error("the file is outside the folder")] Outside,
    /// The file is larger than the limit.
    #[error("the file is too large")] TooLarge,
}

// crates/macos/src/owners.rs, over `getpwuid_r` and `getgrgid_r`
/// The user's and the group's names; the number as text where the system has no name.
pub fn owner_names(uid: u32, gid: u32) -> (String, String);
// crates/macos/src/metadata.rs, beside `is_locked`
/// Whether `flags` (`st_flags`) say the content is not on this Mac (`SF_DATALESS`, 0x4000_0000).
pub fn is_dataless(flags: u32) -> bool;

// crates/testing/src/fake_content.rs
/// One read of the fake: `offset` is 0 and `len` the limit for `read_head` and `read_below`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentRead { pub path: PathBuf, pub offset: u64, pub len: u64 }
impl FakeContent {
    /// Every read asked for, in order. `facts` and `resolve` are no reads.
    pub fn reads(&self) -> Vec<ContentRead>;
    /// Adds `bytes` at the end; the inode stays, the size and the time change.
    pub fn grow(&self, path: &Path, bytes: &[u8]);
    /// Another file under the same name: a new inode and time.
    pub fn replace(&self, path: &Path, bytes: &[u8]);
    /// The facts `facts` answers, changed by `change`; the stamp's size stays the bytes'.
    pub fn with_facts(&self, path: &Path, change: impl FnOnce(&mut FileFacts));
    /// `link` points to `target`.
    pub fn link(&self, link: &Path, target: &Path);
    pub fn folder(&self, path: &Path);
}
```

### `LocalContent`, the rules the signatures do not say

- **`facts`**: `lstat`. `mode` is `st_mode & 0o7777`; `created` is `None` where the birth time is before the epoch;
  anything but a file, a folder or a link (a pipe, a socket, a device) is `NotAFile`. `link_to` is `readlink`'s answer.
- **`resolve`**: `std::fs::canonicalize`; a loop of links is `NotFound`, as a link to nothing is.
- **`read_at`**, in this order: open with `RDONLY | NOFOLLOW | CLOEXEC | NONBLOCK`; `fstat`; the device and the inode; a
  regular file or `NotAFile`; the size (smaller: `Changed`; the same with another time: `Changed`; larger: `grown`);
  then `pread` until `len`, the end, or an error. The buffer is no larger than what is left of the file, so a `len` of 4
  GiB on a small file allocates little. An `offset` at or past the end gives no bytes and is no error. A read
  interrupted by a signal is asked again.
- **`read_below`**: `inside` is checked part by part first, before any call: only `Component::Normal` parts, at least
  one, and the text itself has no empty part (`a//b`, `a/`) and no `.`; else `Outside`. Then `root` with
  `NOFOLLOW | CLOEXEC | NONBLOCK`, and each part with `openat(NOFOLLOW | CLOEXEC | NONBLOCK)` from the one above,
  **without `DIRECTORY`**: with it macOS answers `ENOTDIR` for a link, as for a file (measured on 2026-12-22), without
  it `ELOOP`. So `LOOP` is `Outside`, `NOTDIR` (a file in the middle) and `NOENT` are `NotFound`. The last must be a
  regular file (`NotAFile`). The size from `fstat` above `limit` is `TooLarge` before a byte is read, and the read
  itself stops at `limit + 1` bytes: a file that grows meanwhile is `TooLarge` too.
- Any other error is `Failed`, as in `read_head`.

`FakeContent` follows the same rules on its bytes, its stamps counted from 1 (`put` renews the inode and the time), so a
test of the engine meets the answers of the real one. `fail`, `held` and `panicking` hold for the four new reads too.

## Tests

`crates/system/src/content.rs`, on a `FixtureTree`. `mod negative`:

- `facts_of_a_missing_path_are_not_found`, `facts_of_a_pipe_are_not_a_file_and_do_not_wait`
- `a_link_to_nothing_does_not_resolve`, `a_loop_of_links_does_not_resolve`
- `a_read_of_a_replaced_file_is_changed`, `a_read_of_a_shorter_file_is_changed`,
  `a_read_of_a_file_written_over_in_place_is_changed` (same size, the time set by `File::set_times`)
- `a_read_of_a_pipe_under_the_name_is_changed_and_does_not_wait`, `a_read_through_a_link_is_not_a_file`
- `a_read_of_a_file_without_permission_is_denied`

`mod positive`:

- `the_facts_of_a_file_a_folder_and_a_link_are_the_systems`, `the_facts_of_a_link_are_its_own`
- `a_part_is_read_from_its_offset`, `a_read_past_the_end_is_empty`, `the_last_part_is_shorter`
- `a_file_that_grew_is_read_and_says_so`
- `the_end_of_a_sparse_file_of_2_gb_is_read_with_one_read`
- `a_path_through_links_resolves_to_the_file`

`crates/system/src/content/below.rs`. `mod negative`:

- `an_absolute_path_is_outside`, `a_parent_part_is_outside`, `an_empty_or_dot_part_is_outside`,
  `an_empty_path_is_outside`
- `a_link_as_the_last_part_is_outside`, `a_link_as_a_middle_part_is_outside`, `a_link_that_stays_inside_is_outside_too`
- `a_root_that_is_a_link_is_outside`, `a_file_as_a_middle_part_is_not_found`, `a_folder_is_not_a_file`,
  `a_pipe_is_not_a_file_and_does_not_wait`
- `a_file_above_the_limit_is_too_large`

`mod positive`: `a_file_in_the_folder_is_read_whole`, `a_file_two_folders_below_is_read_whole`,
`a_file_of_exactly_the_limit_is_read`.

`crates/macos/src/owners.rs`: negative `an_unknown_number_is_given_as_a_number`; positive
`the_user_who_runs_the_tests_has_a_name`. `metadata.rs`: `only_the_dataless_flag_is_in_the_cloud`.

`crates/testing/src/fake_content.rs`: negative `a_replaced_file_is_changed`, `a_failing_path_fails_every_read`,
`a_link_below_the_root_is_outside`; positive `a_grown_file_says_so`, `every_read_is_recorded_with_its_place`.

`crates/core/src/content.rs`: `a_stamp_prints_no_path`.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-macos -p commander-testing --locked`
- `cargo nextest run -p commander-engine --test it --locked`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo fmt --all --check`
- `npm run check:crate-deps`; `npm run check:machete`

## Docs

- `docs/architecture/README.md`: the port `ContentSource` (the reads and what each refuses).
- `docs/dependencies.md`: the row `libc`, "Used by" gains the names of an owner.

## Pre-flight

- `unsafe` is in `ffi/owners.rs` alone, one operation per block with its `// SAFETY:`; the two calls are the `_r` ones,
  their buffer grown on `ERANGE` up to 64 KiB, then the number is given.
- Nothing here deletes, renames or writes; every open is `RDONLY`, never through a link, never waiting on a pipe.
- `FakeContent::reads()` changes its type: `lists.rs` of the engine's tests changes in the same commit.

## Commit

`feat(core): files are read in parts, and never outside their folder`

## Notes from the implementation

- The root of `read_below` is opened without `DIRECTORY` too: with it macOS answers `ENOTDIR` for a root that is a link
  (measured on 2026-12-22), and a link must be `Outside`. A root that is a file is `NotFound`, from its first part.
- A slash or `/.` at the end of a path makes macOS follow a link even with `NOFOLLOW` (measured on 2026-12-22): the new
  reads take it off first.
- `FileStamp::grown_in` and `parts_below` are in the core, so `LocalContent` and `FakeContent` share one rule each.
- A folder of `FakeContent` is there only when `folder` made it; a path below one that nobody made works all the same.
