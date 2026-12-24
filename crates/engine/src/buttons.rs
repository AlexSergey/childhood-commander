//! The button bar the engine keeps true: the stored buttons with what each can run now, and their three edits.

use std::sync::Arc;

use commander_core::{
    Button, ButtonBarView, ButtonId, CommandError, KeyCommand, KeyContext, SettingValue, UserCommandsEdit,
    decode_buttons, encode_buttons,
};

use crate::engine::Inner;
use crate::menus::availability;
use crate::programs::{commands_in, user_commands_of};
use crate::registry::Registry;
use crate::settings::{self, SettingsState};
use crate::state::State;

/// The provider's stored buttons; empty without a provider.
pub(crate) fn buttons_in(registry: &Registry, settings: &SettingsState) -> Vec<Button> {
    let Some((_, provision)) = registry.user_commands() else {
        return Vec::new();
    };
    match settings.value(provision.buttons_setting.as_str()) {
        Some(SettingValue::Structured(list)) => decode_buttons(list),
        _ => Vec::new(),
    }
}

/// Whether `commands.button-bar` is on; off without a provider.
pub(crate) fn button_bar_shown(registry: &Registry, state: &State) -> bool {
    registry.user_commands().is_some_and(|(_, provision)| {
        matches!(state.settings.value(provision.button_bar_setting.as_str()), Some(SettingValue::Toggle(true)))
    })
}

/// The bar of the state now: the provider's settings, the described commands, the user commands and the active
/// panel's availability; `ButtonBarView::none()` without a provider.
pub(crate) fn buttons_view(registry: &Registry, state: &State) -> ButtonBarView {
    let Some((_, provision)) = registry.user_commands() else {
        return ButtonBarView::none();
    };
    ButtonBarView::of(
        button_bar_shown(registry, state),
        provision.button_bar_setting.as_str(),
        &buttons_in(registry, &state.settings),
        &registry.described(),
        &user_commands_of(registry, state),
        availability(state),
    )
}

/// The buttons after `edit`, with `known` telling an action or a user command that exists.
fn edited(
    mut buttons: Vec<Button>,
    edit: UserCommandsEdit,
    known: &dyn Fn(&KeyCommand) -> bool,
) -> Result<Vec<Button>, CommandError> {
    let position = |buttons: &[Button], id: ButtonId| {
        buttons.iter().position(|button| button.id == id).ok_or(CommandError::UnknownCommand { command: id.get() })
    };
    match edit {
        UserCommandsEdit::SaveButton { button: draft } => {
            let at = draft.id.map(|id| position(&buttons, id)).transpose()?;
            draft.check(known)?;
            let next = buttons.iter().map(|button| button.id.get()).max().unwrap_or(0).saturating_add(1);
            let button = draft.into_button(at.map_or(ButtonId::new(next), |at| buttons[at].id));
            match at {
                Some(at) => buttons[at] = button,
                None => buttons.push(button),
            }
        }
        UserCommandsEdit::RemoveButton { id } => {
            let at = position(&buttons, id)?;
            buttons.remove(at);
        }
        UserCommandsEdit::MoveButton { id, to } => {
            let at = position(&buttons, id)?;
            let moved = buttons.remove(at);
            buttons.insert(usize::try_from(to).map_or(buttons.len(), |to| to.min(buttons.len())), moved);
        }
        _ => return Err(CommandError::Internal),
    }
    Ok(buttons)
}

/// `SaveButton`, `RemoveButton`, `MoveButton`: checked, written to the buttons setting through the settings path;
/// `ButtonsChanged` follows the save. Refusals: `NotAProvider` without a user-commands provider; `InvalidFields` from
/// `ButtonDraft::check`; `UnknownCommand` for an id not stored (save with an id, remove, move); `SettingsReadOnly` on
/// a read-only file; a stored list that did not decode is never written over (`Setting(problem)`). Nothing changes on
/// a refusal.
pub(crate) fn edit_buttons(inner: &Arc<Inner>, edit: UserCommandsEdit) -> Result<(), CommandError> {
    let (_, provision) = inner.registry.user_commands().ok_or(CommandError::NotAProvider)?;
    let key = provision.buttons_setting.as_str();
    settings::write_computed(inner, key, |state| {
        if let Some(problem) = state.settings.problem(key) {
            return Err(CommandError::Setting(problem.clone()));
        }
        let users = commands_in(&inner.registry, &state.settings);
        let known = |command: &KeyCommand| match command {
            KeyCommand::RunUserCommand { command } => users.iter().any(|user| user.id == *command),
            other => inner.registry.knows(other, KeyContext::Panels),
        };
        let buttons = edited(buttons_in(&inner.registry, &state.settings), edit, &known)?;
        encode_buttons(&buttons).map(|value| Some(SettingValue::Structured(value)))
    })
}

