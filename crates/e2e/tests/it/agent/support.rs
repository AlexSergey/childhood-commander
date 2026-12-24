//! The JSON-RPC helpers of the agent's tests: a session past `initialize`, a tool's call answered through
//! `Session::answer`, and a case of the sandboxes composed for a session.

use commander_app::Host;
use commander_control::Session;
use commander_core::AgentPlace;
use commander_engine::Engine;
use commander_sandbox::{Case, CaseFile};
use commander_testing::TreeSnapshot;
use serde_json::{Value, json};

use crate::sandboxes::phones::CasePhones;
use crate::sandboxes::run::{ComposedCase, case_files_folder, compose_case_with, listed_with};

/// Turns the control on, opens a session in `place` and initializes its protocol.
pub(crate) fn initialized(engine: &Engine, place: AgentPlace) -> Session<'_> {
    engine.set_agent_listening(true).expect("listening");
    let mut session = Session::open(engine, place).expect("a session");
    let initialize = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} });
    session.answer(initialize.to_string().as_bytes()).expect("the answer to initialize");
    let initialized = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    assert_eq!(session.answer(initialized.to_string().as_bytes()), None);
    session
}

/// Calls `tool` with `arguments`: its structured content and whether it is an error.
pub(crate) fn call(session: &mut Session<'_>, tool: &str, arguments: Value) -> (Value, bool) {
    let mut request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool } });
    request["params"]["arguments"] = arguments;
    let answer = session.answer(request.to_string().as_bytes()).expect("an answer");
    let answer: Value = serde_json::from_slice(&answer).expect("a JSON answer");
    let result = &answer["result"];
    assert!(result.is_object(), "a result, not an error: {answer}");
    (result["structuredContent"].clone(), result["isError"] == true)
}

/// A case of `fixtures/sandboxes/` composed in sandbox mode, both panels settled and the control on; a session is
/// opened on it by `session`.
pub(crate) struct Composed {
    case: ComposedCase,
    _phones: CasePhones,
}

impl Composed {
    /// The case `case` of `fixtures/sandboxes/<feature>.toml`, composed by `compose_case`, both panels settled.
    pub(crate) fn case(feature: &str, case: &str) -> Self {
        let case_file = CaseFile::read(&case_files_folder(), feature).expect("the case file");
        let case = case_file.cases.iter().find(|each| each.name == case).expect("the case");
        Self::of(&case_file, case, |_| {})
    }

    /// `case` of `case_file` composed as `Composed::case` does, the app's host changed by `prepare`.
    pub(crate) fn of(case_file: &CaseFile, case: &Case, prepare: impl FnOnce(&mut Host)) -> Self {
        let phones = CasePhones::of(case);
        let composed = compose_case_with(case_file, case, &phones, prepare).expect("the case composed");
        let engine = &composed.composition.engine;
        let events = engine.subscribe();
        listed_with(engine, &events, &phones, &composed.disks).expect("the panels listed");
        engine.set_agent_listening(true).expect("listening");
        Self { case: composed, _phones: phones }
    }

    /// The app's engine.
    pub(crate) fn engine(&self) -> &Engine {
        &self.case.composition.engine
    }

    /// A session at `place`, initialized.
    pub(crate) fn session(&self, place: AgentPlace) -> Session<'_> {
        initialized(self.engine(), place)
    }

    /// The sandbox's tree, without its data folder.
    pub(crate) fn tree(&self) -> TreeSnapshot {
        TreeSnapshot::take_without(&self.case.sandbox, &self.case.data).expect("the sandbox's tree")
    }

    /// The settings file's text in the sandbox's data folder, if there is one. Not the whole folder: the session the
    /// engine writes there after each landing, on a thread of its own, is no setting.
    pub(crate) fn settings(&self) -> Option<String> {
        std::fs::read_to_string(self.case.sandbox.join(&self.case.data).join("settings.json")).ok()
    }

    /// The debug journal's folder in the sandbox's data folder.
    pub(crate) fn journal(&self) -> std::path::PathBuf {
        self.case.sandbox.join(&self.case.data).join(commander_store::JOURNAL_FOLDER)
    }

    /// The text of the file at `path` below the sandbox.
    pub(crate) fn text(&self, path: &str) -> String {
        std::fs::read_to_string(self.case.sandbox.join(path)).expect("the file's text")
    }

    /// The temporary folder the case lives in, removed when this is dropped.
    pub(crate) fn folder(&self) -> std::path::PathBuf {
        self.case.tree.root().to_path_buf()
    }

    /// The folder beside the sandbox, which nothing may change.
    pub(crate) fn outside(&self) -> TreeSnapshot {
        TreeSnapshot::take(&self.case.outside).expect("the outside tree")
    }
}
