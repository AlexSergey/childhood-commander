//! The window's questions: one shown, the rest waiting in the order asked, and the port a run asks through.

use std::collections::VecDeque;
use std::sync::Weak;
use std::sync::mpsc::{self, SyncSender};

use commander_core::{
    ActionId, AnswerKey, AskedBy, CancelToken, CommandError, Confirmation, Event, FieldAnswer, OperationId, Question,
    QuestionId, QuestionView, Questions, Reply, Unanswered, UserCommandId, module_may_ask,
};

use crate::compare::CompareAsk;
use crate::engine::Inner;
use crate::lists::SaveAsk;
use crate::masks::MaskAsk;
use crate::navigation::FilterMaskAsk;
use crate::navigation::favourites::FavouriteAsk;
use crate::navigation::go_to::GoToAsk;
use crate::viewer::AddressAsk;

/// Who waits on a question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Asker {
    /// The running operation.
    Operation(OperationId),
    /// A module's running action.
    Action(ActionId),
    /// The engine itself: the mask dialog, answered under the lock.
    Mask(MaskAsk),
    /// The engine itself: the mask filter's dialog, answered under the lock.
    FilterMask(FilterMaskAsk),
    /// The engine itself: the compare form, answered under the lock.
    Compare(CompareAsk),
    /// The engine itself: the quit question, answered under the lock.
    Quit,
    /// A user command's run: its asked texts and its program question.
    Program(UserCommandId),
    /// The engine itself: the save form, answered under the lock.
    SaveList(SaveAsk),
    /// The engine itself: Go to folder, answered under the lock.
    GoTo(GoToAsk),
    /// The engine itself: the favourite's name dialog, answered under the lock.
    Favourite(FavouriteAsk),
    /// The viewer, before the browser opens an address of the file shown: answered under the lock.
    OpenAddress(AddressAsk),
}

impl Asker {
    /// What the rule knows of it. `Mask`, `FilterMask`, `Compare`, `SaveList`, `GoTo` → `Dialog`; `Favourite` →
    /// `Favourites`; `OpenAddress` → `Viewer`.
    pub(crate) fn asked_by(&self) -> AskedBy {
        match self {
            Asker::Operation(_) => AskedBy::Operation,
            Asker::Action(_) => AskedBy::Action,
            Asker::Mask(_) | Asker::FilterMask(_) | Asker::Compare(_) | Asker::SaveList(_) | Asker::GoTo(_) => {
                AskedBy::Dialog
            }
            Asker::Program(_) => AskedBy::Program,
            Asker::Quit => AskedBy::Quit,
            Asker::Favourite(_) => AskedBy::Favourites,
            Asker::OpenAddress(_) => AskedBy::Viewer,
        }
    }
}

/// A question asked and not yet ended: the asker's thread waits on the other end of `reply`; none waits on the
/// engine's own question.
#[derive(Debug)]
pub(crate) struct Pending {
    id: QuestionId,
    asker: Asker,
    question: Question,
    reply: Option<SyncSender<Result<Reply, Unanswered>>>,
}

impl Pending {
    /// `question` asked by `asker` under `id`; its answer goes to `reply`.
    pub(crate) fn new(
        id: QuestionId,
        asker: Asker,
        question: Question,
        reply: SyncSender<Result<Reply, Unanswered>>,
    ) -> Pending {
        Pending { id, asker, question, reply: Some(reply) }
    }

    /// A question of the engine's own, answered under the lock: no one to wake.
    pub(crate) fn own(id: QuestionId, asker: Asker, question: Question) -> Pending {
        Pending { id, asker, question, reply: None }
    }

    /// Wakes the asker, if a thread waits. The channel holds one message and gets at most one, so this never blocks;
    /// an asker gone (its thread ended) needs no answer.
    fn wake(self, answer: Result<Reply, Unanswered>) -> Asker {
        if let Some(reply) = self.reply {
            let _ = reply.send(answer);
        }
        self.asker
    }

    fn asked(&self) -> Event {
        Event::QuestionAsked { question: Box::new(self.question.view(self.id)) }
    }
}

