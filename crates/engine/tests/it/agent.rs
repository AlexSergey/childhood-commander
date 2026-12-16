//! An agent's session through the engine's public API: the switch, the session's lines, the agent's answers refused
//! or kept in the report, every confirmation asked while it is connected, and rows read without moving the window.

use commander_core::{
    AGENT_TOOL_OPEN, AgentOutcome, AgentPlace, AgentSessionId, AnswerKey, Answerer, ByteSize, CommandError,
    ConflictPair, EntryKind, Event, ItemFacts, LineKind, OperationOutcome, PanelId, Prefix, Question, QuestionId,
    QuestionView, REPORT_ANSWERED_BY_AGENT, ReportLine, TextArg, conflict_question, core_text,
};
use commander_testing::Node;

use crate::questions::helpers::{
    TREE, asking_operations, name, name_form, next_asked, operating, operating_with, request, run_when_free,
    switched_off, trash, until_finished,
};
use crate::support::{Requesting, Setup, assert_no_event_before_the_barrier, engine_on, next_event, wait_both_ready};

/// Two files named `a.txt` of known sizes: `Replace` is offered, and `Skip`.
fn file_conflict() -> Question {
    let file =
        ItemFacts { name: "a.txt".to_owned(), kind: EntryKind::File, size: Some(ByteSize::new(5)), modified: None };
    conflict_question(&ConflictPair { existing: file.clone(), incoming: file, prefix: Prefix::NotChecked }, false)
}

/// Turns the control on and opens a session in `place`; waits for its `AgentConnected`.
fn connect(setup: &Setup, place: AgentPlace) -> AgentSessionId {
    setup.engine.set_agent_listening(true).unwrap();
    let session = setup.engine.agent_connected(place).unwrap();
    next_event(&setup.events, |event| matches!(event, Event::AgentConnected { .. }));
    session
}

fn as_agent(session: AgentSessionId) -> Answerer {
    Answerer::Agent { session }
}

fn agent_answers(
    setup: &Setup,
    session: AgentSessionId,
    shown: &QuestionView,
    answer: AnswerKey,
) -> Result<(), CommandError> {
    setup.engine.answer_as(as_agent(session), shown.id, answer, false, Vec::new())
}

fn user_answers(setup: &Setup, shown: &QuestionView, answer: AnswerKey) {
    setup.engine.answer_question(shown.id, answer, false, Vec::new()).unwrap();
}

/// The report's line the engine adds for the agent's `answer` to `shown`.
fn answered_line(shown: &QuestionView, answer: AnswerKey) -> ReportLine {
    let label = shown.answers.iter().find(|offered| offered.key == answer).unwrap().label.clone();
    ReportLine {
        kind: LineKind::Note,
        text: core_text(REPORT_ANSWERED_BY_AGENT)
            .with("question", TextArg::List(vec![shown.title.clone()]))
            .with("answer", TextArg::List(vec![label])),
    }
}

fn report_lines(outcome: &OperationOutcome) -> Vec<ReportLine> {
    let OperationOutcome::Done { report } = outcome else { unreachable!("the run ends done: {outcome:?}") };
    report.lines.clone()
}

/// An engine both of whose panels list a home folder of `files` files.
fn engine_over_files(files: usize) -> Setup {
    let names: Vec<String> = (0..files).map(|index| format!("home/file-{index:03}.txt")).collect();
    let tree: Vec<Node<'_>> = names.iter().map(|name| Node::File(name.as_str(), 1)).collect();
    let setup = engine_on(&tree, Vec::new());
    wait_both_ready(&setup);
    setup
}

mod negative {
    use super::*;

