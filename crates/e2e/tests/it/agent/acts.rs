//! The acts of an agent's session through `Session::answer`, on the app composed in sandbox mode on a case of
//! `fixtures/sandboxes/`: each act played as a person would and closed by its end, each refusal with its code, an
//! answer only the user may give refused by the engine with the question left for the user, and the tree unchanged
//! by every refusal. "A real disk" is `AgentPlace::RealDisk` given to the same sandbox.

use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use commander_control::Session;
use commander_core::{
    AGENT_TEXT_CHARS, AgentPlace, AnswerKey, Confirmation, Event, ListingState, PanelId, QuestionId, SettingUpdate,
    SettingValue,
};
use commander_testing::{FixtureTree, Node, RecordingOperations};
use serde_json::{Value, json};

use super::support::{Composed, call};
use crate::support::{GUARD, engine_operating, settle, wait_for};

const FILE_OPERATIONS: &str = "file-operations";
const COPY_SKIP: &str = "a copy onto an existing file answered Skip keeps it";
const PERMANENT: &str = "a permanent delete answered with its default changes nothing";
const NO_TRASH: &str = "a Trash that cannot take the item deletes nothing on Cancel";
const LOCKED: &str = "a locked item is never replaced without its own answer";
const RESUME: &str = "Resume is refused on a file that is not a prefix";
const TRASHED: &str = "a delete goes to the sandbox's Trash";
const IMAGE: &str = "a disk image is ejected";

/// The answers that write over an existing item.
const WRITE_OVER: [&str; 4] = ["replace", "replace-if-older", "replace-if-size-differs", "resume"];

/// The words of the line an agent's answer leaves in a report.
const ANSWERED_BY_AGENT: &str = "The agent answered";

/// Opens each of `folders` in `panel`, one below the other.
fn open_all(session: &mut Session<'_>, panel: &str, folders: &[&str]) {
    for folder in folders {
        let (acted, is_error) = call(session, "open", json!({ "panel": panel, "name": folder }));
        assert!(!is_error, "open {folder}: {acted}");
        assert_eq!(acted["outcome"], "done", "{acted}");
    }
}

/// The left panel in `n/src`, the right one in `n/dst`; `a.txt` selected on the left; the copy run, its question
/// read.
fn copy_asked(session: &mut Session<'_>, folder: &str) -> Value {
    open_all(session, "left", &[folder, "src"]);
    open_all(session, "right", &[folder, "dst"]);
    let (selected, is_error) = call(session, "select", json!({ "panel": "left", "names": ["a.txt"] }));
    assert!(!is_error, "{selected}");
    let (acted, is_error) = call(session, "run_command", json!({ "panel": "left", "command": "file-operations.copy" }));
    assert!(!is_error, "{acted}");
    assert_eq!(acted["outcome"], "done", "{acted}");
    acted["question"].clone()
}

/// The question after the agent confirmed the copy of `folder`: the conflict or the lock's.
fn copy_confirmed(session: &mut Session<'_>, folder: &str) -> Value {
    let confirm = copy_asked(session, folder);
    let acted = answer(session, &confirm, "confirm");
    assert!(!acted.1, "{}", acted.0);
    acted.0["question"].clone()
}

/// The agent's `answer` of `key` to `question`.
fn answer(session: &mut Session<'_>, question: &Value, key: &str) -> (Value, bool) {
    call(session, "answer", json!({ "question": question["id"], "answer": key }))
}

/// The left panel's cursor on `name` of `folder`, `action` run on it: its question.
fn asked_on(session: &mut Session<'_>, folder: &str, name: &str, action: &str) -> Value {
    open_all(session, "left", &[folder]);
    let (put, is_error) = call(session, "put_cursor", json!({ "panel": "left", "name": name }));
    assert!(!is_error, "{put}");
    let (acted, is_error) = call(session, "run_command", json!({ "panel": "left", "command": action }));
    assert!(!is_error, "{acted}");
    acted["question"].clone()
}

/// `agentMay` of the answer `key` of `question`.
fn agent_may(question: &Value, key: &str) -> Value {
    let answers = question["answers"].as_array().expect("the answers");
    answers.iter().find(|answer| answer["key"] == key).map(|answer| answer["agentMay"].clone()).unwrap_or_default()
}

/// The question the window shows now.
fn shown(session: &mut Session<'_>) -> Value {
    call(session, "read_window", json!({})).0["question"].clone()
}

