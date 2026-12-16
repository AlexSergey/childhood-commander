//! The questions through the engine's public API: a module's asked with `cx.ask`, an operation's through its port;
//! queued, shown and answered.

use commander_core::{
    AnswerKey, ByteSize, ChoiceOption, CommandError, ConflictPair, CursorMove, DeleteMode, EntryKind, Event, Field,
    FieldAnswer, FieldId, FieldKind, FieldValue, ItemFacts, ModuleError, OPERATION_ZONE_GONE, OperationId,
    OperationOutcome, OperationProgress, OperationReport, PanelId, Phase, Prefix, Question, QuestionId, QuestionView,
    Secret, Selection, SettingUpdate, SettingValue, StoredSettings, Text, TextKey, TextRule, Transfer, TransferFacts,
    Why, ZoneInfo, ZoneKey, ZoneKind, ZoneState, conflict_question, core_text, delete_question, form_question,
    protected_question, quit_question, transfer_question,
};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use crate::support::{
    Asked, Asking, GUARD, Requesting, Setup, assert_no_event_before_the_barrier, engine_on, engine_with_operations,
    engine_with_settings, events_until, next_event, wait_both_ready,
};
use commander_testing::{FakeFolderSource, MemorySettingsStore, Node, RecordingOperations};
use helpers::*;

