# 002/01/07 — Events, commands and errors

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core

The one event enum that goes up, the answers commands return, and the one error shape the UI sees. The design:
[`../00-design.md`](../00-design.md), "Events and commands", "Errors".

## Consumes

Steps 01–06: every id, `Text`, `Locale`, `ZoneView`, `PanelView`, `KeyBinding`, `KeyChord`, `Applies`, `ModuleView`,
`OperationProgress`, `OperationOutcome`, `SettingDescriptor`, `SettingValue`, `SettingProblem`, `SourceError`.

## Files

- `crates/core/src/event.rs` — `Event`.
- `crates/core/src/command.rs` — `Snapshot`, `ActionView`, `SettingsFile`, `SettingView`, `SettingsView`,
  `SettingUpdate`.
- `crates/core/src/error.rs` — `CommandError`, `Refusal`.
- `crates/core/src/lib.rs` — `mod` and `pub use`.

## Produces

```rust
/// Everything that goes up, through one channel. `#[serde(tag = "type", rename_all = "kebab-case")]`.
pub enum Event {
    PanelChanged { panel: PanelId, view: PanelView },
    ActivePanelChanged { panel: PanelId },
    ZonesChanged { zones: Vec<ZoneView> },
    ModuleShows { view: ViewId, module: ModuleId, content: ModuleView },
    ViewClosed { view: ViewId },
    ActionFailed { action: ActionId, reason: Text },
    OperationProgress { operation: OperationId, progress: OperationProgress },
    OperationFinished { operation: OperationId, outcome: OperationOutcome },
    SettingChanged { key: String, value: SettingValue },
    LocaleChanged { locale: Locale },
    ThemeChanged { theme: String },
}

/// The UI's first answer: the whole state it draws, after which events keep it current.
pub struct Snapshot {
    pub left: PanelView, pub right: PanelView, pub active: PanelId,
    pub zones: Vec<ZoneView>, pub keymap: Vec<KeyBinding>, pub actions: Vec<ActionView>,
    pub locale: Locale, pub theme: String,
}
/// An action as the action bar shows it.
pub struct ActionView { pub id: ActionId, pub applies: Applies, pub key: Option<KeyChord>, pub name: Text,
                        pub description: Text }

/// What became of the settings file at start; `is_read_only()` for `NewerVersion` and `Unreadable`.
pub enum SettingsFile { Loaded, Broken, NewerVersion, Unreadable }   // a missing file is `Loaded` (empty)
pub struct SettingView { pub key: String, pub kind: SettingKind, pub value: SettingValue, pub label: Text,
                         pub problem: Option<SettingProblem> }
pub struct SettingsView { pub file: SettingsFile, pub settings: Vec<SettingView> }
/// What the UI sends to change a setting.
pub struct SettingUpdate { pub key: String, pub value: SettingValue }

/// Every refusal a command can give. `code()` is kebab-case, `CODES` lists every code, `text()` is
/// `core.error.<code>` with the variant's fields as arguments, except the two that delegate: `Source(e)` gives
/// `e.text()` (`core.source.<code>`) and `Setting(p)` gives `p.text()` (`core.setting.problem.<code>`). So
/// `core.error.source` and `core.error.setting` are never emitted (plan 04/01 generates its key list accordingly).
/// `SourceError` and `SettingProblem` are `Clone + PartialEq` (steps 02 and 05), as this derive needs.
#[derive(Debug, thiserror::Error, Clone, PartialEq)]
pub enum CommandError {
    UnknownEntry { entry: EntryId },
    UnknownZone { zone: ZoneId },
    UnknownAction { action: String },
    UnknownView { view: ViewId },
    UnknownLocale { locale: String },
    NotApplicable { action: ActionId },
    NotAFolder,
    Source(SourceError),
    ActionRunning,
    Busy { running: OperationId },
    NotRunning { operation: OperationId },
    NotListed,
    Setting(SettingProblem),
    SettingsReadOnly,
    Internal,
}
impl CommandError {
    pub const CODES: &'static [&'static str];
    pub fn code(&self) -> &'static str;
    pub fn text(&self) -> Text;
    pub fn refusal(&self) -> Refusal;
}
/// What the UI gets when a command is refused: the code for tests and logic, the core's text to show.
pub struct Refusal { pub code: String, pub text: Text }
```

## Tests

- Negative: `every_error_has_a_code_listed_in_codes`, `no_two_errors_share_a_code`,
  `settings_file_newer_version_is_read_only`.
- Positive: `a_source_error_speaks_with_the_source_text` (`core.source.gone`),
  `a_setting_error_speaks_with_the_problem_text` (`core.setting.problem.wrong-type`),
  `a_loaded_settings_file_is_writable`, `events_serialize_with_a_kebab_type_tag` (`"type":"panel-changed"`),
  `busy_names_the_running_operation` (the text carries `operation` as a `Count`), `refusal_carries_code_and_text`,
  `snapshot_serializes_camel_case`.

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None.

## Commit

`feat(core): events, commands and the refusal shape`

## Notes from the implementation

- `Applies` gained `Serialize` and `TS` (needed by `ActionView`). The fields of the events' variants are camelCase per
  variant.
- Cleanup 9a removed the duplicated `SourceError` key mapping (`CommandError::Source` delegates to `SourceError::text`)
  and added a camelCase test of the multi-word event fields; no `Snapshot` field has two words, so that test uses the
  settings view instead.
