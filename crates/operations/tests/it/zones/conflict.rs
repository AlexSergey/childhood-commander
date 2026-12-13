//! A name that is taken, for a copy from a zone: what is asked, and what each answer does to the item that is there. On
//! the disk, whose ids change with a swap and a rename; in memory only what the disk cannot be told to do.

use std::fs::{self, File, FileTimes, Permissions};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use commander_core::{
    AnswerKey, EntryKind, LineKind, Phase, Question, QuestionBody, REPORT_FAILED_EXISTS, REPORT_FAILED_NO_FREE_NAME,
    REPORT_FAILED_SPECIAL, REPORT_SKIPPED_ANSWERED, REPORT_SKIPPED_KIND_DIFFERS, REPORT_SKIPPED_NOT_OLDER,
    REPORT_SKIPPED_NOT_OWNER, Why,
};
use commander_testing::{MemoryNode, MemoryZoneFiles, Node, ScriptedQuestions, ScriptedReply, ZoneCall, ZoneCallKind};

use super::support::{Sides, copy_to_server, dated, file, hidden_in, server, sides};
use crate::copying::{Unlock, flags, key, line, read, set_flags, temporary_names};
use crate::support::{Meanwhile, confirm};

/// `/DCIM/a.jpg` and `/DCIM/b.jpg`, each `new` and its letter.
fn pictures() -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[]).with_node("/DCIM/a.jpg", file(b"new a")).with_node("/DCIM/b.jpg", file(b"new b"))
}

/// `pictures` beside `dst` with these files of the user's.
fn with_files(files: &[(&str, &str)]) -> Sides {
    let sides = sides(&[Node::Folder("dst")], pictures());
    for (name, text) in files {
        fs::write(sides.sandbox.home("dst").join(name), text).unwrap();
    }
    sides
}

fn answers(replies: Vec<ScriptedReply>) -> ScriptedQuestions {
    ScriptedQuestions::new([vec![confirm(&[])], replies].concat())
}

fn for_all(answer: AnswerKey) -> ScriptedReply {
    ScriptedReply::Answer { answer, for_all: true, values: Vec::new() }
}

fn offered(question: &Question) -> Vec<AnswerKey> {
    question.answers().iter().map(|answer| answer.key).collect()
}

fn is_conflict(question: &Question) -> bool {
    matches!(question.body(), QuestionBody::Conflict { .. })
}

fn why(question: &Question) -> Option<Why> {
    if let QuestionBody::Protected { why, .. } = question.body() { Some(*why) } else { None }
}

/// The files of `dst` with their text; no hidden one of a run is ever among them.
#[track_caller]
fn texts(sides: &Sides) -> Vec<(String, String)> {
    assert_eq!(temporary_names(&sides.sandbox), Vec::<PathBuf>::new());
    let entries = fs::read_dir(sides.sandbox.home("dst")).unwrap().map(|entry| entry.unwrap().path());
    let mut texts: Vec<_> = entries
        .filter(|path| path.is_file())
        .map(|path| (path.file_name().unwrap().to_str().unwrap().to_owned(), read(&path)))
        .collect();
    texts.sort();
    texts
}

fn both(files: &[(&str, &str)]) -> Vec<(String, String)> {
    files.iter().map(|(name, text)| ((*name).to_owned(), (*text).to_owned())).collect()
}

/// The text of the file `path` in memory.
fn text_of(zone: &MemoryZoneFiles, path: &str) -> Vec<u8> {
    match &zone.files()[Path::new(path)] {
        MemoryNode::File { bytes, .. } => bytes.clone(),
        MemoryNode::Folder => unreachable!("{path} is a folder"),
    }
}

/// How often the names in `/dst` were read.
fn reads_of_dst(server: &MemoryZoneFiles) -> usize {
    server.calls().iter().filter(|call| **call == ZoneCall::Children("/dst".into())).count()
}

mod negative {
    use super::*;

    #[test]
    fn skip_keeps_the_existing_file() {
        let sides = with_files(&[("a.jpg", "old")]);

        let questions = answers(vec![key(AnswerKey::Skip)]);
        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg")]);
        assert_eq!(report.items_done, 0);
        assert_eq!(texts(&sides), both(&[("a.jpg", "old")]));
        assert_eq!(sides.phone.reads(), Vec::<PathBuf>::new());
        sides.the_phone_is_untouched();
    }

