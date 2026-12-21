//! The panels' filters: "Show hidden files" for both panels, a panel's quick filter and its mask filter.

use std::sync::Arc;

use commander_core::{
    CommandError, FilterRequest, MASK_FIELD, NamePattern, PanelFilter, PanelId, QuestionId, RecentLists, Reply,
    SHOW_HIDDEN_SETTING, SettingValue, filter_question, mask_proposal,
};

use crate::engine::Inner;
use crate::menus::check_availability;
use crate::panels::{Arrived, Panel};
use crate::questions::{Asker, Pending};
use crate::registry::Registry;
use crate::settings;
use crate::state::State;

/// What a mask filter's dialog was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FilterMaskAsk {
    pub(crate) panel: PanelId,
}

/// `Engine::toggle_hidden`: writes the setting turned over (`settings::write_computed`), as
/// `toggle_folders_first` does; the panels follow in `after_setting`. After shutdown nothing.
pub(crate) fn toggle_hidden(inner: &Arc<Inner>) -> Result<(), CommandError> {
    if inner.state.lock()?.shut_down {
        return Ok(());
    }
    settings::write_computed(inner, SHOW_HIDDEN_SETTING, |state| {
        Ok(Some(SettingValue::Toggle(!state.settings.is_on(SHOW_HIDDEN_SETTING))))
    })
}

/// Under the lock, after `key` took its value: for `core.panels.show-hidden` both panels take it
/// (`set_filter` with `show_hidden`), left then right, each queued; then `check_availability`. Any other key: nothing.
pub(crate) fn after_setting(registry: &Registry, state: &mut State, key: &str) {
    if key != SHOW_HIDDEN_SETTING {
        return;
    }
    let show_hidden = state.settings.is_on(SHOW_HIDDEN_SETTING);
    for panel in [PanelId::Left, PanelId::Right] {
        let shown = state.panels.get_mut(panel);
        let filter = PanelFilter { show_hidden, ..shown.filter().clone() };
        shown.set_filter(filter);
        state.queue_panel(panel);
    }
    check_availability(registry, state);
}

/// Under the lock, from `end_listing` right after `arrive` and before `listed`: the quick text is cleared when
/// `arrived.left` is not the folder the panel is in now. Every arrival kind passes here, those of later steps too
/// (`Back`, `Forward`, `Linked`, `GoneTo`, `Picked`, `Restored`: ruling C8).
pub(crate) fn arrived(panel: &mut Panel, arrived: &Arrived) {
    if &arrived.left != panel.location() && panel.filter().quick.is_some() {
        let filter = PanelFilter { quick: None, ..panel.filter().clone() };
        panel.set_filter(filter);
    }
}

/// `Engine::filter`, under the lock: the request applied (`set_filter`), the panel queued, `check_availability`.
pub(crate) fn filter(inner: &Arc<Inner>, panel: PanelId, request: FilterRequest) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let shown = state.panels.get_mut(panel);
    let mut filter = shown.filter().clone();
    match request {
        FilterRequest::Quick { text } => filter.quick = Some(text).filter(|text| !text.is_empty()),
        FilterRequest::ClearQuick => filter.quick = None,
        FilterRequest::ClearMask => filter.mask = None,
        FilterRequest::ClearAll => (filter.quick, filter.mask) = (None, None),
    }
    shown.set_filter(filter);
    state.queue_panel(panel);
    check_availability(&inner.registry, &mut state);
    drop(state);
    inner.send_events();
    Ok(())
}

/// `Engine::quick_search`, under the lock: the panel is queued only when the cursor moved to another entry; `true` whenever a name was found.
pub(crate) fn quick_search(inner: &Arc<Inner>, panel: PanelId, text: &str) -> Result<bool, CommandError> {
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(false);
    }
    let shown = state.panels.get_mut(panel);
    let before = shown.cursor_entry().map(|view| view.id);
    if !shown.quick_search(text) {
        return Ok(false);
    }
    if shown.cursor_entry().map(|view| view.id) != before {
        state.queue_panel(panel);
        drop(state);
        inner.send_events();
    }
    Ok(true)
}

/// Queues the dialog with the panel's mask, else `mask_proposal` of its cursor; after shutdown asks nothing.
pub(crate) fn ask_filter_mask(state: &mut State, panel: PanelId) -> Result<(), CommandError> {
    if state.shut_down {
        return Ok(());
    }
    let shown = state.panels.get(panel);
    let proposal = match &shown.filter().mask {
        Some((text, _)) => text.clone(),
        None => mask_proposal(shown.cursor_entry()),
    };
    let question = filter_question(&proposal, &state.recent_lists.masks);
    let id = QuestionId::new(state.question_ids.next()?);
    if let Some(asked) = state.questions.push(Pending::own(id, Asker::FilterMask(FilterMaskAsk { panel }), question)) {
        state.queue(asked);
    }
    Ok(())
}

/// The answered mask becomes the panel's (parsed again; the field's rule refused one that does not parse), the
/// panel is queued, the mask remembered; returns the lists to save. `None` when nothing was applied.
pub(crate) fn apply_filter_mask(state: &mut State, ask: &FilterMaskAsk, reply: &Reply) -> Option<RecentLists> {
    let text = reply.values.text(MASK_FIELD).map(str::trim)?;
    let pattern = NamePattern::parse(text).ok()?;
    let shown = state.panels.get_mut(ask.panel);
    let filter = PanelFilter { mask: Some((text.to_owned(), pattern)), ..shown.filter().clone() };
    shown.set_filter(filter);
    state.queue_panel(ask.panel);
    state.recent_lists.remember_mask(text);
    Some(state.recent_lists.clone())
}
