use commander_core::{
    ActionId, CursorMove, KeyCommand, MaskMode, PanelId, PickerKind, Place, SelectHow, SizeScope, SortKey,
    UserCommandId,
};

use super::*;

mod negative {
    use super::*;

    /// The commands with no core call, one by one: a step that adds a toggle adds its row here.
    #[test]
    fn the_windows_own_commands_do_not_play() {
        let own = [
            KeyCommand::OpenSettings,
            KeyCommand::ShowKeys,
            KeyCommand::ToggleAgentControl,
            KeyCommand::ToggleDebugJournal,
            KeyCommand::ShowBreakdown,
            KeyCommand::UserMenu,
            KeyCommand::ShowMenu,
            KeyCommand::ContextMenu,
            KeyCommand::OpenPalette,
            KeyCommand::EjectZone,
            KeyCommand::ToggleButtonBar,
            KeyCommand::Quit,
            KeyCommand::RunUserCommand { command: UserCommandId::new(1) },
            KeyCommand::QuickFilter,
        ];

        for command in own {
            assert!(!plays(&command), "{command:?}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_core_calls_play() {
        let calls = [
            KeyCommand::MoveCursor { to: CursorMove::Next },
            KeyCommand::Open,
            KeyCommand::OpenParent,
            KeyCommand::GoBack,
            KeyCommand::GoForward,
            KeyCommand::OpenPlace { place: Place::Home },
            KeyCommand::ClearHistory,
            KeyCommand::OpenInOther,
            KeyCommand::SwapPanels,
            KeyCommand::MirrorPanel,
            KeyCommand::ToggleLinked,
            KeyCommand::GoToFolder,
            KeyCommand::ShowPicker { list: PickerKind::History, panel: None },
            KeyCommand::ShowPicker { list: PickerKind::Recent, panel: None },
            KeyCommand::ShowPicker { list: PickerKind::Places, panel: None },
            KeyCommand::ShowPicker { list: PickerKind::Places, panel: Some(PanelId::Left) },
            KeyCommand::ShowPicker { list: PickerKind::Places, panel: Some(PanelId::Right) },
            KeyCommand::AddFavourite { both: false },
            KeyCommand::AddFavourite { both: true },
            KeyCommand::SwitchPanel,
            KeyCommand::ToggleSelect,
            KeyCommand::Select { how: SelectHow::All },
            KeyCommand::SelectByMask { mode: MaskMode::Add },
            KeyCommand::RunAction { action: ActionId::parse("demo.peek").unwrap() },
            KeyCommand::SizeFolders { which: SizeScope::All },
            KeyCommand::CancelSizing,
            KeyCommand::CountEntries,
            KeyCommand::ComparePanels,
            KeyCommand::LoadSelection,
            KeyCommand::SaveSelection,
            KeyCommand::SortBy { key: SortKey::Size },
            KeyCommand::ToggleFoldersFirst,
            KeyCommand::ToggleHidden,
            KeyCommand::FilterByMask,
            KeyCommand::ClearFilters,
        ];

        for command in calls {
            assert!(plays(&command), "{command:?}");
        }
    }
}