/// The lines of `report` an agent's answers left.
fn agent_lines(report: &Value) -> Vec<String> {
    let lines = report["lines"].as_array().expect("the report's lines");
    lines
        .iter()
        .filter_map(|line| line["text"].as_str())
        .filter(|text| text.starts_with(ANSWERED_BY_AGENT))
        .map(str::to_owned)
        .collect()
}

/// The line of the agent's answer `key` to `question`, as a report words it.
fn agent_line(question: &Value, key: &str) -> String {
    let answers = question["answers"].as_array().expect("the answers");
    let label = answers.iter().find(|answer| answer["key"] == key).expect("the answer")["label"].clone();
    format!("{ANSWERED_BY_AGENT} “{}” with “{}”.", question["title"].as_str().unwrap(), label.as_str().unwrap())
}

/// Asserts that `called` was refused with `code`.
#[track_caller]
fn assert_refused(called: &(Value, bool), code: &str) {
    assert!(called.1, "refused: {}", called.0);
    assert_eq!(called.0["code"], code, "{}", called.0);
    assert!(called.0["message"].as_str().is_some_and(|message| !message.is_empty()), "{}", called.0);
}

/// The agent's Cancel of the shown question; it ends the operation.
fn cancelled(session: &mut Session<'_>) {
    let question = shown(session);
    let (acted, is_error) = answer(session, &question, "cancel");
    assert!(!is_error, "{acted}");
    let (waited, _) = call(session, "wait_until", json!({ "what": "operation-ended" }));
    assert_eq!(waited, json!({ "reached": true }));
}

mod negative {
    use super::*;

    #[test]
    fn a_name_not_listed_is_refused_before_the_engine() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let events = composed.engine().subscribe();
        let mut session = composed.session(AgentPlace::Sandbox);
        let before = composed.tree();

        let refused = call(&mut session, "open", json!({ "panel": "left", "name": "nope" }));

