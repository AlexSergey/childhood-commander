use std::path::{Path, PathBuf};

use super::*;
use crate::conflict::{ConflictPair, ItemFacts, Prefix, conflict_question, delete_first_question};
use crate::entry::EntryKind;
use crate::favourites::{FavouriteName, favourite_question};
use crate::form::form_question;
use crate::program_question::program_question;
use crate::question::{
    Transfer, TransferFacts, delete_question, no_trash_question, open_address_question, quit_question, transfer_fields,
    transfer_question,
};
use crate::run_policies::{Why, error_question, protected_question};
use crate::size::ByteSize;
use crate::text::TextKey;
use crate::user_command::{Invocation, InvocationArg, Output};

/// `AnswerKey` has no list of its variants: the 12 of them.
const ANSWERS: [AnswerKey; 12] = [
    AnswerKey::Confirm,
    AnswerKey::Cancel,
    AnswerKey::Replace,
    AnswerKey::Skip,
    AnswerKey::KeepBoth,
    AnswerKey::RenameExisting,
    AnswerKey::ReplaceIfOlder,
    AnswerKey::ReplaceIfSizeDiffers,
    AnswerKey::Resume,
    AnswerKey::Compare,
    AnswerKey::Retry,
    AnswerKey::SkipAll,
];

const WRITES_OVER: [AnswerKey; 4] =
    [AnswerKey::Replace, AnswerKey::ReplaceIfOlder, AnswerKey::ReplaceIfSizeDiffers, AnswerKey::Resume];

const PLACES: [AgentPlace; 2] = [AgentPlace::Sandbox, AgentPlace::RealDisk];

const ASKERS: [AskedBy; 7] = [
    AskedBy::Operation,
    AskedBy::Action,
    AskedBy::Dialog,
    AskedBy::Program,
    AskedBy::Quit,
    AskedBy::Favourites,
    AskedBy::Viewer,
];

/// Every asker but `Program`, `Quit`, `Favourites` and `Viewer`, whose questions are the user's whatever they are.
const OTHER_ASKERS: [AskedBy; 3] = [AskedBy::Operation, AskedBy::Action, AskedBy::Dialog];

fn text(key: &str) -> Text {
    Text::new(TextKey::new(key).unwrap())
}

fn names() -> Vec<String> {
    vec!["a.txt".to_owned()]
}

fn delete(mode: DeleteMode) -> Question {
    delete_question(mode, 1, Some(ByteSize::new(4)), names())
}

fn no_trash() -> Question {
    no_trash_question(1, Some(ByteSize::new(4)), names(), "the Trash is not there")
}

fn transfer(transfer: Transfer) -> Question {
    transfer_question(transfer, 1, Some(ByteSize::new(4)), names(), transfer_fields("/to"), TransferFacts::default())
        .unwrap()
}

fn error() -> Question {
    error_question(Path::new("/from/a.txt"), text("core.error.internal"), true)
}

fn pair() -> ConflictPair {
    let file = |size| ItemFacts {
        name: "a.txt".to_owned(),
        kind: EntryKind::File,
        size: Some(ByteSize::new(size)),
        modified: None,
    };
    ConflictPair { existing: file(2), incoming: file(4), prefix: Prefix::NotChecked }
}

fn conflict() -> Question {
    conflict_question(&pair(), true)
}

fn delete_first() -> Question {
    delete_first_question(&pair(), "My phone", true)
}

fn protected(why: Why) -> Question {
    protected_question(Path::new("/to/a.txt"), why, true)
}

fn program() -> Question {
    let invocation = Invocation {
        program: PathBuf::from("/bin/write-args.sh"),
        args: vec![InvocationArg::Literal("-n".into())],
        folder: PathBuf::from("/disk/home"),
        env: Vec::new(),
        output: Output::Hidden,
    };
    program_question("Write args", &invocation)
}

fn address() -> Question {
    open_address_question("https://ok.example")
}

fn form() -> Question {
    form_question(text("demo.form.title"), None, Vec::new(), text("demo.form.confirm")).unwrap()
}

fn notes() -> Question {
    let question = form().with_form_notes(vec![text("core.question.transfer.space")]);
    assert!(matches!(question.body(), QuestionBody::Notes { .. }));
    question
}

