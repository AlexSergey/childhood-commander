# 002/01/02 — Zones and the `FolderSource` port

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core

The places the user's files live in and the port every one of them is read through, shaped from the start for slow
and disappearing sources; the cancel token and the clock port. The design: [`../00-design.md`](../00-design.md),
"Zones", "Ports".

## Consumes

Step 01: `ZoneId`, `ByteSize`, `Timestamp`, `Text`; plan 001's `Entry`, `EntryKind`.

## Files

- `crates/core/src/cancel.rs` — `CancelToken`.
- `crates/core/src/clock.rs` — the `Clock` port.
- `crates/core/src/zone.rs` — `ZoneKind`, `Space`, `ZoneView`, `ZoneKey`, `ZoneInfo`, the `Zones` port,
  `ZonesWatcher`.
- `crates/core/src/location.rs` — `Location`, `PathView`.
- `crates/core/src/source.rs` — the `FolderSource` port, `Capability`, `Capabilities`, `ListingSink`, `SourceError`.
- `crates/core/src/lib.rs` — `mod` and `pub use`.

## Produces

```rust
/// Cancels a long piece of work; cheap to clone, every clone sees the cancel. `Arc<AtomicBool>` inside.
pub struct CancelToken(..);                        // new, cancel(&self), is_cancelled(&self) -> bool; Clone, Default

pub trait Clock: Send + Sync { fn now(&self) -> Timestamp; }

/// What a zone is: its icon and its place in the tabs' order. More kinds come with their plans.
pub enum ZoneKind { StartupDisk, Volume, Phone, Remote }      // Ord in this order
/// The free and the total space of a zone.
pub struct Space { pub free: ByteSize, pub total: ByteSize }
/// A zone as the UI draws it; `name` is the system's name of the place (user data, not a text key).
pub struct ZoneView { pub id: ZoneId, pub kind: ZoneKind, pub name: String, pub space: Option<Space> }

/// The port's stable name of a zone (a mount point, a device id); the engine maps it to a session `ZoneId`.
pub struct ZoneKey(String);                        // new(impl Into<String>), as_str; Eq, Hash, Ord
/// A zone as the port reports it.
pub struct ZoneInfo { pub key: ZoneKey, pub kind: ZoneKind, pub name: String, pub root: PathBuf,
                      pub space: Option<Space> }
/// Called by a `Zones` adapter when its list may have changed; the engine reads `list()` again.
pub type ZonesWatcher = Box<dyn Fn() + Send + Sync>;
/// What is connected: the startup disk first, then volumes, later phones and servers.
pub trait Zones: Send + Sync {
    fn list(&self) -> Vec<ZoneInfo>;
    fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>>;
    fn watch(&self, watcher: ZonesWatcher);       // replaces an earlier watcher
}

/// A folder inside a zone, in the zone's own terms (for the local disk, an absolute path).
pub struct Location { pub zone: ZoneId, pub path: PathBuf }   // Clone, Eq, Hash
/// A folder as the UI shows it: the names from the zone's root down to it; empty at the root.
pub struct PathView { pub segments: Vec<String> }

/// What a source can do; operations and dialogs follow it (plans 005, 006).
pub enum Capability { Rename, PartialWrites, KeepsDates, Trash }
pub struct Capabilities(BTreeSet<Capability>);     // new(&[Capability]), has(Capability) -> bool, all(), none()

/// Receives a listing in pages; a slow source sends many small ones.
pub trait ListingSink { fn page(&mut self, entries: Vec<Entry>); }
impl ListingSink for Vec<Entry> { /* extends */ }

/// A place shown as a folder: the local disk, a volume, later an archive, a phone, a server.
pub trait FolderSource: Send + Sync {
    fn capabilities(&self) -> Capabilities;
    /// Lists `folder` into `sink`, checking `cancel` between pages; links are listed as links, never followed.
    fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError>;
}

/// Why a source could not list; `code()` is kebab-case, `text()` is `core.source.<code>`.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum SourceError { NotFound, NotAFolder, PermissionDenied, Gone, Cancelled, Failed }
```

## Tests

- Negative: `a_fresh_token_is_not_cancelled`, `no_capabilities_has_none`.
- Positive: `a_cancel_is_seen_by_every_clone`, `a_vec_sink_keeps_pages_in_order` (two pages, no reordering),
  `zone_kinds_order_startup_disk_first`, `capabilities_answer_what_they_hold`,
  `source_errors_have_their_text_keys` (`core.source.not-found`, …), `zone_view_serializes_camel_case`.
- A test `FolderSource` in `#[cfg(test)]` proves the trait is object safe (`Arc<dyn FolderSource>`), and a test
  `Zones` the same.

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None (the architecture docs are rewritten in plan 07).

## Commit

`feat(core): zones and the folder source port`

## Notes from the implementation

- `SourceError` and `Capability` derive `Copy`. `SourceError::text()` first returned the key as a string, because
  `TextKey::new` is fallible and `unwrap` is banned; cleanup 9a made it return a `TextKey` through the crate-private
  infallible `TextKey::core`.
- Doc comments were added to every public constructor and variant in the review round.
