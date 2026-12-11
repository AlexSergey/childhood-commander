//! Loading a selection from a list file: the file is read on a worker, and the panel's selection is replaced by the
//! entries its lines name; every problem is said in the status line. Saving one: the engine's own form, and the
//! `WriteText` its answer requests.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    CommandError, ContentError, EntryId, EntryKind, LIST_LIMIT, ListForm, Location, Operation, PANEL_LIST_LOADED,
    PANEL_LIST_LOADED_ALL, PANEL_LIST_NOT_A_FILE, PANEL_LIST_NOT_TEXT, PANEL_LIST_TOO_LARGE, PANEL_LIST_UNREADABLE,
    PANEL_SAVE_UNLISTABLE, PanelId, QuestionId, Reply, Text, TextArg, core_text, match_list, save_question, saved_list,
};

use crate::engine::Inner;
use crate::operations::{self, Launch, Requester};
use crate::questions::{Asker, Pending};
use crate::state::State;

/// The name of the list reader's thread.
const THREAD_NAME: &str = "commander-list";

/// What a load reads: the panel, the folder it showed and the file.
#[derive(Debug)]
pub(crate) struct ListRead {
    panel: PanelId,
    folder: Location,
    path: PathBuf,
}

/// Under the lock: refuses a stale entry; a row that is not a file says `not-a-file` and is queued; else returns the
/// read to start once the lock is released.
pub(crate) fn load_list(state: &mut State, panel: PanelId, entry: EntryId) -> Result<Option<ListRead>, CommandError> {
    let shown = state.panels.get_mut(panel);
    let (view, path) =
        shown.listed_rows().iter().find(|(view, _)| view.id == entry).ok_or(CommandError::UnknownEntry { entry })?;
    if view.kind != EntryKind::File {
        shown.say(core_text(PANEL_LIST_NOT_A_FILE));
        state.queue_panel(panel);
        return Ok(None);
    }
    let read = ListRead { panel, folder: shown.location().clone(), path: path.clone() };
    Ok(Some(read))
}

/// Starts the read on a worker; a worker that cannot start says `unreadable`.
pub(crate) fn spawn_read(inner: &Arc<Inner>, read: ListRead) {
    let read = Arc::new(read);
    let (worker, job) = (Arc::clone(inner), Arc::clone(&read));
    let spawned = inner.workers.spawn(THREAD_NAME, move || {
        // A read that panics leaves the panel as it is.
        let _ = catch_unwind(AssertUnwindSafe(|| load(&worker, &job)));
    });
    if spawned.is_err() {
        finish(inner, &read, |_| core_text(PANEL_LIST_UNREADABLE));
    }
}

/// Reads the list and says or applies what it holds.
fn load(inner: &Arc<Inner>, read: &ListRead) {
    let head = inner.ports.content.read_head(&read.path, LIST_LIMIT + 1);
    finish(inner, read, |state| match head {
        Err(ContentError::NotAFile) => core_text(PANEL_LIST_NOT_A_FILE),
        Err(_) => core_text(PANEL_LIST_UNREADABLE),
        Ok(head) if u64::try_from(head.bytes.len()).is_ok_and(|len| len > LIST_LIMIT) => {
            core_text(PANEL_LIST_TOO_LARGE)
        }
        Ok(head) => match String::from_utf8(head.bytes) {
            Err(_) => core_text(PANEL_LIST_NOT_TEXT),
            Ok(text) => select_listed(state, read, &text),
        },
    });
}

/// Under the lock: selects the entries `text` names and returns the status that says so.
fn select_listed(state: &mut State, read: &ListRead, text: &str) -> Text {
    let shown = state.panels.get_mut(read.panel);
    let (ids, unmatched) = match_list(text, &read.folder.path, shown.listed_rows());
    let selected = TextArg::Count(u64::try_from(ids.len()).unwrap_or(u64::MAX));
    let status = if unmatched == 0 {
        core_text(PANEL_LIST_LOADED_ALL).with("selected", selected)
    } else {
        core_text(PANEL_LIST_LOADED).with("count", TextArg::Count(unmatched)).with("selected", selected)
    };
    shown.select_only(&ids, status.clone());
    status
}

/// What a save question was asked for: the panel and the folder it showed then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SaveAsk {
    pub(crate) panel: PanelId,
    pub(crate) folder: Location,
}

