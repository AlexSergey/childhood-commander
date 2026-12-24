//! The viewer and an agent: what it reads of a shown file, and the canary, one made-up word that stands inside files
//! and in no name, which is nowhere but in the window.

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use commander_control::{NOT_EXPOSED, Session, Silent, Witness};
use commander_core::{
    AgentPlace, CommandError, CopyWhat, Event, FindHow, FindQuery, FindState, PanelId, ViewerBody, ViewerMode,
    ViewerRequest, ViewerView,
};
use commander_engine::{Engine, Served};
use commander_sandbox::CaseFile;
use commander_testing::{FakeDesktop, FakePreviews, Gate};
use serde_json::{Value, json};

use super::support::{Composed, call};
use crate::support::{GUARD, wait_for};

/// The word that stands in the files, in no name.
const CANARY: &str = "quokkazil";

/// The files of the canary's case that hold the word, each with the mode it is first shown in.
const FILES: [(&str, ViewerMode); 8] = [
    ("a.txt", ViewerMode::Text),
    ("t.csv", ViewerMode::Table),
    ("d.md", ViewerMode::Markdown),
    ("k.json", ViewerMode::Tree),
    ("p.html", ViewerMode::Html),
    ("x.xml", ViewerMode::Tree),
    ("s.svg", ViewerMode::Image),
    ("b.bin", ViewerMode::Hex),
];

/// The word in a first line, a cell, a heading, a key, a title, a comment and an address.
const CASE: &str = r##"
feature = "viewer"

[[case]]
name = "files that hold a word of their own"
kind = "positive"
[[case.dir]]
path = "home/dst"
[[case.file]]
path = "home/a.txt"
text = "quokkazil on the first line\nand a second one\n"
[[case.file]]
path = "home/t.csv"
text = "name,note\nfirst,quokkazil\n"
[[case.file]]
path = "home/d.md"
text = "# quokkazil\n\n[quokkazil](https://quokkazil.example/quokkazil?q=quokkazil)\n\n[write](mailto:quokkazil@quokkazil.example?subject=quokkazil)\n\n![quokkazil](https://quokkazil.example/quokkazil.png)\n"
[[case.file]]
path = "home/k.json"
text = '{"quokkazil": "quokkazil"}'
[[case.file]]
path = "home/p.html"
text = '<html><head><title>quokkazil</title></head><body><!-- quokkazil --><h1>quokkazil</h1><a href="https://quokkazil.example/quokkazil">quokkazil</a><script>quokkazil()</script></body></html>'
[[case.file]]
path = "home/x.xml"
text = '<quokkazil quokkazil="quokkazil"><!-- quokkazil -->quokkazil</quokkazil>'
[[case.file]]
path = "home/s.svg"
text = '<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><title>quokkazil</title><text>quokkazil</text></svg>'
[[case.file]]
path = "home/b.bin"
hex = "00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 71 75 6f 6b 6b 61 7a 69 6c 00"
[case.expect]
"##;

/// Whether `text` holds the word: as letters, or as its bytes written as a list of numbers, decimal or hex, as `Debug`
/// and JSON write them.
fn holds(text: &str) -> bool {
    let text = text.to_lowercase();
    let numbers = text.replace("0x", "").split_whitespace().collect::<String>();
    let listed = |write: fn(&u8) -> String| CANARY.as_bytes().iter().map(write).collect::<Vec<_>>().join(",");
    text.contains(CANARY)
        || numbers.contains(&listed(u8::to_string))
        || numbers.contains(&listed(|byte| format!("{byte:x}")))
}

#[track_caller]
fn assert_without(text: &str, what: &str) {
    assert!(!holds(text), "{what} holds the word of a file: {text}");
}

/// The canary's case composed, the user's clipboard kept, and a session on it.
fn composed() -> (Composed, Arc<FakeDesktop>) {
    let file = CaseFile::parse("viewer", CASE).expect("the canary's case");
    let desktop = Arc::new(FakeDesktop::new());
    let kept = Arc::clone(&desktop);
    (Composed::of(&file, &file.cases[0], |host| host.desktop = kept), desktop)
}

