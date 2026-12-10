# 021/05/01 — The buttons' data

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, app, ui, e2e

The button bar as the core's data, whole in this commit (an IPC change): the snapshot's `buttons: ButtonBarView` and
the event `ButtonsChanged`, each button with its command's title and whether it can run now; the three button edits of
`edit_user_commands` (`SaveButton`, `RemoveButton`, `MoveButton`) written to `commands.buttons` through the settings
path; `UserCommandsView` gains `buttons` and `runnable`; the View menu's "Show the button bar" checked from
`commands.button-bar`; the UI keeps `buttons` from the snapshot, applies `buttons-changed` and turns
`toggle-button-bar` into `updateSetting`. Nothing is drawn yet (step 02). The design:
[`../00-design.md`](../00-design.md), "The button bar", "Implementation" ("The core: user commands, buttons and
programs": `Button`, `ButtonId`, `ButtonSymbol`, `UserCommands`; "The core: settings, …": `Snapshot.buttons`,
`ButtonBarView`, `ButtonView`, `UserCommandsView`, `UserCommandsEdit`, `Event::ButtonsChanged`; "The engine":
availability; "The UI": `use-keymap.ts`'s `toggle-button-bar`); agent's call 14.

## Consumes

- 01/01: `Shape::Buttons`, `Structured`, `ModuleSettings::structured`, `SettingKind::Structured` (always hidden).
- 01/03: the merged keymap in `State.keys`, the path that sends `KeymapChanged` (`crates/engine/src/keys.rs`).
- 01/05: `settings::write(inner, key, value)`, the engine's write of a structured value through the settings path
  (save, `SettingChanged`, `settings-read-only` on a read-only file), as `edit_keymap` uses it.
- 02/01: `Described`, `Availability` (`allows`), `MenuBar`, `menu_bar(…, checked)`; `Registry::described()`.
- 02/02: `crates/engine/src/menus.rs`: the active panel's `Availability`, the last one sent, the place that queues
  `MenuChanged` when it differs; `menu_bar`'s `checked` callback.
- 04/01: `Button { id, label, symbol, runs }`, `ButtonId(u32)`, `ButtonSymbol`, `UserCommand` (`applies()`),
  `UserCommandId`, `UserCommands { list_setting, buttons_setting, trusted_setting, button_bar_setting }`,
  `ModuleDescriptor::user_commands()`.
- 04/04: the module `commands` registered in every build with `commands.button-bar` (a shown toggle, default off) and
  `commands.buttons` (hidden, `Shape::Buttons`, default `[]`); `decode_buttons`, `encode_buttons`;
  `UserCommandsView { commands, placeholders }` and `UserCommandsEdit` with `SaveCommand`, `RemoveCommand`,
  `MoveCommand` (`crates/core/src/user_command.rs`); `Engine::user_commands`, `Engine::edit_user_commands` and its
  match, the save and remove of a user command (`crates/engine/src/programs.rs`).
- 04/05: `get_user_commands`, `edit_user_commands` through the stack (`app/tauri/src/commands.rs`,
  `app/ui/src/ipc/index.ts` `getUserCommands`, `editUserCommands`).
- The stack as built: `crates/engine/src/settings.rs` (`update`, `SettingsState::apply`), `engine.rs`
  (`snapshot_of`), `crates/e2e/tests/lines/mod.rs` (`event_line`), `app/ui/src/state/reduce.ts` (`withSnapshot`),
  `app/ui/src/logic/use-keymap.ts` (`commandFor`), the snapshot fixtures of the UI's tests.

## Files

- `crates/core/src/command.rs` — `Snapshot.buttons`; `ButtonBarView`, `ButtonView`, `ButtonBarView::{of, none}`;
  tests.
- `crates/core/src/user_command.rs` — `ButtonDraft`, `ButtonDraft::check`; `UserCommandsView.buttons`, `.runnable`;
  `RunnableView` (new); `UserCommandsEdit` gains `SaveButton`, `RemoveButton`, `MoveButton`; tests and a wire test.
- `crates/core/src/event.rs` — `Event::ButtonsChanged { buttons }`; a wire test.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `core.field.runs.invalid`.
- `crates/core/src/lib.rs` — the new items exported.
- `crates/engine/src/buttons.rs` (new) — `buttons_view`, `edit_buttons`; tests.
- `crates/engine/src/lib.rs` — `mod buttons;`.
- `crates/engine/src/engine.rs` — `snapshot_of` gives `buttons`; `edit_user_commands` sends the three button
  variants to `buttons::edit_buttons`.
- `crates/engine/src/menus.rs` — when the availability differs, `ButtonsChanged` is queued after `MenuChanged`;
  `menu_bar`'s `checked` answers `ToggleButtonBar` from `commands.button-bar`.
- `crates/engine/src/keys.rs` — the keymap's change also queues `ButtonsChanged` (a button's command may be gone or
  back).
