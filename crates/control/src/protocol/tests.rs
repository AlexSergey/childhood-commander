use std::io::Cursor;
use std::path::Path;

use serde_json::{Value, json};

use super::{Handled, Line, MESSAGE_LIMIT, Protocol, VERSIONS, another_agent, read_line, too_long, tool_result};
use crate::tools::Tool;

fn parsed(bytes: &[u8]) -> Value {
    assert_eq!(bytes.last(), Some(&b'\n'), "a line ends with a newline");
    serde_json::from_slice(bytes).expect("a JSON line")
}

fn reply(protocol: &mut Protocol, line: &str) -> Value {
    let Handled::Reply(bytes) = protocol.handle(line.as_bytes()) else { return Value::Null };
    parsed(&bytes)
}

fn initialized() -> Protocol {
    let mut protocol = Protocol::default();
    reply(&mut protocol, r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
    protocol
}

fn call(arguments: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{{"name":"{arguments}"}}}}"#)
}

fn data_of(line: &str) -> Value {
    let reply = reply(&mut initialized(), line);
    assert_eq!(reply["error"]["code"], -32602, "{line}");
    reply["error"]["data"].clone()
}

mod negative {
    use super::*;

    #[test]
    fn a_line_that_is_not_json_is_a_parse_error() {
        let reply = reply(&mut Protocol::default(), "{not json");

        assert_eq!(reply["error"]["code"], -32700);
        assert_eq!(reply["error"]["message"], "Parse error");
        assert_eq!(reply["id"], Value::Null);
    }