/// An accepted answer whose asker is not woken yet, so the engine can cancel a cancelled asker's run first.
#[must_use = "the asker waits until it is woken"]
#[derive(Debug)]
pub(crate) struct Answered {
    pending: Pending,
    woken: Result<Reply, Unanswered>,
}

impl Answered {
    /// Who asked.
    pub(crate) fn asker(&self) -> &Asker {
        &self.pending.asker
    }

    /// The accepted reply; `None` for Cancel.
    pub(crate) fn reply(&self) -> Option<&Reply> {
        self.woken.as_ref().ok()
    }

    /// Wakes the asker with the answer; returns who it was.
    pub(crate) fn wake(self) -> Asker {
        self.pending.wake(self.woken)
    }
}

/// One window's questions: one shown, the rest waiting in the order asked.
#[derive(Debug, Default)]
pub(crate) struct QuestionQueue {
    shown: Option<Pending>,
    waiting: VecDeque<Pending>,
}

impl QuestionQueue {
    /// Shown at once when none is: `Some(QuestionAsked)`; else waits, `None`.
    pub(crate) fn push(&mut self, pending: Pending) -> Option<Event> {
        if self.shown.is_some() {
            self.waiting.push_back(pending);
            return None;
        }
        let asked = pending.asked();
        self.shown = Some(pending);
        Some(asked)
    }

    /// `UnknownQuestion` unless `id` is the shown one; `Question::check`'s refusal as `BadAnswer` or `InvalidFields`,
    /// the question kept; else the question ends, its asker not woken yet (`Answered`: Cancel wakes it
    /// `Err(Cancelled)`, any other answer `Ok(reply)`), and `[QuestionClosed, QuestionAsked of the next]`.
    pub(crate) fn answer(
        &mut self,
        id: QuestionId,
        answer: AnswerKey,
        for_all: bool,
        values: Vec<FieldAnswer>,
    ) -> Result<(Answered, Vec<Event>), CommandError> {
        let shown = match self.shown.take() {
            Some(shown) if shown.id == id => shown,
            other => {
                self.shown = other;
                return Err(CommandError::UnknownQuestion { question: id });
            }
        };
        let reply = match shown.question.check(answer, for_all, values) {
            Ok(reply) => reply,
            Err(refused) => {
                self.shown = Some(shown);
                return Err(refused.into());
            }
        };
        let woken = if reply.answer == AnswerKey::Cancel { Err(Unanswered::Cancelled) } else { Ok(reply) };
        Ok((Answered { pending: shown, woken }, self.closed(id)))
    }

    /// Wakes every question of `asker` with `Cancelled` and drops it; `[QuestionClosed, QuestionAsked of the next]`
    /// when its question was the shown one, nothing for a waiting one.
    pub(crate) fn purge(&mut self, asker: &Asker) -> Vec<Event> {
        let (purged, kept): (VecDeque<Pending>, VecDeque<Pending>) =
            self.waiting.drain(..).partition(|pending| pending.asker == *asker);
        self.waiting = kept;
        for pending in purged {
            pending.wake(Err(Unanswered::Cancelled));
        }
        let shown = match self.shown.take() {
            Some(shown) if shown.asker == *asker => shown,
            other => {
                self.shown = other;
                return Vec::new();
            }
        };
        let id = shown.id;
        shown.wake(Err(Unanswered::Cancelled));
        self.closed(id)
    }

    /// After the shown question `id` ended: `QuestionClosed`, and the next one's `QuestionAsked` as it is shown.
    fn closed(&mut self, id: QuestionId) -> Vec<Event> {
        let mut events = vec![Event::QuestionClosed { question: id }];
        if let Some(next) = self.waiting.pop_front() {
            events.extend(self.push(next));
        }
        events
    }

    /// Wakes every question with `ShutDown` and empties the queue; no event.
    pub(crate) fn shut_down(&mut self) {
        for pending in self.shown.take().into_iter().chain(self.waiting.drain(..)) {
            pending.wake(Err(Unanswered::ShutDown));
        }
    }

    /// Whether a question of `asker` is shown or waiting.
    pub(crate) fn holds(&self, asker: &Asker) -> bool {
        self.shown.iter().chain(&self.waiting).any(|pending| pending.asker == *asker)
    }

