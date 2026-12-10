//! The core's own commands, described as a module's actions are.

use crate::keymap::KeyCommand;
use crate::mask_question::MaskMode;
use crate::menu::{ContextPlace, MenuId, MenuPlace};
use crate::module::Applies;
use crate::panel::CursorMove;
use crate::text::Text;
use crate::texts::{self, CoreKey, core_text};

/// A command of the core's, described as an action is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreCommand {
    /// The kebab-case id: `core.command.<id>.name`, the sandbox's `bind { command = "<id>" }`.
    pub id: &'static str,
    /// The command a key runs.
    pub command: KeyCommand,
    /// The key of its name.
    pub name: CoreKey,
    /// The key of its description.
    pub description: CoreKey,
    /// Where it applies.
    pub applies: Applies,
    /// Its place in the menu bar; `None` keeps it out of the bar.
    pub menu: Option<MenuPlace>,
    /// The right-click menus it is in.
    pub context: Vec<ContextPlace>,
}

/// A described command: the core's or an action, with its texts and the rule where it applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described {
    /// The command a key runs.
    pub command: KeyCommand,
    /// Its name.
    pub title: Text,
    /// What it does.
    pub description: Text,
    /// Where it applies.
    pub applies: Applies,
    /// Its place in the menu bar; `None` keeps it out of the bar.
    pub menu: Option<MenuPlace>,
    /// The right-click menus it is in.
    pub context: Vec<ContextPlace>,
}

impl CoreCommand {
    /// The command with its texts.
    pub fn described(&self) -> Described {
        Described {
            command: self.command.clone(),
            title: core_text(self.name),
            description: core_text(self.description),
            applies: self.applies,
            menu: self.menu,
            context: self.context.clone(),
        }
    }
}

