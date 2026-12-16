//! The messages of the Model Context Protocol (MCP) as the tools need them: JSON-RPC 2.0, one JSON object a line, read
//! with a limit. Nothing here knows the engine: a line becomes a reply, a checked call or nothing.

mod schema;
#[cfg(test)]
mod tests;

use std::io::{self, BufRead, ErrorKind};

use serde_json::{Map, Value, json};

pub(crate) use schema::{Field, Kind, ROW, check, input_schema};

use crate::tools::Tool;

/// The longest message read: 1 MiB, its `\n` not counted.
pub const MESSAGE_LIMIT: usize = 1 << 20;

/// The protocol's versions answered, the newest first.
pub const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const ANOTHER_AGENT: i64 = -32001;

const INSTRUCTIONS: &str = "This is the window of Childhood Commander, a two-panel file manager for macOS: read it \
with read_window and act with the other tools, as a person would with the keyboard and the menus. An answer that only \
the user may give is refused with needs-the-user, and the question stays in the window for the user to answer.";

/// One line of the stream.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Line {
    /// A line within the limit, without its `\n`.
    Message(Vec<u8>),
    /// A line over the limit, read to its end and dropped.
    TooLong,
    /// Nothing is left to read.
    End,
}

/// Reads up to the next `\n`, keeping at most `limit` bytes: a longer line is read to its end and dropped
/// (`TooLong`). A last line without `\n` is a `Message`; then `End`.
pub(crate) fn read_line(reader: &mut impl BufRead, limit: usize) -> io::Result<Line> {
    let mut line = Vec::new();
    let mut too_long = false;
    let mut read_any = false;
    loop {
        let available = match reader.fill_buf() {
            Ok(available) => available,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if available.is_empty() {
            break;
        }
        read_any = true;
        let newline = available.iter().position(|byte| *byte == b'\n');
        let chunk = newline.unwrap_or(available.len());
        if !too_long {
            if line.len() + chunk > limit {
                too_long = true;
                line = Vec::new();
            } else {
                line.extend_from_slice(&available[..chunk]);
            }
        }
        reader.consume(chunk + usize::from(newline.is_some()));
        if newline.is_some() {
            break;
        }
    }
    Ok(match (read_any, too_long) {
        (false, _) => Line::End,
        (true, true) => Line::TooLong,
        (true, false) => Line::Message(line),
    })
}

/// What a line asks for.
#[derive(Debug)]
pub(crate) enum Handled {
    /// Written back as it is: a result or a JSON-RPC error.
    Reply(Vec<u8>),
    /// A `tools/call` whose arguments fit the tool's schema: the session answers it with `tool_result`.
    Call {
        /// The request's id.
        id: Value,
        /// The tool.
        tool: Tool,
        /// The arguments, checked.
        arguments: Map<String, Value>,
    },
    /// A notification: nothing is written.
    Silent,
}

/// The state of one connection's protocol: whether `initialize` was answered.
#[derive(Debug, Default)]
pub(crate) struct Protocol {
    initialized: bool,
}

impl Protocol {
    pub(crate) fn handle(&mut self, line: &[u8]) -> Handled {
        if line.iter().all(u8::is_ascii_whitespace) {
            return Handled::Silent;
        }
        let Ok(message) = serde_json::from_slice::<Value>(line) else {
            return reply(error(&Value::Null, PARSE_ERROR, "Parse error", None));
        };
        let Some(request) = Request::of(&message) else {
            return reply(error(&usable_id(&message), INVALID_REQUEST, "Invalid Request", None));
        };
        let Some(id) = request.id else {
            return Handled::Silent;
        };
        if !self.initialized && request.method != "initialize" && request.method != "ping" {
            return reply(error(id, INVALID_REQUEST, "Invalid Request", None));
        }
        match request.method {
            "initialize" => {
                self.initialized = true;
                reply(result(id, &initialized(request.params)))
            }
            "ping" => reply(result(id, &json!({}))),
            "tools/list" => reply(result(id, &json!({ "tools": tools() }))),
            "tools/call" => call(id, request.params),
            _ => reply(error(id, METHOD_NOT_FOUND, "Method not found", None)),
        }
    }
}

/// A JSON-RPC request or notification that passed the checks of the envelope.
struct Request<'a> {
    id: Option<&'a Value>,
    method: &'a str,
    params: Option<&'a Value>,
}

