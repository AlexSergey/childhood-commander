//! The sorts of the panels: prepared under the lock, compared on a worker without it, put in place under it again.

use std::sync::Arc;

use commander_core::{
    ByteSize, CommandError, FOLDERS_FIRST_SETTING, Order, PanelId, RowKeys, SettingValue, SortKey, sort_setting,
};

use crate::engine::Inner;
use crate::panels::Panel;
use crate::settings;
use crate::state::{SharedState, State};

/// The name of every sorting thread.
const THREAD_NAME: &str = "commander-sorting";

/// A sort to run without the lock.
#[derive(Debug)]
pub(crate) struct SortJob {
    panel: PanelId,
    number: u64,
    order: Order,
    keys: Arc<RowKeys>,
    counted: Vec<(u32, ByteSize)>,
}

impl SortJob {
    /// Whether no later sort of `shown`'s rows overtook this one, and it has not ended.
    pub(crate) fn is_newest_of(&self, shown: &Panel) -> bool {
        shown.is_sorting(self.number)
    }

    /// The places of the rows in the job's order: the long part, run with no lock held.
    pub(crate) fn places(&self) -> Vec<u32> {
        self.keys.order(self.order, &self.counted)
    }
}

/// Under the lock: the newest sort of `panel`'s rows, by the order asked; an earlier one is overtaken.
pub(crate) fn prepare_sort(state: &mut State, panel: PanelId) -> SortJob {
    let number = state.next_sort;
    state.next_sort += 1;
    let shown = state.panels.get_mut(panel);
    let (keys, counted) = shown.start_sort(number);
    SortJob { panel, number, order: shown.asked(), keys, counted }
}

/// Under the lock: arranges and queues the panel; `false`, nothing changed, when the job was overtaken.
pub(crate) fn finish_sort(state: &mut State, job: &SortJob, places: &[u32]) -> bool {
    let shown = state.panels.get_mut(job.panel);
    if !shown.end_sort(job.number) {
        return false;
    }
    shown.arrange(job.order, places);
    state.queue_panel(job.panel);
    true
}

/// The places of the rows in the job's order, compared with no lock held; `None`, nothing compared, when the job is
/// already overtaken.
fn newest_places(state: &SharedState, job: &SortJob) -> Option<Vec<u32>> {
    let newest = job.is_newest_of(state.lock_lenient().panels.get(job.panel));
    newest.then(|| job.places())
}

/// Sorts the jobs one after another on this thread, the lock taken only to pass over an overtaken one and to finish
/// each; sends the events.
pub(crate) fn run_sorts(inner: &Arc<Inner>, jobs: &[SortJob]) {
    for job in jobs {
        let Some(places) = newest_places(&inner.state, job) else {
            continue;
        };
        let mut state = inner.state.lock_lenient();
        finish_sort(&mut state, job, &places);
        drop(state);
        inner.send_events();
    }
}

/// `run_sorts` on a worker `commander-sorting`; on this thread when no worker starts. No job: no worker.
pub(crate) fn spawn_sorts(inner: &Arc<Inner>, jobs: Vec<SortJob>) {
    if jobs.is_empty() {
        return;
    }
    let jobs = Arc::new(jobs);
    let (worker, sorts) = (Arc::clone(inner), Arc::clone(&jobs));
    if inner.workers.spawn(THREAD_NAME, move || run_sorts(&worker, &sorts)).is_err() {
        run_sorts(inner, &jobs);
    }
}

/// `Engine::sort_by`: the setting is saved between the press and its sort, so `SettingChanged` comes before the panel;
/// a save that fails loses only the memory.
pub(crate) fn sort_by(inner: &Arc<Inner>, panel: PanelId, key: SortKey) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    state.panels.get_mut(panel).ask_sort(key);
    drop(state);
    let _ = remember(inner, panel);
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let job = prepare_sort(&mut state, panel);
    drop(state);
    spawn_sorts(inner, vec![job]);
    Ok(())
}

/// Saves the sort `panel` is asked for at this moment; nothing when the setting already has it.
fn remember(inner: &Arc<Inner>, panel: PanelId) -> Result<(), CommandError> {
    let setting = sort_setting(panel);
    settings::write_computed(inner, setting, |state| {
        let asked = SettingValue::Text(state.panels.get(panel).asked().sort.stored());
        Ok((state.settings.value(setting) != Some(&asked)).then_some(asked))
    })
}

/// Under the lock, after `key` took its value: the sorts of both panels, left first, when it is "Folders before files";
/// none for another key and after shutdown.
pub(crate) fn after_setting(state: &mut State, key: &str) -> Vec<SortJob> {
    if key != FOLDERS_FIRST_SETTING || state.shut_down {
        return Vec::new();
    }
    let folders_first = state.settings.is_on(FOLDERS_FIRST_SETTING);
    [PanelId::Left, PanelId::Right]
        .map(|panel| {
            state.panels.get_mut(panel).ask_folders_first(folders_first);
            prepare_sort(state, panel)
        })
        .into()
}

