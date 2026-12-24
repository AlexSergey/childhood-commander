# 013/02/01a — The view channel, part A: the engine

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** engine, docs

The engine gives the bytes of the picture shown by the full viewer, by an address that holds a token, and nothing else:
the token, the address read, `Engine::serve`. The scheme that asks it is part B. The design:
[`../00-design.md`](../00-design.md), "The view channel"; agent's calls 16 and 17; "Limits".

**The riskiest step of 013**: it opens a way from the web view to the disk. **After this step** `Engine::serve` answers
for an open picture, and nothing asks it yet; the address comes to the window with 02/02.

## Consumes

- 01/01: `ContentSource::{read_below, resolve}`, `ContentError::{Outside, TooLarge}`, `FakeContent::{link, put, reads}`.
- 01/02: `detect`, `FileKind`, `PictureKind`, `HEAD_BYTES`.
- 01/03: `Viewers`, `Session`, `Shown`, the worker, `viewer::zones_changed`.
- As built: `Readers::enter`, `engine_over_content` (`crates/engine/src/testing.rs`).

## Files

- `crates/engine/src/viewer/channel.rs` (new), `crates/engine/src/viewer/{session,worker}.rs`,
  `crates/engine/src/{viewer,engine,lib}.rs` (`Served`), `crates/engine/Cargo.toml` (`proptest` for the tests),
  `Cargo.lock`.
- Docs, below.

## Produces

```rust
// crates/engine/src/engine.rs
/// The channel: `path` is the address's path, its escapes as they came. Reads the disk: never on the main thread.
pub fn serve(&self, path: &str) -> Served;
#[derive(Clone, PartialEq, Eq)]           // `Debug` by hand: the length of the bytes, never the bytes
pub enum Served { Found { bytes: Vec<u8>, media: &'static str, page: bool }, NotFound }

// crates/engine/src/viewer/channel.rs
pub(crate) const PICTURE_LIMIT: u64 = 128 * 1024 * 1024;
/// 32 hex digits from two `RandomState` hashers of the standard library; a new one for each session.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Token(String);
/// What an address asks for: a file below the root of the session `token`.
pub(crate) struct Asked { pub(crate) token: String, pub(crate) inside: PathBuf }
/// Pure. `None` for whatever is not `/<token>/f/<part>/…` with every part a plain name.
pub(crate) fn read_path(path: &str) -> Option<Asked>;
/// What a session gives out: the folder of the shown file, resolved, and the one file in it.
pub(crate) struct Channel { token: Token, root: PathBuf, shown: PathBuf }
```

`Session` gains `channel: Option<Channel>`: made when the worker has found a file of a disk whose kind is `Picture` but
not `PictureKind::System`; its root is the parent of the file, **resolved**; the name is kept as it is. It is dropped
with the session. A phone's file has none until 02/02. `p/<n>` comes with 02/03, the other kinds of session with 06/02
and 07/02: until then `serve` never answers `page: true`; part B builds and tests the shell's half of it, as `Served` is
the contract between the two. That too many ask at once (503) is the shell's own word: the engine has none for it.
`Reload` gives the session a new token.

### `Engine::serve`, in this order

1. `read_path`. 2. Under the lock: the open session whose token is equal; its root, shown name, zone key and
   `CancelToken` are cloned. 3. The path asked for is the shown file's, byte for byte. 4. The lock is dropped;
   `readers.enter(&zone)`; the token is looked at. 5. `read_below(root, inside, PICTURE_LIMIT, &cancel)`, which looks at
   that token before each block of 1 MiB. 6. `detect` on the first `HEAD_BYTES`: a picture but not `System`. 7. Under
   the lock again: the session is still the open one. Only then `Found`. Every other way out is `NotFound`.

| Kind                                            | `media`                                                                                 |
| ----------------------------------------------- | --------------------------------------------------------------------------------------- |
| `Jpeg` · `Png` · `Gif` · `WebP` · `Bmp` · `Svg` | `image/jpeg` · `image/png` · `image/gif` · `image/webp` · `image/bmp` · `image/svg+xml` |

### Every refusal and its test

Each is `NotFound`, before the disk is read unless said; the numbers go on from part B's, which refuses 1 to 4 unread.