#[cfg(test)]
pub(crate) mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[Node::Folder("home/docs"), Node::File("home/a.txt", 5)];

    /// Asks the quit question and returns it as shown.
    pub(crate) fn quit_shown(setup: &Setup) -> QuestionView {
        setup.engine.ask_quit().unwrap();
        let Event::QuestionAsked { question } =
            next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }))
        else {
            unreachable!("only asked questions are awaited")
        };
        *question
    }

    pub(crate) const CANARY: &str = "canary-7f3a";

    pub(crate) fn text(key: &str) -> Text {
        Text::new(TextKey::new(key).unwrap())
    }

    pub(crate) fn field(id: &str, label: &str, kind: FieldKind) -> Field {
        Field { id: FieldId::new(id).unwrap(), label: text(label), hint: None, kind }
    }

    pub(crate) fn required_name() -> Field {
        let kind = FieldKind::Text {
            value: String::new(),
            placeholder: None,
            select: Selection::End,
            rule: TextRule::Required,
            suggestions: Vec::new(),
        };
        field("name", "ask.form.name", kind)
    }

    pub(crate) fn form(fields: Vec<Field>) -> Question {
        form_question(text("ask.form.title"), None, fields, text("ask.form.confirm")).unwrap()
    }

    pub(crate) fn name_form() -> Question {
        form(vec![required_name()])
    }

    /// An engine with the `Asking` module asking `questions`, both panels listed; the receiver of its reports.
    pub(crate) fn asking(questions: Vec<Question>) -> (Setup, std::sync::mpsc::Receiver<Asked>) {
        let (module, reports) = Asking::new(questions);
        let setup = engine_on(TREE, vec![Box::new(module)]);
        wait_both_ready(&setup);
        (setup, reports)
    }

    /// Runs the asking action and waits for its question.
    pub(crate) fn ask(setup: &Setup) -> QuestionView {
        setup.engine.run_action(&Asking::action(), PanelId::Left).unwrap();
        next_asked(setup)
    }

    pub(crate) fn next_asked(setup: &Setup) -> QuestionView {
        let Event::QuestionAsked { question } =
            next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }))
        else {
            unreachable!("only asked questions are awaited")
        };
        *question
    }

    pub(crate) fn value(field: &str, value: FieldValue) -> FieldAnswer {
        FieldAnswer { field: FieldId::new(field).unwrap(), value }
    }

    pub(crate) fn name(name: &str) -> FieldAnswer {
        value("name", FieldValue::Text(name.to_owned()))
    }

    pub(crate) fn confirm(setup: &Setup, id: QuestionId, values: Vec<FieldAnswer>) -> Result<(), CommandError> {
        setup.engine.answer_question(id, AnswerKey::Confirm, false, values)
    }

    pub(crate) fn is_shown(event: &Event) -> bool {
        matches!(event, Event::ModuleShows { .. })
    }

    pub(crate) fn is_failed(event: &Event) -> bool {
        matches!(event, Event::ActionFailed { .. })
    }

    pub(crate) fn is_question(event: &Event) -> bool {
        matches!(event, Event::QuestionAsked { .. } | Event::QuestionClosed { .. })
    }

    /// Two folders named `docs`: `KeepBoth`, `RenameExisting` and `Skip` are offered, "for all" when `for_all`.
    pub(crate) fn conflict(for_all: bool) -> Question {
        let folder = ItemFacts { name: "docs".to_owned(), kind: EntryKind::Folder, size: None, modified: None };
        conflict_question(
            &ConflictPair { existing: folder.clone(), incoming: folder, prefix: Prefix::NotChecked },
            for_all,
        )
    }

    pub(crate) fn trash() -> Question {
        delete_question(DeleteMode::Trash, 1, None, vec!["docs".to_owned()])
    }

    /// A settings file holding each of `keys` switched off.
    pub(crate) fn switched_off(keys: &[&str]) -> MemorySettingsStore {
        let values = keys.iter().map(|key| ((*key).to_owned(), SettingValue::Toggle(false))).collect();
        MemorySettingsStore::with(StoredSettings { values })
    }

    /// A copy question whose destination field shows `destination` and is required.
    pub(crate) fn copy_to(destination: &str) -> Question {
        let kind = FieldKind::Text {
            value: destination.to_owned(),
            placeholder: None,
            select: Selection::End,
            rule: TextRule::Required,
            suggestions: Vec::new(),
        };
        let fields = vec![field("destination", "ask.form.name", kind)];
        transfer_question(Transfer::Copy, 1, None, vec!["docs".to_owned()], fields, TransferFacts::default()).unwrap()
    }

    pub(crate) fn report(items_done: u64) -> OperationReport {
        OperationReport { items_done, ..OperationReport::default() }
    }

    /// An operations port that reports 2 items done, then asks `questions`.
    pub(crate) fn asking_operations(questions: Vec<Question>) -> Arc<RecordingOperations> {
        let step = OperationProgress {
            phase: Phase::Acting,
            items_done: 2,
            items_total: Some(3),
            bytes_done: ByteSize::new(0),
            bytes_total: None,
            current: None,
            seconds_left: None,
            written_to: None,
        };
        Arc::new(RecordingOperations::new().with_progress(vec![step]).asking(questions))
    }

    /// An engine whose operations run on `operations`, with `Requesting` and `Asking` (asking `questions`), both
    /// panels listed and the left cursor on `docs`, off the parent row; the receiver of the asking module's reports.
    pub(crate) fn operating(
        operations: &Arc<RecordingOperations>,
        questions: Vec<Question>,
    ) -> (Setup, std::sync::mpsc::Receiver<Asked>) {
        operating_with(MemorySettingsStore::new(), operations, questions)
    }

    /// `operating` over a settings file that already holds `store`'s values.
    pub(crate) fn operating_with(
        store: MemorySettingsStore,
        operations: &Arc<RecordingOperations>,
        questions: Vec<Question>,
    ) -> (Setup, std::sync::mpsc::Receiver<Asked>) {
        let (module, reports) = Asking::new(questions);
        let modules: Vec<Box<dyn commander_core::Module>> = vec![Box::new(Requesting::new()), Box::new(module)];
        let setup = engine_with_operations(TREE, modules, store, Arc::clone(operations));
        wait_both_ready(&setup);
        setup.engine.move_cursor(PanelId::Left, CursorMove::Next).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, .. }));
        (setup, reports)
    }

    /// Runs the requesting action; the running operation's id (from its progress) and its question.
    pub(crate) fn request(setup: &Setup) -> (OperationId, QuestionView) {
        setup.engine.run_action(&Requesting::action(), PanelId::Left).unwrap();
        let Event::OperationProgress { operation, .. } =
            next_event(&setup.events, |event| matches!(event, Event::OperationProgress { .. }))
        else {
            unreachable!("only progress is awaited")
        };
        (operation, next_asked(setup))
    }

    /// Every event up to the operation's end, and how it ended.
    pub(crate) fn until_finished(setup: &Setup) -> (Vec<Event>, OperationOutcome) {
        let seen = events_until(&setup.events, |event| matches!(event, Event::OperationFinished { .. }));
        let seen: Vec<Event> = seen.into_iter().filter(|event| !matches!(event, Event::MenuChanged { .. })).collect();
        let Some(Event::OperationFinished { outcome, .. }) = seen.last() else { unreachable!("the operation ends") };
        let outcome = outcome.clone();
        (seen, outcome)
    }

    pub(crate) fn closed(seen: &[Event], id: QuestionId) -> bool {
        seen.iter().any(|event| matches!(event, Event::QuestionClosed { question } if *question == id))
    }

    /// Runs the asking action again as soon as the last run has freed the slot; fails the test when the slot is
    /// still taken after `GUARD`, a guard and never a timing assumption.
    pub(crate) fn run_when_free(setup: &Setup) {
        let deadline = Instant::now() + GUARD;
        loop {
            match setup.engine.run_action(&Asking::action(), PanelId::Left) {
                Err(CommandError::ActionRunning) => {
                    assert!(Instant::now() < deadline, "the cancelled action still holds its slot after {GUARD:?}");
                    std::thread::yield_now();
                }
                started => return started.unwrap(),
            }
        }
    }
}