/// `Engine::toggle_folders_first`: the sorts follow the saved setting (`after_setting`).
pub(crate) fn toggle_folders_first(inner: &Arc<Inner>) -> Result<(), CommandError> {
    if inner.state.lock()?.shut_down {
        return Ok(());
    }
    settings::write_computed(inner, FOLDERS_FIRST_SETTING, |state| {
        Ok(Some(SettingValue::Toggle(!state.settings.is_on(FOLDERS_FIRST_SETTING))))
    })
}

#[cfg(test)]
mod tests {
    use commander_core::{
        CursorMove, Entry, EntryId, EntryKind, Event, ListingState, Location, SPACE_ADVANCES_SETTING, SettingValue,
        SizeView, Sort, SortDirection,
    };
    use commander_testing::Node;

    use super::*;
    use crate::listing::Arrival;
    use crate::panels::{Pending, SortedListing};
    use crate::testing::{engine_on, listed_folder, listed_state, next_event, queued};

    const LEFT: PanelId = PanelId::Left;

    /// `key` pressed on the left panel: the job it starts.
    fn press(state: &mut State, key: SortKey) -> SortJob {
        state.panels.get_mut(LEFT).ask_sort(key);
        prepare_sort(state, LEFT)
    }

    fn finish(state: &mut State, job: &SortJob) -> bool {
        finish_sort(state, job, &job.places())
    }

    fn names(state: &State) -> Vec<String> {
        state.panels.get(LEFT).listed_rows().iter().map(|(view, _)| view.name.clone()).collect()
    }

    fn id_of(state: &State, name: &str) -> EntryId {
        state.panels.get(LEFT).listed_rows().iter().find(|(view, _)| view.name == name).unwrap().0.id
    }

    fn shown(state: &State) -> Sort {
        state.panel_view(LEFT).sort
    }

    mod negative {
        use super::*;

        #[test]
        fn an_overtaken_sort_changes_nothing() {
            let mut state = listed_state();
            let first = press(&mut state, SortKey::Size);
            let second = press(&mut state, SortKey::Size);
            assert!(finish(&mut state, &second));
            assert_eq!(queued(&mut state).len(), 1);

            assert!(!finish(&mut state, &first));
            assert_eq!(queued(&mut state), []);
            assert_eq!(names(&state), ["..", "docs", "pics", "c.jpg", "a.jpg", "b.jpg"]);
            assert_eq!(shown(&state), Sort { key: SortKey::Size, direction: SortDirection::Ascending });
        }

        #[test]
        fn an_overtaken_sort_is_not_compared() {
            let mut state = listed_state();
            let first = press(&mut state, SortKey::Size);
            let second = press(&mut state, SortKey::Name);
            let state = SharedState::new(state);
            assert_eq!(newest_places(&state, &first), None);
            assert_eq!(newest_places(&state, &second), Some(second.places()));
        }

        #[test]
        fn a_sort_ended_after_a_failed_open_sorts_the_rows_kept() {
            let mut state = listed_state();
            let cursor = id_of(&state, "c.jpg");
            let panel = state.panels.get_mut(LEFT);
            panel.move_cursor(&CursorMove::To { entry: cursor }).unwrap();
            panel.toggle_select(cursor).unwrap();
            let before = state.panel_view(LEFT);
            let job = press(&mut state, SortKey::Size);
            let panel = state.panels.get_mut(LEFT);
            let location = Location { path: "/root/a/docs".into(), ..listed_folder() };
            panel.begin(Pending { location, root: "/root".into(), arrival: Arrival::Opened });
            assert!(panel.abandon().is_some());

            assert!(finish(&mut state, &job));
            let after = state.panel_view(LEFT);
            assert_eq!(names(&state), ["..", "docs", "pics", "b.jpg", "a.jpg", "c.jpg"]);
            assert_eq!(after.sort, Sort { key: SortKey::Size, direction: SortDirection::Descending });
            assert_eq!(after.cursor.map(|at| at.entry), Some(cursor));
            assert_eq!((after.folder, after.listing), (before.folder, ListingState::Ready));
            assert_eq!((after.selected, after.status), (1, before.status));
            assert!(!finish(&mut state, &job));
        }

        #[test]
        fn another_setting_sorts_nothing() {
            let mut state = listed_state();
            assert!(after_setting(&mut state, SPACE_ADVANCES_SETTING).is_empty());
        }

        #[test]
        fn folders_first_sorts_nothing_after_shutdown() {
            let mut state = listed_state();
            state.settings.apply(FOLDERS_FIRST_SETTING, SettingValue::Toggle(false), &[]);
            state.shut_down = true;
            assert!(after_setting(&mut state, FOLDERS_FIRST_SETTING).is_empty());
        }

