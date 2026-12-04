# 002/01/06 — The module contract

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core

What a feature implements and the engine drives: the `Module` trait, its descriptor, the target it acts on, the
outcomes it may produce and the closed set of views every theme draws. The design:
[`../00-design.md`](../00-design.md), "A module"; agent's call 2 of the design (a module's UI is a typed view).

## Consumes

Step 01: `ModuleId`, `ActionId`, `EntryId`, `PanelId`, `ByteSize`, `Text`, `TextKey`, `Locale`; step 02: `Location`,
`Clock`, `FolderSource`, `CancelToken`; step 03: `KeyChord`; step 04: `Operation`; step 05: `SettingDescriptor`,
`ModuleSettings`; plan 001's `EntryKind`.

## Files

- `crates/core/src/module.rs` — `Module`, `ModuleDescriptor`, `ActionDescriptor`, `Applies`, `Locales`,
  `ModuleContext`, `ModuleError`, `DescriptorError`.
- `crates/core/src/target.rs` — `Target`, `EntryRef`.
- `crates/core/src/view.rs` — `ModuleView`, `ViewBody`, `ListItem`, `ProgressView`, `ConfirmView`, `Tone`, `Outcomes`,
  `Outcome`.
- `crates/core/src/lib.rs` — `mod` and `pub use`.

- **Debug**: the workspace lints `missing_debug_implementations` under `-D warnings`; a public type holding a trait
  object gets a hand-written `Debug` (`f.debug_struct(..).finish_non_exhaustive()`), never an `#[allow]`.
  Here: `ModuleContext` (and `Locales` if it holds no `Debug` field).

## Produces

```rust
pub trait Module: Send + Sync {
    fn descriptor(&self) -> &ModuleDescriptor;
    fn run(&self, action: &ActionId, target: &Target, cx: &ModuleContext<'_>, out: &mut dyn Outcomes)
        -> Result<(), ModuleError>;
}

/// Where an action applies: anywhere in a panel, on the entry under the cursor, or on the selection (the cursor's
/// entry when nothing is selected).
pub enum Applies { Anywhere, Entry, Selection }
/// Its texts by convention: `<module>.action.<name>.name` and `.description`.
pub struct ActionDescriptor { pub id: ActionId, pub applies: Applies, pub default_key: Option<KeyChord> }
impl ActionDescriptor { pub fn name_key(&self) -> TextKey; pub fn description_key(&self) -> TextKey; }

/// A module's dictionaries, embedded with `include_str!`: English always, translations by locale.
pub struct Locales { english: &'static str, translations: Vec<(Locale, &'static str)> }
impl Locales {
    pub fn new(english: &'static str) -> Self;
    pub fn with(self, locale: Locale, json: &'static str) -> Self;
    pub fn english(&self) -> &'static str;
    pub fn get(&self, locale: &Locale) -> Option<&'static str>;     // English for `en`
}

pub struct ModuleDescriptor { id: ModuleId, actions: Vec<ActionDescriptor>, settings: Vec<SettingDescriptor>,
                              texts: Vec<TextKey>, locales: Locales }
impl ModuleDescriptor {
    /// `texts`: the keys the module emits besides its actions' and settings' derived ones. Refuses an action, a
    /// setting or a text outside the module's namespace, and a duplicate of any.
    pub fn new(id: ModuleId, actions: Vec<ActionDescriptor>, settings: Vec<SettingDescriptor>, texts: &[&str],
               locales: Locales) -> Result<Self, DescriptorError>;
    pub fn id(&self) -> &ModuleId;
    pub fn actions(&self) -> &[ActionDescriptor];
    pub fn settings(&self) -> &[SettingDescriptor];
    pub fn texts(&self) -> &[TextKey];
    pub fn locales(&self) -> &Locales;
    /// Every key the module's English dictionary must hold: its actions', its settings', its texts.
    pub fn required_keys(&self) -> Vec<TextKey>;
}
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DescriptorError { OutsideNamespace { id: String }, Duplicate { id: String }, BadText { key: String } }

/// What the module acts on, resolved by the engine from the panel's state (never from the UI).
pub struct Target { pub panel: PanelId, pub folder: Location, pub cursor: Option<EntryRef>,
                    pub selected: Vec<EntryRef> }
impl Target { pub fn applies(&self, applies: Applies) -> bool; }
pub struct EntryRef { pub id: EntryId, pub location: Location, pub name: String, pub kind: EntryKind,
                      pub size: Option<ByteSize> }

/// What a module gets to work with; grows without breaking modules.
#[non_exhaustive]
pub struct ModuleContext<'a> { pub clock: &'a dyn Clock, pub folders: &'a dyn FolderSource,
                               pub settings: &'a ModuleSettings, pub cancel: &'a CancelToken }
impl<'a> ModuleContext<'a> { pub fn new(clock: …, folders: …, settings: …, cancel: …) -> Self; }

#[derive(Debug, thiserror::Error)]
pub enum ModuleError { Cancelled, Failed { reason: Text } }

/// What a module may produce; never IO on the user's files.
pub trait Outcomes {
    fn show(&mut self, view: ModuleView);
    fn request(&mut self, operation: Operation);
    fn navigate(&mut self, panel: PanelId, to: Location);
}
/// The recorded form, for the engine and the module harness.
pub enum Outcome { Show(ModuleView), Request(Operation), Navigate { panel: PanelId, to: Location } }
impl Outcomes for Vec<Outcome> { /* pushes in order */ }

/// A typed view from a closed set: every theme draws every one (plan 05/04). Tagged `kind`.
pub struct ModuleView { pub title: Text, pub body: ViewBody }
pub enum ViewBody { Text { text: Text }, List { items: Vec<ListItem> }, Progress(ProgressView),
                    Confirm(ConfirmView) }
pub struct ListItem { pub text: Text }
pub struct ProgressView { pub label: Text, pub done: u64, pub total: Option<u64> }
/// Drawn by every kit; its answers are plan 006's questions, until then both buttons close the view.
pub struct ConfirmView { pub question: Text, pub items: Vec<Text>, pub confirm: Text, pub tone: Tone }
pub enum Tone { Normal, Danger }
```

## Tests

- Negative: `rejects_an_action_of_another_module`, `rejects_a_setting_of_another_module`,
  `rejects_a_text_outside_the_namespace`, `rejects_a_duplicate_action`,
  `an_entry_action_does_not_apply_without_a_cursor`, `a_selection_action_does_not_apply_to_an_empty_folder`.
- Positive: `derives_the_action_text_keys`, `required_keys_list_actions_settings_and_texts`,
  `a_selection_action_applies_to_the_cursor_entry_when_nothing_is_selected`, `locales_give_english_for_en`,
  `a_vec_records_outcomes_in_order`, `module_view_serializes_tagged`.
- A test module in `#[cfg(test)]` implements `Module` end to end with a `Vec<Outcome>` (proves `Box<dyn Module>`).

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

None.

## Commit

`feat(core): the module contract and its views`

## Notes from the implementation

- `FolderSource::list` takes a `&Path`; `ModuleContext` has a hand-written `Debug`; the view types are serialized only
  (the UI never sends one).
- The duplicate check also refuses a declared text key that collides with a key derived from an action or a setting.
- Changed later, in step 06/02: `ModuleError::Source(SourceError)` was added, so a module passes a failing port through
  and the engine words it with the core's `core.source.*` texts; before it, a module could only fail with a text of its
  own namespace and the raw source code would have reached the user.