impl<'a> Request<'a> {
    fn of(message: &'a Value) -> Option<Self> {
        let object = message.as_object()?;
        if object.get("jsonrpc")? != "2.0" {
            return None;
        }
        let method = object.get("method")?.as_str()?;
        let id = object.get("id");
        if id.is_some_and(|id| !is_usable_id(id)) {
            return None;
        }
        Some(Self { id, method, params: object.get("params") })
    }
}

fn is_usable_id(id: &Value) -> bool {
    id.is_string() || id.is_i64() || id.is_u64()
}

/// The line's id when it is a string or an integer, else null.
fn usable_id(message: &Value) -> Value {
    message.get("id").filter(|id| is_usable_id(id)).cloned().unwrap_or(Value::Null)
}

fn initialized(params: Option<&Value>) -> Value {
    let asked = params.and_then(|params| params.get("protocolVersion")).and_then(Value::as_str);
    let version = VERSIONS.into_iter().find(|version| Some(*version) == asked).unwrap_or(VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "childhood-commander", "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS,
    })
}

fn tools() -> Vec<Value> {
    Tool::ALL
        .iter()
        .map(|tool| {
            json!({
                "name": tool.name(),
                "description": tool.description(),
                "inputSchema": input_schema(tool.fields()),
            })
        })
        .collect()
}

fn call(id: &Value, params: Option<&Value>) -> Handled {
    let invalid = |why: &str| reply(error(id, INVALID_PARAMS, "Invalid params", Some(why)));
    let Some(tool) = params.and_then(|params| params.get("name")).and_then(Value::as_str).and_then(Tool::by_name)
    else {
        return invalid("name: no such tool");
    };
    match check(params.and_then(|params| params.get("arguments")), tool.fields()) {
        Ok(arguments) => Handled::Call { id: id.clone(), tool, arguments },
        Err(why) => invalid(&why),
    }
}

fn reply(bytes: Vec<u8>) -> Handled {
    Handled::Reply(bytes)
}

/// One compact JSON line.
fn line(message: &Value) -> Vec<u8> {
    let mut bytes = message.to_string().into_bytes();
    bytes.push(b'\n');
    bytes
}

fn result(id: &Value, result: &Value) -> Vec<u8> {
    line(&json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn error(id: &Value, code: i64, message: &str, data: Option<&str>) -> Vec<u8> {
    let mut error = json!({ "code": code, "message": message });
    if let Some(data) = data {
        error["data"] = json!(data);
    }
    line(&json!({ "jsonrpc": "2.0", "id": id, "error": error }))
}

/// The answer to a tool's call: its JSON as text and as structured content.
pub(crate) fn tool_result(id: &Value, structured: &Value, is_error: bool) -> Vec<u8> {
    result(
        id,
        &json!({
            "content": [{ "type": "text", "text": structured.to_string() }],
            "structuredContent": structured,
            "isError": is_error,
        }),
    )
}

/// The answer to a line over `MESSAGE_LIMIT`: `-32600`, `id` null.
pub(crate) fn too_long() -> Vec<u8> {
    error(&Value::Null, INVALID_REQUEST, "Invalid Request", Some("the message is longer than 1 MiB"))
}

/// The one line a second connection gets before it is closed: `-32001`, `id` null, `\n` ended.
pub fn another_agent() -> Vec<u8> {
    error(&Value::Null, ANOTHER_AGENT, "Another agent is connected to this window.", None)
}
