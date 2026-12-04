# 002/01/09 — The generated TypeScript bindings

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, app

Every type the IPC carries, rendered by `ts-rs` into the UI's one generated file, so plans 04 and 05 type the UI
against the core's real contracts. The design: [`../00-design.md`](../00-design.md), "Events and commands" (the
TypeScript types are generated from the Rust types).

## Consumes

Steps 01–08: the IPC types; plan 001's bindings test (`app/tauri/tests/bindings.rs`).

## Files

- `app/tauri/tests/bindings.rs` — `bindings()` lists every IPC type below, in this order, after `AppInfo`; a second
  test checks that every type a listed declaration names is itself listed (`TS::dependency_types()`), so a new field
  of a new type cannot slip out of the file.
- `app/ui/src/ipc/bindings.generated.ts` — rewritten by `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test
  bindings`; the diff is read before it is committed.
- `crates/core/tests/typescript.rs` — renders the declarations of the four root types only (`Event`, `Snapshot`,
  `Refusal`, `Dictionary`): every type they reach must derive `TS` or the test does not compile. No second full list:
  the full list lives only in the app's test.

The listed types: `AppInfo`, `PanelId`, `EntryId`, `ZoneId`, `ViewId`, `OperationId`, `ModuleId`, `ActionId`,
`ByteSize`, `Timestamp`, `TextKey`, `TextArg`, `Text`, `Locale`, `ZoneKind`, `Space`, `ZoneView`, `PathView`,
`EntryKind`, `EntryView`, `SortKey`, `SortDirection`, `Sort`, `ListingState`, `PanelView`, `CursorMove`, `Modifier`,
`KeyChord`, `KeyCommand`, `KeyBinding`, `Applies`, `Tone`, `ListItem`, `ProgressView`, `ConfirmView`, `ViewBody`,
`ModuleView`, `OperationProgress`, `OperationReport`, `OperationOutcome`, `SettingKind`, `SettingValue`,
`SettingProblem`, `SettingsFile`, `SettingView`, `SettingsView`, `SettingUpdate`, `ActionView`, `Snapshot`, `Event`,
`Refusal`, `Dictionary`.

## Produces

`app/ui/src/ipc/bindings.generated.ts` with every type above, imported by plans 04 and 05 (`import type { … } from
'../ipc/bindings.generated'`).

## Tests

- Negative: `no_listed_type_names_an_unlisted_one`.
- Positive: `the_generated_bindings_are_up_to_date` (plan 001's test, with the longer list).

## Checks

- `cargo nextest run -p commander-app --test bindings`, `cargo nextest run -p commander-core`
- `npm run lint:ts` (the generated file type-checks), `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

- [`../../../architecture/README.md`](../../../architecture/README.md), "IPC": the bindings list every IPC type of the
  core and a test refuses an unlisted dependency.

## Commit

`feat(app): generate the TypeScript bindings of the core's contracts`

## Notes from the implementation

- The bindings test lists every IPC type with its dependencies and refuses a listed type that names an unlisted one; the
  visitor skips the built-in containers, which have no output path.
- The review found `crates/core/tests/typescript.rs` missing although reported; it was written in the fix round.
- Every hand-typed shape (`transparent`, `try_from`) was checked in the generated file: ids, sizes, keys and locales
  come out as `number` or `string`, and the tagged enums as discriminated unions matching serde.