/// The whole answer of `tool`, as the protocol sends it.
fn raw(session: &mut Session<'_>, tool: &str, arguments: Value) -> String {
    let mut request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool } });
    request["params"]["arguments"] = arguments;
    let answer = session.answer(request.to_string().as_bytes()).expect("an answer");
    String::from_utf8(answer).expect("an answer in UTF-8")
}

/// Calls `tool` and asserts that neither its answer nor any read after it holds the word; its structured content.
#[track_caller]
fn told(session: &mut Session<'_>, tool: &str, arguments: Value) -> Value {
    let answer = raw(session, tool, arguments);
    assert_without(&answer, tool);
    for (read, arguments) in [
        ("read_window", json!({})),
        ("read_report", json!({})),
        ("read_log", json!({})),
        ("read_trace", json!({})),
        ("wait_until", json!({ "what": "panel-listed", "panel": "left" })),
    ] {
        assert_without(&raw(session, read, arguments), read);
    }
    let answer: Value = serde_json::from_str(&answer).expect("a JSON answer");
    answer["result"]["structuredContent"].clone()
}

fn run(session: &mut Session<'_>, command: &str) -> Value {
    told(session, "run_command", json!({ "panel": "left", "command": command }))
}

fn full(engine: &Engine) -> Option<ViewerView> {
    engine.snapshot().expect("a snapshot").viewer
}

fn quick(engine: &Engine) -> Option<ViewerView> {
    engine.snapshot().expect("a snapshot").quick_view
}

/// The view `of` gives once it is `ready`, by the events that bring it.
fn shown(
    events: &Receiver<Event>,
    of: impl Fn() -> Option<ViewerView>,
    ready: impl Fn(&ViewerView) -> bool,
) -> ViewerView {
    loop {
        if let Some(view) = of().filter(|view| ready(view)) {
            return view;
        }
        events.recv_timeout(GUARD).expect("the view within the guard");
    }
}

/// Whether the body of `view` is what its mode shows.
fn is_drawn(view: &ViewerView) -> bool {
    matches!(
        (view.mode, &view.body),
        (ViewerMode::Image, ViewerBody::Image { .. })
            | (ViewerMode::Markdown, ViewerBody::Markdown { .. })
            | (ViewerMode::Html, ViewerBody::Html { .. })
            | (ViewerMode::Table, ViewerBody::Table(_))
            | (ViewerMode::Tree, ViewerBody::Tree(_))
            | (ViewerMode::Text, ViewerBody::Text(_))
            | (ViewerMode::Hex, ViewerBody::Hex(_))
            | (ViewerMode::Info, ViewerBody::Info { .. })
    )
}

/// What the window itself has of the file in `view`: its body, or what the channel gives for the body's address.
fn in_the_window(engine: &Engine, view: &ViewerView) -> String {
    match &view.body {
        ViewerBody::Image { address, .. } | ViewerBody::Html { address } => {
            let path = address.strip_prefix("view://localhost").expect("an address of the channel");
            let served = match engine.serve(path) {
                Served::Found { bytes, .. } => Some(bytes),
                Served::NotFound => None,
            };
            let bytes = served.expect("the address is served");
            String::from_utf8_lossy(&bytes).into_owned()
        }
        ViewerBody::Hex(hex) => hex.rows.iter().map(|row| row.text.as_str()).collect(),
        body => serde_json::to_string(body).expect("the body"),
    }
}

/// Every kept text of the window that is printed, and every event's, is without the word.
fn printed(engine: &Engine, events: &Receiver<Event>) {
    assert_without(&format!("{:?}", engine.snapshot().expect("a snapshot")), "the snapshot's debug text");
    while let Ok(event) = events.try_recv() {
        assert_without(&format!("{event:?}"), "an event's debug text");
    }
}

/// The command of the agent that shows the file in `mode`.
fn command_of(mode: ViewerMode) -> &'static str {
    match mode {
        ViewerMode::Text => "viewer-text",
        ViewerMode::Hex => "viewer-hex",
        ViewerMode::Info => "viewer-info",
        ViewerMode::Image | ViewerMode::Markdown | ViewerMode::Html | ViewerMode::Table | ViewerMode::Tree => {
            "viewer-rendered"
        }
    }
}