#[cfg(test)]
mod tests {
    use commander_core::{
        ActionId, Applies, Arg, ButtonDraft, ButtonSymbol, CursorMove, Event, FolderArg, ListingState, MenuId,
        MenuItem, Module, Output, PanelId, Placeholder, SettingProblem, SettingUpdate, StoreError, StoredSettings,
        Structured, UserCommand, UserCommandId, encode_commands,
    };
    use commander_testing::{MemorySettingsStore, Node};

    use super::*;
    use crate::testing::{
        Setup, TestModule, applying, commands_provider, descriptor, engine_with_settings, next_event,
    };

    const BUTTONS: &str = "commands.buttons";
    const BAR: &str = "commands.button-bar";

    fn peek() -> KeyCommand {
        KeyCommand::RunAction { action: ActionId::parse("demo.peek").unwrap() }
    }

    fn user(id: u32) -> KeyCommand {
        KeyCommand::RunUserCommand { command: UserCommandId::new(id) }
    }

    fn button(id: u32, runs: KeyCommand) -> Button {
        Button { id: ButtonId::new(id), label: format!("B{id}"), symbol: None, runs }
    }

    fn draft(id: Option<u32>, runs: KeyCommand) -> ButtonDraft {
        ButtonDraft { id: id.map(ButtonId::new), label: String::new(), symbol: Some(ButtonSymbol::Folder), runs }
    }

    fn save(id: Option<u32>, runs: KeyCommand) -> UserCommandsEdit {
        UserCommandsEdit::SaveButton { button: draft(id, runs) }
    }

    fn command(id: u32, args: Vec<Arg>) -> UserCommand {
        UserCommand {
            id: UserCommandId::new(id),
            name: format!("Tool {id}"),
            program: "/disk/bin/tool".into(),
            args,
            folder: FolderArg::ActiveFolder,
            output: Output::Hidden,
            group: None,
        }
    }

    fn stored_with(buttons: SettingValue) -> StoredSettings {
        let commands =
            [command(1, vec![Arg::Placeholder { placeholder: Placeholder::CursorPath }]), command(2, vec![])];
        let values = [
            ("commands.list".to_owned(), SettingValue::Structured(encode_commands(&commands).unwrap())),
            (BUTTONS.to_owned(), buttons),
        ];
        StoredSettings { values: values.into() }
    }

    fn store_with(buttons: &[Button]) -> MemorySettingsStore {
        let value = SettingValue::Structured(encode_buttons(buttons).unwrap());
        MemorySettingsStore::with(stored_with(value))
    }