    /// The address asked about, whether its question is shown or waits: there is one at most.
    pub(crate) fn address_asked(&self) -> Option<&AddressAsk> {
        self.shown.iter().chain(&self.waiting).find_map(|pending| match &pending.asker {
            Asker::OpenAddress(ask) => Some(ask),
            _ => None,
        })
    }

    /// How many questions wait behind the shown one.
    #[cfg(test)]
    pub(crate) fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// The shown question, its id and its asker.
    pub(crate) fn shown(&self) -> Option<(QuestionId, &Question, &Asker)> {
        self.shown.as_ref().map(|shown| (shown.id, &shown.question, &shown.asker))
    }

    /// The question shown now, if any.
    pub(crate) fn view(&self) -> Option<QuestionView> {
        self.shown.as_ref().map(|shown| shown.question.view(shown.id))
    }
}

/// The port the engine hands a run.
pub(crate) struct EngineQuestions {
    inner: Weak<Inner>,
    asker: Asker,
    cancel: CancelToken,
}

impl EngineQuestions {
    /// The port of `asker`'s run, whose token is `cancel`.
    pub(crate) fn new(inner: Weak<Inner>, asker: Asker, cancel: CancelToken) -> EngineQuestions {
        EngineQuestions { inner, asker, cancel }
    }

    /// Whether the asker may ask `question`: an operation and a user command's run ask any (the run's questions are
    /// the core's own); an action only a form whose texts are its module's own; the engine never asks through a port.
    fn may_ask(&self, question: &Question) -> bool {
        match &self.asker {
            Asker::Operation(_) | Asker::Program(_) => true,
            Asker::Action(action) => module_may_ask(action.module(), question),
            Asker::Mask(_)
            | Asker::FilterMask(_)
            | Asker::Compare(_)
            | Asker::Quit
            | Asker::SaveList(_)
            | Asker::GoTo(_)
            | Asker::Favourite(_)
            | Asker::OpenAddress(_) => false,
        }
    }
}

impl Questions for EngineQuestions {
    fn ask(&self, question: Question) -> Result<Reply, Unanswered> {
        let Some(inner) = self.inner.upgrade() else {
            return Err(Unanswered::ShutDown);
        };
        let answered = {
            let mut state = inner.state.lock_lenient();
            if state.shut_down {
                return Err(Unanswered::ShutDown);
            }
            if self.cancel.is_cancelled() {
                return Err(Unanswered::Cancelled);
            }
            if !self.may_ask(&question) {
                return Err(Unanswered::Refused);
            }
            if state.agent.session.is_none()
                && let Some(setting) = question.confirmation().and_then(Confirmation::setting)
                && !state.settings.confirms(setting)
                && let Ok(reply) = question.check(AnswerKey::Confirm, false, Vec::new())
            {
                return Ok(reply);
            }
            let id = QuestionId::new(state.question_ids.next().map_err(|_| Unanswered::Refused)?);
            let (reply, answered) = mpsc::sync_channel(1);
            if let Some(asked) = state.questions.push(Pending::new(id, self.asker.clone(), question, reply)) {
                state.queue(asked);
            }
            answered
        };
        inner.send_events();
        drop(inner);
        // A closed channel: the engine is gone.
        answered.recv().unwrap_or(Err(Unanswered::ShutDown))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, TryRecvError, channel};

    use commander_core::{
        CancelToken, CompareOptions, DeleteMode, Field, FieldId, FieldKind, FieldValue, Location, MASK_FIELD,
        MODULE_FAILED, MaskMode, ModuleError, OperationId, PanelId, Selection, Text, TextKey, TextRule, ZoneId,
        compare_question, core_text, delete_question, form_question, mask_question, save_question,
    };
    use commander_testing::Node;

    use super::*;
    use crate::ids::IdCounter;
    use crate::masks::MaskAsk;
    use crate::testing::{TestModule, descriptor, engine_on, next_event};

    type Answered = Receiver<Result<Reply, Unanswered>>;

    fn text(key: &str) -> Text {
        Text::new(TextKey::new(key).unwrap())
    }