/// Queues the save form when `panel` has something to save (the selection, or the cursor's entry); after shutdown, or
/// with nothing to save, asks nothing.
pub(crate) fn ask_save(state: &mut State, panel: PanelId) -> Result<(), CommandError> {
    let shown = state.panels.get(panel);
    if state.shut_down || shown.acted_on().is_empty() {
        return Ok(());
    }
    let ask = SaveAsk { panel, folder: shown.location().clone() };
    let id = QuestionId::new(state.question_ids.next()?);
    if let Some(asked) = state.questions.push(Pending::own(id, Asker::SaveList(ask), save_question())) {
        state.queue(asked);
    }
    Ok(())
}

/// Under the lock: the `WriteText` of the answer, requested by the engine itself, to start once the lock is released;
/// `None` when the panel left the folder, has nothing to save, or a name cannot be a line (then the status says so
/// and the panel is queued).
pub(crate) fn apply_save(state: &mut State, ask: &SaveAsk, reply: &Reply) -> Option<Launch> {
    let shown = state.panels.get(ask.panel);
    if shown.location() != &ask.folder || !shown.is_ready() {
        return None;
    }
    let (name, form) = saved_list(&reply.values)?;
    let rows = shown.acted_on();
    if rows.is_empty() {
        return None;
    }
    let lines: Option<Vec<String>> = rows.iter().map(|(_, path)| line_of(path, form)).collect();
    let Some(lines) = lines.filter(|lines| lines.iter().all(|line| !line.contains(['\n', '\r']))) else {
        state.panels.get_mut(ask.panel).say(core_text(PANEL_SAVE_UNLISTABLE));
        state.queue_panel(ask.panel);
        return None;
    };
    let write = Operation::WriteText { parent: ask.folder.clone(), name, lines };
    operations::request(state, &Requester::Engine, ask.panel, write)
}

/// The line of the entry at `path`: its name or its full path; `None` when that is not UTF-8.
fn line_of(path: &Path, form: ListForm) -> Option<String> {
    match form {
        ListForm::Names => path.file_name()?.to_str().map(str::to_owned),
        ListForm::Paths => path.to_str().map(str::to_owned),
    }
}

/// The worker's end: nothing after shutdown, nothing unless the panel still shows the folder the load began in and
/// is `Ready`; else `outcome` runs under the lock and gives the status to say, the panel is queued and the events
/// are sent.
fn finish(inner: &Arc<Inner>, read: &ListRead, outcome: impl FnOnce(&mut State) -> Text) {
    let mut state = inner.state.lock_lenient();
    let shown = state.panels.get(read.panel);
    if state.shut_down || shown.location() != &read.folder || !shown.is_ready() {
        return;
    }
    let status = outcome(&mut state);
    state.panels.get_mut(read.panel).say(status);
    state.queue_panel(read.panel);
    drop(state);
    inner.send_events();
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use commander_core::{Event, ListingState};
    use commander_testing::{FakeContent, Node};

    use super::*;
    use crate::testing::{engine_over_content, next_event, root};

    mod negative {
        use super::*;

        #[test]
        fn a_list_read_after_the_panel_moved_selects_nothing() {
            let (content, gate) = FakeContent::new().held();
            let content = Arc::new(content);
            content.put(&root().join("home/list.txt"), b"a.txt\n");
            let tree = [Node::File("home/list.txt", 1), Node::File("home/a.txt", 1), Node::File("home/docs/a.txt", 1)];
            let setup = engine_over_content(&tree, Arc::clone(&content));
            for _ in 0..2 {
                next_event(
                    &setup.events,
                    |event| matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
                );
            }
            let id_of = |name: &str| {
                let state = setup.engine.inner().state.lock_lenient();
                let rows = state.panels.get(PanelId::Left).listed_rows();
                rows.iter().find(|(view, _)| view.name == name).map(|(view, _)| view.id).unwrap()
            };
            setup.engine.load_selection(PanelId::Left, id_of("list.txt")).unwrap();
            setup.engine.open_entry(PanelId::Left, id_of("docs")).unwrap();
            next_event(
                &setup.events,
                |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.folder.segments.ends_with(&["docs".to_owned()]) && view.listing == ListingState::Ready),
            );

            gate.open();

            // Every worker has ended: the read's own ended too, and it changed nothing.
            assert!(setup.engine.inner().workers.wait(Duration::from_secs(10)));
            let state = setup.engine.inner().state.lock_lenient();
            let shown = state.panels.get(PanelId::Left);
            assert_eq!(shown.selected_names(), Vec::<std::ffi::OsString>::new());
            assert_eq!(shown.location().path, Path::new("/disk/home/docs"));
            assert_eq!(content.reads().len(), 1);
        }
    }
}
