//! A folder that another entry beside it may be too gets nothing: what only the other one lists would be replaced in
//! silence. Every operation that writes a name into a folder, by every route, is refused before its question, also when
//! it is a folder above that has the double.

use std::path::Path;
use std::sync::Arc;

use commander_core::{
    AnswerKey, CopyOptions, Destination, LineKind, Location, OPERATION_REFUSED_DOUBLED_FOLDER, Operation,
    OperationError, ReportLine, Text, TextArg, core_text,
};
use commander_testing::{MemoryNode, MemoryZoneFiles, Node, ScriptedQuestions};

use super::copy_within::copying;
use super::make::name;
use super::move_within::{NEW, S, empty, holds, over, phone};
use super::support::{PHONE_NAME, Sides, copy_of, file, move_of, on_phone, problems, sides, typed};
use crate::copying::key;
use crate::support::{Meanwhile, confirm};

/// What makes a folder double.
type Double = (fn(MemoryZoneFiles) -> MemoryZoneFiles, &'static str);

const DOUBLES: [Double; 2] = [
    (|zone| zone.with_second_entry("/B", "b"), "b"),
    (|zone| zone.with_twin("/B", "B (2)", MemoryNode::Folder), "B (2)"),
];

pub(super) fn refusal(name: &str, other: &str) -> Text {
    let text = |text: &str| TextArg::Text(text.to_owned());
    core_text(OPERATION_REFUSED_DOUBLED_FOLDER)
        .with("name", text(name))
        .with("other", text(other))
        .with("zone", text(PHONE_NAME))
}

/// `item` under another name in its own folder.
fn renamed(item: &str) -> Destination {
    let path = Path::new(item);
    let folder = on_phone(path.parent().unwrap().to_str().unwrap());
    Destination::As { folder, name: path.file_name().unwrap().to_owned() }
}

/// Every operation that writes a name into `folder` of the phone, with `a.jpg` in it.
fn writing_into(sides: &Sides, folder: &str) -> Vec<(&'static str, Operation)> {
    let (into, inside) = (|| on_phone(folder), format!("{folder}/a.jpg"));
    let own = || vec![on_phone(&inside)];
    let mac: Vec<Location> = vec![sides.sandbox.at("m.txt")];
    let options = CopyOptions::default;
    vec![
        ("a copy within", copy_of(vec![on_phone(S)], into())),
        ("a move within", move_of(vec![on_phone(S)], into())),
        ("a copy from the Mac", copy_of(mac.clone(), into())),
        ("a move from the Mac", move_of(mac, into())),
        ("a rename", Operation::Move { items: own(), to: renamed(&inside), options: options() }),
        ("a copy under a new name", Operation::Copy { items: own(), to: renamed(&inside), options: options() }),
        ("a new folder", Operation::MakeFolder { parent: into(), name: "n".to_owned() }),
        ("a new file", Operation::MakeFile { parent: into(), name: "n".to_owned() }),
        ("a move into a new folder", Operation::MoveToNewFolder { items: own(), parent: into(), name: "n".to_owned() }),
        ("a saved list", Operation::WriteText { parent: into(), name: "n".to_owned(), lines: vec!["a".to_owned()] }),
    ]
}

mod negative {
    use super::*;

    #[test]
    fn nothing_is_written_into_a_folder_that_has_a_double_nor_below_it() {
        for (add, other) in DOUBLES {
            for (renames, moves) in [(true, true), (true, false), (false, true), (false, false)] {
                for folder in ["/B", "/B/in"] {
                    let zone = || {
                        let zone =
                            phone(renames).with_node("/B/a.jpg", file(b"a")).with_node("/B/in/a.jpg", file(b"i"));
                        add(zone.with_facts(|facts| (facts.moves, facts.copies_within) = (moves, true)))
                    };
                    let count = writing_into(&sides(&[], zone()), folder).len();
                    for at in 0..count {
                        let sides = sides(&[Node::File("m.txt", 3)], zone());
                        let (what, operation) = writing_into(&sides, folder).swap_remove(at);
                        let questions = ScriptedQuestions::new(Vec::new());

                        let ended = sides.run(&operation, &questions).result;

                        let what = format!("{what} into {folder}, {other}, renames {renames}, moves {moves}");
                        assert_eq!(ended, Err(OperationError::Refused { reason: refusal("B", other) }), "{what}");
                        assert_eq!(questions.questions(), [], "{what}");
                        sides.nothing_changed();
                    }
                }
            }
        }
    }

    #[test]
    fn a_typed_folder_that_has_a_double_is_refused_under_the_field() {
        let zone = copying(empty(true)).with_node(S, file(NEW)).with_node("/C", MemoryNode::Folder);
        let sides = sides(&[], zone.with_second_entry("/B", "b"));
        let questions = ScriptedQuestions::new(vec![typed("/B"), key(AnswerKey::Cancel)]);
        sides.run(&copy_of(vec![on_phone(S)], on_phone("/C")), &questions).result.unwrap_err();
        let key = OPERATION_REFUSED_DOUBLED_FOLDER.as_str();
        assert_eq!(problems(&questions.questions()[1]), [format!("destination: {key}")]);
        sides.nothing_changed();
    }

    #[test]
    fn a_folder_that_gets_a_double_in_the_question_is_seen_when_the_name_is_asked_again() {
        // The name is taken meanwhile, so the folder is looked at again.
        let operations = [
            Operation::MakeFolder { parent: on_phone("/A"), name: "n".to_owned() },
            Operation::Move { items: vec![on_phone(S)], to: renamed(S), options: CopyOptions::default() },
            Operation::Copy { items: vec![on_phone(S)], to: renamed(S), options: CopyOptions::default() },
        ];
        for operation in operations {
            let zone = Arc::new(phone(true).with_facts(|facts| facts.copies_within = true));
            let other = Arc::clone(&zone);
            let questions = Meanwhile::new(vec![name("his")], 0, move || {
                other.write_over("/A/his", file(b"his"));
                other.add_second_entry("/A", "a");
            });

            let ended = sides(&[], Arc::clone(&zone)).run(&operation, &questions).result.unwrap_err();

            let (OperationError::Refused { reason } | OperationError::Failed { reason, .. }) = &ended else {
                unreachable!("{ended:?}")
            };
            assert_eq!(reason, &refusal("A", "a"), "{operation:?}");
            assert_eq!(questions.questions().len(), 1);
            holds(&zone, "/A/his", b"his");
            holds(&zone, S, NEW);
        }
    }

    #[test]
    fn a_folder_that_gets_a_double_while_the_question_waits_gets_nothing() {
        // The name is free in this entry: what the other one lists under it would be replaced in silence.
        for (renames, moves) in [(true, true), (true, false), (false, true), (false, false)] {
            for folder in ["/B", "/B/in"] {
                let zone = || {
                    let zone = phone(renames).with_node("/B/a (1).jpg", file(b"a"));
                    let zone = zone.with_node("/B/in/none", MemoryNode::Folder).with_node("/B/m", MemoryNode::Folder);
                    zone.with_facts(|facts| (facts.moves, facts.copies_within) = (moves, true))
                };
                let count = writing_into(&sides(&[], zone()), folder).len();
                for at in 0..count {
                    let mut zone = zone();
                    let inside = format!("{folder}/a.jpg");
                    let (what, _) = writing_into(&sides(&[], MemoryZoneFiles::new(&[])), folder).swap_remove(at);
                    if ["a rename", "a copy under a new name", "a move into a new folder"].contains(&what) {
                        zone = zone.with_node(&inside, file(b"a"));
                    }
                    let is_list = what == "a saved list";
                    if is_list {
                        // Its one question is that of a file of its name.
                        zone = zone.with_node(&format!("{folder}/n"), file(b"old"));
                    }
                    if (is_list || what == "a rename") && !renames {
                        // Refused before any question, and never replaced.
                        continue;
                    }
                    let zone = Arc::new(zone);
                    let sides = sides(&[Node::File("m.txt", 3)], Arc::clone(&zone));
                    let (what, operation) = writing_into(&sides, folder).swap_remove(at);
                    let reply = match what {
                        "a saved list" => key(AnswerKey::Replace),
                        what if what.contains("into") || what.contains("from") || what.contains("within") => {
                            if what == "a move into a new folder" { name("new") } else { confirm(&[]) }
                        }
                        _ => name("new"),
                    };
                    let other = Arc::clone(&zone);
                    let questions = Meanwhile::new(vec![reply], 0, move || other.add_second_entry("/B", "b"));

                    let ended = sides.run(&operation, &questions).result;

                    let what = format!("{what} into {folder}, renames {renames}, moves {moves}");
                    assert_eq!(ended, Err(OperationError::Refused { reason: refusal("B", "b") }), "{what}");
                    assert_eq!((questions.questions().len(), zone.acts()), (1, Vec::new()), "{what}");
                    assert!(sides.sandbox.home("m.txt").exists(), "{what}");
                }
            }
        }
    }

    #[test]
    fn no_number_is_chosen_in_a_folder_that_got_a_double() {
        for does in [copy_of, move_of] {
            let zone = Arc::new(copying(over(true)));
            let other = Arc::clone(&zone);
            let replies = vec![confirm(&[]), key(AnswerKey::KeepBoth)];
            let questions = Meanwhile::new(replies, 1, move || other.add_second_entry("/B", "b"));
            let ran = sides(&[], Arc::clone(&zone)).run(&does(vec![on_phone(S)], on_phone("/B")), &questions);
            assert_eq!((ran.result.unwrap().items_done, zone.acts()), (0, Vec::new()));
        }
    }

    #[test]
    fn an_item_gets_no_name_in_its_own_folder_when_that_has_a_double() {
        // Kept beside another it is numbered there first; listed under a number it gets that for its name.
        let kept = over(true);
        let numbered = empty(true).with_node(S, file(NEW)).with_twin(S, "a (2).jpg", file(b"twin"));
        for (zone, item, replies) in [(kept, S, vec![key(AnswerKey::KeepBoth)]), (numbered, "/A/a (2).jpg", Vec::new())]
        {
            let sides = sides(&[], zone.with_second_entry("/A", "a"));
            let questions = ScriptedQuestions::new([vec![confirm(&[])], replies].concat());
            let report = sides.run(&move_of(vec![on_phone(item)], on_phone("/B")), &questions).result.unwrap();
            assert_eq!(report.lines, [ReportLine { kind: LineKind::Failed, text: refusal("A", "a") }]);
            sides.the_phone_is_untouched();
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn an_item_leaves_such_a_folder() {
        let sides = sides(&[], phone(true).with_second_entry("/A", "a"));
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);
        let report = sides.run(&move_of(vec![on_phone(S)], on_phone("/B")), &questions).result.unwrap();
        assert_eq!(report.items_done, 1);
        holds(&sides.phone, "/B/a.jpg", NEW);
    }
}
