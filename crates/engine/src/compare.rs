//! The compare form: a question of the engine's own, asked for both panels and answered under the lock.

use std::collections::BTreeSet;

use commander_core::{
    CommandError, EntryId, Location, PANEL_COMPARED, PANEL_COMPARED_NONE, PanelId, QuestionId, Reply, TextArg,
    compare_listings, compare_options, compare_question, core_text,
};

use crate::questions::{Asker, Pending};
use crate::state::State;

/// What a compare question was asked about: the folders both panels showed then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CompareAsk {
    pub(crate) left: Location,
    pub(crate) right: Location,
}

/// Queues the compare form with the session's options; after shutdown asks nothing.
pub(crate) fn ask_compare(state: &mut State) -> Result<(), CommandError> {
    if state.shut_down {
        return Ok(());
    }
    let ask = CompareAsk {
        left: state.panels.get(PanelId::Left).location().clone(),
        right: state.panels.get(PanelId::Right).location().clone(),
    };
    let question = compare_question(state.compare);
    let id = QuestionId::new(state.question_ids.next()?);
    if let Some(asked) = state.questions.push(Pending::own(id, Asker::Compare(ask), question)) {
        state.queue(asked);
    }
    Ok(())
}

/// Keeps the answered options, then, when both panels still show `ask`'s folders and are `Ready`, replaces both
/// selections and statuses and queues both panels. Every row of both is compared, so a file the other panel's filter
/// hides is not missing there; of those found, only the rows shown are selected and counted.
pub(crate) fn apply_compare(state: &mut State, ask: &CompareAsk, reply: &Reply) {
    let Some(options) = compare_options(&reply.values) else {
        return;
    };
    state.compare = options;
    let (left, right) = (state.panels.get(PanelId::Left), state.panels.get(PanelId::Right));
    if left.location() != &ask.left || right.location() != &ask.right || !left.is_ready() || !right.is_ready() {
        return;
    }
    let views = |rows: &[(commander_core::EntryView, std::path::PathBuf)]| {
        rows.iter().map(|(view, _)| view.clone()).collect::<Vec<_>>()
    };
    let (on_left, on_right) = compare_listings(&views(left.all_rows()), &views(right.all_rows()), options);
    for (panel, mut ids) in [(PanelId::Left, on_left), (PanelId::Right, on_right)] {
        let shown: BTreeSet<EntryId> = state.panels.get(panel).listed_rows().iter().map(|(view, _)| view.id).collect();
        ids.retain(|id| shown.contains(id));
        let status = if ids.is_empty() {
            core_text(PANEL_COMPARED_NONE)
        } else {
            core_text(PANEL_COMPARED).with("count", TextArg::Count(u64::try_from(ids.len()).unwrap_or(u64::MAX)))
        };
        state.panels.get_mut(panel).select_only(&ids, status);
    }
    state.queue_panel(PanelId::Left);
    state.queue_panel(PanelId::Right);
}

#[cfg(test)]
mod tests {
    use commander_core::{
        AnswerKey, COMPARE_DIFFER_FIELD, CompareOptions, Event, FieldAnswer, FieldId, FieldValue, ListingState,
        PanelId, compare_question,
    };
    use commander_testing::Node;

    use super::*;
    use crate::panels::Panel;
    use crate::testing::{engine_on, next_event};

    mod negative {
        use super::*;

        #[test]
        fn a_panel_still_loading_keeps_the_answered_options_and_selects_nothing() {
            let setup = engine_on(&[Node::File("home/a.txt", 1)], Vec::new());
            for _ in 0..2 {
                next_event(
                    &setup.events,
                    |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
                );
            }
            let mut state = setup.engine.inner().state.lock_lenient();
            let ask = CompareAsk {
                left: state.panels.get(PanelId::Left).location().clone(),
                right: state.panels.get(PanelId::Right).location().clone(),
            };
            let loading = Panel::loading(ask.left.clone(), "/disk".into());
            *state.panels.get_mut(PanelId::Left) = loading;
            let size = FieldAnswer {
                field: FieldId::new(COMPARE_DIFFER_FIELD).unwrap(),
                value: FieldValue::Choice("size".to_owned()),
            };
            let reply =
                compare_question(CompareOptions::default()).check(AnswerKey::Confirm, false, vec![size]).unwrap();

            apply_compare(&mut state, &ask, &reply);

            assert_eq!(state.compare.differ, Some(commander_core::Differ::Size));
            assert_eq!(state.panels.get(PanelId::Right).selected_names(), Vec::<std::ffi::OsString>::new());
        }
    }
}