        assert_refused(&refused, "not-listed");
        assert_eq!(refused.0["message"], "“nope” is not listed in that panel.");
        // The engine was asked nothing: the note of the call is the only event before the barrier.
        composed.engine().activate_panel(PanelId::Left).unwrap();
        let told: Vec<Event> = std::iter::from_fn(|| events.recv_timeout(GUARD).ok())
            .take_while(|event| !matches!(event, Event::ActivePanelChanged { .. }))
            .filter(|event| !matches!(event, Event::AgentConnected { .. }))
            .collect();
        assert!(matches!(told.as_slice(), [Event::AgentCommand { .. }]), "{told:?}");
        let (log, _) = call(&mut session, "read_log", json!({}));
        assert_eq!(log["lines"][0]["outcome"], json!({ "kind": "refused", "reason": refused.0["message"] }));
        assert_eq!(composed.tree(), before);
    }

    #[test]
    fn a_name_of_a_mebibyte_is_kept_cut_in_the_line_and_the_refusal() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);
        // As long as a name may be: its call fits in the 1 MiB of a line.
        let name = "x".repeat((1 << 20) - 256);

        let refused = call(&mut session, "put_cursor", json!({ "panel": "left", "name": name }));

        assert_refused(&refused, "not-listed");
        let cut = format!("{}…", "x".repeat(AGENT_TEXT_CHARS));
        assert_eq!(refused.0["message"], format!("“{cut}” is not listed in that panel."));
        let (log, _) = call(&mut session, "read_log", json!({}));
        assert_eq!(log["lines"][0]["details"], json!(["left", cut]));
        assert_eq!(log["lines"][0]["outcome"], json!({ "kind": "refused", "reason": refused.0["message"] }));
    }

    #[test]
    fn a_dotted_id_of_a_mebibyte_is_refused_unknown_and_kept_cut() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let events = composed.engine().subscribe();
        let mut session = composed.session(AgentPlace::Sandbox);
        // As long as an id may be: its call fits in the 1 MiB of a line.
        let id = format!("demo.{}", "a".repeat((1 << 20) - 256));

        let refused = call(&mut session, "run_command", json!({ "panel": "left", "command": id }));

        assert_refused(&refused, "unknown-command");
        let cut = format!("{}…", id.chars().take(AGENT_TEXT_CHARS).collect::<String>());
        let message = refused.0["message"].as_str().unwrap();
        assert!(message.contains(&cut) && message.len() < 2 * AGENT_TEXT_CHARS, "{message}");
        let (log, _) = call(&mut session, "read_log", json!({}));
        assert_eq!(log["lines"][0]["details"], json!(["left", cut]));
        assert_eq!(log["lines"][0]["outcome"], json!({ "kind": "refused", "reason": refused.0["message"] }));
        // Refused before the engine: the note of the call is the only event before the barrier.
        composed.engine().activate_panel(PanelId::Left).unwrap();
        let told: Vec<Event> = std::iter::from_fn(|| events.recv_timeout(GUARD).ok())
            .take_while(|event| !matches!(event, Event::ActivePanelChanged { .. }))
            .filter(|event| !matches!(event, Event::AgentConnected { .. } | Event::AgentCommand { .. }))
            .collect();
        assert_eq!(told, []);
    }

    #[test]
    fn a_zone_name_not_shown_is_refused() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);
        let before = composed.tree();

        let refused = call(&mut session, "open_zone", json!({ "panel": "left", "zone": "nope" }));

        assert_refused(&refused, "no-such-zone");
        assert_eq!(composed.tree(), before);
    }

    #[test]
    fn a_command_not_exposed_is_refused() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);
        let before = composed.tree();
        let settings = composed.data();

        let not_exposed = [
            "quit",
            "open-settings",
            "toggle-folders-first",
            "toggle-button-bar",
            "toggle-agent-control",
            "toggle-debug-journal",
        ];
        for command in not_exposed {
            let refused = call(&mut session, "run_command", json!({ "panel": "left", "command": command }));
            assert_refused(&refused, "not-exposed");
        }
        for command in ["no-such-thing", "file-operations.nope.x"] {
            let refused = call(&mut session, "run_command", json!({ "panel": "left", "command": command }));
            assert_refused(&refused, "unknown-command");
        }

        assert_eq!(composed.data(), settings);
        assert_eq!(composed.tree(), before);
        assert_eq!(shown(&mut session), Value::Null);
    }

    #[test]
    fn an_agents_replace_on_a_real_disk_is_refused_and_nothing_changes() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::RealDisk);
        let before = composed.tree();
        let confirm = copy_asked(&mut session, "n4");
        assert_eq!(agent_may(&confirm, "confirm"), true);
        let (acted, is_error) = answer(&mut session, &confirm, "confirm");
        assert!(!is_error, "{acted}");
        let conflict = acted["question"].clone();
        assert_eq!(agent_may(&conflict, "replace"), false);

        let refused = answer(&mut session, &conflict, "replace");

        assert_refused(&refused, "needs-the-user");
        assert_eq!(shown(&mut session)["id"], conflict["id"]);
        assert_eq!(composed.tree(), before);
        let id = QuestionId::new(u32::try_from(conflict["id"].as_u64().unwrap()).unwrap());
        composed.engine().answer_question(id, AnswerKey::Skip, false, Vec::new()).unwrap();
        let (waited, _) = call(&mut session, "wait_until", json!({ "what": "operation-ended" }));
        assert_eq!(waited, json!({ "reached": true }));
        let (report, _) = call(&mut session, "read_report", json!({}));
        assert_eq!(agent_lines(&report), [agent_line(&confirm, "confirm")]);
        assert_eq!(composed.text("home/n4/dst/a.txt"), "old");
    }

    #[test]
    fn an_agents_permanent_delete_resume_no_trash_and_lock_are_refused() {
        type Refused = fn(&mut Session<'_>) -> (Value, Value);
        let permanent: Refused = |session| {
            let question = asked_on(session, "n2", "a.txt", "file-operations.delete");
            (question.clone(), answer(session, &question, "confirm").0)
        };
        let no_trash: Refused = |session| {
            let trash = asked_on(session, "n3", "a.txt", "file-operations.trash");
            let (acted, is_error) = answer(session, &trash, "confirm");
            assert!(!is_error, "{acted}");
            let question = acted["question"].clone();
            (question.clone(), answer(session, &question, "confirm").0)
        };
        let locked: Refused = |session| {
            let question = copy_confirmed(session, "n7");
            (question.clone(), answer(session, &question, "replace").0)
        };
        let resume: Refused = |session| {
            let question = copy_confirmed(session, "n6");
            (question.clone(), answer(session, &question, "resume").0)
        };
        let cases = [
            (PERMANENT, AgentPlace::Sandbox, permanent),
            (NO_TRASH, AgentPlace::Sandbox, no_trash),
            (LOCKED, AgentPlace::Sandbox, locked),
            (RESUME, AgentPlace::RealDisk, resume),
        ];

        for (case, place, refused_by) in cases {
            let composed = Composed::case(FILE_OPERATIONS, case);
            let mut session = composed.session(place);
            let before = composed.tree();

            let (question, refused) = refused_by(&mut session);

            assert_eq!(refused["code"], "needs-the-user", "{case}: {refused}");
            assert_eq!(shown(&mut session)["id"], question["id"], "{case}");
            assert_eq!(composed.tree(), before, "{case}");
            cancelled(&mut session);
            assert_eq!(composed.tree(), before, "{case}");
        }
    }

    #[test]
    fn a_wait_ends_by_its_limit_and_changes_nothing() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);
        let before = composed.tree();

        let (waited, is_error) = call(&mut session, "wait_until", json!({ "what": "question-asked", "limitMs": 50 }));

        assert!(!is_error, "{waited}");
        assert_eq!(waited, json!({ "reached": false }));
        let (log, _) = call(&mut session, "read_log", json!({}));
        assert_eq!(log["lines"][0]["outcome"], json!({ "kind": "not-reached" }));
        assert_eq!(log["lines"][0]["details"], json!(["question-asked", "50"]));
        assert_eq!(composed.tree(), before);
    }

    #[test]
    fn an_answer_without_a_question_is_refused() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);
        let before = composed.tree();

        let refused = call(&mut session, "answer", json!({ "question": 1, "answer": "confirm" }));
        let no_operation = call(&mut session, "cancel_operation", json!({}));

        assert_refused(&refused, "no-question");
        assert_refused(&no_operation, "no-operation");
        assert_eq!(composed.tree(), before);
    }

    #[test]
    fn an_agents_trash_on_a_real_disk_with_its_confirmation_off_waits_for_the_user() {
        let composed = Composed::case(FILE_OPERATIONS, TRASHED);
        let key = Confirmation::Trash.setting().expect("the Trash's setting").to_owned();
        let off = SettingUpdate { key, value: SettingValue::Toggle(false) };
        composed.engine().update_setting(off).unwrap();
        let mut session = composed.session(AgentPlace::RealDisk);
        let before = composed.tree();

        let question = asked_on(&mut session, "p13", "trashed.txt", "file-operations.trash");
        let refused = answer(&mut session, &question, "confirm");

        assert!(question.is_object(), "asked though the setting is off: {question}");
        assert_eq!(agent_may(&question, "confirm"), false);
        assert_refused(&refused, "needs-the-user");
        assert_eq!(composed.tree(), before);
        let id = QuestionId::new(u32::try_from(question["id"].as_u64().unwrap()).unwrap());
        composed.engine().answer_question(id, AnswerKey::Confirm, false, Vec::new()).unwrap();
        let (waited, _) = call(&mut session, "wait_until", json!({ "what": "operation-ended" }));
        assert_eq!(waited, json!({ "reached": true }));
        assert_eq!(composed.text("home/.Trash/trashed.txt"), "t");
    }

    #[test]
    fn a_session_ended_during_a_wait_ends_the_wait() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);
        let id = session.id();
        let (sender, answers) = mpsc::channel();

        std::thread::scope(|scope| {
            scope.spawn(move || {
                let waited = call(&mut session, "wait_until", json!({ "what": "question-asked", "limitMs": 60_000 }));
                let _ = sender.send((waited, session.is_open()));
            });
            composed.engine().agent_disconnected(id);
            let (waited, is_open) = answers.recv_timeout(GUARD).expect("the wait's answer within the guard");

            assert_refused(&waited, "disconnected");
            assert!(!is_open);
        });
    }

    #[test]
    fn a_selection_with_a_name_not_listed_toggles_nothing() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);
        open_all(&mut session, "left", &["n4", "src"]);
        let before = composed.tree();

        let refused = call(&mut session, "select", json!({ "panel": "left", "names": ["a.txt", "nope"] }));

        assert_refused(&refused, "not-listed");
        let (read, _) = call(&mut session, "read_window", json!({ "panel": "left" }));
        assert_eq!(read["panels"]["left"]["selected"], 0);
        assert_eq!(composed.tree(), before);
    }

    #[test]
    fn a_composed_case_leaves_no_folder_behind() {
        let composed = Composed::case(FILE_OPERATIONS, LOCKED);
        let session = composed.session(AgentPlace::Sandbox);
        let folder = composed.folder();
        assert!(folder.exists());

        drop(session);
        drop(composed);

        assert!(!folder.exists(), "{} is left behind", folder.display());
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_question_says_what_the_agent_may_answer() {
        for place in [AgentPlace::Sandbox, AgentPlace::RealDisk] {
            let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
            let mut session = composed.session(place);

            let conflict = copy_confirmed(&mut session, "n4");

            let answers = conflict["answers"].as_array().expect("the answers");
            assert!(answers.len() > 2, "{conflict}");
            for offered in answers {
                let key = offered["key"].as_str().unwrap();
                let may = place == AgentPlace::Sandbox || !WRITE_OVER.contains(&key);
                assert_eq!(offered["agentMay"], may, "{place:?} {key}");
            }
            cancelled(&mut session);
        }
    }

    #[test]
    fn a_copy_is_run_answered_and_reported() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);
        let confirm = copy_asked(&mut session, "n4");
        let (acted, _) = answer(&mut session, &confirm, "confirm");
        let conflict = acted["question"].clone();

        let (acted, is_error) = answer(&mut session, &conflict, "replace");

        assert!(!is_error, "{acted}");
        assert_eq!(acted["outcome"], "done");
        assert_eq!(acted["question"], Value::Null);
        assert_eq!(acted["report"]["outcome"], "done", "{acted}");
        assert_eq!(agent_lines(&acted["report"]), [agent_line(&confirm, "confirm"), agent_line(&conflict, "replace")]);
        let (read, _) = call(&mut session, "read_window", json!({ "panel": "right" }));
        let rows = read["panels"]["right"]["rows"]["entries"].as_array().unwrap().clone();
        let copied = rows.iter().find(|row| row["name"] == "a.txt").expect("a.txt in dst");
        assert_eq!(copied["size"], 3);
        assert_eq!(composed.text("home/n4/dst/a.txt"), "new");
        assert_eq!(composed.text("home/n4/src/a.txt"), "new");
    }

    #[test]
    fn a_long_run_is_running_then_waited_for() {
        let home = FixtureTree::build(&[Node::Folder("docs"), Node::File("a.txt", 5)]).unwrap();
        let data = FixtureTree::build(&[]).unwrap();
        let (operations, gate) = RecordingOperations::new().held();
        let engine = engine_operating(home.root(), &data.root().join("data"), Arc::new(operations));
        let events = engine.subscribe();
        settle(&engine, &events);
        engine.set_agent_listening(true).unwrap();
        let mut session = Session::open_with_guard(&engine, AgentPlace::Sandbox, Duration::from_millis(100)).unwrap();
        let initialize = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} });
        session.answer(initialize.to_string().as_bytes()).unwrap();
        open_all(&mut session, "right", &["docs"]);
        let (put, is_error) = call(&mut session, "put_cursor", json!({ "panel": "left", "name": "a.txt" }));
        assert!(!is_error, "{put}");

        let (running, is_error) =
            call(&mut session, "run_command", json!({ "panel": "left", "command": "file-operations.copy" }));
        gate.open();
        let (waited, _) = call(&mut session, "wait_until", json!({ "what": "operation-ended" }));
        let (report, _) = call(&mut session, "read_report", json!({}));

        assert!(!is_error, "{running}");
        assert_eq!(running["outcome"], "running");
        assert_eq!(waited, json!({ "reached": true }));
        assert_eq!(report["outcome"], "done");
        let (log, _) = call(&mut session, "read_log", json!({}));
        let outcomes: Vec<&Value> = log["lines"].as_array().unwrap().iter().map(|line| &line["outcome"]).collect();
        assert_eq!(outcomes[2], &json!({ "kind": "running" }));
    }

    #[test]
    fn a_wait_after_a_read_that_saw_the_end_is_reached_at_once() {
        let home = FixtureTree::build(&[Node::Folder("docs"), Node::File("a.txt", 5)]).unwrap();
        let data = FixtureTree::build(&[]).unwrap();
        let (operations, gate) = RecordingOperations::new().held();
        let engine = engine_operating(home.root(), &data.root().join("data"), Arc::new(operations));
        let events = engine.subscribe();
        settle(&engine, &events);
        engine.set_agent_listening(true).unwrap();
        // A short guard: a wait for listings that came already would end by it, not reached.
        let mut session = Session::open_with_guard(&engine, AgentPlace::Sandbox, Duration::from_millis(100)).unwrap();
        let initialize = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} });
        session.answer(initialize.to_string().as_bytes()).unwrap();
        open_all(&mut session, "right", &["docs"]);
        let (put, is_error) = call(&mut session, "put_cursor", json!({ "panel": "left", "name": "a.txt" }));
        assert!(!is_error, "{put}");
        let (running, _) =
            call(&mut session, "run_command", json!({ "panel": "left", "command": "file-operations.copy" }));
        assert_eq!(running["outcome"], "running");
        gate.open();
        wait_for(&events, |event| matches!(event, Event::OperationFinished { .. }));
        let mut unlisted = vec![PanelId::Left, PanelId::Right];
        while !unlisted.is_empty() {
            if let Event::PanelChanged { panel, view } = events.recv_timeout(GUARD).expect("the panels listed again")
                && view.listing == ListingState::Ready
            {
                unlisted.retain(|waiting| *waiting != panel);
            }
        }
        // Every event so far reached the session's receiver too.
        settle(&engine, &events);
        call(&mut session, "read_window", json!({}));

        let (waited, _) = call(&mut session, "wait_until", json!({ "what": "operation-ended" }));
        let (acted, _) = call(&mut session, "activate_panel", json!({ "panel": "left" }));

        assert_eq!(waited, json!({ "reached": true }));
        assert_eq!(acted["outcome"], "done");
    }

    #[test]
    fn every_act_is_a_line_of_the_log() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);
        let confirm = copy_asked(&mut session, "n4");
        let (acted, _) = answer(&mut session, &confirm, "confirm");
        let conflict = acted["question"].clone();
        let refused = call(&mut session, "put_cursor", json!({ "panel": "left", "name": "nope", "row": 3 }));
        let not_for_all =
            call(&mut session, "answer", json!({ "question": conflict["id"], "answer": "replace", "forAll": true }));
        answer(&mut session, &conflict, "replace");
        call(&mut session, "activate_panel", json!({ "panel": "right" }));
        call(&mut session, "open_parent", json!({ "panel": "right" }));
        call(&mut session, "wait_until", json!({ "what": "panel-listed", "panel": "right", "limitMs": 1000 }));

        let (log, _) = call(&mut session, "read_log", json!({}));

        let line =
            |tool: &str, details: Value| json!({ "tool": tool, "details": details, "outcome": { "kind": "done" } });
        let confirm_id = confirm["id"].to_string();
        let conflict_id = conflict["id"].to_string();
        let expected = [
            line("Opened a folder", json!(["left", "n4"])),
            line("Opened a folder", json!(["left", "src"])),
            line("Opened a folder", json!(["right", "n4"])),
            line("Opened a folder", json!(["right", "dst"])),
            line("Selected", json!(["left", "a.txt"])),
            line("Ran a command", json!(["left", "file-operations.copy"])),
            line("Answered the question", json!([confirm_id, "confirm"])),
            json!({
                "tool": "Moved the cursor",
                "details": ["left", "nope", "3"],
                "outcome": { "kind": "refused", "reason": refused.0["message"] },
            }),
            json!({
                "tool": "Answered the question",
                "details": [conflict_id, "replace", "for-all"],
                "outcome": { "kind": "refused", "reason": not_for_all.0["message"] },
            }),
            line("Answered the question", json!([conflict_id, "replace"])),
            line("Switched to a panel", json!(["right"])),
            line("Went up", json!(["right"])),
            line("Waited", json!(["panel-listed", "right", "1000"])),
        ];
        let lines = log["lines"].as_array().unwrap();
        assert_eq!(lines.len(), expected.len(), "{log}");
        for ((number, line), expected) in (1..).zip(lines).zip(expected) {
            assert_eq!(line["number"], number);
            assert_eq!(line["tool"], expected["tool"], "{line}");
            assert_eq!(line["details"], expected["details"], "{line}");
            assert_eq!(line["outcome"], expected["outcome"], "{line}");
        }
    }

    #[test]
    fn eject_zone_ejects_the_panels_zone() {
        let composed = Composed::case("volumes", IMAGE);
        let mut session = composed.session(AgentPlace::Sandbox);
        let (opened, is_error) = call(&mut session, "open_zone", json!({ "panel": "left", "zone": "CARD" }));
        assert!(!is_error, "{opened}");
        let outside = composed.outside();

        let (acted, is_error) = call(&mut session, "run_command", json!({ "panel": "left", "command": "eject-zone" }));

        assert!(!is_error, "{acted}");
        assert_eq!(acted["outcome"], "done");
        let (read, _) = call(&mut session, "read_window", json!({}));
        let zones = read["zones"].as_array().unwrap();
        assert!(zones.iter().all(|zone| zone["name"] != "CARD"), "{read}");
        assert_eq!(composed.outside(), outside);
        assert_eq!(composed.text("home/p7/CARD/a.txt"), "abc");
    }
}
