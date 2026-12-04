# 002/01/03 — The panels' view and the keymap

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core

What the UI draws for a panel, how the cursor moves, and the default keymap as data. The design:
[`../00-design.md`](../00-design.md), "The panels' model lives in the core"; plans 003 and 007 extend `Sort` and the
keymap.

## Consumes

Step 01: `PanelId`, `EntryId`, `ZoneId`, `ActionId`, `ByteSize`, `Text`; step 02: `Space`, `PathView`; plan 001's
`EntryKind`.

## Files

- `crates/core/src/panel.rs` — `EntryView`, `Sort`, `SortKey`, `SortDirection`, `ListingState`, `PanelView`,
  `CursorMove`.
- `crates/core/src/keymap.rs` — `Modifier`, `KeyChord`, `KeyChordError`, `KeyCommand`, `KeyBinding`,
  `default_keymap()`.
- `crates/core/src/lib.rs` — `mod` and `pub use`.

## Produces

```rust
/// One row of a panel; `size` is `None` for a folder.
pub struct EntryView { pub id: EntryId, pub name: String, pub kind: EntryKind, pub size: Option<ByteSize> }

/// The panel's order. Only `Name` ascending exists until plan 007 adds the others.
pub struct Sort { pub key: SortKey, pub direction: SortDirection }   // Default: Name, Ascending
pub enum SortKey { Name }
pub enum SortDirection { Ascending, Descending }

pub enum ListingState { Loading, Ready, Failed }

/// Everything a theme needs to draw a panel; the core owns all of it.
pub struct PanelView {
    pub zone: ZoneId,
    pub space: Option<Space>,
    pub folder: PathView,
    pub entries: Vec<EntryView>,
    pub cursor: Option<EntryId>,
    pub selected: Vec<EntryId>,                     // in listing order
    pub sort: Sort,
    pub listing: ListingState,
    pub status: Text,                               // "12 entries, 2 selected", "Loading…", why a listing failed
}

/// Where the cursor goes; internally tagged `kind`.
pub enum CursorMove { To { entry: EntryId }, Next, Previous, First, Last }

/// A modifier key, in the order macOS writes them.
pub enum Modifier { Control, Option, Shift, Command }
/// A key as `KeyboardEvent.key` names it (`ArrowDown`, `Enter`, `F2`, `a`) with its modifiers, sorted and unique.
pub struct KeyChord { key: String, modifiers: Vec<Modifier> }
impl KeyChord {
    pub fn new(key: &str, modifiers: &[Modifier]) -> Result<Self, KeyChordError>;   // sorts, deduplicates
    pub fn key(&self) -> &str;
    pub fn modifiers(&self) -> &[Modifier];
}
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum KeyChordError { EmptyKey, Whitespace { key: String } }   // `Space` is written as the word

/// What a key does; internally tagged `kind`. The UI turns it into the matching command on the active panel.
pub enum KeyCommand { MoveCursor { to: CursorMove }, ToggleSelect, Open, SwitchPanel, RunAction { action: ActionId } }
pub struct KeyBinding { pub chord: KeyChord, pub command: KeyCommand }

/// The browsing keys: ArrowUp/ArrowDown (previous/next), Home/End (first/last), Enter (open), Tab (switch panel),
/// Space (toggle the selection). The engine adds the modules' declared keys.
pub fn default_keymap() -> Vec<KeyBinding>;
```

`KeyChord` serializes as `{ "key": "F2", "modifiers": ["shift"] }`; the UI matches it against a `KeyboardEvent`
(`Space` against `" "`), plan 05/03.

## Tests

- Negative: `rejects_an_empty_key`, `rejects_a_key_with_whitespace`, `the_default_keymap_binds_no_chord_twice`,
  `cursor_move_to_needs_an_entry` (deserializing `{ "kind": "to" }` fails).
- Positive: `sorts_and_deduplicates_modifiers`, `the_default_sort_is_by_name_ascending`,
  `the_default_keymap_binds_the_browsing_keys`, `panel_view_serializes_camel_case`,
  `key_command_serializes_internally_tagged`.

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None.

## Commit

`feat(core): the panels' view and the default keymap`

## Notes from the implementation

- `CursorMove`, `Sort`, `SortKey` and `SortDirection` derive `Deserialize` (the UI sends them); the keymap types are
  serialized only. The default sort is by name, ascending.
- The space bar is written `Space`; a key of whitespace is refused. Cleanup 9a builds `default_keymap()` through
  `KeyChord::new` and adds a test that modifiers make distinct chords.