mod negative {
    use super::*;

    #[test]
    fn cancel_on_the_quit_question_sends_no_quit_confirmed() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        let shown = quit_shown(&setup);
        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        let seen = events_until(&setup.events, |event| matches!(event, Event::QuestionClosed { .. }));
        assert!(!seen.contains(&Event::QuitConfirmed), "{seen:?}");
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_second_ask_quit_asks_nothing_more() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        let shown = quit_shown(&setup);
        setup.engine.ask_quit().unwrap();
        assert_no_event_before_the_barrier(&setup);
        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        let seen = events_until(&setup.events, |event| matches!(event, Event::QuestionClosed { .. }));
        assert!(!seen.iter().any(|event| matches!(event, Event::QuestionAsked { .. })), "{seen:?}");
    }

    #[test]
    fn ask_quit_after_shutdown_asks_nothing() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        setup.engine.shutdown();
        setup.engine.ask_quit().unwrap();
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }

    #[test]
    fn a_module_question_that_is_not_a_form_is_refused() {
        let (setup, reports) = asking(vec![delete_question(DeleteMode::Trash, 1, None, vec!["a".to_owned()])]);
        setup.engine.run_action(&Asking::action(), PanelId::Left).unwrap();
        let seen = events_until(&setup.events, is_failed);
        assert!(!seen.iter().any(is_question), "{seen:?}");
        let Some(Event::ActionFailed { reason, .. }) = seen.last() else { unreachable!("the run fails") };
        assert_eq!(reason.key().as_str(), "core.module.failed");
        assert!(matches!(reports.recv().unwrap(), Err(ModuleError::Failed { .. })));
    }

    #[test]
    fn a_module_question_with_a_foreign_text_is_refused() {
        let foreign = form_question(text("other.form.title"), None, Vec::new(), text("ask.form.confirm")).unwrap();
        let (setup, _reports) = asking(vec![foreign]);
        setup.engine.run_action(&Asking::action(), PanelId::Left).unwrap();
        let seen = events_until(&setup.events, is_failed);
        assert!(!seen.iter().any(is_question), "{seen:?}");
        let Some(Event::ActionFailed { reason, .. }) = seen.last() else { unreachable!("the run fails") };
        assert_eq!(reason.key().as_str(), "core.module.failed");
    }

    #[test]
    fn the_always_asked_questions_are_shown_with_every_setting_off() {
        let off = ["core.confirm.trash", "core.confirm.copy", "core.confirm.move", "core.confirm.drop"];
        let always = ["core.confirm.permanent-delete", "core.confirm.conflict", "core.confirm.protected"];
        let store = switched_off(&[&off[..], &always[..]].concat());
        let permanent = delete_question(DeleteMode::Permanent, 1, None, vec!["docs".to_owned()]);
        let locked = protected_question(Path::new("/disk/docs"), Why::Locked, false);
        let questions = vec![permanent.clone(), conflict(false), locked.clone()];
        let operations = asking_operations(questions.clone());
        let (setup, _reports) = operating_with(store, &operations, Vec::new());
        let (_, first) = request(&setup);
        assert_eq!(first, questions[0].view(first.id));
        confirm(&setup, first.id, Vec::new()).unwrap();
        let second = next_asked(&setup);
        assert_eq!(second, questions[1].view(second.id));
        setup.engine.answer_question(second.id, AnswerKey::Skip, false, Vec::new()).unwrap();
        let third = next_asked(&setup);
        assert_eq!(third, questions[2].view(third.id));
        setup.engine.answer_question(third.id, AnswerKey::Skip, false, Vec::new()).unwrap();
        until_finished(&setup);
        assert_eq!(operations.replies().len(), 3);
    }

    #[test]
    fn a_damaged_trash_setting_still_asks() {
        let values = [("core.confirm.trash".to_owned(), SettingValue::Text("no".to_owned()))].into();
        let store = MemorySettingsStore::with(StoredSettings { values });
        let operations = asking_operations(vec![trash()]);
        let (setup, _reports) = operating_with(store, &operations, Vec::new());
        let (_, shown) = request(&setup);
        assert_eq!(shown, trash().view(shown.id));
    }

    #[test]
    fn a_skipped_question_whose_field_is_refused_is_shown() {
        let operations = asking_operations(vec![copy_to("")]);
        let (setup, _reports) = operating_with(switched_off(&["core.confirm.copy"]), &operations, Vec::new());
        let (_, shown) = request(&setup);
        assert_eq!(shown, copy_to("").view(shown.id));
    }

    #[test]
    fn a_module_delete_question_is_refused_with_the_trash_off() {
        let (module, reports) = Asking::new(vec![trash()]);
        let setup = engine_with_settings(TREE, vec![Box::new(module)], switched_off(&["core.confirm.trash"]));
        wait_both_ready(&setup);
        setup.engine.run_action(&Asking::action(), PanelId::Left).unwrap();
        let seen = events_until(&setup.events, is_failed);
        assert!(!seen.iter().any(is_question), "{seen:?}");
        let Some(Event::ActionFailed { reason, .. }) = seen.last() else { unreachable!("the run fails") };
        assert_eq!(reason.key().as_str(), "core.module.failed");
        assert!(matches!(reports.recv().unwrap(), Err(ModuleError::Failed { .. })));
    }

    #[test]
    fn an_answer_to_no_question_is_unknown() {
        let (setup, _reports) = asking(Vec::new());
        let refused = confirm(&setup, QuestionId::new(1), Vec::new()).unwrap_err();
        assert_eq!(refused, CommandError::UnknownQuestion { question: QuestionId::new(1) });
        assert_eq!(refused.refusal().code, "unknown-question");
    }

    #[test]
    fn a_double_answer_is_unknown() {
        let (setup, _reports) = asking(vec![name_form()]);
        let shown = ask(&setup);
        confirm(&setup, shown.id, vec![name("Photos")]).unwrap();
        let seen = events_until(&setup.events, is_shown);
        assert_eq!(
            confirm(&setup, shown.id, vec![name("Photos")]),
            Err(CommandError::UnknownQuestion { question: shown.id })
        );
        let closed = seen.iter().filter(|event| matches!(event, Event::QuestionClosed { .. })).count();
        assert_eq!(closed, 1);
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_refused_field_keeps_the_question_shown() {
        let (setup, _reports) = asking(vec![name_form()]);
        let shown = ask(&setup);
        let refused = confirm(&setup, shown.id, vec![name("")]).unwrap_err();
        let CommandError::InvalidFields { problems } = &refused else { unreachable!("{refused:?}") };
        assert_eq!(problems.len(), 1);
        let refusal = refused.refusal();
        assert_eq!(refusal.code, "invalid-fields");
        assert_eq!(refusal.fields.iter().map(|problem| problem.field.as_str()).collect::<Vec<_>>(), ["name"]);
        assert_eq!(setup.engine.snapshot().unwrap().question, Some(shown));
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn cancel_ends_the_action_with_nothing_shown() {
        let (setup, reports) = asking(vec![name_form()]);
        let shown = ask(&setup);
        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        assert!(matches!(reports.recv().unwrap(), Err(ModuleError::Cancelled)));

        run_when_free(&setup);
        let seen = events_until(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));
        assert!(matches!(seen.first(), Some(Event::QuestionClosed { question }) if *question == shown.id), "{seen:?}");
        assert!(!seen.iter().any(|event| is_shown(event) || is_failed(event)), "{seen:?}");
    }

    #[test]
    fn shutdown_wakes_a_waiting_action() {
        let (setup, reports) = asking(vec![name_form()]);
        ask(&setup);
        setup.engine.shutdown();
        assert!(matches!(reports.recv().unwrap(), Err(ModuleError::Cancelled)));
    }

    #[test]
    fn cancel_ends_the_operation_with_its_done_part() {
        let operations = asking_operations(vec![conflict(false)]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let (running, shown) = request(&setup);

        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        let (seen, outcome) = until_finished(&setup);
        assert!(closed(&seen, shown.id), "{seen:?}");
        assert_eq!(outcome, OperationOutcome::Cancelled { report: report(2) });
        assert_eq!(operations.replies(), []);
        assert_eq!(setup.engine.cancel_operation(running), Err(CommandError::NotRunning { operation: running }));
    }

    #[test]
    fn cancel_operation_closes_its_question() {
        let operations = asking_operations(vec![trash()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let (running, shown) = request(&setup);

        setup.engine.cancel_operation(running).unwrap();
        let (seen, outcome) = until_finished(&setup);
        assert!(closed(&seen, shown.id), "{seen:?}");
        assert_eq!(outcome, OperationOutcome::Cancelled { report: report(2) });
        let late = confirm(&setup, shown.id, Vec::new()).unwrap_err();
        assert_eq!(late.refusal().code, "unknown-question");
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }

    #[test]
    fn a_zone_gone_closes_its_question() {
        let operations = asking_operations(vec![trash()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let key = ZoneKey::new("/stick");
        let info = ZoneInfo {
            key: key.clone(),
            kind: ZoneKind::Volume,
            name: "Stick".to_owned(),
            root: "/stick".into(),
            space: None,
            state: ZoneState::Ready,
            parts: None,
            epoch: 0,
            volume: None,
        };
        let stick = FakeFolderSource::new(Path::new("/stick"), &[Node::File("a.txt", 1)]).unwrap();
        setup.zones.add(info, Arc::new(stick));
        let Event::ZonesChanged { zones } = next_event(&setup.events, |e| matches!(e, Event::ZonesChanged { .. }))
        else {
            unreachable!("only zones are awaited")
        };
        let volume = zones.iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id;
        setup.engine.open_zone(PanelId::Left, volume).unwrap();
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.zone == volume && view.listing == commander_core::ListingState::Ready),
        );
        let (_, shown) = request(&setup);

        setup.zones.remove(&key);
        let (seen, outcome) = until_finished(&setup);
        assert!(closed(&seen, shown.id), "{seen:?}");
        assert_eq!(outcome, OperationOutcome::Failed { reason: core_text(OPERATION_ZONE_GONE), report: report(2) });
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }

    #[test]
    fn shutdown_wakes_a_waiting_operation() {
        let operations = asking_operations(vec![trash()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        request(&setup);

        setup.engine.shutdown();
        assert_eq!(setup.events.try_iter().collect::<Vec<_>>(), []);
        assert_eq!(operations.replies(), []);
    }

    #[test]
    fn an_answer_after_cancel_is_unknown() {
        let operations = asking_operations(vec![trash()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let (_, shown) = request(&setup);

        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, Vec::new()).unwrap();
        let late = confirm(&setup, shown.id, Vec::new()).unwrap_err();
        assert_eq!(late.refusal().code, "unknown-question");
        let (seen, outcome) = until_finished(&setup);
        assert_eq!(outcome, OperationOutcome::Cancelled { report: report(2) });
        assert_eq!(seen.iter().filter(|event| matches!(event, Event::QuestionClosed { .. })).count(), 1);
        // The end lists both panels (both show the folder it touched) again; nothing else follows.
        wait_both_ready(&setup);
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn no_event_carries_a_secret() {
        let password = field("password", "ask.form.password", FieldKind::Secret);
        let (setup, reports) = asking(vec![form(vec![required_name(), password])]);
        let shown = ask(&setup);
        let canary = || value("password", FieldValue::Secret(Secret::new(CANARY.to_owned())));

        let refused = confirm(&setup, shown.id, vec![name(""), canary()]).unwrap_err();
        let refusal = refused.refusal();
        let snapshot = serde_json::to_string(&setup.engine.snapshot().unwrap()).unwrap();
        confirm(&setup, shown.id, vec![name("Photos"), canary()]).unwrap();
        let seen = events_until(&setup.events, is_shown);

        let mut written = vec![
            serde_json::to_string(&refusal).unwrap(),
            format!("{refusal:?}"),
            format!("{refused:?}"),
            snapshot,
            serde_json::to_string(&setup.engine.snapshot().unwrap()).unwrap(),
        ];
        written.extend(seen.iter().map(|event| serde_json::to_string(event).unwrap()));
        for text in &written {
            assert!(!text.contains(CANARY), "{text}");
        }
        let reply = reports.recv().unwrap().unwrap();
        assert_eq!(reply.values.secret("password").map(Secret::expose), Some(CANARY));
    }
}

mod positive {
    use super::*;

    #[test]
    fn ask_quit_shows_the_quit_question() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        let question = quit_shown(&setup);
        assert_eq!(question, quit_question().view(question.id));
        assert_eq!(setup.engine.snapshot().unwrap().question, Some(question));
    }

    #[test]
    fn quit_sends_quit_confirmed() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        let question = quit_shown(&setup);
        setup.engine.answer_question(question.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
        let seen = events_until(&setup.events, |event| matches!(event, Event::QuitConfirmed));
        assert!(seen.contains(&Event::QuestionClosed { question: question.id }), "{seen:?}");
    }

    #[test]
    fn a_module_asks_and_gets_its_values() {
        let options = [("one", "ask.form.first"), ("two", "ask.form.second")]
            .map(|(value, label)| ChoiceOption { value: value.to_owned(), label: text(label) });
        let kind =
            field("kind", "ask.form.kind", FieldKind::Choice { options: options.to_vec(), selected: "one".into() });
        let flag = field("flag", "ask.form.flag", FieldKind::Check { on: false });
        let (setup, reports) = asking(vec![form(vec![required_name(), kind, flag])]);
        let shown = ask(&setup);

        let values = vec![
            name("Photos"),
            value("kind", FieldValue::Choice("two".into())),
            value("flag", FieldValue::Check(true)),
        ];
        confirm(&setup, shown.id, values).unwrap();
        let reply = reports.recv().unwrap().unwrap();
        assert_eq!(reply.answer, AnswerKey::Confirm);
        assert_eq!(
            (reply.values.text("name"), reply.values.choice("kind"), reply.values.check("flag")),
            (Some("Photos"), Some("two"), Some(true))
        );

        let seen = events_until(&setup.events, is_shown);
        let order: Vec<&Event> = seen.iter().filter(|event| is_question(event) || is_shown(event)).collect();
        assert!(
            matches!(order.as_slice(), [Event::QuestionClosed { question }, Event::ModuleShows { .. }] if *question == shown.id),
            "{order:?}"
        );
    }

    #[test]
    fn the_snapshot_holds_the_shown_question() {
        let (setup, _reports) = asking(vec![name_form()]);
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
        let shown = ask(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().question, Some(shown.clone()));
        confirm(&setup, shown.id, vec![name("Photos")]).unwrap();
        events_until(&setup.events, is_shown);
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }

    #[test]
    fn a_second_module_question_waits_for_the_first() {
        let (setup, reports) = asking(vec![name_form(), name_form()]);
        let first = ask(&setup);
        assert_eq!(first.id, QuestionId::new(1));
        confirm(&setup, first.id, vec![name("One")]).unwrap();
        let seen = events_until(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));
        assert!(matches!(seen.first(), Some(Event::QuestionClosed { question }) if *question == first.id));
        let Some(Event::QuestionAsked { question: second }) = seen.last() else { unreachable!("the second is asked") };
        assert_eq!(second.id, QuestionId::new(2));

        confirm(&setup, second.id, vec![name("Two")]).unwrap();
        let replies: Vec<Asked> = vec![reports.recv().unwrap(), reports.recv().unwrap()];
        let names: Vec<Option<String>> =
            replies.into_iter().map(|reply| reply.unwrap().values.text("name").map(str::to_owned)).collect();
        assert_eq!(names, [Some("One".to_owned()), Some("Two".to_owned())]);
    }

    #[test]
    fn an_operation_waits_for_its_answer() {
        let operations = asking_operations(vec![trash()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let (_, shown) = request(&setup);
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().question, Some(shown.clone()));

        confirm(&setup, shown.id, Vec::new()).unwrap();
        let (seen, outcome) = until_finished(&setup);
        assert!(matches!(seen.first(), Some(Event::QuestionClosed { question }) if *question == shown.id), "{seen:?}");
        assert_eq!(outcome, OperationOutcome::Done { report: report(0) });
        let replies = operations.replies();
        assert_eq!(replies.iter().map(|reply| reply.answer).collect::<Vec<_>>(), [AnswerKey::Confirm]);
    }

    #[test]
    fn an_answer_for_all_reaches_the_run() {
        let operations = asking_operations(vec![conflict(true)]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let (_, shown) = request(&setup);

        setup.engine.answer_question(shown.id, AnswerKey::KeepBoth, true, Vec::new()).unwrap();
        until_finished(&setup);
        let replies = operations.replies();
        assert_eq!(
            replies.iter().map(|reply| (reply.answer, reply.for_all)).collect::<Vec<_>>(),
            [(AnswerKey::KeepBoth, true)]
        );
    }

    #[test]
    fn a_skippable_confirmation_turned_off_is_answered_without_showing() {
        let baseline = asking_operations(vec![conflict(false)]);
        let (reference, _reports) = operating(&baseline, Vec::new());
        let (_, first_id) = request(&reference);

        let operations = asking_operations(vec![trash(), conflict(false)]);
        let (setup, _reports) = operating_with(switched_off(&["core.confirm.trash"]), &operations, Vec::new());
        let (_, shown) = request(&setup);
        assert_eq!(shown, conflict(false).view(shown.id));
        assert_eq!(shown.id, first_id.id);
        setup.engine.answer_question(shown.id, AnswerKey::Skip, false, Vec::new()).unwrap();
        let (seen, _) = until_finished(&setup);
        assert_eq!(seen.iter().filter(|event| matches!(event, Event::QuestionAsked { .. })).count(), 0, "{seen:?}");
        let replies = operations.replies();
        assert_eq!(replies.iter().map(|reply| reply.answer).collect::<Vec<_>>(), [AnswerKey::Confirm, AnswerKey::Skip]);
    }

    #[test]
    fn a_skipped_copy_keeps_its_destination() {
        let operations = asking_operations(vec![copy_to("/disk/out")]);
        let (setup, _reports) = operating_with(switched_off(&["core.confirm.copy"]), &operations, Vec::new());
        setup.engine.run_action(&Requesting::action(), PanelId::Left).unwrap();
        let (_, outcome) = until_finished(&setup);
        assert!(matches!(outcome, OperationOutcome::Done { .. }), "{outcome:?}");
        let replies = operations.replies();
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].answer, AnswerKey::Confirm);
        assert_eq!(replies[0].values.text("destination"), Some("/disk/out"));
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }

    #[test]
    fn turning_a_confirmation_back_on_asks_again() {
        let operations = asking_operations(vec![trash()]);
        let (setup, _reports) = operating_with(switched_off(&["core.confirm.trash"]), &operations, Vec::new());
        let on = SettingUpdate { key: "core.confirm.trash".to_owned(), value: SettingValue::Toggle(true) };
        setup.engine.update_setting(on).unwrap();
        let (_, shown) = request(&setup);
        assert_eq!(shown, trash().view(shown.id));
    }
}