/// Every command of the core's, in the key editor's order.
#[expect(clippy::too_many_lines, reason = "a table: one entry per command")]
pub fn core_commands() -> Vec<CoreCommand> {
    vec![
        CoreCommand {
            id: "move-cursor-previous",
            command: KeyCommand::MoveCursor { to: CursorMove::Previous },
            name: texts::COMMAND_MOVE_CURSOR_PREVIOUS_NAME,
            description: texts::COMMAND_MOVE_CURSOR_PREVIOUS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
        },
        CoreCommand {
            id: "move-cursor-next",
            command: KeyCommand::MoveCursor { to: CursorMove::Next },
            name: texts::COMMAND_MOVE_CURSOR_NEXT_NAME,
            description: texts::COMMAND_MOVE_CURSOR_NEXT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
        },
        CoreCommand {
            id: "move-cursor-first",
            command: KeyCommand::MoveCursor { to: CursorMove::First },
            name: texts::COMMAND_MOVE_CURSOR_FIRST_NAME,
            description: texts::COMMAND_MOVE_CURSOR_FIRST_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
        },
        CoreCommand {
            id: "move-cursor-last",
            command: KeyCommand::MoveCursor { to: CursorMove::Last },
            name: texts::COMMAND_MOVE_CURSOR_LAST_NAME,
            description: texts::COMMAND_MOVE_CURSOR_LAST_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
        },
        CoreCommand {
            id: "move-cursor-page-up",
            command: KeyCommand::MoveCursor { to: CursorMove::PageUp },
            name: texts::COMMAND_MOVE_CURSOR_PAGE_UP_NAME,
            description: texts::COMMAND_MOVE_CURSOR_PAGE_UP_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
        },
        CoreCommand {
            id: "move-cursor-page-down",
            command: KeyCommand::MoveCursor { to: CursorMove::PageDown },
            name: texts::COMMAND_MOVE_CURSOR_PAGE_DOWN_NAME,
            description: texts::COMMAND_MOVE_CURSOR_PAGE_DOWN_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
        },
        CoreCommand {
            id: "open",
            command: KeyCommand::Open,
            name: texts::COMMAND_OPEN_NAME,
            description: texts::COMMAND_OPEN_DESCRIPTION,
            applies: Applies::Entry,
            menu: Some(MenuPlace::new(MenuId::File, 0, 0)),
            context: vec![ContextPlace::Entry],
        },
        CoreCommand {
            id: "open-parent",
            command: KeyCommand::OpenParent,
            name: texts::COMMAND_OPEN_PARENT_NAME,
            description: texts::COMMAND_OPEN_PARENT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 0, 0)),
            context: Vec::new(),
        },
        CoreCommand {
            id: "switch-panel",
            command: KeyCommand::SwitchPanel,
            name: texts::COMMAND_SWITCH_PANEL_NAME,
            description: texts::COMMAND_SWITCH_PANEL_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Go, 0, 1)),
            context: Vec::new(),
        },
        CoreCommand {
            id: "toggle-select",
            command: KeyCommand::ToggleSelect,
            name: texts::COMMAND_TOGGLE_SELECT_NAME,
            description: texts::COMMAND_TOGGLE_SELECT_DESCRIPTION,
            applies: Applies::Entry,
            menu: Some(MenuPlace::new(MenuId::Selection, 0, 0)),
            context: Vec::new(),
        },
        CoreCommand {
            id: "select-by-mask",
            command: KeyCommand::SelectByMask { mode: MaskMode::Add },
            name: texts::COMMAND_SELECT_BY_MASK_NAME,
            description: texts::COMMAND_SELECT_BY_MASK_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Selection, 1, 0)),
            context: vec![ContextPlace::Background],
        },
        CoreCommand {
            id: "unselect-by-mask",
            command: KeyCommand::SelectByMask { mode: MaskMode::Remove },
            name: texts::COMMAND_UNSELECT_BY_MASK_NAME,
            description: texts::COMMAND_UNSELECT_BY_MASK_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Selection, 1, 1)),
            context: vec![ContextPlace::Background],
        },
        CoreCommand {
            id: "open-settings",
            command: KeyCommand::OpenSettings,
            name: texts::COMMAND_OPEN_SETTINGS_NAME,
            description: texts::COMMAND_OPEN_SETTINGS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::App, 1, 0)),
            context: Vec::new(),
        },
        CoreCommand {
            id: "show-keys",
            command: KeyCommand::ShowKeys,
            name: texts::COMMAND_SHOW_KEYS_NAME,
            description: texts::COMMAND_SHOW_KEYS_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Help, 0, 0)),
            context: Vec::new(),
        },
        CoreCommand {
            id: "user-menu",
            command: KeyCommand::UserMenu,
            name: texts::COMMAND_USER_MENU_NAME,
            description: texts::COMMAND_USER_MENU_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Commands, 0, 1)),
            context: Vec::new(),
        },
        CoreCommand {
            id: "show-menu",
            command: KeyCommand::ShowMenu,
            name: texts::COMMAND_SHOW_MENU_NAME,
            description: texts::COMMAND_SHOW_MENU_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
        },
        CoreCommand {
            id: "context-menu",
            command: KeyCommand::ContextMenu,
            name: texts::COMMAND_CONTEXT_MENU_NAME,
            description: texts::COMMAND_CONTEXT_MENU_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
        },
        CoreCommand {
            id: "open-palette",
            command: KeyCommand::OpenPalette,
            name: texts::COMMAND_OPEN_PALETTE_NAME,
            description: texts::COMMAND_OPEN_PALETTE_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::Commands, 0, 0)),
            context: Vec::new(),
        },
        CoreCommand {
            id: "toggle-button-bar",
            command: KeyCommand::ToggleButtonBar,
            name: texts::COMMAND_TOGGLE_BUTTON_BAR_NAME,
            description: texts::COMMAND_TOGGLE_BUTTON_BAR_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: Some(MenuPlace::new(MenuId::View, 0, 0)),
            context: Vec::new(),
        },
        CoreCommand {
            id: "quit",
            command: KeyCommand::Quit,
            name: texts::COMMAND_QUIT_NAME,
            description: texts::COMMAND_QUIT_DESCRIPTION,
            applies: Applies::Anywhere,
            menu: None,
            context: Vec::new(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::Dictionary;
    use crate::locale::Locale;
    use crate::mask_question::MaskMode;
    use crate::module::Applies;
    use crate::panel::CursorMove;
    use crate::text::TextKey;
    use crate::texts::core_dictionary;

    mod negative {
        use super::*;

        #[test]
        fn no_core_command_id_is_repeated() {
            let commands = core_commands();
            for (at, command) in commands.iter().enumerate() {
                assert!(commands[..at].iter().all(|earlier| earlier.id != command.id), "{} is repeated", command.id);
            }
        }

        #[test]
        fn no_core_command_is_repeated() {
            let commands = core_commands();
            for (at, command) in commands.iter().enumerate() {
                assert!(commands[..at].iter().all(|earlier| earlier.command != command.command), "{}", command.id);
            }
        }
    }

    mod positive {
        use super::*;

        fn english() -> Dictionary {
            core_dictionary(&Locale::english()).unwrap().unwrap()
        }

        #[test]
        fn the_core_commands_are_the_twenty_in_order() {
            let ids: Vec<&str> = core_commands().iter().map(|command| command.id).collect();
            assert_eq!(
                ids,
                [
                    "move-cursor-previous",
                    "move-cursor-next",
                    "move-cursor-first",
                    "move-cursor-last",
                    "move-cursor-page-up",
                    "move-cursor-page-down",
                    "open",
                    "open-parent",
                    "switch-panel",
                    "toggle-select",
                    "select-by-mask",
                    "unselect-by-mask",
                    "open-settings",
                    "show-keys",
                    "user-menu",
                    "show-menu",
                    "context-menu",
                    "open-palette",
                    "toggle-button-bar",
                    "quit",
                ]
            );
            let by_id = |id: &str| core_commands().into_iter().find(|command| command.id == id).unwrap();
            assert_eq!(by_id("move-cursor-page-down").command, KeyCommand::MoveCursor { to: CursorMove::PageDown });
            assert_eq!(by_id("unselect-by-mask").command, KeyCommand::SelectByMask { mode: MaskMode::Remove });
            assert_eq!(by_id("open").applies, Applies::Entry);
            assert_eq!(by_id("toggle-select").applies, Applies::Entry);
            assert_eq!(by_id("quit").applies, Applies::Anywhere);
        }

        #[test]
        fn the_core_commands_have_the_designs_places() {
            let by_id = |id: &str| core_commands().into_iter().find(|command| command.id == id).unwrap();
            let place = |id: &str| by_id(id).menu.map(|place| (place.menu, place.group, place.order));
            assert_eq!(place("open-settings"), Some((MenuId::App, 1, 0)));
            assert_eq!(place("open"), Some((MenuId::File, 0, 0)));
            assert_eq!(place("toggle-select"), Some((MenuId::Selection, 0, 0)));
            assert_eq!(place("select-by-mask"), Some((MenuId::Selection, 1, 0)));
            assert_eq!(place("unselect-by-mask"), Some((MenuId::Selection, 1, 1)));
            assert_eq!(place("open-palette"), Some((MenuId::Commands, 0, 0)));
            assert_eq!(place("user-menu"), Some((MenuId::Commands, 0, 1)));
            assert_eq!(place("toggle-button-bar"), Some((MenuId::View, 0, 0)));
            assert_eq!(place("open-parent"), Some((MenuId::Go, 0, 0)));
            assert_eq!(place("switch-panel"), Some((MenuId::Go, 0, 1)));
            assert_eq!(place("show-keys"), Some((MenuId::Help, 0, 0)));
            for none in ["move-cursor-next", "move-cursor-page-down", "show-menu", "context-menu", "quit"] {
                assert_eq!(place(none), None, "{none}");
            }
            assert_eq!(by_id("open").context, [ContextPlace::Entry]);
            assert_eq!(by_id("select-by-mask").context, [ContextPlace::Background]);
            assert_eq!(by_id("unselect-by-mask").context, [ContextPlace::Background]);
            assert_eq!(by_id("quit").context.len(), 0);
            assert_eq!(by_id("open").described().menu, by_id("open").menu);
        }

        #[test]
        fn each_core_command_has_its_name_and_description_keys() {
            let english = english();
            for command in core_commands() {
                assert_eq!(command.name.as_str(), format!("core.command.{}.name", command.id));
                assert_eq!(command.description.as_str(), format!("core.command.{}.description", command.id));
                assert!(english.has(&TextKey::new(command.name.as_str()).unwrap()), "{}", command.id);
                assert!(english.has(&TextKey::new(command.description.as_str()).unwrap()), "{}", command.id);
            }
        }

        #[test]
        fn described_resolves_the_core_keys() {
            let open = core_commands().into_iter().find(|command| command.id == "open").unwrap();
            let described = open.described();
            assert_eq!(described.command, KeyCommand::Open);
            assert_eq!(described.title.key().as_str(), "core.command.open.name");
            assert_eq!(described.description.key().as_str(), "core.command.open.description");
            assert_eq!(described.applies, Applies::Entry);
        }
    }
}
