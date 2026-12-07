# 004/02/03 — The Trash port

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** operations, docs

The `Trash` port the delete of plan 005 calls, with the two Trashes of a development build: the sandbox's, which
renames an admitted item into `home/.Trash` under a free name, and the one that refuses every call outside a sandbox.
Nothing calls it yet. The design: [`../00-design.md`](../00-design.md), "Sandbox mode of the app" (the Trash row),
"Implementation" ("The Trash", the `trash.rs` tests); agent's call 19 of the design; review focus 2 (a link as the
item, acted on as itself) of [the global plan](../readme.md).

## Consumes

02/01: `SandboxRoot` (`path`, `home`, `trash`), `Reach::Sandbox`, `Admitted`, `Role`, `test_sandbox`. Plan 002:
`extension_of`, `EntryKind`.

## Files

- `crates/operations/src/trash.rs` (new) — `Trash`, `SandboxTrash`, `RefusingTrash`, `TrashError`.
- `crates/operations/src/lib.rs` — `pub use trash::{RefusingTrash, SandboxTrash, Trash, TrashError};`.

## Produces

```rust
// trash.rs — as the design spells them
pub trait Trash: Send + Sync {
    /// Where the item went.
    fn trash(&self, item: &Admitted) -> Result<PathBuf, TrashError>;
}
#[derive(Clone, Debug)] pub struct SandboxTrash { root: SandboxRoot }
impl SandboxTrash { pub fn new(root: SandboxRoot) -> SandboxTrash; }
#[derive(Clone, Copy, Debug, Default)] pub struct RefusingTrash;
#[derive(Debug, thiserror::Error)]
pub enum TrashError { Refused, OutsideSandbox { path }, InTrash { path }, BadTrash { path },
                      Move { path, source: std::io::Error } }   // the design's messages
```

`SandboxTrash::trash`, in order:

1. The item strictly inside `<root>/home` (`Path::starts_with(root.home())`, not `home` itself), as every path a
   sandbox's reach admits is — else `OutsideSandbox` (an `Admitted` of another reach).
2. The item `home/.Trash` or below it — `InTrash`.
3. The Trash `<root>/home/.Trash` read with `symlink_metadata`: missing → `fs::create_dir` (an error is
   `Move { path: <trash> }`); a link or not a folder → `BadTrash`.
4. The name: the item's file name; its kind from `symlink_metadata(item)` (a link is a link, never followed). The first
   free one of `<name>`, `<stem> 2.<ext>`, `<stem> 3.<ext>`, … where `<ext>` is `extension_of(name, EntryKind::File)`
   for a file and none for a folder or a link (`photos 2`, `.zshrc 2`, `a 2.txt`); free means `symlink_metadata` is
   `NotFound`.
5. `fs::rename(item, <trash>/<free name>)` — a move inside the sandbox, never onto an existing name (one process
   writes a sandbox; the check and the rename are not atomic, held by review); an error is `Move { path: item }`.
   Returns the new path.

`RefusingTrash::trash` is always `Err(TrashError::Refused)`.

## Tests

On `test_sandbox()`; every item is admitted by `Reach::Sandbox(root.clone()).admit(path, Role::Existing)`.

- negative `the_refusing_trash_refuses` (`Refused`, the item still there), `an_item_outside_the_sandbox_is_refused`
  (an item admitted by a second sandbox's reach: `OutsideSandbox`, nothing moved),
  `an_item_in_the_trash_is_refused` (`home/.Trash/old.txt`: `InTrash`), `a_trash_that_is_a_link_is_refused`
  (`home/.Trash` moved aside with `fs::rename` and replaced by a link to `home/docs`: `BadTrash`, `home/docs`
  unchanged), `a_taken_name_is_never_replaced` (`home/.Trash/a.txt` holding `older`, then `home/a.txt` trashed: it
  goes to `home/.Trash/a 2.txt`, the older one still holds `older`).
- positive `moves_an_item_into_the_trash` (`home/a.txt` → `home/.Trash/a.txt`, returned, gone from `home/`),
  `makes_the_trash_when_missing` (a sandbox whose `home/.Trash` was moved aside), `numbers_a_taken_name`
  (`a.txt`, `a 2.txt` taken → `a 3.txt`; a folder `docs` taken → `docs 2`), `moves_a_link_as_a_link` (`home/out` →
  `/etc`: `home/.Trash/out` is a link to `/etc`, `/etc` untouched).

## Checks

- `cargo nextest run -p commander-operations`
- `cargo check -p commander-operations --release` (ruling R4: in every step of this plan)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

`docs/architecture/README.md` — the `commander-operations` row (owned by 02/01) adds "the `Trash` port with
`SandboxTrash` and `RefusingTrash` (the real Trash comes with plan 005)".

## Commit

`feat(operations): the Trash port, the sandbox's Trash and the refusing one`