| #   | Refused                                                               | Where                          | Test                                              |
| --- | --------------------------------------------------------------------- | ------------------------------ | ------------------------------------------------- |
| 5   | no token, a short or a long one, other than lower-case hex            | engine, `read_path`            | `a_malformed_token_is_refused`                    |
| 6   | a token of no open session                                            | engine                         | `an_unknown_token_is_refused_and_nothing_is_read` |
| 7   | the token of a closed session                                         | engine                         | `a_closed_viewers_token_is_dead`                  |
| 8   | the token of a session another took the place of                      | engine                         | `a_replaced_viewers_token_is_dead`                |
| 9   | the token of a session whose zone went away or is ejected             | engine                         | `the_token_dies_with_its_zone`                    |
| 10  | the first part is not `f` (`p` until 02/03)                           | engine                         | `an_unknown_first_part_is_refused`                |
| 11  | nothing after `f/`                                                    | engine                         | `the_root_itself_is_refused`                      |
| 12  | `.` and `..`, written plainly or as `%2e`, `%2E%2e`                   | engine                         | `dots_are_refused_however_written`                |
| 13  | an empty part: `f//a`, `f/a/`, `//`                                   | engine                         | `an_empty_part_is_refused`                        |
| 14  | an escaped `/` in a part (`%2F`)                                      | engine                         | `an_escaped_slash_is_refused`                     |
| 15  | a NUL (`%00`)                                                         | engine                         | `a_nul_is_refused`                                |
| 16  | a broken escape: `%`, `%4`, `%zz`                                     | engine                         | `a_broken_escape_is_refused`                      |
| 17  | an escape that does not decode to UTF-8 (`%ff`)                       | engine                         | `an_escape_that_is_not_utf_8_is_refused`          |
| 18  | an escape written twice (`%252e%252e`): decoded once, so another name | engine                         | `an_escape_is_decoded_once`                       |
| 19  | another file of the folder, a style too                               | engine                         | `another_file_of_the_folder_is_refused_unread`    |
| 20  | a file below the folder                                               | engine                         | `a_file_in_a_folder_below_is_refused_unread`      |
| 21  | the shown name is a link by now                                       | engine, `read_below` `Outside` | `a_file_that_became_a_link_is_refused`            |
| 22  | the root is a link by now                                             | engine, `read_below` `Outside` | `a_root_that_became_a_link_is_refused`            |
| 23  | the file is gone, denied, a folder or a pipe by now                   | engine, `read_below`           | `a_file_that_cannot_be_read_is_refused`           |
| 24  | larger than `PICTURE_LIMIT`                                           | engine, `TooLarge`             | `a_picture_above_the_limit_is_refused`            |
| 25  | what is there now is no picture, or one macOS decodes                 | engine, after the read         | `bytes_that_are_no_picture_are_refused`           |
| 26  | the session closed while the file was read                            | engine, after the read         | `a_viewer_closed_during_the_read_gets_nothing`    |
| 27  | a session of a file that is no picture                                | engine                         | `a_viewer_of_a_text_serves_nothing`               |

`after_shutdown_everything_is_refused` stands beside them. **A refusal says nothing**: no reason is given or logged.

## Tests

`crates/engine/src/viewer/channel.rs`, in the crate, as only there the token is seen. `mod negative`: rows 5 to 27 and
`after_shutdown_everything_is_refused`. The tests that say "unread" look at `FakeContent::reads()`. `mod positive`:

- `the_shown_picture_is_served_with_its_media_type` (a table of the six kinds)
- `a_name_with_spaces_signs_and_other_letters_is_served`, `a_link_opened_serves_its_target_from_the_targets_folder`
- `two_sessions_have_two_tokens`, `a_token_is_32_hex_digits`, `a_picture_is_read_as_a_reader_of_its_zone` (an eject
  waits for it)
- a property test: `no_path_leads_outside`: any string either reads as `None` or as parts that are all plain names.
- `reload_gives_a_new_token`

`crates/system/src/content/below.rs` (01/01) holds the same refusals on a real tree.

## Checks

- `cargo nextest run -p commander-engine --locked`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo fmt --all --check`
- `npm run check:crate-deps`; `npm run check:machete`; `npm run check:deny`; `npm run check:locks`

## Docs

- `docs/architecture/README.md`: the channel: the address, the token, what is served.
- `docs/dependencies.md`: `proptest` used by the tests of `engine`.

## Pre-flight

- Nothing outside the session's root: the path must be the shown file's own, byte for byte, and `read_below` opens each
  part with `O_NOFOLLOW` from the resolved root, so a link put there later is refused too.
- A stale token is refused twice: before the read and again under the lock after it (rows 7 to 9 and 26).
- `serve` runs on a thread of the shell; it takes the lock twice for a moment, never over the read, and is a reader of
  its zone, so an eject waits for it as for any other.

## Commit

`feat(engine): the shown picture is served by its token, and nothing else`

## Notes from the implementation

- The folder of the file is resolved, not the file: were the name a link by then, the root would be the folder of its
  target. The path of a link that was opened is the resolved one already (01/03b).
- After the folder is resolved, what lies there under the name must be the file whose head was read (`facts`, the device
  and the inode of the stamp), or no channel is made: a folder swapped for a link meanwhile leads to no other picture.
  A file that grew or was written in place is the same file.
- `read_below` takes the session's end token and opens the file once, so its blocks are of one file whatever takes the
  name meanwhile. A close, another file, an eject, a zone that goes and the quit stop it within a block. A `Reload` does
  not: its old address gets nothing, but the read goes on to its end.
- `not_started` speaks only while the session has no thread: a `Reload` may have started one since.
- The channel stays while the same file is shown, so another mode keeps the token. It is dropped by `Reload`, by a look
  or a read that failed, and when the file is no such picture any more.
- After the read the token is looked for again, not the session alone, so an address from before a `Reload` gets
  nothing either.
- `FakeContent::before_reads` acts before `read_below` too, and its `resolve` finds a folder nobody made when something
  is below it, as the disk always has the folder of a file.
- `read_below` opens its root with `O_NOFOLLOW_ANY`, so a link above the root is refused too (measured on 2026-12-22:
  macOS refuses that flag together with `O_NOFOLLOW`).
