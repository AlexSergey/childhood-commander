use std::fs;
use std::os::unix::ffi::OsStrExt;

use commander_core::{AnswerKey, CopyOptions, FieldAnswer, FieldId, FieldValue, Location, Transfer, ZoneId};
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

fn planned(sandbox: &TestSandbox, item: &str, to: &str, transfer: Transfer) -> TransferPlan {
    let destination = sandbox.path("home").join(to);
    with_run(sandbox, Vec::new(), |run| plan(run, &[at(sandbox, item)], &destination, transfer, None).unwrap())
}

/// The acts' sources, relative to `home`.
fn acts(sandbox: &TestSandbox, plan: &TransferPlan) -> Vec<String> {
    let home = sandbox.path("home");
    plan.acts.iter().map(|act| act.source.path.strip_prefix(&home).unwrap().to_string_lossy().into_owned()).collect()
}

mod negative {
    use super::*;

    #[test]
    fn a_move_within_a_volume_never_walks_its_top_folder() {
        let sandbox = sandbox_with(&["t/a.txt", "t/b/c.txt"], &["dst"]);

        let plan = planned(&sandbox, "t", "dst", Transfer::Move);

        assert_eq!(acts(&sandbox, &plan), ["t"]);
        assert!(plan.same_volume && plan.unwalked);
        assert_eq!(plan.needed(Transfer::Move), 0);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_copy_walks_every_entry_of_a_folder() {
        let sandbox = sandbox_with(&["t/a.txt", "t/b/c.txt"], &["dst"]);

        let plan = planned(&sandbox, "t", "dst", Transfer::Copy);

        assert_eq!(acts(&sandbox, &plan), ["t", "t/a.txt", "t/b", "t/b/c.txt"]);
        assert!(!plan.unwalked);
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