    /// The commands' module, and `demo.peek` for an entry; both panels listed and the bar sent once (the baseline).
    fn ready(store: MemorySettingsStore) -> Setup {
        let modules: Vec<Box<dyn Module>> = vec![
            Box::new(TestModule::new(applying(&descriptor("demo", &[("demo.peek", None)]), Applies::Entry))),
            Box::new(TestModule::new(commands_provider("commands"))),
        ];
        let tree = [Node::Folder("home"), Node::File("home/a.txt", 1), Node::File("home/b.txt", 1)];
        let setup = engine_with_settings(&tree, modules, store);
        for _ in 0..2 {
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
            );
        }
        setup.engine.snapshot().unwrap();
        setup
    }

    fn stored(setup: &Setup) -> Vec<Button> {
        setup.engine.user_commands().unwrap().buttons
    }

    fn ids(buttons: &[Button]) -> Vec<u32> {
        buttons.iter().map(|button| button.id.get()).collect()
    }

    fn next_bar(setup: &Setup) -> ButtonBarView {
        match next_event(&setup.events, |event| matches!(event, Event::ButtonsChanged { .. })) {
            Event::ButtonsChanged { buttons } => buttons,
            other => unreachable!("only the bar is awaited: {other:?}"),
        }
    }

    fn move_cursor_to(setup: &Setup, name: &str) {
        let rows = setup.engine.snapshot().unwrap().left.rows.entries;
        let entry = rows.iter().find(|entry| entry.name == name).unwrap().id;
        setup.engine.move_cursor(PanelId::Left, CursorMove::To { entry }).unwrap();
    }

    mod negative {
        use super::*;

        #[test]
        fn a_button_without_a_user_commands_provider_is_refused() {
            let modules: Vec<Box<dyn Module>> = vec![Box::new(TestModule::new(descriptor("demo", &[])))];
            let setup = engine_with_settings(&[Node::Folder("home")], modules, MemorySettingsStore::new());
            assert_eq!(
                setup.engine.edit_user_commands(save(None, KeyCommand::UserMenu)),
                Err(CommandError::NotAProvider)
            );
            assert_eq!(setup.engine.snapshot().unwrap().buttons, ButtonBarView::none());
            assert_eq!(setup.store.saved(), []);
        }

        #[test]
        fn saving_a_button_on_a_read_only_file_is_refused_and_nothing_changes() {
            let store = MemorySettingsStore::failing_load(StoreError::NewerVersion { found: 9 });
            let setup = ready(store);
            let result = setup.engine.edit_user_commands(save(None, KeyCommand::UserMenu));
            assert_eq!(result, Err(CommandError::SettingsReadOnly));
            assert_eq!(stored(&setup), []);
            assert_eq!(setup.store.saved(), []);
        }

        #[test]
        fn saving_a_button_of_an_unknown_action_is_refused_and_nothing_is_saved() {
            let setup = ready(store_with(&[]));
            let gone = KeyCommand::RunAction { action: ActionId::parse("demo.gone").unwrap() };
            for runs in [gone, user(9), KeyCommand::OpenSettings] {
                let Err(CommandError::InvalidFields { problems }) = setup.engine.edit_user_commands(save(None, runs))
                else {
                    unreachable!("a refusal under the field runs")
                };
                assert_eq!(problems[0].field.as_str(), "runs");
            }
            assert_eq!(stored(&setup), []);
            assert_eq!(setup.store.saved(), []);
        }

        #[test]
        fn removing_an_unknown_button_is_refused() {
            let setup = ready(store_with(&[button(1, KeyCommand::UserMenu)]));
            let edit = UserCommandsEdit::RemoveButton { id: ButtonId::new(7) };
            assert_eq!(setup.engine.edit_user_commands(edit), Err(CommandError::UnknownCommand { command: 7 }));
            assert_eq!(
                setup.engine.edit_user_commands(save(Some(7), KeyCommand::UserMenu)),
                Err(CommandError::UnknownCommand { command: 7 })
            );
            assert_eq!(setup.store.saved(), []);
        }

        #[test]
        fn moving_an_unknown_button_is_refused() {
            let setup = ready(store_with(&[button(1, KeyCommand::UserMenu)]));
            let edit = UserCommandsEdit::MoveButton { id: ButtonId::new(7), to: 0 };
            assert_eq!(setup.engine.edit_user_commands(edit), Err(CommandError::UnknownCommand { command: 7 }));
            assert_eq!(setup.store.saved(), []);
        }

        #[test]
        fn a_cursor_move_that_changes_nothing_sends_no_buttons_changed() {
            let setup = ready(store_with(&[button(1, peek())]));
            move_cursor_to(&setup, "a.txt");
            assert!(next_bar(&setup).buttons[0].enabled);
            move_cursor_to(&setup, "b.txt");
            // The save is the barrier: the first bar sent after it is its own, and holds the new button.
            setup.engine.edit_user_commands(save(None, KeyCommand::UserMenu)).unwrap();
            assert_eq!(ids(&stored(&setup)), [1, 2]);
            assert_eq!(next_bar(&setup).buttons.len(), 2);
        }

        #[test]
        fn an_edit_over_buttons_that_did_not_decode_is_refused_and_writes_nothing() {
            let broken = SettingValue::Structured(Structured::new(serde_json::json!({"not": "a list"})));
            let setup = ready(MemorySettingsStore::with(stored_with(broken)));
            let wrong = CommandError::Setting(SettingProblem::WrongType { key: BUTTONS.to_owned() });
            let id = ButtonId::new(1);
            let edits = [
                save(None, KeyCommand::UserMenu),
                UserCommandsEdit::RemoveButton { id },
                UserCommandsEdit::MoveButton { id, to: 0 },
                UserCommandsEdit::RemoveCommand { id: UserCommandId::new(1) },
            ];
            for edit in edits {
                assert_eq!(setup.engine.edit_user_commands(edit), Err(wrong.clone()));
            }
            assert_eq!(setup.store.saved(), []);
        }

        #[test]
        fn a_removal_whose_save_fails_leaves_the_list_and_the_buttons_as_they_were() {
            let buttons = [button(1, user(1)), button(2, KeyCommand::UserMenu)];
            let setup = ready(store_with(&buttons).with_failing_save(StoreError::Broken));
            let edit = UserCommandsEdit::RemoveCommand { id: UserCommandId::new(1) };
            assert_eq!(setup.engine.edit_user_commands(edit), Err(CommandError::Internal));
            let page = setup.engine.user_commands().unwrap();
            assert_eq!(page.commands.iter().map(|command| command.id.get()).collect::<Vec<_>>(), [1, 2]);
            assert_eq!(ids(&page.buttons), [1, 2]);
            assert_eq!(setup.store.saved(), []);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_saved_button_gets_the_next_id_and_is_sent_in_buttons_changed() {
            let setup = ready(store_with(&[button(1, KeyCommand::UserMenu), button(4, KeyCommand::UserMenu)]));
            setup.engine.edit_user_commands(save(None, user(2))).unwrap();
            let bar = next_bar(&setup);
            assert_eq!(bar.buttons.iter().map(|view| view.id.get()).collect::<Vec<_>>(), [1, 4, 5]);
            assert_eq!(bar.buttons[2].runs, user(2));
            assert_eq!(bar.buttons[2].symbol, Some(ButtonSymbol::Folder));
            assert_eq!(setup.store.saved().len(), 1);
        }

        #[test]
        fn the_first_button_gets_id_one() {
            let setup = ready(store_with(&[]));
            setup.engine.edit_user_commands(save(None, KeyCommand::UserMenu)).unwrap();
            assert_eq!(ids(&stored(&setup)), [1]);
        }

        #[test]
        fn saving_a_button_with_its_id_replaces_it_in_place() {
            let setup = ready(store_with(&[button(1, KeyCommand::UserMenu), button(2, KeyCommand::UserMenu)]));
            setup.engine.edit_user_commands(save(Some(1), user(2))).unwrap();
            let buttons = stored(&setup);
            assert_eq!(ids(&buttons), [1, 2]);
            assert_eq!((buttons[0].runs.clone(), buttons[0].label.as_str()), (user(2), ""));
        }

        #[test]
        fn moving_a_button_past_the_end_puts_it_last() {
            let setup = ready(store_with(&[
                button(1, KeyCommand::UserMenu),
                button(2, KeyCommand::UserMenu),
                button(3, KeyCommand::UserMenu),
            ]));
            setup.engine.edit_user_commands(UserCommandsEdit::MoveButton { id: ButtonId::new(1), to: 99 }).unwrap();
            assert_eq!(ids(&stored(&setup)), [2, 3, 1]);
            setup.engine.edit_user_commands(UserCommandsEdit::MoveButton { id: ButtonId::new(3), to: 0 }).unwrap();
            assert_eq!(ids(&stored(&setup)), [3, 2, 1]);
        }

        #[test]
        fn removing_a_button_sends_the_bar_without_it() {
            let setup = ready(store_with(&[button(1, KeyCommand::UserMenu), button(2, KeyCommand::UserMenu)]));
            setup.engine.edit_user_commands(UserCommandsEdit::RemoveButton { id: ButtonId::new(1) }).unwrap();
            let bar = next_bar(&setup);
            assert_eq!(bar.buttons.iter().map(|view| view.id.get()).collect::<Vec<_>>(), [2]);
        }

        #[test]
        fn turning_the_bar_on_sends_buttons_changed_and_checks_the_view_item() {
            let setup = ready(store_with(&[]));
            let update = SettingUpdate { key: BAR.to_owned(), value: SettingValue::Toggle(true) };
            setup.engine.update_setting(update).unwrap();
            let Event::MenuChanged { menu } =
                next_event(&setup.events, |event| matches!(event, Event::MenuChanged { .. }))
            else {
                unreachable!("a menu is awaited")
            };
            let view = menu.menus.iter().find(|menu| menu.id == MenuId::View).unwrap();
            let checked = view.items.iter().find_map(|item| match item {
                MenuItem::Command { command: KeyCommand::ToggleButtonBar, checked, .. } => Some(*checked),
                _ => None,
            });
            assert_eq!(checked, Some(Some(true)));
            let bar = next_bar(&setup);
            assert_eq!((bar.shown, bar.setting.as_str()), (true, BAR));
        }

        #[test]
        fn the_parent_row_greys_an_entry_buttons_and_a_file_enables_it() {
            let setup = ready(store_with(&[button(1, peek())]));
            assert!(!setup.engine.snapshot().unwrap().buttons.buttons[0].enabled);
            move_cursor_to(&setup, "a.txt");
            assert!(next_bar(&setup).buttons[0].enabled);
        }

        #[test]
        fn removing_a_user_command_drops_its_buttons() {
            let buttons = [button(1, user(1)), button(2, KeyCommand::UserMenu), button(3, user(2)), button(4, user(1))];
            let setup = ready(store_with(&buttons));
            let before = setup.store.saved().len();
            setup.engine.edit_user_commands(UserCommandsEdit::RemoveCommand { id: UserCommandId::new(1) }).unwrap();
            assert_eq!(ids(&stored(&setup)), [2, 3]);
            let saves = setup.store.saved();
            assert_eq!(saves.len(), before + 1, "one save holds the list and the buttons");
            let Some(SettingValue::Structured(last)) = saves.last().and_then(|saved| saved.values.get(BUTTONS)) else {
                unreachable!("the buttons are stored")
            };
            assert_eq!(ids(&decode_buttons(last)), [2, 3]);
            let bar = next_bar(&setup);
            assert_eq!(bar.buttons.len(), 2);
        }

        #[test]
        fn a_stored_button_of_a_gone_command_is_greyed() {
            let setup = ready(store_with(&[button(1, user(9)), button(2, KeyCommand::OpenSettings)]));
            let bar = setup.engine.snapshot().unwrap().buttons;
            assert_eq!(bar.buttons.len(), 1);
            assert!(!bar.buttons[0].enabled);
            assert_eq!(bar.buttons[0].title.key().as_str(), "core.error.unknown-command");
        }

        #[test]
        fn the_snapshot_carries_the_bar() {
            let setup = ready(store_with(&[button(1, KeyCommand::UserMenu)]));
            let bar = setup.engine.snapshot().unwrap().buttons;
            assert_eq!((bar.shown, bar.setting.as_str(), bar.buttons.len()), (false, BAR, 1));
            assert!(bar.buttons[0].enabled);
        }

        #[test]
        fn the_commands_page_lists_the_buttons_and_what_they_may_run() {
            let setup = ready(store_with(&[button(1, KeyCommand::UserMenu)]));
            let page = setup.engine.user_commands().unwrap();
            assert_eq!(ids(&page.buttons), [1]);
            let runnable: Vec<KeyCommand> = page.runnable.iter().map(|view| view.command.clone()).collect();
            assert_eq!(runnable, [peek(), user(1), user(2), KeyCommand::UserMenu]);
            assert_eq!(page.runnable[1].title.key().as_str(), "core.command.user.name");
        }
    }
}
