//! `commander_control::Session` and `serve` on an engine over fakes: the session opens on the engine, answers a
//! client's lines and ends with its stream, with the engine's switch, or when it is dropped.

use std::io::{BufRead, BufReader, Cursor, PipeReader, Write};
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};

use commander_control::{ControlError, MESSAGE_LIMIT, Session, serve};
use commander_core::{AgentPlace, Event, PanelId};
use commander_engine::Engine;
use commander_testing::FakeFolderSource;
use serde_json::{Value, json};

use crate::support::{GUARD, SOURCE_ROOT, engine_over_source, wait_for};

const INITIALIZE: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
const PING: &str = r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#;
const LIST: &str = r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#;

fn listening_engine() -> Engine {
    let source = FakeFolderSource::new(Path::new(SOURCE_ROOT), &[]).expect("a fake tree");
    let engine = engine_over_source(source);
    engine.set_agent_listening(true).expect("listening");
    engine
}

/// Each line `answers` gives, read on a thread of its own: a test waits for one at most `GUARD` and never hangs.
fn answer_lines(answers: PipeReader) -> Receiver<String> {
    let (sent, lines) = channel();
    std::thread::spawn(move || {
        let mut answers = BufReader::new(answers);
        loop {
            let mut line = String::new();
            if answers.read_line(&mut line).unwrap_or(0) == 0 || sent.send(line).is_err() {
                return;
            }
        }
    });
    lines
}

fn lines(bytes: &[u8]) -> Vec<Value> {
    bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| serde_json::from_slice(line).unwrap())
        .collect()
}

mod negative {
    use super::*;

    #[test]
    fn a_session_cannot_open_while_control_is_off() {
        let source = FakeFolderSource::new(Path::new(SOURCE_ROOT), &[]).expect("a fake tree");
        let engine = engine_over_source(source);

        let refused = Session::open(&engine, AgentPlace::Sandbox);

        assert!(matches!(refused, Err(ControlError::Refused(refusal)) if refusal.code == "control-off"));
    }

    #[test]
    fn a_second_session_cannot_open_beside_one() {
        let engine = listening_engine();
        let _first = Session::open(&engine, AgentPlace::Sandbox).expect("a session");

        let refused = Session::open(&engine, AgentPlace::Sandbox);

        assert!(matches!(refused, Err(ControlError::Refused(refusal)) if refusal.code == "agent-connected"));
    }

    #[test]
    fn a_call_after_the_engine_ended_the_session_is_refused_and_plays_nothing() {
        let engine = listening_engine();
        let mut session = Session::open(&engine, AgentPlace::Sandbox).expect("a session");
        session.answer(INITIALIZE.as_bytes()).expect("the answer to initialize");
        engine.set_agent_listening(false).expect("not listening");
        let call = json!({
            "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "activate_panel", "arguments": { "panel": "right" } },
        });

        let answer = session.answer(call.to_string().as_bytes()).expect("an answer");

        let answer: Value = serde_json::from_slice(&answer).unwrap();
        assert_eq!(answer["result"]["isError"], true, "{answer}");
        assert_eq!(answer["result"]["structuredContent"]["code"], "disconnected", "{answer}");
        assert_eq!(engine.snapshot().unwrap().active, PanelId::Left);
    }

    #[test]
    fn a_line_over_the_limit_is_refused_and_the_session_goes_on() {
        let engine = listening_engine();
        let long = format!("{}\n", "x".repeat(MESSAGE_LIMIT + 1));
        let input = Cursor::new(format!("{INITIALIZE}\n{long}{PING}\n"));
        let mut output = Vec::new();

        serve(&engine, AgentPlace::Sandbox, input, &mut output).expect("the session ends well");

        let answers = lines(&output);
        assert_eq!(answers.len(), 3, "{answers:?}");
        assert_eq!(answers[1]["error"]["code"], -32600);
        assert_eq!(answers[1]["id"], Value::Null);
        assert_eq!(answers[2]["id"], 2);
    }
}

mod positive {
    use super::*;

    #[test]
    fn serve_answers_line_by_line_and_ends_the_session_with_its_input() {
        let engine = listening_engine();
        let events = engine.subscribe();
        let input = Cursor::new(format!("{INITIALIZE}\n{PING}\n{LIST}\n"));
        let mut output = Vec::new();

        serve(&engine, AgentPlace::Sandbox, input, &mut output).expect("the session ends well");

        let answers = lines(&output);
        assert_eq!(
            answers.iter().map(|answer| answer["id"].clone()).collect::<Vec<_>>(),
            [json!(1), json!(2), json!(3)]
        );
        assert_eq!(answers[2]["result"]["tools"].as_array().map(Vec::len), Some(15));
        wait_for(&events, |event| matches!(event, Event::AgentConnected { .. }));
        wait_for(&events, |event| matches!(event, Event::AgentDisconnected { .. }));
        assert!(engine.snapshot().unwrap().agent.is_none());
    }

    #[test]
    fn serve_ends_when_the_engine_ends_the_session() {
        let engine = listening_engine();
        let events = engine.subscribe();
        let (input, client) = std::io::pipe().expect("a pipe");
        let (answers, output) = std::io::pipe().expect("a pipe");
        let answers = answer_lines(answers);
        let shared = &engine;

        let ended = std::thread::scope(|scope| {
            // Owned here: a failed assert drops it while unwinding, so the session reads its end and the scope ends.
            let mut client = client;
            let (done, served) = channel();
            scope.spawn(move || done.send(serve(shared, AgentPlace::Sandbox, BufReader::new(input), output)));
            wait_for(&events, |event| matches!(event, Event::AgentConnected { .. }));
            engine.set_agent_listening(false).unwrap();
            // The session ends after the line in progress: its answer, then the end of the stream.
            writeln!(client, "{INITIALIZE}").unwrap();
            assert!(answers.recv_timeout(GUARD).expect("the answer").contains("protocolVersion"));
            assert_eq!(answers.recv_timeout(GUARD), Err(RecvTimeoutError::Disconnected));
            served.recv_timeout(GUARD).expect("serve returned")
        });

        assert!(ended.is_ok());
        assert!(engine.snapshot().unwrap().agent.is_none());
    }

    #[test]
    fn dropping_a_session_ends_it_once() {
        let engine = listening_engine();

        let session = Session::open(&engine, AgentPlace::Sandbox).expect("a session");
        assert!(session.is_open());
        drop(session);

        assert!(engine.snapshot().unwrap().agent.is_none());
        assert!(Session::open(&engine, AgentPlace::Sandbox).is_ok());
    }
}