    fn name_form() -> Question {
        let kind = FieldKind::Text {
            value: String::new(),
            placeholder: None,
            select: Selection::End,
            rule: TextRule::Required,
            suggestions: Vec::new(),
        };
        let name = Field { id: FieldId::new("name").unwrap(), label: text("demo.form.name"), hint: None, kind };
        form_question(text("demo.form.title"), None, vec![name], text("demo.form.confirm")).unwrap()
    }

    fn trash() -> Question {
        delete_question(DeleteMode::Trash, 1, None, vec!["a".to_owned()])
    }

    fn asker(name: &str) -> Asker {
        Asker::Action(ActionId::parse(&format!("demo.{name}")).unwrap())
    }

    fn mask_asker() -> Asker {
        let folder = Location { zone: ZoneId::new(1), path: "/root".into() };
        Asker::Mask(MaskAsk { panel: PanelId::Left, mode: MaskMode::Add, folder })
    }

    /// Pushes `question` under `id` for `asker`; returns the event and the asker's end of the channel.
    fn push(queue: &mut QuestionQueue, id: u32, asker: Asker, question: Question) -> (Option<Event>, Answered) {
        let (reply, answered) = mpsc::sync_channel(1);
        (queue.push(Pending::new(QuestionId::new(id), asker, question, reply)), answered)
    }

    fn name(value: &str) -> Vec<FieldAnswer> {
        vec![FieldAnswer { field: FieldId::new("name").unwrap(), value: FieldValue::Text(value.to_owned()) }]
    }

