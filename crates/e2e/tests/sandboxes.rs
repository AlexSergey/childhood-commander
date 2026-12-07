//! Every case of every case file, run: each case in a temporary folder holding the sandbox and an outside canary, the
//! case file generated into it, the app composed in sandbox mode on a fixed probe and a fake clock, the steps played
//! through the engine's commands with entries found by name. A negative case leaves the sandbox byte for byte as it
//! was, every expectation holds, nothing outside the sandbox changes, and the report is compared with
//! `fixtures/sandboxes/golden/<feature>.txt`; what the core answered, for the UI's tests to play, is compared with
//! `<feature>.json`. `UPDATE_GOLDEN=1 npm run test:e2e:core` rewrites both.

#![cfg(test)]

mod lines;
#[path = "browse/probe.rs"]
mod probe;
#[path = "sandboxes/run.rs"]
mod run;
#[expect(dead_code, reason = "a shared test module; this crate uses part of it")]
mod support;

use commander_core::ModuleId;
use commander_sandbox::{CaseFile, CaseKind, Expected};
use commander_testing::{FixtureTree, Node};
use run::{case_files_folder, check_expected, judge, root_reads_a_locked_folder, run_feature};
use support::assert_golden;

/// The features whose case files this test runs.
const TESTED: [&str; 2] = ["demo", "panels"];

/// The core's features with a case file of their own; a later plan adds to it.
const CORE_FEATURES: &[&str] = &["panels"];

/// The registered modules without a case file, by id, in the modules' order.
fn missing_case_files(modules: &[ModuleId], features: &[String]) -> Vec<String> {
    modules
        .iter()
        .map(ModuleId::as_str)
        .filter(|id| !features.iter().any(|feature| feature == id))
        .map(str::to_owned)
        .collect()
}

/// The case files whose feature is neither a registered module nor one of `CORE_FEATURES`, sorted.
fn unknown_case_files(modules: &[ModuleId], features: &[String]) -> Vec<String> {
    let mut unknown: Vec<String> = features
        .iter()
        .filter(|feature| {
            !CORE_FEATURES.contains(&feature.as_str())
                && !modules.iter().any(|module| module.as_str() == feature.as_str())
        })
        .cloned()
        .collect();
    unknown.sort();
    unknown
}

fn expected(path: &str) -> Expected {
    Expected { path: path.to_owned(), text: None, size: None, folder: None, link: None, absent: None }
}

/// A sandbox folder with `home/a.txt` of three bytes.
fn sandbox() -> FixtureTree {
    FixtureTree::build(&[Node::File("home/a.txt", 3)]).unwrap()
}

fn assert_feature(feature: &str) {
    match run_feature(feature) {
        Ok(run) => {
            assert_golden(&run.report, &format!("sandboxes/golden/{feature}.txt"));
            assert_golden(&run.answers, &format!("sandboxes/golden/{feature}.json"));
        }
        Err(failure) => assert!(failure.is_empty(), "{failure}"),
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_registered_module_without_a_case_file_fails() {
        let modules = [ModuleId::new("demo").unwrap(), ModuleId::new("ghost").unwrap()];
        let features = ["demo".to_owned(), "panels".to_owned()];

        assert_eq!(missing_case_files(&modules, &features), ["ghost"]);
    }

    #[test]
    fn a_case_file_of_an_unknown_feature_fails() {
        let modules = [ModuleId::new("demo").unwrap()];
        let features = ["demo".to_owned(), "panels".to_owned(), "stray".to_owned()];

        assert_eq!(unknown_case_files(&modules, &features), ["stray"]);
    }

    #[test]
    fn an_expectation_that_does_not_hold_is_reported() {
        let tree = sandbox();

        let size = check_expected(tree.root(), &Expected { size: Some(5), ..expected("home/a.txt") });
        let absent = check_expected(tree.root(), &Expected { absent: Some(true), ..expected("home/a.txt") });
        let link = check_expected(tree.root(), &Expected { link: Some("x".to_owned()), ..expected("home/a.txt") });

        let size = size.unwrap_err();
        assert!(size.contains("home/a.txt") && size.contains('5') && size.contains('3'), "{size}");
        assert!(absent.unwrap_err().contains("home/a.txt"));
        assert!(link.unwrap_err().contains("home/a.txt"));
    }

    #[test]
    fn a_change_in_a_negative_case_fails() {
        assert!(judge(CaseKind::Negative, "~ home/a.txt").is_err());
        assert_eq!(judge(CaseKind::Positive, "~ home/a.txt"), Ok("tree changed\n    ~ home/a.txt".to_owned()));
    }
}

mod positive {
    use super::*;

    #[test]
    fn an_expectation_that_holds_is_its_report_line() {
        let tree = sandbox();

        let size = check_expected(tree.root(), &Expected { size: Some(3), ..expected("home/a.txt") });
        let folder = check_expected(tree.root(), &Expected { folder: Some(true), ..expected("home") });
        let absent = check_expected(tree.root(), &Expected { absent: Some(true), ..expected("home/gone") });

        assert_eq!(size, Ok("home/a.txt size 3".to_owned()));
        assert_eq!(folder, Ok("home folder".to_owned()));
        assert_eq!(absent, Ok("home/gone absent".to_owned()));
        assert_eq!(judge(CaseKind::Negative, ""), Ok("tree unchanged".to_owned()));
    }

    #[test]
    fn the_panels_cases_hold() {
        if root_reads_a_locked_folder() {
            println!("skipped: root reads a folder of mode 000");
            return;
        }
        assert_feature("panels");
    }

    #[test]
    fn the_demo_cases_hold() {
        assert_feature("demo");
    }

    #[test]
    fn every_case_file_has_its_test() {
        let features = CaseFile::features(&case_files_folder()).unwrap();

        assert_eq!(features, TESTED);
    }

    #[test]
    fn every_registered_module_has_a_case_file() {
        let modules = commander_app::module_ids().unwrap();
        let features = CaseFile::features(&case_files_folder()).unwrap();

        assert_eq!(missing_case_files(&modules, &features), Vec::<String>::new());
        assert_eq!(unknown_case_files(&modules, &features), Vec::<String>::new());
    }
}