    #[test]
    fn resume_is_never_offered() {
        // The existing one is the start of the one that comes.
        let sides = with_files(&[("a.jpg", "new")]);

        let questions = answers(vec![key(AnswerKey::Skip)]);
        sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        let asked = questions.questions();
        assert!(is_conflict(&asked[1]) && offered(&asked[1]).contains(&AnswerKey::Replace));
        assert!(!offered(&asked[1]).contains(&AnswerKey::Resume));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn replace_if_older_for_all_skips_a_newer_one() {
        let sides = with_files(&[("a.jpg", "old a"), ("b.jpg", "old b")]);
        for (name, secs) in [("a.jpg", 1_500_000_000), ("b.jpg", 1_700_000_000)] {
            let when = SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
            let existing = File::options().write(true).open(sides.sandbox.home("dst").join(name)).unwrap();
            existing.set_times(FileTimes::new().set_modified(when)).unwrap();
        }

        let questions = answers(vec![for_all(AnswerKey::ReplaceIfOlder)]);
        let operation = sides.copy(&["/DCIM/a.jpg", "/DCIM/b.jpg"], "dst");
        let report = sides.run(&operation, &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_NOT_OLDER, "b.jpg")]);
        assert_eq!(texts(&sides), both(&[("a.jpg", "new a"), ("b.jpg", "old b")]));
        assert_eq!(questions.questions().len(), 2);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn an_item_put_there_after_the_answer_is_asked_about_again() {
        let sides = with_files(&[("a.jpg", "old")]);
        let (tree, target) = (&sides.sandbox.tree, sides.sandbox.home("dst/a.jpg"));
        let date = fs::metadata(&target).unwrap().modified().unwrap();
        let replies = vec![confirm(&[]), key(AnswerKey::Replace), key(AnswerKey::Skip)];
        let questions = Meanwhile::new(replies, 1, || {
            tree.rename("sandbox/home/dst/a.jpg", "sandbox/home/dst/aside.jpg").unwrap();
            // Of the same size and date: only its place on the disk tells.
            fs::write(&target, "his").unwrap();
            let target = File::options().write(true).open(&target).unwrap();
            target.set_times(FileTimes::new().set_modified(date)).unwrap();
        });

        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg")]);
        let asked = questions.questions();
        assert_eq!(asked.len(), 3);
        assert!(is_conflict(&asked[2]));
        assert_eq!(texts(&sides), both(&[("a.jpg", "his"), ("aside.jpg", "old")]));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_file_written_over_after_the_answer_is_asked_about_again() {
        // In memory the file keeps its id then, as on a phone; its size and its date tell.
        for node in [file(b"longer than before"), dated(b"old", 1_600_000_001)] {
            // Three looks of the plan, two at the folders after the answer, act 3's, the one at the hidden name, then the
            // one right before the swap.
            let server = server(&[]).with_node("/dst/a.jpg", file(b"old"));
            let server = Arc::new(server.adding_before(ZoneCallKind::Look, 8, "/dst/a.jpg", node.clone()));
            let sides = sides(&[], pictures()).with_server(&server);
            let questions = answers(vec![key(AnswerKey::Replace), key(AnswerKey::Skip)]);

            sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

            assert_eq!(questions.questions().len(), 3);
            assert_eq!(server.files()[Path::new("/dst/a.jpg")], node);
            assert_eq!(hidden_in(&server), Vec::<PathBuf>::new());
            sides.the_phone_is_untouched();
            server.assert_kept();
        }
    }

    #[test]
    fn a_locked_file_is_asked_before_replace_and_stays_locked_on_skip() {
        for (replies, asked_in_all) in
            [(vec![key(AnswerKey::Skip)], 2), (vec![key(AnswerKey::Replace), key(AnswerKey::Skip)], 3)]
        {
            let sides = with_files(&[("a.jpg", "old")]);
            let target = sides.sandbox.home("dst/a.jpg");
            let _unlock = Unlock(vec![target.clone()]);
            set_flags(&target, commander_macos::UF_IMMUTABLE);

            let questions = answers(replies);
            let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

            assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_ANSWERED, "a.jpg")]);
            let asked = questions.questions();
            assert_eq!(asked.len(), asked_in_all);
            assert_eq!(why(&asked[1]), Some(Why::Locked));
            assert!(commander_macos::is_locked(flags(&target)));
            assert_eq!(texts(&sides), both(&[("a.jpg", "old")]));
            sides.the_phone_is_untouched();
        }
    }

    #[test]
    fn another_users_file_is_skipped_without_a_question() {
        let theirs = MemoryNode::File { bytes: b"old".to_vec(), modified: None, protected: Some(Why::NotOwner) };
        let server = Arc::new(server(&[]).with_node("/dst/a.jpg", theirs.clone()));
        let sides = sides(&[], pictures()).with_server(&server);

        let questions = answers(Vec::new());
        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_NOT_OWNER, "a.jpg")]);
        assert_eq!(questions.questions().len(), 1);
        assert_eq!(server.files()[Path::new("/dst/a.jpg")], theirs);
        assert_eq!(server.acts(), []);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_name_that_keeps_coming_back_fails_after_three_times() {
        // Each time the copy is to take its name an app has just taken it.
        let taken = |server: MemoryZoneFiles, nth: usize, path: &str| {
            server.adding_before(ZoneCallKind::Rename, nth, path, file(b"other"))
        };
        let server = taken(server(&[]), 1, "/dst/a.jpg");
        let server = Arc::new(taken(taken(server, 2, "/dst/a (2).jpg"), 3, "/dst/a (3).jpg"));
        let sides = sides(&[], pictures()).with_server(&server);

        let questions = answers(vec![key(AnswerKey::KeepBoth), key(AnswerKey::KeepBoth), key(AnswerKey::KeepBoth)]);
        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg"]), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "a.jpg")]);
        assert_eq!(questions.questions().len(), 3);
        assert_eq!(hidden_in(&server), Vec::<PathBuf>::new());
        for path in ["/dst/a.jpg", "/dst/a (2).jpg", "/dst/a (3).jpg"] {
            assert_eq!(text_of(&server, path), b"other");
        }
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn two_names_of_one_run_never_replace_each_other() {
        // Two spellings of one name: two files on the phone, one name on the disk. The plan does not see it.
        let (composed, parted) = ("/DCIM/re\u{301}.jpg", "/DCIM/r\u{e9}.jpg");
        for existing in [false, true] {
            let phone = pictures().with_node(composed, file(b"first")).with_node(parted, file(b"second"));
            let sides = sides(&[Node::Folder("dst")], phone);
            if existing {
                fs::write(sides.sandbox.home("dst/re\u{301}.jpg"), "old").unwrap();
            }
            // The second is all the same asked about no more: "for all" never reaches the first.
            let replies = if existing { vec![for_all(AnswerKey::Replace)] } else { Vec::new() };
            let questions = answers(replies);

            let report = sides.run(&sides.copy(&[composed, parted], "dst"), &questions).result.unwrap();

            assert_eq!(report.done, [PathBuf::from(composed)]);
            assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "r\u{e9}.jpg")]);
            let texts = texts(&sides);
            assert_eq!(texts.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>(), ["first"]);
            sides.the_phone_is_untouched();
        }
    }

    /// `/DCIM/notes`, `/DCIM/todo` and `/DCIM/notes (2)`; the answers rename the existing `notes`, then replace all.
    fn after_a_rename() -> (MemoryZoneFiles, [&'static str; 3], ScriptedQuestions) {
        let items = ["/DCIM/notes", "/DCIM/todo", "/DCIM/notes (2)"];
        let phone = items.iter().fold(MemoryZoneFiles::new(&[]), |phone, path| phone.with_node(path, file(b"new")));
        (phone, items, answers(vec![key(AnswerKey::RenameExisting), for_all(AnswerKey::Replace)]))
    }

    #[test]
    fn an_existing_file_this_run_renamed_is_never_replaced_by_it() {
        let (phone, items, questions) = after_a_rename();
        let sides = sides(&[Node::Folder("dst")], phone);
        for name in ["notes", "todo"] {
            fs::write(sides.sandbox.home("dst").join(name), format!("old {name}")).unwrap();
        }

        let report = sides.run(&sides.copy(&items, "dst"), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "notes (2)")]);
        assert_eq!(texts(&sides), both(&[("notes", "new"), ("notes (2)", "old notes"), ("todo", "new")]));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn an_existing_file_this_run_renamed_is_never_replaced_by_it_in_memory() {
        let (phone, items, questions) = after_a_rename();
        let server = Arc::new(server(&[("/dst/notes", b"old notes"), ("/dst/todo", b"old todo")]));
        let sides = sides(&[], phone).with_server(&server);

        let report = sides.run(&copy_to_server(&items), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "notes (2)")]);
        assert_eq!(text_of(&server, "/dst/notes (2)"), b"old notes");
        assert_eq!(text_of(&server, "/dst/todo"), b"new");
        sides.the_phone_is_untouched();
    }

    #[test]
    fn an_old_file_kept_under_a_visible_name_is_never_replaced_by_this_run() {
        // Written over right after the swap (as `another_file_where_the_old_one_was_put_is_never_removed`), it is kept
        // at `a (2).jpg`, where a later item of the run lands.
        let hidden = "/dst/.a.jpg.ccpart-1-1";
        let server = server(&[("/dst/a.jpg", b"old")]).adding_before(ZoneCallKind::Look, 10, hidden, file(b"precious"));
        let server = Arc::new(server);
        let phone = pictures().with_node("/DCIM/a (2).jpg", file(b"second"));
        let sides = sides(&[], phone).with_server(&server);
        let questions = answers(vec![for_all(AnswerKey::Replace)]);

        let operation = copy_to_server(&["/DCIM/a.jpg", "/DCIM/a (2).jpg"]);
        let report = sides.run(&operation, &questions).result.unwrap();

        assert_eq!(report.lines.len(), 2);
        assert_eq!(report.lines[1], line(LineKind::Failed, REPORT_FAILED_EXISTS, "a (2).jpg"));
        assert_eq!(text_of(&server, "/dst/a (2).jpg"), b"precious");
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn a_free_name_taken_since_the_folder_was_read_is_never_chosen() {
        // The folder is read for `a.jpg`; by the turn of `b.jpg` an app has taken the name that looks free.
        let server = server(&[("/dst/a.jpg", b"old"), ("/dst/b.jpg", b"old")]);
        let server = Arc::new(server.adding_before(ZoneCallKind::WriteNew, 1, "/dst/b (2).jpg", file(b"app's")));
        let sides = sides(&[], pictures()).with_server(&server);
        let questions = answers(vec![for_all(AnswerKey::KeepBoth)]);

        let operation = copy_to_server(&["/DCIM/a.jpg", "/DCIM/b.jpg"]);
        let report = sides.run(&operation, &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (2, Vec::new()));
        assert_eq!(text_of(&server, "/dst/b (2).jpg"), b"app's");
        assert_eq!(text_of(&server, "/dst/b (3).jpg"), b"new b");
        assert_eq!(reads_of_dst(&server), 2);
        sides.the_phone_is_untouched();
        server.assert_kept();
    }

    #[test]
    fn two_folders_of_one_run_are_never_merged() {
        let (first, second) = ("/DCIM/re\u{301}", "/DCIM/r\u{e9}");
        let phone = pictures()
            .with_node(&format!("{first}/a.jpg"), file(b"first"))
            .with_node(&format!("{second}/a.jpg"), file(b"second"));
        let sides = sides(&[Node::Folder("dst")], phone);

        let questions = answers(Vec::new());
        let report = sides.run(&sides.copy(&[first, second], "dst"), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_EXISTS, "r\u{e9}")]);
        assert_eq!(read(&sides.sandbox.home("dst/r\u{e9}/a.jpg")), "first");
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_folder_is_never_replaced_by_a_file() {
        let sides = with_files(&[("b.jpg", "old b")]);
        fs::create_dir(sides.sandbox.home("dst/a.jpg")).unwrap();

        // Given for the file, the answer does not reach the folder.
        let questions = answers(vec![for_all(AnswerKey::Replace)]);
        let operation = sides.copy(&["/DCIM/b.jpg", "/DCIM/a.jpg"], "dst");
        let report = sides.run(&operation, &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_SKIPPED_KIND_DIFFERS, "a.jpg")]);
        assert_eq!(texts(&sides), both(&[("b.jpg", "new b")]));
        assert!(sides.sandbox.home("dst/a.jpg").is_dir());
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_pipe_is_left_alone_without_a_question() {
        let sides = with_files(&[]);
        sides.sandbox.tree.fifo("sandbox/home/dst/a.jpg").unwrap();

        let questions = answers(Vec::new());
        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!(report.lines, [line(LineKind::Skipped, REPORT_FAILED_SPECIAL, "a.jpg")]);
        assert_eq!(questions.questions().len(), 1);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn keep_both_past_9999_fails_the_item() {
        let name = "/DCIM/a (9999).jpg";
        let sides = sides(&[Node::File("dst/a (9999).jpg", 1)], pictures().with_node(name, file(b"new")));

        for answer in [AnswerKey::KeepBoth, AnswerKey::RenameExisting] {
            let questions = answers(vec![key(answer)]);
            let report = sides.run(&sides.copy(&[name], "dst"), &questions).result.unwrap();

            assert_eq!(report.lines, [line(LineKind::Failed, REPORT_FAILED_NO_FREE_NAME, "a (9999).jpg")]);
            assert_eq!(texts(&sides).len(), 1);
        }
        sides.the_phone_is_untouched();
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_names_of_a_folder_are_read_once_for_all_the_free_names_of_a_run() {
        // The last one meets the name the first was given: that name is known as taken without another read.
        let phone = pictures().with_node("/DCIM/a (1).jpg", file(b"third"));
        let server = Arc::new(server(&[("/dst/a.jpg", b"old"), ("/dst/b.jpg", b"old"), ("/dst/a (1).jpg", b"old")]));
        let sides = sides(&[], phone).with_server(&server);
        let questions = answers(vec![for_all(AnswerKey::KeepBoth)]);
        let operation = copy_to_server(&["/DCIM/a.jpg", "/DCIM/b.jpg", "/DCIM/a (1).jpg"]);

        let report = sides.run(&operation, &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (3, Vec::new()));
        assert_eq!(text_of(&server, "/dst/a (2).jpg"), b"new a");
        assert_eq!(text_of(&server, "/dst/a (3).jpg"), b"third");
        assert_eq!(text_of(&server, "/dst/b (2).jpg"), b"new b");
        assert_eq!(reads_of_dst(&server), 1);
        sides.the_phone_is_untouched();
    }

    /// `й.jpg` and its numbered names up to `last`, parted as another program may write them: one name each with the
    /// composed ones, for the disk and for a phone.
    fn parted(last: u32) -> Vec<String> {
        let numbered = (2..=last).map(|number| format!("{PARTED} ({number}).jpg"));
        [format!("{PARTED}.jpg")].into_iter().chain(numbered).collect()
    }

    const PARTED: &str = "\u{438}\u{306}";
    const COMPOSED: &str = "\u{439}";

    #[test]
    fn keep_both_goes_on_past_numbered_names_in_another_unicode_form() {
        // Six are more than the tries a name that keeps coming back gets.
        for last in [2, 6] {
            let source = format!("/DCIM/{COMPOSED}.jpg");
            let sides = sides(&[Node::Folder("dst")], pictures().with_node(&source, file(b"new")));
            for name in parted(last) {
                fs::write(sides.sandbox.home("dst").join(name), "old").unwrap();
            }
            let questions = answers(vec![key(AnswerKey::KeepBoth)]);

            let report = sides.run(&sides.copy(&[&source], "dst"), &questions).result.unwrap();

            assert_eq!((report.items_done, report.lines), (1, Vec::new()));
            assert_eq!(questions.questions().len(), 2);
            let copied = format!("{COMPOSED} ({}).jpg", last + 1);
            assert_eq!(read(&sides.sandbox.home("dst").join(copied)), "new");
            assert_eq!(texts(&sides).iter().filter(|(_, text)| text == "old").count(), parted(last).len());
            sides.the_phone_is_untouched();
        }
    }

    #[test]
    fn keep_both_goes_on_past_numbered_names_in_another_unicode_form_in_memory() {
        for last in [2, 6] {
            let source = format!("/DCIM/{COMPOSED}.jpg");
            let there = parted(last).into_iter().map(|name| format!("/dst/{name}"));
            let server = there.fold(server(&[]).ignoring_case(), |server, path| server.with_node(&path, file(b"old")));
            let server = Arc::new(server);
            let sides = sides(&[], pictures().with_node(&source, file(b"new"))).with_server(&server);
            let questions = answers(vec![key(AnswerKey::KeepBoth)]);

            let report = sides.run(&copy_to_server(&[&source]), &questions).result.unwrap();

            assert_eq!((report.items_done, report.lines), (1, Vec::new()));
            assert_eq!(questions.questions().len(), 2);
            assert_eq!(text_of(&server, &format!("/dst/{COMPOSED} ({}).jpg", last + 1)), b"new");
            assert_eq!(reads_of_dst(&server), 1);
            sides.the_phone_is_untouched();
        }
    }

    #[test]
    fn the_names_of_a_folder_are_read_again_once_a_run_whatever_forms_they_have() {
        // Two names that the set cannot show, after an item that had the folder read.
        let composed = ["\u{439}", "\u{451}"];
        let there = ["\u{438}\u{306}", "\u{435}\u{308}"];
        let phone =
            composed.iter().fold(pictures(), |phone, name| phone.with_node(&format!("/DCIM/{name}.jpg"), file(b"new")));
        let files = there.iter().flat_map(|name| [format!("/dst/{name}.jpg"), format!("/dst/{name} (2).jpg")]);
        let zone = server(&[("/dst/a.jpg", b"old")]).ignoring_case();
        let server = Arc::new(files.fold(zone, |zone, path| zone.with_node(&path, file(b"old"))));
        let sides = sides(&[], phone).with_server(&server);
        let sources = ["/DCIM/a.jpg".to_owned()].into_iter().chain(composed.map(|name| format!("/DCIM/{name}.jpg")));
        let sources: Vec<_> = sources.collect();

        let operation = copy_to_server(&sources.iter().map(String::as_str).collect::<Vec<_>>());
        let report = sides.run(&operation, &answers(vec![for_all(AnswerKey::KeepBoth)])).result.unwrap();

        assert_eq!((report.items_done, report.lines), (3, Vec::new()));
        for name in composed {
            assert_eq!(text_of(&server, &format!("/dst/{name} (3).jpg")), b"new");
        }
        assert_eq!(reads_of_dst(&server), 2);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn rename_existing_goes_on_past_a_numbered_name_in_another_unicode_form() {
        // The existing one is composed, its numbered name parted.
        let source = format!("/DCIM/{COMPOSED}.jpg");
        let sides = sides(&[Node::Folder("dst")], pictures().with_node(&source, file(b"new")));
        let dst = sides.sandbox.home("dst");
        fs::write(dst.join(format!("{COMPOSED}.jpg")), "old").unwrap();
        fs::write(dst.join(format!("{PARTED} (2).jpg")), "older").unwrap();
        let questions = answers(vec![key(AnswerKey::RenameExisting)]);

        let report = sides.run(&sides.copy(&[&source], "dst"), &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        let at = |name: &str| read(&dst.join(format!("{COMPOSED}{name}.jpg")));
        assert_eq!([at(""), at(" (2)"), at(" (3)")], ["new", "older", "old"]);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn an_item_that_appears_after_an_answer_for_all_is_decided_by_it() {
        // As the disk's executor: "all" is all the items of the run.
        for (answer, left) in [(AnswerKey::Replace, "new b"), (AnswerKey::Skip, "came")] {
            let sides = with_files(&[("a.jpg", "old")]);
            let target = sides.sandbox.home("dst/b.jpg");
            let questions = answers(vec![for_all(answer)]);
            let operation = sides.copy(&["/DCIM/a.jpg", "/DCIM/b.jpg"], "dst");

            let ran = sides.run_told(&operation, &questions, |told, _| {
                if told.current.as_deref() == Some("b.jpg") && told.phase == Phase::Acting && !target.exists() {
                    fs::write(&target, "came").unwrap();
                }
            });

            ran.result.unwrap();
            assert_eq!(questions.questions().len(), 2, "{answer:?}");
            assert_eq!(read(&target), left, "{answer:?}");
            sides.the_phone_is_untouched();
        }
    }

    #[test]
    fn replace_swaps_then_removes_the_old() {
        let sides = with_files(&[("a.jpg", "old a"), ("b.jpg", "old b")]);
        let target = sides.sandbox.home("dst/a.jpg");
        let old = fs::metadata(&target).unwrap().ino();

        let questions = answers(vec![for_all(AnswerKey::Replace)]);
        let operation = sides.copy(&["/DCIM/a.jpg", "/DCIM/b.jpg"], "dst");
        let report = sides.run(&operation, &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (2, Vec::new()));
        assert_ne!(fs::metadata(&target).unwrap().ino(), old);
        assert_eq!(texts(&sides), both(&[("a.jpg", "new a"), ("b.jpg", "new b")]));
        assert_eq!(questions.questions().len(), 2);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_protected_file_is_replaced_after_its_own_answer() {
        for protect in [
            |path: &Path| set_flags(path, commander_macos::UF_IMMUTABLE),
            |path: &Path| fs::set_permissions(path, Permissions::from_mode(0o444)).unwrap(),
        ] {
            let sides = with_files(&[("a.jpg", "old")]);
            let target = sides.sandbox.home("dst/a.jpg");
            let _unlock = Unlock(vec![target.clone()]);
            protect(&target);

            let questions = answers(vec![key(AnswerKey::Replace), key(AnswerKey::Replace)]);
            let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

            assert_eq!((report.items_done, report.lines), (1, Vec::new()));
            assert_eq!(questions.questions().len(), 3);
            assert_eq!(texts(&sides), both(&[("a.jpg", "new a")]));
            sides.the_phone_is_untouched();
        }
    }

    #[test]
    fn keep_both_numbers() {
        let sides = with_files(&[("a.jpg", "old"), ("a (2).jpg", "older")]);

        let questions = answers(vec![key(AnswerKey::KeepBoth)]);
        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(texts(&sides), both(&[("a (2).jpg", "older"), ("a (3).jpg", "new a"), ("a.jpg", "old")]));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn rename_existing_then_writes() {
        let sides = with_files(&[("a.jpg", "old")]);

        let questions = answers(vec![key(AnswerKey::RenameExisting)]);
        let report = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        assert_eq!(texts(&sides), both(&[("a (2).jpg", "old"), ("a.jpg", "new a")]));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_file_makes_room_for_a_folder_or_is_kept_beside_it() {
        for (answer, folder, aside) in
            [(AnswerKey::RenameExisting, "DCIM", "DCIM (2)"), (AnswerKey::KeepBoth, "DCIM (2)", "DCIM")]
        {
            let sides = with_files(&[("DCIM", "old")]);

            let questions = answers(vec![key(answer)]);
            let report = sides.run(&sides.copy(&["/DCIM"], "dst"), &questions).result.unwrap();

            assert_eq!((report.items_done, report.lines), (1, Vec::new()));
            let dst = sides.sandbox.home("dst");
            assert_eq!(read(&dst.join(aside)), "old");
            assert_eq!(read(&dst.join(folder).join("a.jpg")), "new a");
            assert_eq!(read(&dst.join(folder).join("b.jpg")), "new b");
            assert_eq!(questions.questions().len(), 2);
            sides.the_phone_is_untouched();
        }
    }

    #[test]
    fn merges_two_folders() {
        let sides = sides(&[Node::File("dst/DCIM/x.txt", 1), Node::File("dst/DCIM/a.jpg", 1)], pictures());

        let questions = answers(vec![key(AnswerKey::Replace)]);
        let report = sides.run(&sides.copy(&["/DCIM"], "dst"), &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (1, Vec::new()));
        // Only the file in both is asked about.
        assert_eq!(questions.questions().len(), 2);
        let at = |name: &str| sides.sandbox.home("dst/DCIM").join(name);
        assert!(at("x.txt").is_file());
        assert_eq!((read(&at("a.jpg")), read(&at("b.jpg"))), ("new a".to_owned(), "new b".to_owned()));
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_name_taken_meanwhile_is_asked_as_a_conflict() {
        // Taken while the copy is read: the bytes are kept, and the answer is done to them.
        let cases = [
            (AnswerKey::Replace, vec![("a.jpg", "new a")]),
            (AnswerKey::KeepBoth, vec![("a (2).jpg", "new a"), ("a.jpg", "other")]),
            (AnswerKey::RenameExisting, vec![("a (2).jpg", "other"), ("a.jpg", "new a")]),
            (AnswerKey::Skip, vec![("a.jpg", "other")]),
        ];
        for (answer, left) in cases {
            let sides = with_files(&[]);
            let target = sides.sandbox.home("dst/a.jpg");
            let questions = answers(vec![key(answer)]);

            let ran = sides.run_told(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions, |told, _| {
                if told.bytes_done.get() > 0 && !target.exists() {
                    fs::write(&target, "other").unwrap();
                }
            });

            ran.result.unwrap();
            let asked = questions.questions();
            assert_eq!(asked.len(), 2);
            assert!(
                matches!(asked[1].body(), QuestionBody::Conflict { existing, .. } if existing.kind == EntryKind::File)
            );
            assert_eq!(texts(&sides), both(&left), "{answer:?}");
            assert_eq!(sides.phone.reads().len(), 1, "{answer:?}");
            sides.the_phone_is_untouched();
        }
    }
}