    fn asked(id: u32, question: &Question) -> Event {
        Event::QuestionAsked { question: Box::new(question.view(QuestionId::new(id))) }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_answer_to_a_waiting_question_is_unknown() {
            let mut queue = QuestionQueue::default();
            let _first = push(&mut queue, 1, asker("a"), trash());
            let (_, waiting) = push(&mut queue, 2, asker("b"), trash());
            assert_eq!(
                queue.answer(QuestionId::new(2), AnswerKey::Confirm, false, Vec::new()).unwrap_err(),
                CommandError::UnknownQuestion { question: QuestionId::new(2) }
            );
            assert_eq!(waiting.try_recv(), Err(TryRecvError::Empty));
            assert_eq!(queue.view().map(|view| view.id), Some(QuestionId::new(1)));
        }

        #[test]
        fn an_answer_twice_is_unknown() {
            let mut queue = QuestionQueue::default();
            let _shown = push(&mut queue, 1, asker("a"), trash());
            let _ = queue.answer(QuestionId::new(1), AnswerKey::Confirm, false, Vec::new()).unwrap().0.wake();
            assert_eq!(
                queue.answer(QuestionId::new(1), AnswerKey::Confirm, false, Vec::new()).unwrap_err(),
                CommandError::UnknownQuestion { question: QuestionId::new(1) }
            );
        }

        #[test]
        fn a_refused_answer_keeps_the_question_shown_and_sends_nothing() {
            let mut queue = QuestionQueue::default();
            let (_, answered) = push(&mut queue, 1, asker("a"), name_form());
            let refused = queue.answer(QuestionId::new(1), AnswerKey::Confirm, false, name("")).unwrap_err();
            let CommandError::InvalidFields { problems } = refused else { unreachable!("{refused:?}") };
            assert_eq!(problems.iter().map(|problem| problem.field.as_str()).collect::<Vec<_>>(), ["name"]);
            assert_eq!(queue.view(), Some(name_form().view(QuestionId::new(1))));
            assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));
        }

        #[test]
        fn an_answer_not_offered_is_a_bad_answer() {
            let mut queue = QuestionQueue::default();
            let (_, answered) = push(&mut queue, 1, asker("a"), trash());
            assert_eq!(
                queue.answer(QuestionId::new(1), AnswerKey::Replace, false, Vec::new()).unwrap_err(),
                CommandError::BadAnswer
            );
            assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));
            assert!(queue.view().is_some());
        }

        #[test]
        fn an_own_question_cancelled_has_no_reply_and_wakes_no_one() {
            let mut queue = QuestionQueue::default();
            let _ =
                queue.push(Pending::own(QuestionId::new(1), mask_asker(), mask_question(MaskMode::Add, "*.jpg", &[])));
            let (answered, events) = queue.answer(QuestionId::new(1), AnswerKey::Cancel, false, Vec::new()).unwrap();
            assert_eq!(answered.reply(), None);
            assert_eq!(answered.wake(), mask_asker());
            assert_eq!(events, [Event::QuestionClosed { question: QuestionId::new(1) }]);
        }

        #[test]
        fn a_compare_question_is_never_a_modules() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let folder = Location { zone: ZoneId::new(1), path: "/root".into() };
            let ask = CompareAsk { left: folder.clone(), right: folder };
            let questions =
                EngineQuestions::new(Arc::downgrade(setup.engine.inner()), Asker::Compare(ask), CancelToken::new());
            assert_eq!(questions.ask(compare_question(CompareOptions::default())), Err(Unanswered::Refused));
        }

        #[test]
        fn a_save_question_is_never_a_modules() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let folder = Location { zone: ZoneId::new(1), path: "/root".into() };
            let ask = SaveAsk { panel: PanelId::Left, folder };
            let questions =
                EngineQuestions::new(Arc::downgrade(setup.engine.inner()), Asker::SaveList(ask), CancelToken::new());
            assert_eq!(questions.ask(save_question()), Err(Unanswered::Refused));
        }

        #[test]
        fn an_exhausted_question_counter_refuses_the_question() {
            let (sent, got) = channel();
            let module = TestModule::with_run(descriptor("demo", &[("demo.ask", None)]), move |_, _, cx, _| {
                let asked = cx.questions.ask(name_form());
                let refused = asked == Err(Unanswered::Refused);
                let _ = sent.send(asked);
                if refused { Err(ModuleError::Failed { reason: core_text(MODULE_FAILED) }) } else { Ok(()) }
            });
            let setup = engine_on(&[Node::Folder("home")], vec![Box::new(module)]);
            setup.engine.inner().state.lock_lenient().question_ids = IdCounter::starting_at(u32::MAX);
            setup.engine.run_action(&ActionId::parse("demo.ask").unwrap(), PanelId::Left).unwrap();
            assert_eq!(got.recv().unwrap(), Err(Unanswered::Refused));
            let failed = next_event(&setup.events, |event| matches!(event, Event::ActionFailed { .. }));
            let Event::ActionFailed { reason, .. } = failed else { unreachable!("only failures are awaited") };
            assert_eq!(reason, core_text(MODULE_FAILED));
            assert_eq!(setup.engine.snapshot().unwrap().question, None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_second_question_waits_and_is_shown_next() {
            let mut queue = QuestionQueue::default();
            let (first_event, first) = push(&mut queue, 1, asker("a"), trash());
            assert_eq!(first_event, Some(asked(1, &trash())));
            let (second_event, second) = push(&mut queue, 2, asker("b"), name_form());
            assert_eq!(second_event, None);

            let (answered, events) = queue.answer(QuestionId::new(1), AnswerKey::Confirm, false, Vec::new()).unwrap();
            assert_eq!(answered.wake(), asker("a"));
            assert_eq!(events, [Event::QuestionClosed { question: QuestionId::new(1) }, asked(2, &name_form())]);
            assert_eq!(first.try_recv().unwrap().unwrap().answer, AnswerKey::Confirm);
            assert_eq!(second.try_recv(), Err(TryRecvError::Empty));

            let (answered, events) = queue.answer(QuestionId::new(2), AnswerKey::Confirm, false, name("x")).unwrap();
            assert_eq!(answered.wake(), asker("b"));
            assert_eq!(events, [Event::QuestionClosed { question: QuestionId::new(2) }]);
            assert_eq!(second.try_recv().unwrap().unwrap().values.text("name"), Some("x"));
            assert_eq!(queue.view(), None);
        }

        #[test]
        fn cancel_wakes_the_asker_cancelled() {
            let mut queue = QuestionQueue::default();
            let (_, answered) = push(&mut queue, 1, asker("a"), name_form());
            let (accepted, events) = queue.answer(QuestionId::new(1), AnswerKey::Cancel, false, Vec::new()).unwrap();
            assert_eq!(answered.try_recv(), Err(TryRecvError::Empty));
            assert_eq!(accepted.wake(), asker("a"));
            assert_eq!(events, [Event::QuestionClosed { question: QuestionId::new(1) }]);
            assert_eq!(answered.try_recv(), Ok(Err(Unanswered::Cancelled)));
        }

        #[test]
        fn shut_down_wakes_every_asker() {
            let mut queue = QuestionQueue::default();
            let (_, shown) = push(&mut queue, 1, asker("a"), trash());
            let (_, waiting) = push(&mut queue, 2, asker("b"), trash());
            queue.shut_down();
            assert_eq!(shown.try_recv(), Ok(Err(Unanswered::ShutDown)));
            assert_eq!(waiting.try_recv(), Ok(Err(Unanswered::ShutDown)));
            assert_eq!(queue.view(), None);
            assert_eq!(
                queue.answer(QuestionId::new(2), AnswerKey::Confirm, false, Vec::new()).unwrap_err(),
                CommandError::UnknownQuestion { question: QuestionId::new(2) }
            );
        }

        #[test]
        fn purge_wakes_only_its_asker() {
            let mut queue = QuestionQueue::default();
            let operation = Asker::Operation(OperationId::new(1));
            let (_, shown) = push(&mut queue, 1, operation.clone(), trash());
            let (_, waiting) = push(&mut queue, 2, asker("a"), name_form());

            let events = queue.purge(&operation);
            assert_eq!(events, [Event::QuestionClosed { question: QuestionId::new(1) }, asked(2, &name_form())]);
            assert_eq!(shown.try_recv(), Ok(Err(Unanswered::Cancelled)));
            assert_eq!(waiting.try_recv(), Err(TryRecvError::Empty));
            assert_eq!(queue.view(), Some(name_form().view(QuestionId::new(2))));
        }

        #[test]
        fn purging_a_waiting_question_sends_nothing() {
            let mut queue = QuestionQueue::default();
            let operation = Asker::Operation(OperationId::new(1));
            let (_, shown) = push(&mut queue, 1, asker("a"), name_form());
            let (_, waiting) = push(&mut queue, 2, operation.clone(), trash());

            assert_eq!(queue.purge(&operation), []);
            assert_eq!(waiting.try_recv(), Ok(Err(Unanswered::Cancelled)));
            assert_eq!(shown.try_recv(), Err(TryRecvError::Empty));
            assert_eq!(queue.view(), Some(name_form().view(QuestionId::new(1))));
            let (answered, events) = queue.answer(QuestionId::new(1), AnswerKey::Confirm, false, name("x")).unwrap();
            assert_eq!(answered.wake(), asker("a"));
            assert_eq!(events, [Event::QuestionClosed { question: QuestionId::new(1) }]);
        }

        #[test]
        fn an_own_question_answered_gives_its_reply() {
            let mut queue = QuestionQueue::default();
            let question = mask_question(MaskMode::Remove, "*.jpg", &[]);
            let _ = queue.push(Pending::own(QuestionId::new(1), mask_asker(), question.clone()));
            let (answered, _) = queue.answer(QuestionId::new(1), AnswerKey::Confirm, false, Vec::new()).unwrap();
            let checked = question.check(AnswerKey::Confirm, false, Vec::new()).unwrap();
            assert_eq!(answered.reply(), Some(&checked));
            assert_eq!(answered.reply().and_then(|reply| reply.values.text(MASK_FIELD)), Some("*.jpg"));
            assert_eq!(answered.wake(), mask_asker());
            assert_eq!(queue.view(), None);
        }

        #[test]
        fn view_is_the_shown_question() {
            let mut queue = QuestionQueue::default();
            assert_eq!(queue.view(), None);
            let _shown = push(&mut queue, 7, asker("a"), name_form());
            let _waiting = push(&mut queue, 8, asker("b"), trash());
            assert_eq!(queue.view(), Some(name_form().view(QuestionId::new(7))));
        }
    }
}