/// Each file of `FILES` shown in each of its modes, in full by the agent and in the quick view; after each the window
/// has the word, and no answer, read or printed text does. `seen` is told each mode that the word was found in.
fn walk(composed: &Composed, session: &mut Session<'_>, mut seen: impl FnMut(&str, ViewerMode)) {
    let engine = composed.engine();
    let events = engine.subscribe();
    let mut check = |name: &str, view: &ViewerView| {
        assert!(view.name == name && is_drawn(view), "{name}: {:?} {:?}", view.mode, view.body);
        if view.mode != ViewerMode::Info {
            assert!(holds(&in_the_window(engine, view)), "{name} as {:?} shows no word of it", view.mode);
            seen(name, view.mode);
        }
    };
    for (name, first) in FILES {
        told(session, "put_cursor", json!({ "panel": "left", "name": name }));
        run(session, "view");
        let view = shown(&events, || full(engine), |view| view.name == name && is_drawn(view));
        assert_eq!(view.mode, first, "{name}");
        for mode in view.modes {
            run(session, command_of(mode));
            check(name, &shown(&events, || full(engine), |view| view.mode == mode && is_drawn(view)));
            printed(engine, &events);
        }
        run(session, "viewer-close");
    }
    run(session, "quick-view");
    for (name, _) in FILES {
        told(session, "put_cursor", json!({ "panel": "left", "name": name }));
        let view = shown(&events, || quick(engine), |view| view.name == name && is_drawn(view));
        for mode in view.modes {
            engine.viewer(ViewerRequest::SetMode { viewer: view.viewer, mode }).expect("the mode set");
            check(name, &shown(&events, || quick(engine), |view| view.mode == mode && is_drawn(view)));
            told(session, "read_window", json!({}));
            printed(engine, &events);
        }
    }
    run(session, "quick-view");
}

/// The user finds the word in the text of `a.txt`, and copies it from a text, a table, a tree and the bytes.
fn found_and_copied(composed: &Composed, desktop: &FakeDesktop, session: &mut Session<'_>) {
    let engine = composed.engine();
    let events = engine.subscribe();
    let cases = [
        ("a.txt", ViewerMode::Text),
        ("t.csv", ViewerMode::Table),
        ("k.json", ViewerMode::Tree),
        ("b.bin", ViewerMode::Hex),
    ];
    for (name, mode) in cases {
        told(session, "put_cursor", json!({ "panel": "left", "name": name }));
        run(session, "view");
        let view = shown(&events, || full(engine), |view| view.name == name && view.mode == mode && is_drawn(view));
        let viewer = view.viewer;
        let copy = match &view.body {
            ViewerBody::Text(body) => {
                let query =
                    FindQuery { text: CANARY.to_owned(), how: FindHow::Text, match_case: false, whole_words: false };
                engine.viewer(ViewerRequest::Find { viewer, query, back: false, asked: 1 }).expect("a search");
                let is_found = |view: &ViewerView| {
                    view.find.as_ref().is_some_and(|find| matches!(find.state, FindState::Found { .. }))
                };
                shown(&events, || full(engine), is_found);
                Some((CopyWhat::All, body.read))
            }
            ViewerBody::Table(body) => {
                let row = body.rows.iter().find(|row| row.cells.iter().any(|cell| holds(cell)));
                Some((CopyWhat::Cell { row: row.expect("a row with the word").row, column: 1 }, body.read))
            }
            ViewerBody::Tree(body) => Some((CopyWhat::Node { node: body.rows[0].node }, body.read)),
            ViewerBody::Hex(body) => Some((CopyWhat::Bytes { from: 0, to: body.size, as_text: true }, body.read)),
            _ => None,
        };
        let (what, read) = copy.expect("a body that is copied from");
        let copies = desktop.copied().len();
        engine.viewer(ViewerRequest::Copy { viewer, what, read }).expect("a copy");
        shown(&events, || full(engine), |view| view.said.is_some());
        assert!(desktop.copied().get(copies).is_some_and(|text| holds(text)), "{name}: nothing copied");
        told(session, "read_window", json!({}));
        printed(engine, &events);
        run(session, "viewer-close");
    }
}

