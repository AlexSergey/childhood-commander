use std::fs;
use std::os::unix::ffi::OsStrExt;

use commander_core::{
    AnswerKey, CopyOptions, FieldAnswer, FieldId, FieldValue, Location, NamePattern, Transfer, ZoneId,
};
use commander_testing::ScriptedReply;

use super::{TransferPlan, confirm, plan};
use crate::executor::test_run::with_run;
use crate::test_sandbox::{TestSandbox, test_sandbox};

/// The test sandbox with `files` (each one byte) and `folders` added under `home`.
fn sandbox_with(files: &[&str], folders: &[&str]) -> TestSandbox {
    let sandbox = test_sandbox();
    for folder in folders {
        fs::create_dir_all(sandbox.path("home").join(folder)).unwrap();
    }
    for file in files {
        let path = sandbox.path("home").join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "1").unwrap();
    }
    sandbox
}

fn at(sandbox: &TestSandbox, relative: &str) -> Location {
    Location { zone: ZoneId::new(1), path: sandbox.path("home").join(relative) }
}

fn planned(sandbox: &TestSandbox, item: &str, to: &str, only: &str, transfer: Transfer) -> TransferPlan {
    let options = CopyOptions { only: Some(NamePattern::parse(only).unwrap()), verify: false };
    let destination = sandbox.path("home").join(to);
    with_run(sandbox, Vec::new(), |run| {
        plan(run, &[at(sandbox, item)], &destination, &options, transfer, None).unwrap()
    })
}

/// The acts' sources, relative to `home`.
fn acts(sandbox: &TestSandbox, plan: &TransferPlan) -> Vec<String> {
    let home = sandbox.path("home");
    plan.acts.iter().map(|act| act.source.path.strip_prefix(&home).unwrap().to_string_lossy().into_owned()).collect()
}

mod negative {
    use super::*;

    #[test]
    fn a_folder_the_mask_leaves_empty_is_dropped() {
        let sandbox = sandbox_with(&["t/a.txt", "t/b.jpg", "t/sub/c.txt", "t/other/d.jpg"], &["t/empty", "dst"]);

        let plan = planned(&sandbox, "t", "dst", "*.txt", Transfer::Copy);

        assert_eq!(acts(&sandbox, &plan), ["t", "t/a.txt", "t/sub", "t/sub/c.txt"]);
        assert_eq!((plan.items(), plan.bytes()), (1, 2));
    }

    #[test]
    fn an_exclusion_reaches_into_folders() {
        let sandbox = sandbox_with(&["t/a.txt", "t/sub/x.tmp", "t/sub/y.txt"], &["dst"]);

        let plan = planned(&sandbox, "t", "dst", "|*.tmp", Transfer::Copy);

        assert_eq!(acts(&sandbox, &plan), ["t", "t/a.txt", "t/sub", "t/sub/y.txt"]);
    }

    #[test]
    fn a_folders_only_exclusion_drops_the_folder_and_its_content() {
        let sandbox = sandbox_with(&["t/a.txt", "t/tmp/b.txt", "t/tmp/deep/c.txt"], &["dst"]);

        for only in ["|tmp/", "*.txt|tmp/"] {
            let plan = planned(&sandbox, "t", "dst", only, Transfer::Copy);

            assert_eq!(acts(&sandbox, &plan), ["t", "t/a.txt"], "{only}");
        }
    }

    #[test]
    fn an_exclusion_reaches_into_a_folder_kept_whole() {
        let sandbox = sandbox_with(&["t/photos/a.jpg", "t/photos/x.tmp", "t/photos/tmp/b.jpg"], &["dst"]);

        let plan = planned(&sandbox, "t", "dst", "photos/|*.tmp;tmp/", Transfer::Copy);

        assert_eq!(acts(&sandbox, &plan), ["t", "t/photos", "t/photos/a.jpg"]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_folders_only_mask_keeps_the_folder_whole() {
        let sandbox = sandbox_with(&["t/photos/a.jpg", "t/notes.txt"], &["t/photos/empty", "dst"]);

        let plan = planned(&sandbox, "t", "dst", "photos/", Transfer::Copy);

        assert_eq!(acts(&sandbox, &plan), ["t", "t/photos", "t/photos/a.jpg", "t/photos/empty"]);
    }

    #[test]
    fn a_move_within_a_volume_plans_the_top_item_only() {
        let sandbox = sandbox_with(&["t/a.txt", "t/b/c.txt"], &["dst"]);

        let plan = planned(&sandbox, "t", "dst", "*", Transfer::Move);

        assert_eq!(acts(&sandbox, &plan), ["t"]);
        assert!(plan.same_volume && plan.unwalked);
        assert_eq!(plan.needed(Transfer::Move), 0);
    }

    #[test]
    fn an_unchanged_destination_keeps_its_exact_path() {
        let sandbox = sandbox_with(&[], &[]);
        // APFS refuses a name that is not valid UTF-8, so the proposed path is compared as bytes on a plain one.
        let proposed = Location { zone: ZoneId::new(1), path: sandbox.path("home").join("my dst") };
        fs::create_dir(&proposed.path).unwrap();
        let shown = proposed.path.to_string_lossy().into_owned();
        let values = vec![FieldAnswer { field: FieldId::new("destination").unwrap(), value: FieldValue::Text(shown) }];
        let replies = vec![ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }];

        let (confirmed, report) = with_run(&sandbox, replies, |run| {
            let confirmed =
                confirm(run, &[at(&sandbox, "a.txt")], &proposed, &CopyOptions::default(), Transfer::Copy).unwrap();
            (confirmed, run.report.clone())
        });

        assert_eq!(confirmed.plan.destination.as_os_str().as_bytes(), proposed.path.as_os_str().as_bytes());
        assert_eq!(report.written_to, None);
    }
}