    #[test]
    fn a_session_is_refused_while_control_is_off() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        assert_eq!(setup.engine.agent_connected(AgentPlace::RealDisk), Err(CommandError::ControlOff));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().agent, None);
    }

    #[test]
    fn a_second_session_is_refused() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        let first = connect(&setup, AgentPlace::RealDisk);
        assert_eq!(setup.engine.agent_connected(AgentPlace::Sandbox), Err(CommandError::AgentConnected));
        assert_no_event_before_the_barrier(&setup);
        let agent = setup.engine.snapshot().unwrap().agent.unwrap();
        assert_eq!((agent.session, agent.place), (first, AgentPlace::RealDisk));
    }

    #[test]
    fn an_answer_of_an_ended_session_is_refused() {
        let operations = asking_operations(vec![file_conflict()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let session = connect(&setup, AgentPlace::Sandbox);
        let (_, shown) = request(&setup);
        setup.engine.agent_disconnected(session);
        next_event(&setup.events, |event| matches!(event, Event::AgentDisconnected { .. }));

        assert_eq!(agent_answers(&setup, session, &shown, AnswerKey::Skip), Err(CommandError::NoAgent));
        assert_eq!(setup.engine.snapshot().unwrap().question, Some(shown));
    }

    #[test]
    fn an_agents_replace_on_a_real_disk_needs_the_user_and_the_question_stays() {
        let operations = asking_operations(vec![file_conflict()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let session = connect(&setup, AgentPlace::RealDisk);
        let (_, shown) = request(&setup);

        assert_eq!(
            agent_answers(&setup, session, &shown, AnswerKey::Replace),
            Err(CommandError::NeedsTheUser { question: shown.id })
        );
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().question, Some(shown));
        assert_eq!(operations.replies(), []);
    }

    #[test]
    fn a_confirmation_turned_off_is_asked_while_an_agent_is_connected() {
        let operations = asking_operations(vec![trash()]);
        let (setup, _reports) = operating_with(switched_off(&["core.confirm.trash"]), &operations, Vec::new());
        let session = connect(&setup, AgentPlace::RealDisk);
        let (_, shown) = request(&setup);
        assert_eq!(shown, trash().view(shown.id));

        assert_eq!(
            agent_answers(&setup, session, &shown, AnswerKey::Confirm),
            Err(CommandError::NeedsTheUser { question: shown.id })
        );
        assert_eq!(setup.engine.snapshot().unwrap().question, Some(shown));
        assert_eq!(operations.replies(), []);
    }

    #[test]
    fn an_agents_answer_to_a_question_not_shown_is_refused() {
        let operations = asking_operations(vec![file_conflict()]);
        let (setup, _reports) = operating(&operations, vec![name_form()]);
        let session = connect(&setup, AgentPlace::RealDisk);
        let (_, conflict) = request(&setup);
        run_when_free(&setup);
        // The form waits behind the conflict; question ids are given in the order asked. An agent may confirm a form:
        // only that it is not shown refuses it.
        let waiting = QuestionId::new(conflict.id.get() + 1);

        assert_eq!(
            setup.engine.answer_as(as_agent(session), waiting, AnswerKey::Confirm, false, vec![name("One")]),
            Err(CommandError::UnknownQuestion { question: waiting })
        );
        assert_eq!(setup.engine.snapshot().unwrap().question, Some(conflict.clone()));
        user_answers(&setup, &conflict, AnswerKey::Skip);
        assert_eq!(next_asked(&setup), name_form().view(waiting));
    }

    #[test]
    fn agent_may_needs_the_shown_question() {
        let operations = asking_operations(vec![file_conflict()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let before = QuestionId::new(1);
        assert_eq!(
            setup.engine.agent_may(before, AnswerKey::Skip, AgentPlace::Sandbox),
            Err(CommandError::UnknownQuestion { question: before })
        );
        let (_, shown) = request(&setup);
        let other = QuestionId::new(shown.id.get() + 1);

        assert_eq!(
            setup.engine.agent_may(other, AnswerKey::Skip, AgentPlace::Sandbox),
            Err(CommandError::UnknownQuestion { question: other })
        );
        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_question_open_when_the_agent_leaves_stays_the_users() {
        let operations = asking_operations(vec![file_conflict()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let session = connect(&setup, AgentPlace::Sandbox);
        let (_, shown) = request(&setup);
        setup.engine.agent_disconnected(session);
        next_event(&setup.events, |event| matches!(event, Event::AgentDisconnected { .. }));
        assert_eq!(setup.engine.snapshot().unwrap().question, Some(shown.clone()));
        assert_eq!(setup.engine.snapshot().unwrap().agent, None);

        user_answers(&setup, &shown, AnswerKey::Skip);
        let (_, outcome) = until_finished(&setup);
        assert_eq!(report_lines(&outcome), []);
    }

    #[test]
    fn an_operation_runs_on_when_the_agent_leaves() {
        let operations = asking_operations(vec![file_conflict(), file_conflict()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let session = connect(&setup, AgentPlace::RealDisk);
        let (_, first) = request(&setup);
        agent_answers(&setup, session, &first, AnswerKey::Skip).unwrap();
        setup.engine.agent_disconnected(session);
        let second = next_asked(&setup);
        user_answers(&setup, &second, AnswerKey::Skip);

        let (_, outcome) = until_finished(&setup);
        assert_eq!(report_lines(&outcome), [answered_line(&first, AnswerKey::Skip)]);
        let replies = operations.replies();
        assert_eq!(replies.iter().map(|reply| reply.answer).collect::<Vec<_>>(), [AnswerKey::Skip, AnswerKey::Skip]);
    }
}

mod positive {
    use super::*;

    /// The check of "Let an agent control this window" in a `MenuChanged`, when `event` is one.
    fn agent_check(event: &Event) -> Option<bool> {
        let Event::MenuChanged { menu } = event else { return None };
        menu.menus.iter().flat_map(|menu| &menu.items).find_map(|item| match item {
            commander_core::MenuItem::Command {
                command: commander_core::KeyCommand::ToggleAgentControl,
                checked,
                ..
            } => *checked,
            _ => None,
        })
    }

    #[test]
    fn the_switch_tells_the_help_menus_check() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);

        setup.engine.set_agent_listening(true).unwrap();
        next_event(&setup.events, |event| agent_check(event) == Some(true));
        setup.engine.set_agent_listening(false).unwrap();

        next_event(&setup.events, |event| agent_check(event) == Some(false));
    }

    #[test]
    fn agent_may_says_what_the_rule_says() {
        let operations = asking_operations(vec![file_conflict()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let (_, shown) = request(&setup);

        assert_eq!(setup.engine.agent_may(shown.id, AnswerKey::Replace, AgentPlace::RealDisk), Ok(false));
        assert_eq!(setup.engine.agent_may(shown.id, AnswerKey::Replace, AgentPlace::Sandbox), Ok(true));
        assert_eq!(setup.engine.agent_may(shown.id, AnswerKey::Skip, AgentPlace::RealDisk), Ok(true));
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.engine.snapshot().unwrap().question, Some(shown));
    }

    #[test]
    fn the_user_answers_what_the_agent_may_not() {
        let operations = asking_operations(vec![file_conflict()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        let session = connect(&setup, AgentPlace::RealDisk);
        let (_, shown) = request(&setup);
        assert_eq!(
            agent_answers(&setup, session, &shown, AnswerKey::Replace),
            Err(CommandError::NeedsTheUser { question: shown.id })
        );

        user_answers(&setup, &shown, AnswerKey::Replace);
        let (_, outcome) = until_finished(&setup);
        assert_eq!(report_lines(&outcome), []);
        let replies = operations.replies();
        assert_eq!(replies.iter().map(|reply| reply.answer).collect::<Vec<_>>(), [AnswerKey::Replace]);
    }

    #[test]
    fn an_agents_answer_is_a_line_of_the_report() {
        for place in [AgentPlace::Sandbox, AgentPlace::RealDisk] {
            let operations = asking_operations(vec![file_conflict()]);
            let (setup, _reports) = operating(&operations, Vec::new());
            let session = connect(&setup, place);
            let (_, shown) = request(&setup);
            agent_answers(&setup, session, &shown, AnswerKey::Skip).unwrap();

            let (_, outcome) = until_finished(&setup);
            assert_eq!(report_lines(&outcome), [answered_line(&shown, AnswerKey::Skip)], "{place:?}");
            assert_eq!(operations.replies().len(), 1);
        }
        let operations = asking_operations(vec![file_conflict()]);
        let (setup, _reports) = operating(&operations, Vec::new());
        connect(&setup, AgentPlace::Sandbox);
        let (_, shown) = request(&setup);
        user_answers(&setup, &shown, AnswerKey::Skip);
        let (_, outcome) = until_finished(&setup);
        assert_eq!(report_lines(&outcome), []);
    }

    #[test]
    fn the_confirmations_are_skipped_again_after_the_session() {
        let operations = asking_operations(vec![trash()]);
        let (setup, _reports) = operating_with(switched_off(&["core.confirm.trash"]), &operations, Vec::new());
        let session = connect(&setup, AgentPlace::RealDisk);
        setup.engine.agent_disconnected(session);
        next_event(&setup.events, |event| matches!(event, Event::AgentDisconnected { .. }));

        setup.engine.run_action(&Requesting::action(), PanelId::Left).unwrap();
        let (seen, outcome) = until_finished(&setup);
        assert!(!seen.iter().any(|event| matches!(event, Event::QuestionAsked { .. })), "{seen:?}");
        assert!(matches!(outcome, OperationOutcome::Done { .. }), "{outcome:?}");
        let replies = operations.replies();
        assert_eq!(replies.iter().map(|reply| reply.answer).collect::<Vec<_>>(), [AnswerKey::Confirm]);
    }

    #[test]
    fn the_session_keeps_its_last_500_lines() {
        let setup = engine_on(TREE, Vec::new());
        wait_both_ready(&setup);
        let session = connect(&setup, AgentPlace::RealDisk);
        for index in 0..501 {
            let details = vec![format!("{index}")];
            setup.engine.agent_note(session, core_text(AGENT_TOOL_OPEN), details, AgentOutcome::Done).unwrap();
        }

        let last =
            next_event(&setup.events, |event| matches!(event, Event::AgentCommand { line } if line.details == ["500"]));
        let Event::AgentCommand { line } = last else { unreachable!("only commands are awaited") };
        assert_eq!(line.number, 501);
        let agent = setup.engine.snapshot().unwrap().agent.unwrap();
        assert_eq!(agent.lines.len(), 500);
        assert_eq!((agent.lines[0].number, agent.lines[0].details.as_slice()), (2, ["1".to_owned()].as_slice()));
        assert_eq!(agent.lines.last(), Some(&line));
        assert_eq!(agent.dropped, 1);
    }

    #[test]
    fn rows_are_read_without_moving_the_window() {
        let setup = engine_over_files(300);
        let before = setup.engine.snapshot().unwrap().left;

        let rows = setup.engine.rows(PanelId::Left, 256, 256).unwrap();
        assert_eq!((rows.first, rows.entries.len()), (256, 45));
        assert_eq!(rows.entries.last().map(|entry| entry.name.as_str()), Some("file-299.txt"));
        let past = setup.engine.rows(PanelId::Left, 400, 10).unwrap();
        assert_eq!((past.first, past.entries.len()), (400, 0));

        assert_no_event_before_the_barrier(&setup);
        let after = setup.engine.snapshot().unwrap().left;
        assert_eq!(after.rows.first, 0);
        assert_eq!((after.rows, after.cursor), (before.rows, before.cursor));
        assert_eq!(after.total, 301);
    }
}
