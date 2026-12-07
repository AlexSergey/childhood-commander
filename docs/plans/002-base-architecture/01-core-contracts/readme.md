# 002/01 — Core contracts

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, app

Every type, trait and port the rest of plan 002 and the later plans build on, in `commander-core`: ids, `Text`, zones,
the `FolderSource` port, the panels' view, the keymap, operations as data, settings, the module contract, events,
commands, errors and the dictionary — with no IO, fully tested, and rendered to TypeScript. The design:
[`../00-design.md`](../00-design.md), "Zones", "The panels' model lives in the core", "A module", "Ports", "Events and
commands", "Errors", "Settings and the app's own data", "Localization".

Runs first; its steps in order, each builds on the previous ones. After it the core's contracts are fixed for the
other plans: a contract missing in a later step is added to `crates/core` in that step, named in its "Files" and in
the plan's conclusions.

## Steps

| #   | Step                                                                 | Status      | Consumes |
| --- | -------------------------------------------------------------------- | ----------- | -------- |
| 01  | [Ids, sizes, texts and locales](./01-ids-texts-locales.md)           | ✔️ done | —        |
| 02  | [Zones and the `FolderSource` port](./02-zones-and-folder-source.md) | ✔️ done | 01       |
| 03  | [The panels' view and the keymap](./03-panel-view-and-keymap.md)     | ✔️ done | 01, 02   |
| 04  | [Operations as data and their port](./04-operations.md)              | ✔️ done | 01, 02   |
| 05  | [Settings types and the settings port](./05-settings-types.md)       | ✔️ done | 01       |
| 06  | [The module contract](./06-module-contract.md)                       | ✔️ done | 01–05    |
| 07  | [Events, commands and errors](./07-events-commands-errors.md)        | ✔️ done | 01–06    |
| 08  | [The dictionary type](./08-dictionary-type.md)                       | ✔️ done | 01       |
| 09  | [The generated TypeScript bindings](./09-generated-bindings.md)      | ✔️ done | 01–08    |

## Agent's calls (to check)

1. **`PanelId` is an enum** `{ Left, Right }`, not `PanelId(u8)`: the design's comment names the two values, and an
   enum makes a third panel unrepresentable.
2. **The cursor moves by a `CursorMove`** (`To { entry }`, `Next`, `Previous`, `First`, `Last`), not only by an
   `EntryId`: a key moves the cursor relative to where it is, and the UI never computes a neighbour from a listing it
   may only see in part (paging, plan 003).
3. **The default keymap is data in the core** (`default_keymap()`, `KeyBinding`, `KeyCommand`): the acceptance starts
   from a key press, and the design keeps key bindings out of the UI's logic. It holds the few browsing keys and the
   modules' declared default keys; the keymap's settings and the hotkeys module stay later (idea
   [Hotkeys](../../021-commands/00-design.md)).
4. **A zone is identified by the port with a stable `ZoneKey`** (its mount point or device id), and the engine gives it
   the session-scoped `ZoneId` the design names; the port's `watch` takes a callback that only says "the list
   changed", and the engine reads the list again.
5. **Operations carry `Location`s** (zone and path) the engine checks against the entries it listed; resolving a zone
   to the paths an operation needs is refined by plan 005 with the first real operation.
6. **The UI gets a `Refusal { code, text }`**, the serialized form of `CommandError`, so it shows the core's text and
   never rebuilds one from an error's fields.
7. **IPC fields are camelCase and enum tags kebab-case** (`#[serde(rename_all = "camelCase")]` on structs,
   `rename_all = "kebab-case"` on enums), so the generated TypeScript reads naturally and tags can be text-key segments.
8. **Three events beyond the design's list**: `ActivePanelChanged`, `ViewClosed` and `ActionFailed`, so the active
   panel, a closed module view and a failed module action reach the UI through the one channel like everything else.
9. **A module declares the text keys it emits** (`ModuleDescriptor::texts`) besides the ones derived from its actions
   and settings, so the engine and the harness can check its dictionary is complete and has no unused key.
10. **Every IPC type is listed in `app/tauri/tests/bindings.rs`** from this plan on: the step that adds or changes an
    IPC type regenerates the bindings in the same commit.

## Conclusions

Built 2026-12-04: every contract of plan 002 in `commander-core`, with no IO, and their TypeScript bindings generated
into the UI's one file.

**Built**

- Ids, sizes, `Text` and locales; zones and the `FolderSource` port with the cancel token and the clock; the panels'
  view and the default keymap as data; operations as data and their port; the settings types and port; the module
  contract with its closed set of views; events, commands and `Refusal`; the dictionary type; the bindings test, which
  refuses an IPC type that names an unlisted one.
- Two cleanups beyond the steps. **3a**: the ts-rs serde warnings were noise (every hand-typed shape was already right);
  each shape got a test and the warnings were silenced with ts-rs's `no-serde-warnings` feature. **9a**: the reviews'
  minors of the plan, done before the engine built on it: every public item documented (`#![warn(missing_docs)]`),
  `SourceError::text` returns a `TextKey`, no invented fallback keys (`TextKey::derived`), `default_keymap` through
  `KeyChord::new`, `DictionaryError::PluralConflict`, `SettingError::DuplicateOption`, per-variant tests.

**Contracts added to the core after this plan**

- `TextKey::core` (crate-private, step 01/04), later replaced by the typed catalog `CoreKey` and `core_text` (04/01).
- `ModuleError::Source(SourceError)` (06/02): a module passes a port failure through and the engine words it.
- `module_texts.rs` (04/02, 06/01): `ModuleDescriptor::check_texts`, `is_own_text`, `foreign_texts`, `is_inside`; and
  `listed.rs` (final review): `check_listed`. One rule each, called by the engine and the harness.
- `Registry`-facing helpers `Locales::translations`, `Clone` on `DictionaryError`, the settings schema
  (`SettingsSchema`, `core_settings`, `THEMES`, 03/03).

**Decided**

- The agent's calls above were built as written. A locale with a region (`pt-BR`) is not yet a valid setting option; the
  format is settled with the first such locale.
