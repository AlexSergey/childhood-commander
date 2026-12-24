//! The parity: every sandbox case played a second time by an agent's session, each step with a tool sent as the
//! protocol's message, gives the goldens the runner gives, byte for byte.

use std::path::Path;

use commander_control::NOT_EXPOSED;
use commander_core::{
    Event, LineKind, OperationId, OperationOutcome, OperationReport, REPORT_ANSWERED_BY_AGENT, ReportLine, Text,
    TextArg, TextKey, core_text,
};
use commander_sandbox::{Case, CaseFile, Side, Step};
use serde_json::{Value, json};

use crate::sandboxes::run::agent::{AgentAnswers, AgentCase, is_never_the_agents};
use crate::sandboxes::run::{Driver, case_files_folder, root_reads_a_locked_folder, run_case, run_feature_with};

/// The features whose cases read a folder or a file of mode `0o000`: skipped when the tests run as root.
const READ_A_LOCKED_FOLDER: [&str; 3] = ["panels", "selection", "viewer"];

/// The features among `case_files` that no test of `played` plays.
fn left_out<'a>(case_files: &'a [String], played: &[&str]) -> Vec<&'a str> {
    case_files.iter().map(String::as_str).filter(|feature| !played.contains(feature)).collect()
}

fn golden(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sandboxes/golden").join(name);
    std::fs::read_to_string(path).unwrap()
}

/// The lines of the case named `case` in `<feature>.txt`, after its own `case N …` line.
fn golden_case_lines(feature: &str, case: &str) -> Vec<String> {
    let report = golden(&format!("{feature}.txt"));
    let mut lines =
        report.lines().skip_while(|line| !(line.starts_with("case ") && line.ends_with(&format!(": {case}"))));
    assert!(lines.next().is_some(), "no case `{case}` in the golden of {feature}");
    lines.take_while(|line| !line.starts_with("case ")).map(str::to_owned).collect()
}

/// The questions an answer of the user's alone is given to, by the golden's `kind=`: a user command's program, a
/// delete (permanent, or with no Trash) and a protected item.
const THE_USERS: [&str; 3] = ["program", "delete", "protected"];

/// How the title of a favourite's name dialog begins in the golden: a form whose answer is the user's alone.
const FAVOURITES_FORM: &str = " title=core.question.favourite.";

/// The steps of `case` played by a tool, by their numbers: every step of a kind with a tool, but a command an agent
/// never runs and the answers left to the user.
fn tool_steps_of(case: &Case, left_to_user: &[usize]) -> Vec<usize> {
    (1..)
        .zip(&case.steps)
        .filter(|(number, step)| {
            let has_a_tool = match step {
                Step::Command { command, .. } => !NOT_EXPOSED.contains(&command.as_str()),
                Step::Open { .. }
                | Step::Cursor { .. }
                | Step::View { .. }
                | Step::Parent { .. }
                | Step::Activate { .. }
                | Step::Select { .. }
                | Step::Run { .. }
                | Step::Filter { .. }
                | Step::Pick { .. }
                | Step::SelectByMask { .. }
                | Step::UnselectByMask { .. }
                | Step::OpenZone { .. }
                | Step::Answer { .. } => true,
                _ => false,
            };
            has_a_tool && !left_to_user.contains(number)
        })
        .map(|(number, _)| number)
        .collect()
}

/// The line of the question shown before step `number`, from the case's golden lines.
fn asked_before(lines: &[String], number: usize) -> Option<&String> {
    let step = format!("  step {number} ");
    let before = lines.iter().take_while(|line| !line.starts_with(&step));
    before.filter(|line| line.contains("question-asked")).last()
}

/// The `kind=` of a question's line.
fn kind_of(asked: &str) -> Option<&str> {
    asked.split(' ').find_map(|word| word.strip_prefix("kind="))
}

/// Whether the question of the line `asked` may be left to the user: by its kind, or a favourite's name dialog.
fn is_the_users(asked: &str) -> bool {
    asked.contains(FAVOURITES_FORM) || kind_of(asked).is_some_and(|kind| THE_USERS.contains(&kind))
}

/// What the agent's run of `case` must have done: a tool for each step that has one, every call in the session's
/// list, an answer left to the user only for a question of the user's, and every program's question and favourite's name
/// left to the user.
fn assert_played_by_the_agent(feature: &str, case: &Case, agent: &AgentCase) {
    let named = format!("{feature}, `{}`", case.name);
    assert_eq!(agent.tool_steps, tool_steps_of(case, &agent.left_to_user), "{named}");
    assert_eq!(agent.log["lines"].as_array().map(Vec::len), Some(agent.calls), "{named}");
    let lines = golden_case_lines(feature, &case.name);
    for number in &agent.left_to_user {
        let asked = asked_before(&lines, *number);
        assert!(asked.is_some_and(|asked| is_the_users(asked)), "{named}, step {number}: {asked:?}");
    }
    for (number, step) in (1..).zip(&case.steps) {
        let is_never_the_agents = matches!(step, Step::Answer { .. })
            && asked_before(&lines, number)
                .is_some_and(|asked| kind_of(asked) == Some("program") || asked.contains(FAVOURITES_FORM));
        if is_never_the_agents {
            assert!(agent.left_to_user.contains(&number), "{named}, step {number}");
        }
    }
}

fn text(key: &str) -> Text {
    Text::new(TextKey::new(key).unwrap())
}

mod negative {
    use super::*;

    const LOCKED: &str = "a locked item is replaced after its own answer";

