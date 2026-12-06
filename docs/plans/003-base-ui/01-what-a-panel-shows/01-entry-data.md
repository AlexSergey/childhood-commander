# 003/01/01 — Entry data: extension, date, hidden

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, system, testing, engine, app,
ui

Each entry carries its last change and whether it is hidden; each row the UI receives carries its extension, its date,
its hidden flag and whether it is selected. The extension rule lives in one function of the core, so no other place
(engine, UI, kit) splits a name. The design: [`../00-design.md`](../00-design.md), "The core" (`entry.rs`, `panel.rs`),
"The system" ("The local source"); agent's call 3 of the design.

## Consumes

Plan 002: `Entry`, `EntryKind`, `EntryView`, `Timestamp`, `Panel::listed`, `LocalFolderSource`, `FakeFolderSource`,
`usePanel`, `EntryModel`, `formatDate`.

## Files

- `crates/core/src/entry.rs` — `Entry.modified`, `Entry.hidden`, `with_modified`, `with_hidden`, `extension_of`.
- `crates/core/src/panel.rs` — `EntryView` + `extension`, `modified`, `hidden`, `selected`.
- `crates/core/src/lib.rs` — exports `extension_of`.
- `crates/engine/src/panels.rs` — `Panel::listed` fills the new fields (`extension_of(&entry.name, entry.kind)`);
  `Panel::view` sets `selected` from the selection.
- `crates/system/src/local_source.rs` — `entry_of` fills `modified` (`modified_of`) and ORs in `UF_HIDDEN`
  (`hidden_by_flags`, `std::os::macos::fs::MetadataExt::st_flags`).
- `crates/testing/src/fake_source.rs` — `with_modified`, `with_hidden`; the private node record gains both fields.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated.
- `app/ui/src/i18n/format.ts` (+ `format.test.ts`, `index.ts`) — `formatDateTime`.
- `app/ui/src/logic/models.ts`, `use-panel.ts` (+ test) — `EntryModel.extension`, `modified`, `hidden`; `selected`
  read from the row.
- `app/ui/src/test/fixtures.ts`, `app/ui/e2e/fixtures/demo.ts` — the fixture `EntryView`s gain the new fields.
- `app/ui/src/themes/modern/entry-row.tsx`, `app/ui/src/test/plain-kit/index.tsx` — compile; a hidden row carries
  `data-hidden` (no new column yet: plan 03).
- `app/tauri/src/commands.rs` — test fixtures, if any build an `EntryView`.

## Produces

```rust
// commander-core, as the design spells them, plus:
pub fn extension_of(name: &str, kind: EntryKind) -> Option<&str>;   // re-exported from the crate root
// commander-system, private:
fn modified_of(at: io::Result<SystemTime>) -> Option<Timestamp>;    // None before 1970 or when unknown
fn hidden_by_flags(flags: u32) -> bool;                              // UF_HIDDEN = 0x8000, a named const
// commander-testing
impl FakeFolderSource {
    pub fn with_modified(self, path: &str, at: Timestamp) -> Self;   // path relative to the root; unknown: ignored
    pub fn with_hidden(self, paths: &[&str]) -> Self;                // ORs in the flag, as the system does
}
```

```ts
export const formatDateTime = (secs: number, locale: Locale): string; // dateStyle 'short', timeStyle 'short'
// EntryModel + readonly extension: string; readonly modified: string; readonly hidden: boolean  ('' when none)
```

- `EntryView.selected` duplicates `PanelView.selected` until step 02 turns the latter into a count.

## Tests

- Negative (core): `a_dot_name_without_another_dot_has_no_extension` (".zshrc"), `a_trailing_dot_is_no_extension`
  ("name."), `a_folder_has_no_extension` ("a.b"), `a_link_has_no_extension`, `a_name_without_a_dot_has_none`,
  `with_hidden_false_never_unhides_a_dot_name`.
- Negative (system): `a_date_before_1970_is_none` (a fixture file set with `File::set_modified(UNIX_EPOCH - 1 day)`),
  `an_unknown_date_is_none`, `flags_without_uf_hidden_are_not_hidden`.
- Negative (UI): `an entry without a date shows an empty date`, `a folder shows no extension`.
- Positive (core): `the_extension_is_the_last_part` ("archive.tar.gz" → "gz"), `a_dot_name_is_hidden`,
  `with_modified_and_with_hidden_set_the_fields`, `entry_view_serializes_the_new_fields_camel_case`.
- Positive (system): `lists_the_modification_time_in_seconds`, `a_file_marked_hidden_is_hidden` (`chflags hidden` on
  a fixture file), `hidden_by_flags_reads_uf_hidden`.
- Positive (engine): `a_listed_row_carries_extension_date_and_hidden`, `a_selected_row_says_so`.
- Positive (UI): `formats a date and time in the locale` (`86_400 + 13 * 3600 + 300`, `en`: contains `1/2/70` and
  `1:05`), `maps the extension, date and hidden flag of a row`.

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-testing -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `npx vitest run src/i18n src/logic src/themes src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npm run test:e2e:ui`

## Docs

None.

## Commit

`feat(core): entries carry their extension, date and hidden flag`

## Notes from the implementation

- `Entry::new` sets `hidden` from a leading dot, so `with_hidden(false)` never unhides a dot name (it ORs).
- The UI fixtures build rows with a small `entryView` helper; the e2e demo derives a file's extension from its name.
- The existing local-source and use-panel tests no longer compare whole entries: the date comes from the real disk.
