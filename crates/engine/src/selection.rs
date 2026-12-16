//! The selection's requests applied under the lock, and the names Restore brings back.

use std::ffi::OsString;

use commander_core::{CommandError, CursorMove, Location, OperationKind, PanelId, SelectRequest};
use commander_core::{SPACE_ADVANCES_SETTING, SPACE_SIZES_FOLDER_SETTING};

use crate::sizes::{Sizing, prepare_sizing};
use crate::state::State;

/// A panel's selected names kept when an operation it requested was accepted, with the folder they were in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) folder: Location,
    pub(crate) names: Vec<OsString>,
}

/// The kinds that act on the selected items, so Restore may bring them back (ruling C5): a copy, a move, a trash, a
/// permanent delete, a move into a new folder; a rename, a copy under a new name, a new folder or file and a saved
/// list keep nothing.
const KEEPING: &[OperationKind] = &[
    OperationKind::Copy,
    OperationKind::Move,
    OperationKind::Trash,
    OperationKind::DeletePermanently,
    OperationKind::MoveToNewFolder,
];

/// Under the lock: changes `panel`'s selection as `request` says and queues the panel. `ToggleByKey` then moves the
/// cursor to the next row when `core.panels.space-advances` is on, and marks its entry `Counting` when
/// `core.panels.space-sizes-folder` is on and the toggle selected a folder of unknown size (unselecting never sizes).
/// Returns the sizing to start once the lock is released (none after shutdown). `UnknownEntry` for a stale entry,
/// nothing queued.
pub(crate) fn select(
    state: &mut State,
    panel: PanelId,
    request: &SelectRequest,
) -> Result<Option<Sizing>, CommandError> {
    let shown = state.panels.get(panel).location();
    let kept = match state.kept.get(&panel) {
        Some(kept) if kept.folder == *shown => kept.names.clone(),
        _ => Vec::new(),
    };
    state.panels.get_mut(panel).select(request, &kept)?;
    let mut sizing = None;
    if let SelectRequest::ToggleByKey { entry } = request {
        if state.settings.is_on(SPACE_ADVANCES_SETTING) {
            state.panels.get_mut(panel).move_cursor(&CursorMove::Next)?;
        }
        // Last, after every fallible step: a prepared sizing is always returned, so its token and rows never leak.
        if !state.shut_down
            && state.settings.is_on(SPACE_SIZES_FOLDER_SETTING)
            && state.panels.get(panel).is_selected(*entry)
            && let Some(folder) = state.panels.get(panel).folder_to_size(*entry)
        {
            sizing = prepare_sizing(state, panel, vec![folder]);
        }
    }
    state.queue_panel(panel);
    Ok(sizing)
}

/// Under the lock: keeps `panel`'s selected names with the folder it shows, when something is selected and `kind`
/// acts on the selected items (`KEEPING`); an empty selection, or another kind, keeps the names kept earlier.
pub(crate) fn keep(state: &mut State, panel: PanelId, kind: OperationKind) {
    if !KEEPING.contains(&kind) {
        return;
    }
    let shown = state.panels.get(panel);
    let names = shown.selected_names();
    if names.is_empty() {
        return;
    }
    let folder = shown.location().clone();
    state.kept.insert(panel, Kept { folder, names });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::ids::IdCounter;
    use crate::keys::Keys;
    use crate::panels::{Panel, Panels, SortedListing};
    use crate::settings::SettingsState;
    use crate::testing::engine_on;
    use crate::zones::ZoneTable;
    use commander_core::{Entry, EntryId, EntryKind, Event, FunctionKeys, Order, SettingsSchema, ZoneId};
    use commander_testing::Node;

    fn folder() -> Location {
        Location { zone: ZoneId::new(1), path: "/root/a".into() }
    }

    /// A state whose panels both list `a.jpg` and `b.jpg` in `/root/a`.
    fn state() -> State {
        let panel = || {
            let mut panel = Panel::loading(folder(), "/root".into());
            let entries = vec![Entry::new("a.jpg", EntryKind::File, 1), Entry::new("b.jpg", EntryKind::File, 2)];
            panel.listed(SortedListing::new(entries, Order::default()), &mut IdCounter::new(), None).unwrap();
            panel
        };
        let settings =
            SettingsState::load(&SettingsSchema::new(&[]).unwrap(), &commander_testing::MemorySettingsStore::new());
        State::new(
            ZoneTable::default(),
            IdCounter::new(),
            Panels::new(panel(), panel()),
            "/Users/me".into(),
            settings,
            Keys::default(),
            FunctionKeys::Standard,
        )
    }

    fn names(names: &[&str]) -> Vec<OsString> {
        names.iter().map(OsString::from).collect()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_stale_entry_queues_nothing() {
            let mut state = state();
            let toggle = SelectRequest::Toggle { entry: EntryId::new(9999) };
            assert_eq!(
                select(&mut state, PanelId::Left, &toggle).err(),
                Some(CommandError::UnknownEntry { entry: EntryId::new(9999) })
            );
            assert_eq!(state.take_outbox(), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn all_none_and_invert_publish_the_panel_before_they_return() {
            let setup = engine_on(&[Node::File("home/a.jpg", 1), Node::Folder("home/docs")], Vec::new());
            // A thread of the engine that is still sending would send these too, perhaps after the command returned.
            assert!(setup.engine.wait_idle(Duration::from_secs(10)));
            setup.events.try_iter().for_each(drop);
            let mut published = Vec::new();
            for request in [SelectRequest::All, SelectRequest::None, SelectRequest::Invert] {
                setup.engine.select(PanelId::Left, request).unwrap();
                published.push(setup.events.try_iter().find_map(|event| match event {
                    Event::PanelChanged { panel: PanelId::Left, view } => Some(view.selected),
                    _ => None,
                }));
            }
            assert_eq!(published, [Some(2), Some(0), Some(2)]);
        }

        #[test]
        fn keep_stores_the_selected_names_with_the_folder() {
            let mut state = state();
            select(&mut state, PanelId::Left, &SelectRequest::All).unwrap();
            keep(&mut state, PanelId::Left, OperationKind::Copy);
            assert_eq!(
                state.kept.get(&PanelId::Left),
                Some(&Kept { folder: folder(), names: names(&["a.jpg", "b.jpg"]) })
            );
        }

        #[test]
        fn a_move_to_a_new_folder_keeps_the_names_for_restore() {
            let mut state = state();
            select(&mut state, PanelId::Left, &SelectRequest::All).unwrap();
            keep(&mut state, PanelId::Left, OperationKind::MoveToNewFolder);
            assert_eq!(
                state.kept.get(&PanelId::Left),
                Some(&Kept { folder: folder(), names: names(&["a.jpg", "b.jpg"]) })
            );
        }

        #[test]
        fn keep_with_nothing_selected_keeps_the_earlier_names() {
            let mut state = state();
            select(&mut state, PanelId::Left, &SelectRequest::All).unwrap();
            keep(&mut state, PanelId::Left, OperationKind::Trash);
            select(&mut state, PanelId::Left, &SelectRequest::None).unwrap();
            keep(&mut state, PanelId::Left, OperationKind::Move);
            assert_eq!(
                state.kept.get(&PanelId::Left),
                Some(&Kept { folder: folder(), names: names(&["a.jpg", "b.jpg"]) })
            );
        }
    }
}