- `crates/engine/src/settings.rs` — an update of the provider's `button_bar_setting` queues `ButtonsChanged` and
  `MenuChanged` (the item's check) after `SettingChanged`.
- `crates/engine/src/programs.rs` (04/04's `edit_user_commands`) — `RemoveCommand` also drops the buttons that run
  the removed command (in the same one save as the list and its key changes, `write_computed_many`); the page gains
  `buttons` and `runnable`; a save or a remove queues `ButtonsChanged` after `KeymapChanged` (through `refresh_keys`).
- `app/tauri/tests/bindings.rs` — `listed::<ButtonBarView>`, `listed::<ButtonView>`, `listed::<ButtonDraft>`,
  `listed::<RunnableView>`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated, never edited.
- `app/ui/src/state/reduce.ts`, `reduce.test.ts` — `buttons-changed`.
- `app/ui/src/state/connect.ts` — the event handed to the reducer as the others are (if it lists them).
- `app/ui/src/logic/use-keymap.ts`, `use-keymap.test.tsx` — `toggle-button-bar`.
- `app/ui/src/ipc/mock.ts` — the snapshot's `buttons`; `getUserCommands` answers `buttons: []`, `runnable: []`.
- `app/ui/src/test/fixtures.ts`, `app/ui/e2e/fixtures/browse.ts`, `app/ui/e2e/fixtures/demo.ts`,
  `app/ui/e2e/sandbox-cases.ts` — every `Snapshot` fixture gains `buttons: { buttons: [], setting:
  'commands.button-bar', shown: false }`.
- `crates/e2e/tests/sandboxes/run.rs` — `write` drops `ButtonsChanged` as 02/02 made it drop `MenuChanged`: no
  sandbox golden changes.

## Produces

```rust
// crates/core/src/command.rs
pub struct Snapshot { /* … as after plans 01, 02, then: */
    /// The button bar: shown or not, its buttons and what they can run now.
    pub buttons: ButtonBarView,
}

/// The button bar as the UI draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ButtonBarView {
    /// Whether the bar is shown (`commands.button-bar`).
    pub shown: bool,
    /// The toggle's key, which `toggle-button-bar` updates; empty without a user-commands provider.
    pub setting: String,
    /// The buttons in the user's order.
    pub buttons: Vec<ButtonView>,
}

/// One button.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ButtonView {
    pub id: ButtonId,
    /// The user's label, as typed; empty when the button shows its command's title.
    pub label: String,
    pub symbol: Option<ButtonSymbol>,
    /// `RunAction`, `RunUserCommand` or `UserMenu`.
    pub runs: KeyCommand,
    /// The command's title, for the tooltip and a button without a label: the action's name,
    /// `core.command.user.name { name }` for a user command, `core.command.user-menu.name` for the user menu,
    /// `core.error.unknown-command` when the action or the user command is gone.
    pub title: Text,
    /// Whether it can run now: the action's or the user command's `applies` met by the active panel; the user menu
    /// always; a gone command never.
    pub enabled: bool,
}

impl ButtonBarView {
    /// Pure: the bar from the stored buttons, the toggle, the described commands, the user commands and the active
    /// panel's availability. A button whose `runs` is any other command (a hand-edited file) is left out.
    pub fn of(
        shown: bool,
        setting: &str,
        buttons: &[Button],
        commands: &[Described],
        user: &[UserCommand],
        at: Availability,
    ) -> ButtonBarView;
    /// No provider: hidden, no key, no button.
    pub fn none() -> ButtonBarView;
}

/// The commands' page (`get_user_commands`), with the buttons' part (`crates/core/src/user_command.rs`).
pub struct UserCommandsView {
    pub commands: Vec<UserCommand>,
    /// The stored buttons, in order.
    pub buttons: Vec<Button>,
    pub placeholders: Vec<PlaceholderView>,
    /// What a button may run: every action (the registry's order), every user command (the user's order), then the
    /// user menu; each with its title as in `ButtonView::title`.
    pub runnable: Vec<RunnableView>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RunnableView { pub command: KeyCommand, pub title: Text }

#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum UserCommandsEdit {
    SaveCommand { command: UserCommandDraft }, RemoveCommand { id: UserCommandId },
    MoveCommand { id: UserCommandId, to: u32 },
    /// `button.id: None` adds it last with the next id (the largest stored + 1, from 1); `Some` replaces it in place.
    SaveButton { button: ButtonDraft },
    RemoveButton { id: ButtonId },
    /// `to` past the end puts it last.
    MoveButton { id: ButtonId, to: u32 },
}
// {"kind":"save-button","button":{"id":null,"label":"","symbol":"folder",
//   "runs":{"kind":"run-action","action":"file-operations.make-folder"}}}

// crates/core/src/user_command.rs
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ButtonDraft {
    pub id: Option<ButtonId>,
    pub label: String,
    pub symbol: Option<ButtonSymbol>,
    pub runs: KeyCommand,
}
impl ButtonDraft {
    /// Refuses `runs` that is not `RunAction`, `RunUserCommand` or `UserMenu`, or names an action or a user command
    /// `known` does not know: `CommandError::InvalidFields` with one problem under the field `runs`
    /// (`core.field.runs.invalid`).
    pub fn check(&self, known: &dyn Fn(&KeyCommand) -> bool) -> Result<(), CommandError>;
    /// The button to store, with its id.
    pub fn into_button(self, id: ButtonId) -> Button;
}

// crates/core/src/event.rs
pub enum Event { /* … */
    /// The button bar changed: shown, its buttons or what they can run.
    #[serde(rename_all = "camelCase")]
    ButtonsChanged { buttons: ButtonBarView },   // {"type":"buttons-changed","buttons":{…}}
}

// crates/engine/src/buttons.rs (new)
/// The bar of the state now: the provider's settings, the described commands, the user commands and the active
/// panel's availability; `ButtonBarView::none()` without a provider.
pub(crate) fn buttons_view(inner: &Inner, state: &State) -> ButtonBarView;
/// `SaveButton`, `RemoveButton`, `MoveButton`: checked, written to the buttons setting through the settings path,
/// then `ButtonsChanged`. Refusals: `no-provider` without a user-commands provider; `invalid-fields` from
/// `ButtonDraft::check`; `unknown-command` for an id not stored (save with `Some`, remove, move);
/// `settings-read-only` on a read-only file, nothing changed.
pub(crate) fn edit_buttons(inner: &Arc<Inner>, edit: UserCommandsEdit) -> Result<(), CommandError>;
```

When `ButtonsChanged` is queued, always after the event that caused it and only when the view differs from the one
last sent (kept beside the last availability in `menus.rs`'s state): the active panel's availability changed (after
`MenuChanged`); `commands.button-bar` updated (after `SettingChanged`, with `MenuChanged` for the View item's check);
the keymap or the user commands changed (after `KeymapChanged`); a button edit.

Dictionary key (core): `core.field.runs.invalid` — "A button runs an action, a command of yours or the user menu."

```ts
// app/ui/src/state/reduce.ts
case 'buttons-changed':
  return withSnapshot(state, (snapshot) => ({ ...snapshot, buttons: action.buttons }));
// app/ui/src/logic/use-keymap.ts, commandFor: no cursor needed
case 'toggle-button-bar': {
  const { setting, shown } = snapshot.buttons;
  return setting === '' ? null : (): Promise<void> => updateSetting({ key: setting, value: !shown });
}
```

## Tests

- `crates/core/src/command.rs`, `mod negative`: `a_button_of_a_gone_action_is_greyed_with_the_gone_title`,
  `a_button_of_a_gone_user_command_is_greyed`, `an_entry_action_button_is_greyed_without_a_cursor`,
  `a_button_running_open_settings_is_left_out`; `mod positive`: `the_user_menu_button_is_always_enabled`,
  `a_user_command_button_follows_its_applies`, `a_selection_action_button_is_enabled_with_a_cursor`,
  `the_buttons_keep_the_users_order`, `the_bar_is_camel_case_on_the_wire`
  (`{"shown":false,"setting":"commands.button-bar","buttons":[…]}`), `no_provider_gives_a_hidden_empty_bar`.
- `crates/core/src/user_command.rs`, negative: `a_draft_running_open_settings_is_refused_under_runs`,
  `a_draft_running_an_unknown_action_is_refused_under_runs`, `a_draft_running_a_gone_user_command_is_refused`;
  positive: `a_draft_running_an_action_a_user_command_or_the_user_menu_passes`, `save_button_is_tagged_on_the_wire`.
- `crates/core/src/event.rs`, positive: `buttons_changed_is_tagged_on_the_wire`.
- `crates/engine/src/buttons.rs`, negative: `a_button_without_a_user_commands_provider_is_refused`,
  `saving_a_button_on_a_read_only_file_is_refused_and_nothing_changes`,
  `saving_a_button_of_an_unknown_action_is_refused_and_nothing_is_saved`, `removing_an_unknown_button_is_refused`,
  `moving_an_unknown_button_is_refused`, `a_cursor_move_that_changes_nothing_sends_no_buttons_changed`; positive:
  `a_saved_button_gets_the_next_id_and_is_sent_in_buttons_changed`, `saving_a_button_with_its_id_replaces_it_in_place`,
  `moving_a_button_past_the_end_puts_it_last`, `removing_a_button_sends_the_bar_without_it`,
  `turning_the_bar_on_sends_buttons_changed_and_checks_the_view_item`,
  `the_parent_row_greys_an_entry_buttons_and_a_file_enables_it`, `removing_a_user_command_drops_its_buttons`,
  `a_stored_button_of_a_gone_command_is_greyed` (a hand-edited file),
  `the_snapshot_carries_the_bar`, `the_commands_page_lists_the_buttons_and_what_they_may_run`.
- `app/ui/src/state/reduce.test.ts`, negative `buttons-changed before the snapshot is ignored`; positive
  `buttons-changed replaces the bar`.
- `app/ui/src/logic/use-keymap.test.tsx`, negative `sends nothing for toggle-button-bar while paused`, `sends nothing
  for toggle-button-bar without a provider (no setting key)`; positive `toggle-button-bar sends update_setting with
  the bar's key and the opposite value` (a test keymap binding a chord to `toggle-button-bar`).

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (no golden changes: the runner drops `ButtonsChanged`; the `.json` goldens hold the
  actions and the keymap, not the snapshot's `buttons`)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/state src/logic src/ipc` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (no screenshot changes: nothing is drawn)

## Docs

`docs/architecture/README.md`: "Events and commands" — the event `buttons-changed`, the snapshot's `buttons`;
`edit_user_commands`' three button edits.

## Commit

`feat(core): the button bar's data and its edits`

## Pre-flight

- The button edits, `ButtonDraft`, `RunnableView` and the page's `buttons` and `runnable` are born here (the
  controller's ruling); `UserCommandsView` and `UserCommandsEdit` live in `user_command.rs` (04/04), not in
  `command.rs`.
- The sandbox runner drops `ButtonsChanged` as it drops `MenuChanged` (02/02): writing it would put the availability's
  bar into every golden. The writer's planned golden rewrite is not done; no `.txt` or `.json` golden changes here.
- A removed user command takes its buttons with it (ids are the largest plus one, so a new command may get the id
  back and must not inherit a button); a stored button of a gone command (a hand-edited file) is still drawn greyed
  with `core.error.unknown-command` as its title.
- The engine's writes are 01/05's `settings::write`.