    #[test]
    fn a_batch_is_refused() {
        let reply = reply(&mut initialized(), r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#);

        assert_eq!(reply["error"]["code"], -32600);
        assert_eq!(reply["id"], Value::Null);
    }

    #[test]
    fn a_message_that_is_no_request_is_invalid() {
        let mut protocol = initialized();

        for line in [
            r#"{"id":3,"method":"ping"}"#,
            r#"{"jsonrpc":"1.0","id":3,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":5}"#,
            r#"{"jsonrpc":"2.0","id":3}"#,
            r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#,
            r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
        ] {
            let reply = reply(&mut protocol, line);
            assert_eq!(reply["error"]["code"], -32600, "{line}");
            assert_eq!(reply["error"]["message"], "Invalid Request", "{line}");
        }
    }

    #[test]
    fn an_invalid_request_answers_with_its_id_when_it_has_a_usable_one() {
        let mut protocol = initialized();

        let of_integer = reply(&mut protocol, r#"{"jsonrpc":"2.0","id":3,"method":5}"#);
        let of_string = reply(&mut protocol, r#"{"jsonrpc":"2.0","id":"a","method":5}"#);
        let of_float = reply(&mut protocol, r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#);

        assert_eq!(of_integer["id"], 3);
        assert_eq!(of_string["id"], "a");
        assert_eq!(of_float["id"], Value::Null);
    }

    #[test]
    fn a_line_over_one_mebibyte_is_refused_and_the_session_goes_on() {
        let mut input = vec![b'x'; MESSAGE_LIMIT + 1];
        input.extend_from_slice(b"\n{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"ping\"}\n");
        let mut reader = Cursor::new(input);

        let first = read_line(&mut reader, MESSAGE_LIMIT).unwrap();
        let second = read_line(&mut reader, MESSAGE_LIMIT).unwrap();
        let refusal = parsed(&too_long());
        let Line::Message(ping) = second else { unreachable!("the ping's line, not {second:?}") };
        let answer = reply(&mut Protocol::default(), &String::from_utf8(ping).unwrap());

        assert_eq!(first, Line::TooLong);
        assert_eq!(refusal["error"]["code"], -32600);
        assert_eq!(refusal["id"], Value::Null);
        assert_eq!(answer["result"], json!({}));
        assert_eq!(answer["id"], 9);
    }

    #[test]
    fn a_request_before_initialize_is_refused() {
        let mut protocol = Protocol::default();

        let listed = reply(&mut protocol, r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
        let pinged = reply(&mut protocol, r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#);

        assert_eq!(listed["error"]["code"], -32600);
        assert_eq!(listed["id"], 1);
        assert_eq!(pinged["result"], json!({}));
    }

    #[test]
    fn an_unknown_method_is_not_found() {
        let reply = reply(&mut initialized(), r#"{"jsonrpc":"2.0","id":"m","method":"resources/list"}"#);

        assert_eq!(reply["error"]["code"], -32601);
        assert_eq!(reply["error"]["message"], "Method not found");
        assert_eq!(reply["id"], "m");
    }

    #[test]
    fn an_unknown_tool_is_invalid_params() {
        let reply = reply(&mut initialized(), &call("delete_everything"));

        assert_eq!(reply["error"]["code"], -32602);
        assert_eq!(reply["error"]["message"], "Invalid params");
        assert_eq!(reply["error"]["data"], "name: no such tool");
        assert_eq!(reply["id"], 7);
    }

    #[test]
    fn arguments_outside_the_schema_are_refused() {
        let with = |name: &str, arguments: &str| {
            data_of(&format!(
                r#"{{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{{"name":"{name}","arguments":{arguments}}}}}"#
            ))
        };

        assert_eq!(with("open_parent", "{}"), "panel: needed");
        assert_eq!(with("open_parent", r#"{"panel":"middle"}"#), "panel: must be left or right");
        assert_eq!(with("open_parent", r#"{"panel":"left","path":"/"}"#), "path: not a field of this tool");
        assert_eq!(with("read_window", r#"{"count":257}"#), "count: must be a whole number from 1 to 256");
        assert_eq!(with("read_window", r#"{"count":"5"}"#), "count: must be a whole number from 1 to 256");
        assert_eq!(with("read_window", "[]"), "arguments: must be an object");
        assert_eq!(with("select", r#"{"panel":"left","names":[]}"#), "names: must be 1 to 1000 names");
        let long = format!(r#"{{"panel":"left","text":"{}"}}"#, "é".repeat(1_025));
        assert_eq!(with("filter", &long), "text: must be a text of at most 1024 characters");
        assert_eq!(with("select", r#"{"panel":"left","names":[{"name":"a"}]}"#), "names[0]: needs a name and a row");
        assert_eq!(
            with("select", r#"{"panel":"left","names":[{"name":"a","row":4294967296}]}"#),
            "names[0]: needs a name and a row"
        );
        assert_eq!(with("wait_until", r#"{"what":"panel-listed"}"#), "panel: needed by panel-listed");
        assert_eq!(
            with("wait_until", r#"{"what":"never"}"#),
            "what: must be one of operation-ended, question-asked, panel-listed, zones-changed"
        );
        assert_eq!(
            with("answer", r#"{"question":0,"answer":"confirm"}"#),
            "question: must be a whole number from 1 to 4294967295"
        );
    }

    #[test]
    fn a_notification_gets_no_answer() {
        let mut protocol = initialized();

        let initialized = protocol.handle(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        let unknown = protocol.handle(br#"{"jsonrpc":"2.0","method":"notifications/whatever","params":{}}"#);
        let blank = protocol.handle(b"  \r");

        assert!(matches!(initialized, Handled::Silent));
        assert!(matches!(unknown, Handled::Silent));
        assert!(matches!(blank, Handled::Silent));
    }
}

mod positive {
    use super::*;

    #[test]
    fn initialize_answers_the_version_asked_when_known() {
        for version in VERSIONS {
            let line = format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"{version}"}}}}"#
            );

            let reply = reply(&mut Protocol::default(), &line);

            assert_eq!(reply["result"]["protocolVersion"], version);
            assert_eq!(reply["result"]["serverInfo"]["name"], "childhood-commander");
            assert_eq!(reply["result"]["capabilities"], json!({ "tools": { "listChanged": false } }));
            assert!(reply["result"]["instructions"].as_str().is_some_and(|text| text.contains("read_window")));
        }
    }

    #[test]
    fn initialize_answers_the_newest_version_otherwise() {
        let line = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#;

        let reply = reply(&mut Protocol::default(), line);

        assert_eq!(reply["result"]["protocolVersion"], "2025-06-18");
    }

    #[test]
    fn a_second_initialize_is_answered_the_same() {
        let mut protocol = initialized();

        let again = reply(&mut protocol, r#"{"jsonrpc":"2.0","id":2,"method":"initialize","params":{}}"#);

        assert_eq!(again["result"]["protocolVersion"], "2025-06-18");
    }

    #[test]
    fn tools_list_is_its_golden() {
        let listed = reply(&mut initialized(), r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
        let mut actual = serde_json::to_string_pretty(&listed["result"]).unwrap();
        actual.push('\n');

        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/control/tools.json");
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(&path, &actual).unwrap();
        }

        assert_eq!(actual, std::fs::read_to_string(&path).unwrap());
        let tools = listed["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), Tool::ALL.len());
        let names: Vec<&str> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();
        let select = names.iter().position(|name| *name == "select").unwrap();
        assert_eq!(names.get(select + 1), Some(&"pick"));
        assert_eq!(names.get(select + 2), Some(&"filter"));
        assert_eq!(names.len(), 17);
        for (tool, listed) in Tool::ALL.iter().zip(tools) {
            assert_eq!(listed["name"], tool.name());
            assert_eq!(listed["inputSchema"]["additionalProperties"], false, "{}", tool.name());
        }
    }

    #[test]
    fn a_second_agent_gets_one_line_of_its_own_error() {
        let line = another_agent();

        assert_eq!(line.iter().position(|byte| *byte == b'\n'), Some(line.len() - 1));
        let refusal = parsed(&line);
        assert_eq!(refusal["error"]["code"], -32001);
        assert_eq!(refusal["error"]["message"], "Another agent is connected to this window.");
        assert_eq!(refusal["id"], Value::Null);
    }

    #[test]
    fn ping_answers_an_empty_result() {
        let reply = reply(&mut Protocol::default(), r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#);

        assert_eq!(reply, json!({ "jsonrpc": "2.0", "id": "p", "result": {} }));
    }

    #[test]
    fn a_call_that_fits_its_schema_is_handed_to_the_session() {
        let line = r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"open","arguments":{"panel":"left","name":"a","row":2}}}"#;

        let handled = initialized().handle(line.as_bytes());

        assert!(
            matches!(&handled, Handled::Call { id, tool: Tool::Open, arguments } if *id == 7 && arguments["row"] == 2)
        );
    }

    #[test]
    fn a_call_without_arguments_fits_a_tool_that_needs_none() {
        let handled = initialized().handle(call("read_report").as_bytes());

        assert!(matches!(handled, Handled::Call { tool: Tool::ReadReport, .. }));
    }

    #[test]
    fn a_result_has_its_text_and_its_structured_content() {
        let structured = json!({ "code": "x", "n": [1, 2] });

        let answer = parsed(&tool_result(&json!(4), &structured, true));

        assert_eq!(answer["id"], 4);
        assert_eq!(answer["result"]["isError"], true);
        assert_eq!(answer["result"]["structuredContent"], structured);
        let text = answer["result"]["content"][0]["text"].as_str().unwrap();
        assert_eq!(serde_json::from_str::<Value>(text).unwrap(), structured);
        assert!(!text.contains('\n'));
    }

    #[test]
    fn a_last_line_without_its_newline_is_read() {
        let mut reader = Cursor::new(b"one\ntwo".to_vec());

        assert_eq!(read_line(&mut reader, 16).unwrap(), Line::Message(b"one".to_vec()));
        assert_eq!(read_line(&mut reader, 16).unwrap(), Line::Message(b"two".to_vec()));
        assert_eq!(read_line(&mut reader, 16).unwrap(), Line::End);
    }

    #[test]
    fn a_line_of_exactly_the_limit_is_read_and_one_byte_more_is_not() {
        let mut reader = Cursor::new(b"abcd\nabcde\nxy\n".to_vec());

        assert_eq!(read_line(&mut reader, 4).unwrap(), Line::Message(b"abcd".to_vec()));
        assert_eq!(read_line(&mut reader, 4).unwrap(), Line::TooLong);
        assert_eq!(read_line(&mut reader, 4).unwrap(), Line::Message(b"xy".to_vec()));
        assert_eq!(read_line(&mut reader, 4).unwrap(), Line::End);
    }
}