/// The user's copy of `a.txt` into `dst`, run by the agent: the journal has a run then.
fn copied_a_file(session: &mut Session<'_>) {
    told(session, "open", json!({ "panel": "right", "name": "dst" }));
    told(session, "put_cursor", json!({ "panel": "left", "name": "a.txt" }));
    let acted = run(session, "file-operations.copy");
    told(session, "answer", json!({ "question": acted["question"]["id"], "answer": "confirm" }));
    told(session, "wait_until", json!({ "what": "operation-ended" }));
}

/// The text of every file below `folder`, and every name.
fn files_of(folder: &Path, into: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let entry = entry.expect("an entry");
        if entry.file_type().expect("its kind").is_dir() {
            files_of(&entry.path(), into);
        } else {
            let bytes = std::fs::read(entry.path()).expect("the file");
            into.push((entry.path().display().to_string(), String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
}

/// The user opens `name` and follows its link: the question before the browser is shown, with the word in it.
fn asked_about_a_link(composed: &Composed, name: &str, follow: impl FnOnce(&Engine, &ViewerView)) {
    let engine = composed.engine();
    let events = engine.subscribe();
    let rows = engine.snapshot().expect("a snapshot").left.rows.entries;
    let entry = rows.iter().find(|row| row.name == name).expect("the file").id;
    engine.move_cursor(PanelId::Left, commander_core::CursorMove::To { entry }).expect("the cursor");
    engine.viewer(ViewerRequest::Open { panel: PanelId::Left }).expect("the viewer");
    let view = shown(&events, || full(engine), |view| view.name == name && is_drawn(view));
    follow(engine, &view);
    let asked = wait_for(&events, |event| matches!(event, Event::QuestionAsked { .. }));
    assert_without(&format!("{asked:?}"), "the question's debug text");
    let question = engine.snapshot().expect("a snapshot").question.expect("a question");
    let message = serde_json::to_string(&question).expect("the question");
    assert!(holds(&message), "the user's question holds no address of the file: {message}");
}

fn follow_the_first(engine: &Engine, view: &ViewerView) {
    engine.viewer(ViewerRequest::Follow { viewer: view.viewer, link: 0 }).expect("the link followed");
}

fn follow_the_second(engine: &Engine, view: &ViewerView) {
    engine.viewer(ViewerRequest::Follow { viewer: view.viewer, link: 1 }).expect("the link followed");
}

/// The click on the first link of a page: the address the writer put in its place.
fn click_in_the_page(engine: &Engine, view: &ViewerView) {
    let page = in_the_window(engine, view);
    let start = page.find("view://localhost/").expect("a link of the channel");
    let link = page.get(start..).expect("the rest of the page");
    let address: String = link.chars().take_while(|character| *character != '"').collect();
    assert!(!engine.page_navigates(&address), "{address}");
}

/// How the user follows a link of the shown file.
type Follow = fn(&Engine, &ViewerView);

/// The three links whose address is a word of their file: of a document, to the web and by mail, and of a page.
fn links() -> [(&'static str, Follow); 3] {
    [("d.md", follow_the_first), ("d.md", follow_the_second), ("p.html", click_in_the_page)]
}

fn assert_refused(session: &mut Session<'_>, id: &str, code: &str) {
    let (refused, is_error) = call(session, "run_command", json!({ "panel": "left", "command": id }));
    assert!(is_error, "{id}: {refused}");
    assert_eq!(refused["code"], code, "{id}: {refused}");
    assert_without(&refused.to_string(), id);
}

/// The viewer's commands an agent may run.
const EXPOSED: [&str; 10] = [
    "viewer-close",
    "viewer-rendered",
    "viewer-text",
    "viewer-hex",
    "viewer-info",
    "viewer-reload",
    "viewer-next",
    "viewer-previous",
    "viewer-mark",
    "viewer-back",
];

mod negative {
    use super::*;

    #[test]
    fn holds_finds_no_word_that_is_not_there() {
        let other = "quokkazim".as_bytes();
        let part = &CANARY.as_bytes()[1..];
        let texts = [
            "quokka zil".to_owned(),
            format!("{other:?}"),
            format!("{other:x?}"),
            format!("{part:?}"),
            serde_json::to_string(part).expect("numbers"),
        ];

        for text in texts {
            assert!(!holds(&text), "{text}");
        }
    }

    #[test]
    fn the_canary_is_found_where_it_must_be() {
        let (composed, _desktop) = composed();
        let mut session = composed.session(AgentPlace::Sandbox);
        let mut found = Vec::new();

        walk(&composed, &mut session, |name, mode| found.push((name.to_owned(), mode)));

        assert!(holds("QuokkaZil"));
        for (name, first) in FILES {
            for mode in [first, ViewerMode::Hex] {
                // In full and in the quick view.
                let times = found.iter().filter(|(of, as_)| of == name && *as_ == mode).count();
                assert!(times >= 2, "{name} as {mode:?}: {times}");
            }
        }
    }

    #[test]
    fn no_word_of_a_shown_file_reaches_an_agent() {
        let (composed, desktop) = composed();
        composed.engine().set_debug_journal(true).expect("the journal on");
        let mut session = composed.session(AgentPlace::Sandbox);

        walk(&composed, &mut session, |_, _| {});
        found_and_copied(&composed, &desktop, &mut session);
    }

    #[test]
    fn no_word_of_a_shown_file_is_in_the_journal() {
        let (composed, desktop) = composed();
        composed.engine().set_debug_journal(true).expect("the journal on");
        let mut session = composed.session(AgentPlace::Sandbox);
        walk(&composed, &mut session, |_, _| {});
        found_and_copied(&composed, &desktop, &mut session);
        for (name, follow) in links() {
            asked_about_a_link(&composed, name, follow);
            let (acted, _) = call(&mut session, "read_window", json!({}));
            let question = acted["question"]["id"].clone();
            told(&mut session, "answer", json!({ "question": question, "answer": "cancel" }));
        }
        copied_a_file(&mut session);

        let mut journal = Vec::new();
        files_of(&composed.journal(), &mut journal);
        assert!(journal.iter().any(|(_, text)| text.contains("a.txt")), "no run was written: {journal:?}");
        let mut data = Vec::new();
        files_of(composed.journal().parent().expect("the data folder"), &mut data);
        assert!(data.len() > journal.len(), "{data:?}");
        for (path, text) in journal.iter().chain(&data) {
            assert_without(text, path);
        }
    }

    #[test]
    fn no_error_and_no_debug_text_holds_a_word_of_a_shown_file() {
        let (composed, _desktop) = composed();
        let engine = composed.engine();
        let events = engine.subscribe();
        let mut session = composed.session(AgentPlace::Sandbox);
        told(&mut session, "put_cursor", json!({ "panel": "left", "name": "d.md" }));
        run(&mut session, "view");
        let viewer = full(engine).expect("a viewer").viewer;

        let mut errors: Vec<CommandError> = [
            ViewerRequest::SetMode { viewer, mode: ViewerMode::Table },
            ViewerRequest::GoTo { viewer, text: "1".to_owned(), asked: 1 },
            ViewerRequest::Browse { viewer, step: commander_core::BrowseStep::Next },
            ViewerRequest::Mark { viewer },
        ]
        .into_iter()
        .filter_map(|request| engine.viewer(request).err())
        .collect();
        run(&mut session, "viewer-close");
        errors.extend(engine.viewer(ViewerRequest::Reload { viewer }).err());
        errors.extend(engine.viewer_text(viewer).err());

        assert_eq!(errors.len(), 6, "{errors:?}");
        for error in errors {
            assert_without(&format!("{error:?} {error} {:?}", error.refusal()), "an error");
        }
        assert_refused(&mut session, "viewer-text", "unknown-viewer");
        printed(engine, &events);
    }

    #[test]
    fn the_address_of_a_links_question_is_not_read() {
        let (composed, _desktop) = composed();
        let mut session = composed.session(AgentPlace::Sandbox);
        for (name, follow) in links() {
            asked_about_a_link(&composed, name, follow);

            let window = told(&mut session, "read_window", json!({}));
            let question = &window["question"];
            assert!(question["id"].is_u64(), "{window}");
            assert_eq!((&question["message"], &question["danger"]), (&Value::Null, &Value::Null), "{question}");
            for (act, arguments) in [
                ("activate_panel", json!({ "panel": "left" })),
                ("put_cursor", json!({ "panel": "left", "name": name })),
            ] {
                let acted = told(&mut session, act, arguments);
                let question = &acted["question"];
                assert!(question["id"].is_u64(), "{act}: {acted}");
                assert_eq!((&question["message"], &question["danger"]), (&Value::Null, &Value::Null), "{act}");
            }
            // A wait words no question: one that began to would have to word it without its message too.
            let waited = told(&mut session, "wait_until", json!({ "what": "question-asked", "limitMs": 1 }));
            assert_eq!(waited, json!({ "reached": true }));
            told(&mut session, "answer", json!({ "question": question["id"], "answer": "cancel" }));
            run(&mut session, "viewer-close");
        }
    }

    #[test]
    fn an_agent_may_not_open_a_link() {
        let (composed, desktop) = composed();
        let mut session = composed.session(AgentPlace::Sandbox);
        for (name, follow) in links() {
            asked_about_a_link(&composed, name, follow);
            let window = told(&mut session, "read_window", json!({}));
            let question = window["question"].clone();
            let may: Vec<(&str, bool)> = question["answers"]
                .as_array()
                .expect("the answers")
                .iter()
                .map(|answer| (answer["key"].as_str().expect("a key"), answer["agentMay"] == true))
                .collect();
            assert_eq!(may, [("confirm", false), ("cancel", true)], "{question}");

            let confirmed = raw(&mut session, "answer", json!({ "question": question["id"], "answer": "confirm" }));

            assert_without(&confirmed, "the refused answer");
            assert!(confirmed.contains("\"isError\":true"), "{confirmed}");
            let still = told(&mut session, "read_window", json!({}));
            assert_eq!(still["question"]["id"], question["id"], "the question stays for the user");
            let cancelled = told(&mut session, "answer", json!({ "question": question["id"], "answer": "cancel" }));
            assert_eq!(cancelled["outcome"], "done", "{cancelled}");
            run(&mut session, "viewer-close");
        }
        assert_eq!(desktop.opened(), Vec::<String>::new());
    }

    #[test]
    fn a_viewer_command_not_exposed_is_refused() {
        let (composed, _desktop) = composed();
        let mut session = composed.session(AgentPlace::Sandbox);
        told(&mut session, "put_cursor", json!({ "panel": "left", "name": "a.txt" }));
        run(&mut session, "view");
        let hidden: Vec<&&str> = NOT_EXPOSED.iter().filter(|id| id.starts_with("viewer-")).collect();
        let before = full(composed.engine());

        for id in &hidden {
            assert_refused(&mut session, id, "not-exposed");
        }

        assert_eq!(hidden.len(), 17);
        assert_eq!(full(composed.engine()).map(|view| view.mode), before.map(|view| view.mode));
    }

    #[test]
    fn a_viewer_command_with_no_viewer_is_refused() {
        let (composed, _desktop) = composed();
        let mut session = composed.session(AgentPlace::Sandbox);

        for id in EXPOSED {
            assert_refused(&mut session, id, "unknown-viewer");
        }

        assert_eq!(full(composed.engine()), None);
    }
}

mod positive {
    use super::*;

    #[test]
    fn holds_finds_the_word_however_it_is_written() {
        let bytes = CANARY.as_bytes();
        let texts = [
            "a QuokkaZil b".to_owned(),
            format!("{bytes:?}"),
            format!("{bytes:#?}"),
            format!("{bytes:x?}"),
            format!("{bytes:X?}"),
            format!("{bytes:#x?}"),
            serde_json::to_string(bytes).expect("numbers"),
            serde_json::to_string_pretty(bytes).expect("numbers"),
            format!("row [0, {}, 0]", "113, 117, 111, 107, 107, 97, 122, 105, 108"),
        ];

        for text in texts {
            assert!(holds(&text), "{text}");
        }
    }

    #[test]
    fn an_agent_reads_what_is_shown() {
        let (composed, _desktop) = composed();
        let mut session = composed.session(AgentPlace::Sandbox);
        let none = told(&mut session, "read_window", json!({}));
        assert_eq!((&none["viewer"], &none["quickView"]), (&Value::Null, &Value::Null));
        told(&mut session, "put_cursor", json!({ "panel": "left", "name": "d.md" }));

        run(&mut session, "view");
        let window = told(&mut session, "read_window", json!({}));

        let expected = json!({
            "name": "d.md",
            "mode": "markdown",
            "modes": ["markdown", "text", "hex", "info"],
            "notes": ["1 image on the web is not loaded."],
            "failed": null,
            "at": null,
            "of": null,
        });
        assert_eq!(window["viewer"], expected);
        assert_eq!(window["quickView"], Value::Null);
    }

    #[test]
    fn an_agent_goes_through_the_pictures() {
        let composed = Composed::case("viewer", "through the pictures of a folder");
        let mut session = composed.session(AgentPlace::Sandbox);
        told(&mut session, "open", json!({ "panel": "left", "name": "p13" }));
        told(&mut session, "put_cursor", json!({ "panel": "left", "name": "1.svg" }));
        run(&mut session, "view");

        run(&mut session, "viewer-next");
        let window = told(&mut session, "read_window", json!({}));

        let viewer = &window["viewer"];
        assert_eq!((&viewer["name"], &viewer["at"], &viewer["of"]), (&json!("2.svg"), &json!(2), &json!(3)));
    }

    #[test]
    fn the_exposed_viewer_commands_are_listed() {
        let (composed, _desktop) = composed();
        let mut session = composed.session(AgentPlace::Sandbox);

        let listed = told(&mut session, "list_commands", json!({}));

        let ids: Vec<&str> = listed["commands"]
            .as_array()
            .expect("the commands")
            .iter()
            .filter_map(|command| command["id"].as_str())
            .filter(|id| id.starts_with("view") || *id == "quick-view")
            .collect();
        for id in EXPOSED.iter().chain(&["view", "quick-view"]) {
            assert!(ids.contains(id), "{id} is not listed: {ids:?}");
        }
        assert_eq!(ids.len(), EXPOSED.len() + 2, "{ids:?}");
    }

    /// Opens the gate of the decoder once the viewer says that the file is opening.
    struct Opens(Arc<Gate>);

    impl Witness for Opens {
        fn saw(&mut self, event: &Event) -> bool {
            if matches!(event, Event::ViewerChanged { viewer: Some(view) } if view.body == ViewerBody::Opening) {
                assert!(self.0.wait_until_reached(), "the decoder was not asked");
                self.0.open();
            }
            Silent.saw(event)
        }
    }

    #[test]
    fn a_played_view_ends_when_the_file_is_shown() {
        // A TIFF is a picture macOS decodes.
        const TIFF: &str = "feature = \"viewer\"\n[[case]]\nname = \"a tiff\"\nkind = \"positive\"\n\
                            [[case.file]]\npath = \"home/p.tif\"\nhex = \"49 49 2a 00 08 00 00 00 00 00 00 00\"\n\
                            [case.expect]\n";
        let file = CaseFile::parse("viewer", TIFF).expect("the case");
        let (previews, gate) = FakePreviews::of(2, 2).held();
        let composed = Composed::of(&file, &file.cases[0], |host| host.previews = Arc::new(previews));
        let mut session = composed.session(AgentPlace::Sandbox);
        told(&mut session, "put_cursor", json!({ "panel": "left", "name": "p.tif" }));
        let request = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "run_command", "arguments": { "panel": "left", "command": "view" } },
        });

        let answer = session.answer_with(request.to_string().as_bytes(), &mut Opens(gate)).expect("an answer");

        let answer: Value = serde_json::from_slice(&answer).expect("a JSON answer");
        assert_eq!(answer["result"]["structuredContent"]["outcome"], "done", "{answer}");
        let body = full(composed.engine()).map(|view| view.body);
        assert!(matches!(body, Some(ViewerBody::Image { .. })), "{body:?}");
    }
}
