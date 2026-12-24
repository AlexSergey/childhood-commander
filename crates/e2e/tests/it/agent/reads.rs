//! The reads of an agent's session through `Session::answer`, on an engine over a fixture tree: the window, the
//! report, the session's own list and the commands, in the window's words, each call a line of the session.

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use commander_control::Session;
use commander_core::{
    AGENT_TOOL_LIST_COMMANDS, AGENT_TOOL_OPEN, AGENT_TOOL_READ_LOG, AGENT_TOOL_READ_REPORT, AGENT_TOOL_READ_WINDOW,
    ActionId, AgentLine, AgentPlace, AnswerKey, Event, FavouriteEdit, FieldAnswer, FieldValue, LineKind, ListingState,
    OperationReport, PanelId, REPORT_SKIPPED_NOT_OLDER, ReportLine, SelectRequest, TextArg, Transfer, TransferFacts,
    core_commands, core_text, name_field, transfer_question,
};
use commander_engine::Engine;
use commander_testing::{FixtureTree, Node, RecordingOperations, TreeSnapshot};
use serde_json::{Value, json};

use super::support::{call, initialized};
use crate::support::{engine, engine_operating, settle, wait_for};

/// The home: a folder and three files of 5, 7 and 9 bytes.
const HOME: &[Node<'_>] =
    &[Node::Folder("docs"), Node::File("a.txt", 5), Node::File("b.txt", 7), Node::File("c.txt", 9)];

/// The core commands an agent never runs.
const NOT_EXPOSED: [&str; 32] = [
    "open-settings",
    "show-keys",
    "toggle-agent-control",
    "toggle-debug-journal",
    "user-menu",
    "show-menu",
    "context-menu",
    "open-palette",
    "toggle-button-bar",
    "toggle-folders-first",
    "toggle-hidden",
    "clear-history",
    "add-favourite",
    "add-favourite-both",
    "quit",
    "viewer-zoom-in",
    "viewer-zoom-out",
    "viewer-actual-size",
    "viewer-fit",
    "viewer-rotate-right",
    "viewer-rotate-left",
    "viewer-slideshow",
    "viewer-wrap",
    "viewer-encoding",
    "viewer-find",
    "viewer-find-next",
    "viewer-find-previous",
    "viewer-go-to",
    "viewer-select-all",
    "viewer-copy",
    "viewer-outline",
    "viewer-quick-look",
];

/// The engine's trees, removed when this is dropped.
struct Trees {
    home: FixtureTree,
    data: FixtureTree,
}

impl Trees {
    fn new() -> Self {
        Self { home: FixtureTree::build(HOME).unwrap(), data: FixtureTree::build(&[]).unwrap() }
    }
}

/// `support::engine` over `trees`, both panels listed, with a receiver of its events.
fn started(trees: &Trees) -> (Engine, Receiver<Event>) {
    let engine = engine(trees.home.root(), &trees.data.root().join("data"));
    let events = engine.subscribe();
    settle(&engine, &events);
    (engine, events)
}

/// Each entry of a read panel's rows as `(name, row, kind, size)`.
fn rows(panel: &Value) -> Vec<(Value, Value, Value, Value)> {
    let entries = panel["rows"]["entries"].as_array().expect("the rows' entries");
    entries
        .iter()
        .map(|row| (row["name"].clone(), row["row"].clone(), row["kind"].clone(), row["size"].clone()))
        .collect()
}

fn ids(listed: &Value) -> Vec<String> {
    let commands = listed["commands"].as_array().expect("the commands");
    commands.iter().map(|command| command["id"].as_str().expect("an id").to_owned()).collect()
}

/// The next `count` lines the window was told of.
fn told_lines(events: &Receiver<Event>, count: usize) -> Vec<AgentLine> {
    (0..count)
        .map(|_| match wait_for(events, |event| matches!(event, Event::AgentCommand { .. })) {
            Event::AgentCommand { line } => line,
            _ => unreachable!("only an AgentCommand is waited for"),
        })
        .collect()
}

mod negative {
    use super::*;

    #[test]
    fn a_row_window_past_the_listing_is_empty() {
        let trees = Trees::new();
        let (engine, _events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);
        let before = engine.snapshot().unwrap();

        let (read, is_error) = call(&mut session, "read_window", json!({ "first": 10000 }));

        assert!(!is_error, "{read}");
        for panel in ["left", "right"] {
            assert_eq!(read["panels"][panel]["rows"]["entries"], json!([]), "{panel}");
            assert_eq!(read["panels"][panel]["rows"]["total"], 4, "{panel}");
        }
        let after = engine.snapshot().unwrap();
        assert_eq!(after.left.rows.first, before.left.rows.first);
        assert_eq!(after.right.rows.first, before.right.rows.first);
    }

    #[test]
    fn a_panel_without_a_filter_reads_it_empty() {
        let trees = Trees::new();
        let (engine, _events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);

        let (read, is_error) = call(&mut session, "read_window", json!({}));

        assert!(!is_error, "{read}");
        for panel in ["left", "right"] {
            assert_eq!(
                read["panels"][panel]["filter"],
                json!({ "quick": null, "mask": null, "leftOut": 0 }),
                "{panel}"
            );
        }
    }

    #[test]
    fn a_command_not_exposed_is_not_listed() {
        let trees = Trees::new();
        let (engine, _events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);

        let (listed, is_error) = call(&mut session, "list_commands", json!({}));

        assert!(!is_error, "{listed}");
        let ids = ids(&listed);
        assert!(ids.iter().any(|id| id == "select-all"), "{ids:?}");
        for id in NOT_EXPOSED.iter().chain(&["show-breakdown"]) {
            assert!(!ids.iter().any(|listed| listed == id), "{id} is listed");
        }
        let core: Vec<&str> = core_commands().iter().map(|command| command.id).collect();
        for id in &ids {
            assert!(ActionId::parse(id).is_ok() || core.contains(&id.as_str()), "{id} is no action nor core command");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_viewers_commands_are_listed() {
        let trees = Trees::new();
        let (engine, _events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);

        let (listed, is_error) = call(&mut session, "list_commands", json!({}));

        assert!(!is_error, "{listed}");
        let ids = ids(&listed);
        let viewers = ["view", "viewer-close", "viewer-rendered", "viewer-text", "viewer-hex", "viewer-info"];
        for id in viewers.iter().chain(&["viewer-reload", "viewer-next", "viewer-previous", "viewer-mark"]) {
            assert!(ids.iter().any(|listed| listed == id), "{id} is not listed: {ids:?}");
        }
    }

    #[test]
    fn the_window_is_read_in_the_windows_words() {
        let trees = Trees::new();
        let (engine, _events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);

        let (read, is_error) = call(&mut session, "read_window", json!({}));
        let (part, _) = call(&mut session, "read_window", json!({ "panel": "left", "first": 1, "count": 2 }));

        assert!(!is_error, "{read}");
        assert_eq!(read["active"], "left");
        for panel in ["left", "right"] {
            let view = &read["panels"][panel];
            assert_eq!(view["zone"], "Disk");
            assert_eq!(view["folder"], json!([]));
            assert_eq!(view["status"], "4 items, 0 selected");
            assert_eq!(view["selected"], 0);
            assert_eq!(view["notice"], Value::Null);
            assert_eq!(view["stale"], false);
            assert_eq!(view["rows"]["first"], 0);
            assert_eq!(view["rows"]["total"], 4);
            assert_eq!(
                rows(view),
                [
                    (json!("docs"), json!(0), json!("folder"), Value::Null),
                    (json!("a.txt"), json!(1), json!("file"), json!(5)),
                    (json!("b.txt"), json!(2), json!("file"), json!(7)),
                    (json!("c.txt"), json!(3), json!("file"), json!(9)),
                ]
            );
            assert_eq!(view["cursor"], json!({ "name": "docs", "row": 0 }));
        }
        let disk = &read["zones"][0];
        assert_eq!(
            (&disk["name"], &disk["kind"], &disk["notice"], &disk["readOnly"], &disk["mounted"]),
            (&json!("Disk"), &json!("startup-disk"), &Value::Null, &json!(false), &json!(true))
        );
        assert_eq!(read["question"], Value::Null);
        assert_eq!(read["operation"], Value::Null);
        assert_eq!(read["agent"], json!({ "session": session.id().get(), "place": "sandbox" }));
        assert_eq!(part["panels"]["right"], Value::Null);
        assert_eq!(part["panels"]["left"]["rows"]["first"], 1);
        assert_eq!(
            rows(&part["panels"]["left"]),
            [(json!("a.txt"), json!(1), json!("file"), json!(5)), (json!("b.txt"), json!(2), json!("file"), json!(7)),]
        );
    }

    #[test]
    fn the_filter_is_read_and_set_by_the_agent() {
        let trees = Trees::new();
        let (engine, _events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);
        let tree = TreeSnapshot::take(trees.home.root()).unwrap();

        let (filtered, is_error) = call(&mut session, "filter", json!({ "panel": "left", "text": "a" }));
        let (read, _) = call(&mut session, "read_window", json!({}));

        assert!(!is_error, "{filtered}");
        assert_eq!(read["panels"]["left"]["filter"], json!({ "quick": "a", "mask": null, "leftOut": 3 }));
        assert_eq!(rows(&read["panels"]["left"]), [(json!("a.txt"), json!(0), json!("file"), json!(5))]);
        assert_eq!(read["panels"]["right"]["filter"], json!({ "quick": null, "mask": null, "leftOut": 0 }));

        let (cleared, is_error) = call(&mut session, "filter", json!({ "panel": "left", "text": "" }));
        let (read, _) = call(&mut session, "read_window", json!({}));

        assert!(!is_error, "{cleared}");
        assert_eq!(read["panels"]["left"]["filter"], json!({ "quick": null, "mask": null, "leftOut": 0 }));
        assert_eq!(read["panels"]["left"]["rows"]["total"], 4);
        assert_eq!(TreeSnapshot::take(trees.home.root()).unwrap(), tree);
    }

    #[test]
    fn read_window_reads_the_picker_in_words() {
        let trees = Trees::new();
        let (engine, _events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);
        let (closed, _) = call(&mut session, "read_window", json!({}));
        assert_eq!(closed["picker"], Value::Null);

        let (opened, is_error) =
            call(&mut session, "run_command", json!({ "panel": "right", "command": "show-places" }));
        let (read, _) = call(&mut session, "read_window", json!({}));

        assert!(!is_error, "{opened}");
        let picker = &read["picker"];
        assert_eq!(picker["kind"], "places");
        assert_eq!(picker["panel"], "right");
        assert_eq!(picker["title"], "Places");
        assert_eq!(picker["group"], Value::Null);
        assert_eq!(picker["typed"], "");
        let home = picker["items"].as_array().unwrap().iter().find(|item| item["label"] == "Home").unwrap();
        assert_eq!(home["letter"], "h");
        assert_eq!(home["kind"], "place");
        assert_eq!(home["state"], "here");
        assert_eq!(home["current"], true);
        assert!(home["detail"].is_string(), "{home}");
    }

    #[test]
    fn read_window_reads_the_favourites() {
        let trees = Trees::new();
        let (engine, events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);
        let (none, _) = call(&mut session, "read_window", json!({}));
        assert_eq!(none["favourites"], json!([]));

        engine.edit_favourites(FavouriteEdit::Add { panel: PanelId::Left, both: false }).unwrap();
        let Event::QuestionAsked { question } = wait_for(&events, |event| matches!(event, Event::QuestionAsked { .. }))
        else {
            unreachable!("only a question is awaited")
        };
        let name = vec![FieldAnswer { field: name_field(), value: FieldValue::Text("Home".to_owned()) }];
        engine.answer_question(question.id, AnswerKey::Confirm, false, name).unwrap();
        wait_for(&events, |event| matches!(event, Event::FavouritesChanged { .. }));
        let (read, is_error) = call(&mut session, "read_window", json!({}));

        assert!(!is_error, "{read}");
        assert_eq!(read["favourites"], json!([{ "name": "Home", "kind": "folder", "available": true }]));
    }

    #[test]
    fn the_link_is_read_by_the_agent() {
        let trees = Trees::new();
        let (engine, _events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);
        let (read, _) = call(&mut session, "read_window", json!({}));
        assert_eq!(read["linked"], false);

        let (acted, is_error) =
            call(&mut session, "run_command", json!({ "panel": "left", "command": "toggle-linked" }));
        assert!(!is_error, "{acted}");
        let (opened, is_error) = call(&mut session, "open", json!({ "panel": "left", "name": "docs" }));
        assert!(!is_error, "{opened}");
        let (read, _) = call(&mut session, "read_window", json!({}));

        assert_eq!(read["linked"], true);
        // The open ended once both panels were listed: the right one followed into `docs`.
        for panel in ["left", "right"] {
            assert_eq!(read["panels"][panel]["folder"], json!(["docs"]), "{panel}");
            let listed = rows(&read["panels"][panel]);
            assert!(listed.iter().all(|(name, ..)| name == ".."), "{panel}: {listed:?}");
        }
    }

    #[test]
    fn every_call_is_a_line_of_the_log() {
        let trees = Trees::new();
        let (engine, events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);

        call(&mut session, "read_window", json!({ "panel": "left", "first": 1 }));
        call(&mut session, "read_report", json!({}));
        call(&mut session, "list_commands", json!({ "query": "sel" }));
        let (refused, is_error) = call(&mut session, "open", json!({ "panel": "left", "name": "nope" }));
        let (log, _) = call(&mut session, "read_log", json!({}));

        assert!(is_error);
        let done = json!({ "kind": "done" });
        assert_eq!(
            log,
            json!({
                "lines": [
                    { "number": 1, "tool": "Read the window", "details": ["left", "1"], "outcome": done },
                    { "number": 2, "tool": "Read the report", "details": [], "outcome": done },
                    { "number": 3, "tool": "Listed the commands", "details": ["sel"], "outcome": done },
                    {
                        "number": 4,
                        "tool": "Opened a folder",
                        "details": ["left", "nope"],
                        "outcome": { "kind": "refused", "reason": refused["message"] },
                    },
                ],
                "dropped": 0,
            })
        );
        let told = told_lines(&events, 5);
        let tools = [
            AGENT_TOOL_READ_WINDOW,
            AGENT_TOOL_READ_REPORT,
            AGENT_TOOL_LIST_COMMANDS,
            AGENT_TOOL_OPEN,
            AGENT_TOOL_READ_LOG,
        ];
        for ((line, read), tool) in told.iter().zip(log["lines"].as_array().unwrap()).zip(tools) {
            assert_eq!(line.tool, core_text(tool));
            assert_eq!(json!(line.number), read["number"]);
            assert_eq!(json!(line.details), read["details"]);
            assert_eq!(serde_json::to_value(&line.outcome).unwrap()["kind"], read["outcome"]["kind"]);
        }
        assert_eq!(told[4].tool, core_text(AGENT_TOOL_READ_LOG));
    }

    #[test]
    fn the_report_is_read_once_an_operation_ended() {
        let trees = Trees::new();
        let skipped = ReportLine {
            kind: LineKind::Skipped,
            text: core_text(REPORT_SKIPPED_NOT_OLDER).with("name", TextArg::Text("c.txt".to_owned())),
        };
        let report = OperationReport { items_done: 2, lines: vec![skipped], ..OperationReport::default() };
        let names = vec!["a.txt".to_owned(), "b.txt".to_owned()];
        let confirmation =
            transfer_question(Transfer::Copy, 2, None, names, Vec::new(), TransferFacts::default()).unwrap();
        let operations = Arc::new(RecordingOperations::new().asking(vec![confirmation]).answering(Ok(report)));
        let engine = engine_operating(trees.home.root(), &trees.data.root().join("data"), operations);
        let events = engine.subscribe();
        let snapshot = settle(&engine, &events);
        let mut session: Session<'_> = initialized(&engine, AgentPlace::Sandbox);
        let (none, _) = call(&mut session, "read_report", json!({}));
        let id_of = |name: &str| snapshot.left.rows.entries.iter().find(|entry| entry.name == name).unwrap().id;
        let docs = snapshot.right.rows.entries.iter().find(|entry| entry.name == "docs").unwrap().id;
        engine.open_entry(PanelId::Right, docs).unwrap();
        wait_for(&events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Right, view }
                if view.listing == ListingState::Ready && view.folder.segments == ["docs"])
        });
        for name in ["a.txt", "b.txt"] {
            engine.select(PanelId::Left, SelectRequest::Toggle { entry: id_of(name) }).unwrap();
        }
        engine.run_action(&ActionId::parse("file-operations.copy").unwrap(), PanelId::Left).unwrap();
        let Event::QuestionAsked { question } = wait_for(&events, |event| matches!(event, Event::QuestionAsked { .. }))
        else {
            unreachable!("only a question is waited for")
        };
        engine.answer_question(question.id, AnswerKey::Confirm, false, Vec::new()).unwrap();
        let Event::OperationFinished { operation, .. } =
            wait_for(&events, |event| matches!(event, Event::OperationFinished { .. }))
        else {
            unreachable!("only an operation's end is waited for")
        };
        settle(&engine, &events);

        let (read, is_error) = call(&mut session, "read_report", json!({}));

        assert_eq!(none, json!({ "none": true }));
        assert!(!is_error, "{read}");
        assert_eq!(
            read,
            json!({
                "operation": serde_json::to_value(operation).unwrap(),
                "outcome": "done",
                "summary": "Copied 2 items.",
                "lines": [{ "kind": "skipped", "text": "“c.txt” was skipped: the existing item is not older." }],
            })
        );
    }

    #[test]
    fn list_commands_gives_the_ids_run_command_runs() {
        let trees = Trees::new();
        let (engine, _events) = started(&trees);
        let mut session = initialized(&engine, AgentPlace::Sandbox);

        let (listed, is_error) = call(&mut session, "list_commands", json!({}));

        assert!(!is_error, "{listed}");
        let commands = listed["commands"].as_array().unwrap();
        let title = |id: &str| commands.iter().find(|command| command["id"] == id).map(|command| &command["title"]);
        assert_eq!(title("select-all"), Some(&json!("Select all")));
        assert_eq!(title("sort-by-size"), Some(&json!("Sort by size")));
        assert_eq!(title("eject-zone"), Some(&json!("Eject")));
        assert!(ids(&listed).iter().any(|id| id.contains('.')), "a module's action is listed");
        for command in commands {
            assert!(command["keys"].is_array() && command["menu"].is_array() && command["enabled"].is_boolean());
        }
    }
}