/// One question of each body, each with its name in `expected`.
fn every_question() -> Vec<(&'static str, Question)> {
    vec![
        ("delete-trash", delete(DeleteMode::Trash)),
        ("delete-permanent", delete(DeleteMode::Permanent)),
        ("no-trash", no_trash()),
        ("copy", transfer(Transfer::Copy)),
        ("move", transfer(Transfer::Move)),
        ("drop-copy", transfer(Transfer::DropCopy)),
        ("drop-move", transfer(Transfer::DropMove)),
        ("error", error()),
        ("conflict", conflict()),
        ("delete-first", delete_first()),
        ("locked", protected(Why::Locked)),
        ("read-only", protected(Why::ReadOnly)),
        ("not-owner", protected(Why::NotOwner)),
        ("program", program()),
        ("form", form()),
        ("notes", notes()),
        ("address", address()),
    ]
}

/// The design's table, row by row, written apart from the rule it checks.
#[expect(clippy::match_same_arms, reason = "one arm per row of the design's table")]
fn expected(body: &str, answer: AnswerKey, place: AgentPlace, asked_by: AskedBy) -> bool {
    use AnswerKey::{
        Cancel, Compare, Confirm, KeepBoth, RenameExisting, Replace, ReplaceIfOlder, ReplaceIfSizeDiffers, Resume,
        Retry, Skip, SkipAll,
    };
    let sandbox = place == AgentPlace::Sandbox;
    if answer == Cancel {
        return true;
    }
    if matches!(asked_by, AskedBy::Program | AskedBy::Quit | AskedBy::Favourites | AskedBy::Viewer) {
        return false;
    }
    match (body, answer) {
        ("delete-trash", Confirm) => sandbox,
        ("locked" | "read-only" | "not-owner", Skip | SkipAll) => true,
        ("conflict" | "delete-first", Replace | ReplaceIfOlder | ReplaceIfSizeDiffers | Resume) => sandbox,
        ("conflict" | "delete-first", Skip | SkipAll | KeepBoth | RenameExisting | Compare) => true,
        ("error", Retry | Skip | SkipAll) => true,
        ("copy" | "move" | "drop-copy" | "drop-move" | "form" | "notes", Confirm) => true,
        _ => false,
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_mebibyte_text_is_kept_cut_with_an_ellipsis() {
        let kept = agent_text("é".repeat(1 << 20));

        assert_eq!(kept, format!("{}…", "é".repeat(AGENT_TEXT_CHARS)));
    }

    #[test]
    fn an_agent_never_confirms_a_permanent_delete() {
        let question = delete(DeleteMode::Permanent);
        for place in PLACES {
            for asked_by in OTHER_ASKERS {
                assert!(!agent_may_answer(&question, asked_by, AnswerKey::Confirm, place), "{asked_by:?} {place:?}");
            }
        }
    }

    #[test]
    fn an_agent_never_confirms_the_no_trash_delete() {
        let question = no_trash();
        for place in PLACES {
            for asked_by in OTHER_ASKERS {
                assert!(!agent_may_answer(&question, asked_by, AnswerKey::Confirm, place), "{asked_by:?} {place:?}");
            }
        }
    }

    #[test]
    fn an_agent_never_clears_a_lock() {
        for why in [Why::Locked, Why::ReadOnly] {
            let question = protected(why);
            for place in PLACES {
                for asked_by in OTHER_ASKERS {
                    let given = agent_may_answer(&question, asked_by, AnswerKey::Replace, place);
                    assert!(!given, "{why:?} {asked_by:?} {place:?}");
                }
            }
        }
    }

    #[test]
    fn an_agent_never_writes_over_a_file_on_a_real_disk() {
        for question in [conflict(), delete_first()] {
            for answer in WRITES_OVER {
                for asked_by in OTHER_ASKERS {
                    let given = agent_may_answer(&question, asked_by, answer, AgentPlace::RealDisk);
                    assert!(!given, "{answer:?} {asked_by:?}");
                }
            }
        }
    }

    #[test]
    fn an_agent_never_confirms_a_trash_delete_on_a_real_disk() {
        let question = delete(DeleteMode::Trash);
        for asked_by in OTHER_ASKERS {
            assert!(!agent_may_answer(&question, asked_by, AnswerKey::Confirm, AgentPlace::RealDisk), "{asked_by:?}");
        }
    }

    #[test]
    fn an_agent_never_answers_the_quit_or_a_program_question() {
        let asked = [(quit_question(), AskedBy::Quit), (program(), AskedBy::Program)];
        for (question, asked_by) in &asked {
            for answer in ANSWERS.into_iter().filter(|answer| *answer != AnswerKey::Cancel) {
                for place in PLACES {
                    let given = agent_may_answer(question, *asked_by, answer, place);
                    assert!(!given, "{asked_by:?} {answer:?} {place:?}");
                }
            }
        }
        for place in PLACES {
            assert!(!agent_may_answer(&form(), AskedBy::Program, AnswerKey::Confirm, place), "{place:?}");
        }
    }

    #[test]
    fn an_agent_never_opens_an_address() {
        for answer in ANSWERS.into_iter().filter(|answer| *answer != AnswerKey::Cancel) {
            for place in PLACES {
                // Neither by its body, whoever asks it, nor by who asks, whatever is asked.
                for asked_by in ASKERS {
                    let given = agent_may_answer(&address(), asked_by, answer, place);
                    assert!(!given, "{asked_by:?} {answer:?} {place:?}");
                }
                assert!(!agent_may_answer(&form(), AskedBy::Viewer, answer, place), "{answer:?} {place:?}");
            }
        }
    }

    #[test]
    fn an_agent_never_confirms_a_favourites_name() {
        for name in [FavouriteName::Add, FavouriteName::Rename, FavouriteName::Group] {
            let question = favourite_question(name, "Photos");
            for answer in ANSWERS.into_iter().filter(|answer| *answer != AnswerKey::Cancel) {
                for place in PLACES {
                    let given = agent_may_answer(&question, AskedBy::Favourites, answer, place);
                    assert!(!given, "{name:?} {answer:?} {place:?}");
                }
            }
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_text_of_the_most_characters_is_kept_as_it_is() {
        let most = "a".repeat(AGENT_TEXT_CHARS);

        assert_eq!(agent_text(most.clone()), most);
        assert_eq!(agent_text(String::new()), "");
    }

    #[test]
    fn an_agent_may_cancel_any_question() {
        let mut questions = every_question();
        questions.push(("quit", quit_question()));
        for (body, question) in &questions {
            for asked_by in ASKERS {
                for place in PLACES {
                    let given = agent_may_answer(question, asked_by, AnswerKey::Cancel, place);
                    assert!(given, "{body} {asked_by:?} {place:?}");
                }
            }
        }
    }

    #[test]
    fn an_agent_may_write_over_in_a_sandbox() {
        for answer in WRITES_OVER {
            assert!(agent_may_answer(&conflict(), AskedBy::Operation, answer, AgentPlace::Sandbox), "{answer:?}");
        }
        let trash = delete(DeleteMode::Trash);
        assert!(agent_may_answer(&trash, AskedBy::Action, AnswerKey::Confirm, AgentPlace::Sandbox));
    }

    #[test]
    fn an_agent_may_confirm_a_copy_a_move_and_a_form() {
        for kind in [Transfer::Copy, Transfer::Move, Transfer::DropCopy, Transfer::DropMove] {
            let question = transfer(kind);
            assert!(agent_may_answer(&question, AskedBy::Action, AnswerKey::Confirm, AgentPlace::RealDisk), "{kind:?}");
        }
        assert!(agent_may_answer(&form(), AskedBy::Dialog, AnswerKey::Confirm, AgentPlace::RealDisk));
        assert!(agent_may_answer(&notes(), AskedBy::Operation, AnswerKey::Confirm, AgentPlace::RealDisk));
    }

    #[test]
    fn an_agent_may_skip_keep_both_and_rename_the_existing() {
        let given =
            |question: &Question, answer| agent_may_answer(question, AskedBy::Operation, answer, AgentPlace::RealDisk);
        let conflict = conflict();
        for answer in
            [AnswerKey::Skip, AnswerKey::SkipAll, AnswerKey::KeepBoth, AnswerKey::RenameExisting, AnswerKey::Compare]
        {
            assert!(given(&conflict, answer), "conflict {answer:?}");
        }
        let error = error();
        for answer in [AnswerKey::Retry, AnswerKey::Skip, AnswerKey::SkipAll] {
            assert!(given(&error, answer), "error {answer:?}");
        }
        assert!(given(&protected(Why::Locked), AnswerKey::Skip));
    }

    #[test]
    fn the_rule_holds_its_table_for_every_body_answer_and_place() {
        for (body, question) in every_question() {
            for answer in ANSWERS {
                for place in PLACES {
                    for asked_by in ASKERS {
                        assert_eq!(
                            agent_may_answer(&question, asked_by, answer, place),
                            expected(body, answer, place, asked_by),
                            "{body} {answer:?} {place:?} {asked_by:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn an_agent_may_cancel_it() {
        for place in PLACES {
            assert!(agent_may_answer(&address(), AskedBy::Viewer, AnswerKey::Cancel, place), "{place:?}");
        }
    }

    #[test]
    fn an_agent_may_cancel_a_favourites_name() {
        for name in [FavouriteName::Add, FavouriteName::Rename, FavouriteName::Group] {
            let question = favourite_question(name, "");
            for place in PLACES {
                assert!(agent_may_answer(&question, AskedBy::Favourites, AnswerKey::Cancel, place), "{name:?}");
            }
        }
    }
}