    #[test]
    fn no_case_file_is_left_out_by_the_tests_below() {
        let case_files = CaseFile::features(&case_files_folder()).unwrap();
        assert_eq!(left_out(&case_files, positive::PLAYED), Vec::<&str>::new(), "a case file needs its test here");
        assert_eq!(positive::PLAYED.len(), case_files.len());

        let one_more = [case_files, vec!["one-more".to_owned()]].concat();
        assert_eq!(left_out(&one_more, positive::PLAYED), ["one-more"]);
    }

    #[test]
    fn an_answer_only_the_user_may_give_is_never_sent_as_the_agents() {
        let file = CaseFile::read(&case_files_folder(), "file-operations").unwrap();
        let case = file.cases.iter().find(|case| case.name == LOCKED).unwrap();
        // Step 8 replaces the locked item (question 2): only the user may; step 9 replaces it on the conflict
        // (question 3), which an agent may in a sandbox.
        let lock_cleared = 8;
        assert!(matches!(&case.steps[lock_cleared - 1], Step::Answer { answer, .. } if answer == "replace"));

        let (lines, ui_case) = run_case(&file, case, Driver::Agent).unwrap();

        let agent = ui_case.agent.as_ref().unwrap();
        assert_eq!(agent.left_to_user, [lock_cleared]);
        let answers: Vec<&Value> = agent.log["lines"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|line| line["tool"] == "Answered the question")
            .collect();
        let given: Vec<&Value> = answers.iter().map(|line| &line["details"]).collect();
        assert_eq!(given, [&json!(["1", "confirm"]), &json!(["3", "replace"])], "{answers:?}");
        assert_eq!(lines.join("\n"), golden_case_lines("file-operations", LOCKED).join("\n"));
    }

    #[test]
    fn only_a_command_an_agent_never_runs_is_left_to_the_user() {
        let command = |command: &str| Step::Command { panel: Side::Left, command: command.to_owned() };

        assert!(!is_never_the_agents(&command("sort-by-name")));
        assert!(!is_never_the_agents(&command("no-such-command")));
        assert!(!is_never_the_agents(&Step::Run { panel: Side::Left, action: "file-operations.copy".to_owned() }));
        assert!(is_never_the_agents(&command("toggle-folders-first")));
    }

    #[test]
    fn an_answered_by_agent_line_without_its_answer_fails_the_case() {
        let line = ReportLine {
            kind: LineKind::Note,
            text: core_text(REPORT_ANSWERED_BY_AGENT)
                .with("question", TextArg::List(vec![text("core.question.copy.title")]))
                .with("answer", TextArg::List(vec![text("core.answer.confirm")])),
        };
        let outcome =
            OperationOutcome::Done { report: OperationReport { lines: vec![line], ..OperationReport::default() } };
        let display = outcome.display();
        let event = Event::OperationFinished {
            operation: OperationId::new(1),
            outcome,
            summary: text("core.outcome.copy.done"),
            display,
        };
        let mut answers = AgentAnswers::new("the made-up case");

        let failure = answers.taken_out(&event).unwrap_err();

        assert!(failure.contains("the made-up case"), "{failure}");
    }
}

mod positive {
    use super::*;

    /// A test for each case file, so that each has its own time: `PLAYED` are the features of these tests.
    macro_rules! each_case_is_played_by_an_agent {
        ($($test:ident: $feature:literal),+ $(,)?) => {
            pub(super) const PLAYED: &[&str] = &[$($feature),+];

            $(
                #[test]
                fn $test() {
                    assert_every_case_gives_its_golden($feature);
                }
            )+
        };
    }

    each_case_is_played_by_an_agent! {
        every_case_of_android_gives_its_golden: "android",
        every_case_of_commands_gives_its_golden: "commands",
        every_case_of_demo_gives_its_golden: "demo",
        every_case_of_file_operations_gives_its_golden: "file-operations",
        every_case_of_hotkeys_gives_its_golden: "hotkeys",
        every_case_of_navigation_gives_its_golden: "navigation",
        every_case_of_panels_gives_its_golden: "panels",
        every_case_of_select_by_mask_gives_its_golden: "select-by-mask",
        every_case_of_selection_gives_its_golden: "selection",
        every_case_of_sorting_gives_its_golden: "sorting",
        every_case_of_viewer_gives_its_golden: "viewer",
        every_case_of_volumes_gives_its_golden: "volumes",
    }

    /// Every case of the case file of `feature`, by its steps and its goldens.
    fn assert_every_case_gives_its_golden(feature: &str) {
        // The other tests rewrite the goldens meanwhile: the next run without the variable compares them.
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            return;
        }
        if READ_A_LOCKED_FOLDER.contains(&feature) && root_reads_a_locked_folder() {
            return;
        }
        let file = CaseFile::read(&case_files_folder(), feature).unwrap();
        match run_feature_with(feature, Driver::Agent) {
            Ok(run) => {
                assert_eq!(run.report, golden(&format!("{feature}.txt")), "the report of {feature}");
                assert_eq!(run.answers, golden(&format!("{feature}.json")), "the answers of {feature}");
                assert_eq!(run.agent.len(), file.cases.len(), "{feature}");
                for (case, agent) in file.cases.iter().zip(&run.agent) {
                    assert_played_by_the_agent(feature, case, agent);
                }
                assert!(run.agent.iter().any(|agent| !agent.tool_steps.is_empty()), "{feature}");
            }
            Err(failure) => assert!(failure.is_empty(), "{failure}"),
        }
    }
}
