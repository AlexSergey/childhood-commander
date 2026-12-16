//! The copy's conflicts on a fixture sandbox: a protected existing item asked first, then the conflict; Skip, Replace
//! (an atomic swap), Keep both, Rename the existing and Resume (the prefix checked again) applied; two folders merged
//! without a question; a name taken meanwhile asked as a conflict. No temporary name is ever left.

use std::fs::{self, File, FileTimes, Permissions};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::copying::*;
use crate::support::{Meanwhile, Sandbox, confirm, run, sandbox};
use commander_core::{
    AnswerKey, CopyError, LineKind, OPERATION_STOPPED, OPERATION_ZONE_GONE, OperationError, Question, QuestionBody,
    REPORT_FAILED_EXISTS, REPORT_FAILED_NO_FREE_NAME, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_NOT_OLDER, ReportLine,
    SANDBOX_MARKER, Why, core_text,
};
use commander_testing::{Node, ScriptedQuestions};
use helpers::*;

#[cfg(test)]
mod helpers {
    use super::*;

    /// `home/<name>` holding `incoming` and `home/dst/<name>` holding `existing`, for each pair.
    pub(crate) fn with_files(files: &[(&str, &str, &str)]) -> Sandbox {
        let sandbox = sandbox(&[Node::Folder("dst")]);
        for (name, incoming, existing) in files {
            fs::write(sandbox.home(name), incoming).unwrap();
            fs::write(sandbox.home(&format!("dst/{name}")), existing).unwrap();
        }
        sandbox
    }

    pub(crate) fn modified(path: &Path, secs: u64) {
        let when = SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
        File::options().write(true).open(path).unwrap().set_times(FileTimes::new().set_modified(when)).unwrap();
    }

    pub(crate) fn offered(question: &Question) -> Vec<AnswerKey> {
        question.answers().iter().map(|answer| answer.key).collect()
    }

    pub(crate) fn is_conflict(question: &Question) -> bool {
        matches!(question.body(), QuestionBody::Conflict { .. })
    }

    pub(crate) fn protected_why(question: &Question) -> Option<Why> {
        match question.body() {
            QuestionBody::Protected { why, .. } => Some(*why),
            _ => None,
        }
    }

    /// `answer` with "for all".
    pub(crate) fn for_all(answer: AnswerKey) -> commander_testing::ScriptedReply {
        commander_testing::ScriptedReply::Answer { answer, for_all: true, values: Vec::new() }
    }

    pub(crate) fn none() -> Vec<PathBuf> {
        Vec::new()
    }
}

mod negative {
    use super::*;