        #[test]
        fn a_sort_of_rows_listed_again_changes_nothing() {
            let mut state = listed_state();
            let job = press(&mut state, SortKey::Size);
            let panel = state.panels.get_mut(LEFT);
            let listing = SortedListing::new(vec![Entry::new("new.jpg", EntryKind::File, 1)], Order::default());
            panel.listed(listing, &mut state.entry_ids, None).unwrap();

            assert!(!finish(&mut state, &job));
            assert_eq!(queued(&mut state), []);
            assert_eq!(names(&state), ["..", "new.jpg"]);
            assert_eq!(shown(&state), Sort::default());
        }

        #[test]
        fn a_sort_of_a_panel_moved_home_changes_nothing() {
            let mut state = listed_state();
            let job = press(&mut state, SortKey::Size);
            *state.panels.get_mut(LEFT) = Panel::loading(listed_folder(), "/root".into());

            assert!(!finish(&mut state, &job));
            assert_eq!(queued(&mut state), []);
            assert_eq!(names(&state), Vec::<String>::new());
            assert_eq!(shown(&state), Sort::default());
        }

        #[test]
        fn a_key_pressed_while_a_sort_runs_wins_over_it() {
            for size_ends_first in [true, false] {
                let mut state = listed_state();
                let by_size = press(&mut state, SortKey::Size);
                let by_name = press(&mut state, SortKey::Name);
                let (first, last) = if size_ends_first { (&by_size, &by_name) } else { (&by_name, &by_size) };
                assert_eq!(finish(&mut state, first), !size_ends_first);
                assert_eq!(finish(&mut state, last), size_ends_first);

                assert_eq!(names(&state), ["..", "docs", "pics", "a.jpg", "b.jpg", "c.jpg"]);
                assert_eq!(shown(&state), Sort::default());
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn two_quick_presses_reverse_the_key_asked() {
            let mut state = listed_state();
            let first = press(&mut state, SortKey::Size);
            let second = press(&mut state, SortKey::Size);
            assert!(!finish(&mut state, &first));
            assert!(finish(&mut state, &second));
            assert_eq!(shown(&state), Sort { key: SortKey::Size, direction: SortDirection::Ascending });
            assert_eq!(names(&state), ["..", "docs", "pics", "c.jpg", "a.jpg", "b.jpg"]);
        }

        #[test]
        fn a_finished_sort_queues_the_panel_once() {
            let mut state = listed_state();
            let job = press(&mut state, SortKey::Size);
            assert_eq!(queued(&mut state), []);
            assert!(finish(&mut state, &job));
            let view = state.panel_view(LEFT);
            assert_eq!(view.sort, Sort { key: SortKey::Size, direction: SortDirection::Descending });
            assert_eq!(queued(&mut state), [Event::PanelChanged { panel: LEFT, view }]);

            assert!(!finish(&mut state, &job));
            assert_eq!(queued(&mut state), []);
        }

        #[test]
        fn a_partial_size_counts_in_the_size_sort() {
            let mut state = listed_state();
            let pics = id_of(&state, "pics");
            let partial = SizeView::Counted { bytes: ByteSize::new(5), partial: true };
            assert!(state.panels.get_mut(LEFT).set_size(pics, partial));
            let job = press(&mut state, SortKey::Size);
            assert!(finish(&mut state, &job));
            assert_eq!(names(&state), ["..", "pics", "docs", "b.jpg", "a.jpg", "c.jpg"]);
        }

        #[test]
        fn folders_first_set_to_the_same_value_sorts_both_panels() {
            let mut state = listed_state();
            let jobs = after_setting(&mut state, FOLDERS_FIRST_SETTING);
            assert_eq!(jobs.iter().map(|job| job.panel).collect::<Vec<_>>(), [LEFT, PanelId::Right]);
        }

        #[test]
        fn a_second_sort_after_an_arrange_finds_every_row() {
            let mut state = listed_state();
            let by_size = press(&mut state, SortKey::Size);
            assert!(finish(&mut state, &by_size));
            assert_eq!(names(&state), ["..", "docs", "pics", "b.jpg", "a.jpg", "c.jpg"]);

            let by_name = press(&mut state, SortKey::Name);
            assert!(finish(&mut state, &by_name));
            assert_eq!(names(&state), ["..", "docs", "pics", "a.jpg", "b.jpg", "c.jpg"]);
        }

        #[test]
        fn a_sort_that_gets_no_worker_runs_on_its_caller() {
            let setup = engine_on(&[Node::File("home/a", 1), Node::File("home/b", 2)], Vec::new());
            for _ in 0..2 {
                next_event(
                    &setup.events,
                    |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
                );
            }
            setup.engine.inner().workers.close();
            setup.engine.sort_by(LEFT, SortKey::Size).unwrap();
            let view = setup.engine.snapshot().unwrap().left;
            assert_eq!(view.sort, Sort { key: SortKey::Size, direction: SortDirection::Descending });
            let names: Vec<_> = view.rows.entries.iter().map(|entry| entry.name.as_str()).collect();
            assert_eq!(names, ["..", "b", "a"]);
        }
    }
}
