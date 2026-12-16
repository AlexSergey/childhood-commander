//! The debug journal read by an agent's session, on the app composed in sandbox mode with its own data folder: no
//! tool turns it on; the user's switch does, and `read_trace` reads the run a copy wrote, a page at a time.

use commander_control::Session;
use commander_core::{AgentPlace, JournalRead};
use serde_json::{Map, Value, json};

use super::support::{Composed, call};

const FILE_OPERATIONS: &str = "file-operations";
const COPY_SKIP: &str = "a copy onto an existing file answered Skip keeps it";

/// The text every text argument takes: the id of the journal's switch.
const SWITCH: &str = "toggle-debug-journal";

/// The tools the session lists, each with its input schema.
fn listed_tools(session: &mut Session<'_>) -> Vec<Value> {
    let list = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
    let answer = session.answer(list.to_string().as_bytes()).expect("the tools' list");
    let answer: Value = serde_json::from_slice(&answer).expect("a JSON answer");
    answer["result"]["tools"].as_array().expect("the tools").clone()
}

/// A value `schema` takes: an enum's first, a number's minimum, `SWITCH` for a text, one name, no values.
fn value_of(schema: &Value) -> Value {
    if let Some(first) = schema["enum"].as_array().and_then(|values| values.first()) {
        return first.clone();
    }
    match schema["type"].as_str() {
        Some("integer") => schema["minimum"].clone(),
        Some("boolean") => json!(true),
        Some("array") => json!([SWITCH]),
        Some("object") => json!({}),
        _ => json!(SWITCH),
    }
}

/// Every argument `tool`'s schema takes, each with a value it takes.
fn arguments_of(tool: &Value) -> Value {
    let properties = tool["inputSchema"]["properties"].as_object().cloned().unwrap_or_default();
    let arguments: Map<String, Value> =
        properties.iter().map(|(name, schema)| (name.clone(), value_of(schema))).collect();
    Value::Object(arguments)
}

/// The user turns the journal on, then the agent runs the copy of `n4/src/a.txt` onto `n4/dst`, confirms it and
/// answers its conflict Replace, and the copy ends done.
fn copied_with_the_journal_on(composed: &Composed) -> Session<'_> {
    composed.engine().set_debug_journal(true).expect("the journal on");
    let mut session = composed.session(AgentPlace::Sandbox);
    for (panel, folder) in [("left", "n4"), ("left", "src"), ("right", "n4"), ("right", "dst")] {
        let (opened, is_error) = call(&mut session, "open", json!({ "panel": panel, "name": folder }));
        assert!(!is_error, "{opened}");
    }
    let (selected, is_error) = call(&mut session, "select", json!({ "panel": "left", "names": ["a.txt"] }));
    assert!(!is_error, "{selected}");
    let (acted, _) = call(&mut session, "run_command", json!({ "panel": "left", "command": "file-operations.copy" }));
    let mut question = acted["question"].clone();
    for key in ["confirm", "replace"] {
        let (acted, is_error) = call(&mut session, "answer", json!({ "question": question["id"], "answer": key }));
        assert!(!is_error, "{acted}");
        question = acted["question"].clone();
    }
    let (waited, _) = call(&mut session, "wait_until", json!({ "what": "operation-ended" }));
    assert_eq!(waited, json!({ "reached": true }));
    session
}

/// A line of a page, as its JSON object.
fn line(page: &Value, index: usize) -> Value {
    serde_json::from_str(page["lines"][index].as_str().expect("a line")).expect("a JSON line")
}

mod negative {
    use super::*;

    #[test]
    fn no_tool_turns_the_journal_on() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);

        let tools = listed_tools(&mut session);
        for tool in &tools {
            let name = tool["name"].as_str().expect("a tool's name");
            let _answered = call(&mut session, name, arguments_of(tool));
        }
        let refused = call(&mut session, "run_command", json!({ "panel": "left", "command": SWITCH }));

        assert_eq!(tools.len(), 15);
        assert!(refused.1, "{}", refused.0);
        assert_eq!(refused.0["code"], "not-exposed");
        let page = composed.engine().journal(JournalRead { run: None, from: 0, limit: 1 }).expect("a page");
        assert!(!page.on);
        assert!(!composed.journal().exists(), "{}", composed.journal().display());
    }

    #[test]
    fn read_trace_of_a_run_not_kept_is_refused() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = composed.session(AgentPlace::Sandbox);

        let (refused, is_error) = call(&mut session, "read_trace", json!({ "run": 7 }));

        assert!(is_error, "{refused}");
        assert_eq!(refused["code"], "journal-unreadable");
        assert!(refused["message"].as_str().is_some_and(|message| !message.is_empty()), "{refused}");
    }
}

mod positive {
    use super::*;

    #[test]
    fn read_trace_reads_the_last_run() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = copied_with_the_journal_on(&composed);

        let (page, is_error) = call(&mut session, "read_trace", json!({}));

        assert!(!is_error, "{page}");
        assert_eq!(page["on"], true);
        assert_eq!(page["runs"], json!([1]));
        assert_eq!(page["run"], 1);
        assert_eq!(page["next"], Value::Null);
        let lines = page["lines"].as_array().expect("the lines").len();
        let (first, last) = (line(&page, 0), line(&page, lines - 1));
        assert_eq!((&first["kind"], &first["operation"]), (&json!("begin"), &json!("copy")), "{first}");
        assert_eq!((&last["kind"], &last["outcome"]), (&json!("end"), &json!("done")), "{last}");
    }

    #[test]
    fn read_trace_reads_a_page_from_a_line_on() {
        let composed = Composed::case(FILE_OPERATIONS, COPY_SKIP);
        let mut session = copied_with_the_journal_on(&composed);
        let (whole, _) = call(&mut session, "read_trace", json!({}));

        let (page, is_error) = call(&mut session, "read_trace", json!({ "run": 1, "from": 2, "limit": 1 }));

        assert!(!is_error, "{page}");
        assert!(whole["lines"].as_array().expect("the lines").len() > 2, "{whole}");
        assert_eq!(page["lines"], json!([whole["lines"][1]]));
        assert_eq!(page["next"], 3);
        let (log, _) = call(&mut session, "read_log", json!({}));
        let read = log["lines"].as_array().and_then(|lines| lines.last()).expect("the page's line");
        assert_eq!(read["tool"], "Read the debug journal");
        assert_eq!(read["details"], json!(["1", "2", "1"]));
    }
}