    #[test]
    fn skip_keeps_the_existing_file() {
        let sandbox = with_files(&[("a.txt", "new", "old")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.txt")]);
        assert_eq!(read(&sandbox.home("dst/a.txt")), "old");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn replace_if_older_for_all_skips_a_newer_item() {
        let sandbox = with_files(&[("a.txt", "new a", "old a"), ("b.txt", "new b", "old b")]);
        modified(&sandbox.home("a.txt"), 1_600_000_000);
        modified(&sandbox.home("dst/a.txt"), 1_500_000_000);
        modified(&sandbox.home("b.txt"), 1_600_000_000);
        modified(&sandbox.home("dst/b.txt"), 1_700_000_000);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), for_all(AnswerKey::ReplaceIfOlder)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt", "b.txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_NOT_OLDER, "b.txt")]);
        assert_eq!(read(&sandbox.home("dst/a.txt")), "new a");
        assert_eq!(read(&sandbox.home("dst/b.txt")), "old b");
        assert_eq!(questions.questions().len(), 2);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn resume_is_not_offered_on_a_file_that_is_not_a_prefix() {
        let sandbox = with_files(&[("a.txt", "abcd", "abX")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        ran.result.unwrap();
        let asked = questions.questions();
        assert!(is_conflict(&asked[1]));
        assert!(!offered(&asked[1]).contains(&AnswerKey::Resume));
        assert!(offered(&asked[1]).contains(&AnswerKey::Replace));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn resume_rechecks_the_prefix() {
        let sandbox = with_files(&[("a.txt", "abcd", "ab")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let existing = sandbox.home("dst/a.txt");
        let replies = vec![confirm(&[]), key(AnswerKey::Resume), key(AnswerKey::Skip)];
        let questions = Meanwhile::new(replies, 1, || fs::write(&existing, "aX").unwrap());

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.txt")]);
        let asked = questions.questions();
        assert_eq!(asked.len(), 3);
        assert!(offered(&asked[1]).contains(&AnswerKey::Resume));
        assert!(is_conflict(&asked[2]) && !offered(&asked[2]).contains(&AnswerKey::Resume));
        assert_eq!(read(&sandbox.home("dst/a.txt")), "aX");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_refusal_after_a_resume_that_failed_midway_ends_failed() {
        let sandbox = with_files(&[("a.txt", "abcd", "ab")]);
        let broken = CopyError::Failed { kind: "other".to_owned() };
        let (ports, _) = ports(&sandbox, "dst", disk().failing_at(1, broken), false);
        let marker = sandbox.root.path().join(SANDBOX_MARKER);
        // The retry finds another file than the one answered about, and asks again.
        let answers = [AnswerKey::Resume, AnswerKey::Retry, AnswerKey::Replace].map(key);
        let replies = [confirm(&[])].into_iter().chain(answers).collect();
        let questions = Meanwhile::new(replies, 2, || fs::write(&marker, "no marker").unwrap());

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        let Err(OperationError::Failed { reason, .. }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(reason.key(), core_text(OPERATION_STOPPED).key());
        assert_eq!(read(&sandbox.home("dst/a.txt")), "abc");
    }

    #[test]
    fn an_append_into_another_disk_ends_the_run_as_one_that_went() {
        let sandbox = with_files(&[("a.txt", "abcd", "ab")]);
        let (ports, _) = ports(&sandbox, "dst", disk().failing_at(0, CopyError::Gone), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Resume)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        let Err(OperationError::Failed { reason, .. }) = ran.result else { unreachable!("{:?}", ran.result) };
        assert_eq!(reason, core_text(OPERATION_ZONE_GONE));
        assert_eq!(read(&sandbox.home("dst/a.txt")), "ab");
        assert_eq!(questions.questions().len(), 2);
    }

    #[test]
    fn a_locked_existing_item_is_asked_before_replace() {
        let sandbox = with_files(&[("a.txt", "new", "old")]);
        let _unlock = Unlock(vec![sandbox.home("dst/a.txt")]);
        set_flags(&sandbox.home("dst/a.txt"), commander_macos::UF_IMMUTABLE);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines.len(), 1);
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        assert_eq!(protected_why(&asked[1]), Some(Why::Locked));
        assert_eq!(read(&sandbox.home("dst/a.txt")), "old");
        assert!(commander_macos::is_locked(flags(&sandbox.home("dst/a.txt"))));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_protected_for_all_is_kept_per_why() {
        let sandbox = with_files(&[("a.txt", "new a", "old a"), ("b.txt", "new b", "old b")]);
        let _unlock = Unlock(vec![sandbox.home("dst/a.txt")]);
        set_flags(&sandbox.home("dst/a.txt"), commander_macos::UF_IMMUTABLE);
        fs::set_permissions(sandbox.home("dst/b.txt"), Permissions::from_mode(0o444)).unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let replies = vec![confirm(&[]), for_all(AnswerKey::Replace), key(AnswerKey::Replace), key(AnswerKey::Skip)];
        let questions = ScriptedQuestions::new(replies);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt", "b.txt"], "dst"), &questions);

        ran.result.unwrap();
        let asked = questions.questions();
        assert_eq!(asked.len(), 4);
        assert_eq!(protected_why(&asked[1]), Some(Why::Locked));
        assert!(is_conflict(&asked[2]));
        assert_eq!(protected_why(&asked[3]), Some(Why::ReadOnly));
        assert_eq!(read(&sandbox.home("dst/a.txt")), "new a");
        assert_eq!(read(&sandbox.home("dst/b.txt")), "old b");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn an_unreadable_existing_file_is_asked_as_protected() {
        let sandbox = with_files(&[("a.txt", "new", "old")]);
        let existing = sandbox.home("dst/a.txt");
        fs::set_permissions(&existing, Permissions::from_mode(0o000)).unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.txt")]);
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        assert_eq!(protected_why(&asked[1]), Some(Why::ReadOnly));
        fs::set_permissions(&existing, Permissions::from_mode(0o644)).unwrap();
        assert_eq!(read(&existing), "old");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_read_only_existing_file_is_asked_as_protected() {
        let sandbox = with_files(&[("a.txt", "new", "old")]);
        fs::set_permissions(sandbox.home("dst/a.txt"), Permissions::from_mode(0o444)).unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Skip)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.txt")]);
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        assert_eq!(protected_why(&asked[1]), Some(Why::ReadOnly));
        assert_eq!(read(&sandbox.home("dst/a.txt")), "old");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn replace_never_swaps_out_an_item_put_there_after_the_answer() {
        let sandbox = with_files(&[("a.txt", "new", "old")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let tree = &sandbox.tree;
        let target = sandbox.home("dst/a.txt");
        let replies = vec![confirm(&[]), key(AnswerKey::Replace), key(AnswerKey::Skip)];
        let questions = Meanwhile::new(replies, 1, || {
            tree.rename("sandbox/home/dst/a.txt", "sandbox/home/dst/aside.txt").unwrap();
            fs::write(&target, "other").unwrap();
        });

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.txt")]);
        let asked = questions.questions();
        assert_eq!(asked.len(), 3);
        assert!(is_conflict(&asked[2]));
        assert_eq!(read(&target), "other");
        assert_eq!(read(&sandbox.home("dst/aside.txt")), "old");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn cancel_on_a_conflict_keeps_what_was_done() {
        let sandbox = with_files(&[("b.txt", "new b", "old b")]);
        fs::write(sandbox.home("a.txt"), "new a").unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Cancel)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt", "b.txt"], "dst"), &questions);

        assert_eq!(cancelled(ran.result).items_done, 1);
        assert_eq!(read(&sandbox.home("dst/a.txt")), "new a");
        assert_eq!(read(&sandbox.home("dst/b.txt")), "old b");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn replace_on_a_full_disk_keeps_the_existing_file() {
        let sandbox = with_files(&[("a.txt", "new", "old")]);
        let (ports, _) = ports(&sandbox, "dst", disk().failing_at(1, CopyError::NoSpace), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Replace)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [ReportLine { kind: LineKind::Failed, text: CopyError::NoSpace.text("a.txt") }]);
        assert_eq!(read(&sandbox.home("dst/a.txt")), "old");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn keep_both_past_9999_fails_the_item() {
        // `free_name` goes on from the name's own number: past 9999 there is none.
        let sandbox = with_files(&[("a (9999).txt", "new", "old")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::KeepBoth)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a (9999).txt"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_NO_FREE_NAME, "a (9999).txt")]);
        assert_eq!(fs::read_dir(sandbox.home("dst")).unwrap().count(), 1);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn an_item_this_run_renamed_is_never_replaced_for_all() {
        let sandbox = with_files(&[("n", "new n", "old n"), ("o", "new o", "old o")]);
        fs::write(sandbox.home("n (2)"), "new n (2)").unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let replies = vec![confirm(&[]), key(AnswerKey::RenameExisting), for_all(AnswerKey::Replace)];
        let questions = ScriptedQuestions::new(replies);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["n", "o", "n (2)"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "n (2)")]);
        assert_eq!(report.items_done, 2);
        assert_eq!(read(&sandbox.home("dst/n (2)")), "old n");
        assert_eq!(read(&sandbox.home("dst/o")), "new o");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn an_item_renamed_onto_a_name_planned_as_taken_is_never_replaced_for_all() {
        let sandbox = with_files(&[("n", "new n", "old n"), ("o", "new o", "old o"), ("n (2)", "new 2", "old 2")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let replies = vec![confirm(&[]), key(AnswerKey::RenameExisting), for_all(AnswerKey::Replace)];
        let tree = &sandbox.tree;
        // The name the plan saw taken is free when the old item is renamed.
        let questions = Meanwhile::new(replies, 1, || {
            tree.rename("sandbox/home/dst/n (2)", "sandbox/home/dst/aside").unwrap();
        });

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["n", "o", "n (2)"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "n (2)")]);
        assert_eq!(read(&sandbox.home("dst/n (2)")), "old n");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_folder_this_run_renamed_is_never_merged_into() {
        let sandbox = sandbox(&[Node::File("dst/n/own", 1), Node::File("n (2)/x", 1)]);
        fs::write(sandbox.home("n"), "new n").unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::RenameExisting)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["n", "n (2)"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "n (2)")]);
        assert!(exists(&sandbox.home("dst/n (2)/own")) && !exists(&sandbox.home("dst/n (2)/x")));
    }
}

mod positive {
    use super::*;

    #[test]
    fn replace_swaps_atomically() {
        let sandbox = with_files(&[("a.txt", "new", "old")]);
        let old = fs::metadata(sandbox.home("dst/a.txt")).unwrap().ino();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Replace)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(read(&sandbox.home("dst/a.txt")), "new");
        assert_ne!(fs::metadata(sandbox.home("dst/a.txt")).unwrap().ino(), old);
        assert_eq!(fs::read_dir(sandbox.home("dst")).unwrap().count(), 1);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn replace_clears_a_lock_only_after_its_answer() {
        let sandbox = with_files(&[("a.txt", "new a", "old a"), ("b.txt", "new b", "old b")]);
        let _unlock = Unlock(vec![sandbox.home("dst/a.txt"), sandbox.home("dst/b.txt")]);
        set_flags(&sandbox.home("dst/a.txt"), commander_macos::UF_IMMUTABLE);
        set_flags(&sandbox.home("dst/b.txt"), commander_macos::UF_IMMUTABLE);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let replies = vec![confirm(&[]), key(AnswerKey::Replace), key(AnswerKey::Replace), key(AnswerKey::Skip)];
        let questions = ScriptedQuestions::new(replies);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt", "b.txt"], "dst"), &questions);

        ran.result.unwrap();
        assert_eq!(read(&sandbox.home("dst/a.txt")), "new a");
        assert!(!commander_macos::is_locked(flags(&sandbox.home("dst/a.txt"))));
        assert_eq!(read(&sandbox.home("dst/b.txt")), "old b");
        assert!(commander_macos::is_locked(flags(&sandbox.home("dst/b.txt"))));
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn keep_both_numbers() {
        let sandbox = with_files(&[("a.txt", "new", "old")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::KeepBoth)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, []);
        assert_eq!(read(&sandbox.home("dst/a.txt")), "old");
        assert_eq!(read(&sandbox.home("dst/a (2).txt")), "new");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn rename_existing_then_writes() {
        let sandbox = with_files(&[("a.txt", "new", "old")]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::RenameExisting)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, []);
        assert_eq!(read(&sandbox.home("dst/a (2).txt")), "old");
        assert_eq!(read(&sandbox.home("dst/a.txt")), "new");
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn resume_appends() {
        let sandbox = with_files(&[("a.txt", "abcd", "ab")]);
        let inode = fs::metadata(sandbox.home("dst/a.txt")).unwrap().ino();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[]), key(AnswerKey::Resume)]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(read(&sandbox.home("dst/a.txt")), "abcd");
        assert_eq!(fs::metadata(sandbox.home("dst/a.txt")).unwrap().ino(), inode);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn merges_two_folders() {
        let sandbox = sandbox(&[Node::File("t/y.txt", 1), Node::File("dst/t/x.txt", 1)]);
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let questions = ScriptedQuestions::new(vec![confirm(&[])]);

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["t"], "dst"), &questions);

        let report = ran.result.unwrap();
        assert_eq!((report.items_done, report.lines.len()), (1, 0));
        assert!(exists(&sandbox.home("dst/t/x.txt")) && exists(&sandbox.home("dst/t/y.txt")));
        assert_eq!(questions.questions().len(), 1);
        assert_eq!(temporary_names(&sandbox), none());
    }

    #[test]
    fn a_name_taken_meanwhile_is_asked_as_a_conflict() {
        let sandbox = sandbox(&[Node::Folder("dst")]);
        fs::write(sandbox.home("a.txt"), "new").unwrap();
        let (ports, _) = ports(&sandbox, "dst", disk(), false);
        let taken = sandbox.home("dst/a.txt");
        let replies = vec![confirm(&[]), key(AnswerKey::KeepBoth)];
        let questions = Meanwhile::new(replies, 0, || fs::write(&taken, "other").unwrap());

        let ran = run(&sandbox.executor(ports), &copy(&sandbox, &["a.txt"], "dst"), &questions);

        assert_eq!(ran.result.unwrap().lines, []);
        let asked = questions.questions();
        assert_eq!(asked.len(), 2);
        assert!(is_conflict(&asked[1]));
        assert_eq!(read(&sandbox.home("dst/a.txt")), "other");
        assert_eq!(read(&sandbox.home("dst/a (2).txt")), "new");
        assert_eq!(temporary_names(&sandbox), none());
    }
}
