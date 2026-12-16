use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use commander_core::{
    Journal, JournalError, JournalPage, JournalRead, OperationKind, Trace, TraceAct, TraceEnd, TraceResult, TraceRun,
    TraceStep,
};
use commander_testing::{FixtureTree, Node};

use super::{FileJournal, JOURNAL_FILE_BYTES};
use crate::DataFolder;

const FIRST_PAGE: JournalRead = JournalRead { run: None, from: 0, limit: 500 };

/// A journal, off, in the data folder `data` of a fixture tree that also holds `outside/`.
fn journal() -> (FixtureTree, FileJournal) {
    let tree = FixtureTree::build(&[Node::Folder("data"), Node::Folder("outside")]).unwrap();
    let journal = FileJournal::new(DataFolder::open(tree.root().join("data")).unwrap());
    (tree, journal)
}

fn folder(tree: &FixtureTree) -> PathBuf {
    tree.root().join("data/journal")
}

fn step() -> TraceStep {
    TraceStep::new(TraceAct::Call("rename-swap"), vec![PathBuf::from("/s/a.txt")], TraceResult::Ok)
}

/// `count` runs of one step each, ended.
fn runs(journal: &FileJournal, count: usize) {
    for _ in 0..count {
        let run = journal.begin(OperationKind::Copy, 1).unwrap();
        journal.step(run, step());
        journal.end(run, TraceEnd::Done);
    }
}

/// The names in `folder`, sorted.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> =
        fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn lines(file: &Path) -> Vec<String> {
    fs::read_to_string(file).unwrap().lines().map(str::to_owned).collect()
}

fn unreadable(detail: &str) -> JournalError {
    JournalError::Unreadable { detail: detail.to_owned() }
}

mod negative {
    use super::*;

    #[test]
    fn nothing_is_written_while_off() {
        let (tree, journal) = journal();

        assert_eq!(journal.begin(OperationKind::Copy, 1), None);
        journal.step(TraceRun::new(1), step());
        journal.end(TraceRun::new(1), TraceEnd::Done);

        assert!(!journal.is_on());
        assert!(!folder(&tree).exists());
        assert_eq!(journal.read(FIRST_PAGE), Ok(JournalPage::default()));
    }

    #[test]
    fn a_journal_folder_that_is_a_link_is_refused() {
        let (tree, journal) = journal();
        symlink(tree.root().join("outside"), folder(&tree)).unwrap();

        assert_eq!(journal.set_on(true), Err(unreadable("a-link")));
        assert!(!journal.is_on());
        assert_eq!(journal.begin(OperationKind::Copy, 1), None);
        assert_eq!(journal.read(FIRST_PAGE), Err(unreadable("a-link")));
        assert_eq!(names(&tree.root().join("outside")), Vec::<String>::new());
    }

    #[test]
    fn a_journal_folder_that_is_a_file_is_refused() {
        let (tree, journal) = journal();
        fs::write(folder(&tree), b"").unwrap();

        assert_eq!(journal.set_on(true), Err(unreadable("not-a-folder")));
        assert!(!journal.is_on());
        assert_eq!(journal.begin(OperationKind::Copy, 1), None);
    }

    #[test]
    fn a_file_over_4_mib_is_cut_with_its_line() {
        let (tree, journal) = journal();
        journal.set_on(true).unwrap();
        let run = journal.begin(OperationKind::Copy, 1).unwrap();
        let long = PathBuf::from(format!("/s/{}", "a".repeat(1000)));

        for _ in 0..5000 {
            journal.step(run, TraceStep::new(TraceAct::Call("rename"), vec![long.clone()], TraceResult::Ok));
        }
        journal.end(run, TraceEnd::Done);

        let file = folder(&tree).join("000001.jsonl");
        let lines = lines(&file);
        let cut = format!(r#"{{"n":{},"kind":"cut"}}"#, lines.len());
        assert_eq!(lines.last(), Some(&cut));
        let size = fs::metadata(&file).unwrap().len();
        assert!(size - (cut.len() as u64 + 1) <= JOURNAL_FILE_BYTES);
        assert!(size > JOURNAL_FILE_BYTES - 2000);
        assert!(lines[1..lines.len() - 1].iter().all(|line| line.contains(r#""kind":"step""#)));
        assert!(!lines.iter().any(|line| line.contains(r#""kind":"end""#)));
    }

    #[test]
    fn rotation_removes_nothing_but_journal_files() {
        let (tree, journal) = journal();
        journal.set_on(true).unwrap();
        let folder = folder(&tree);
        let target = tree.root().join("outside/kept.txt");
        fs::write(&target, b"kept").unwrap();
        fs::write(folder.join("notes.txt"), b"").unwrap();
        fs::create_dir(folder.join("000001.jsonl")).unwrap();
        symlink(&target, folder.join("000002.jsonl")).unwrap();
        fs::write(folder.join("1.jsonl"), b"").unwrap();
        fs::write(folder.join("0000001.jsonl"), b"").unwrap();

        runs(&journal, 25);

        let mut expected: Vec<String> = (8..=27).map(|run| format!("{run:06}.jsonl")).collect();
        expected.extend(["0000001.jsonl", "000001.jsonl", "000002.jsonl", "1.jsonl", "notes.txt"].map(str::to_owned));
        expected.sort();
        assert_eq!(names(&folder), expected);
        assert!(folder.join("000001.jsonl").is_dir());
        assert!(fs::symlink_metadata(folder.join("000002.jsonl")).unwrap().file_type().is_symlink());
        assert_eq!(fs::read(&target).unwrap(), b"kept");
    }

    #[test]
    fn turning_the_journal_off_stops_its_runs_at_once() {
        let (tree, journal) = journal();
        journal.set_on(true).unwrap();
        let run = journal.begin(OperationKind::Move, 1).unwrap();
        journal.step(run, step());

        journal.set_on(false).unwrap();
        journal.step(run, step());
        journal.end(run, TraceEnd::Done);
        journal.set_on(true).unwrap();
        journal.step(run, step());

        assert_eq!(lines(&folder(&tree).join("000001.jsonl")).len(), 2);
        assert!(journal.read(FIRST_PAGE).unwrap().on);
    }

    #[test]
    fn a_run_not_kept_is_no_run() {
        let (_tree, journal) = journal();
        assert_eq!(journal.read(JournalRead { run: Some(1), ..FIRST_PAGE }), Err(JournalError::NoRun { run: 1 }));

        journal.set_on(true).unwrap();
        runs(&journal, 1);

        assert_eq!(journal.read(JournalRead { run: Some(5), ..FIRST_PAGE }), Err(JournalError::NoRun { run: 5 }));
    }
}

mod positive {
    use super::*;

    #[test]
    fn each_run_is_a_file_numbered_after_the_last() {
        let (tree, journal) = journal();
        journal.set_on(true).unwrap();
        assert_eq!(journal.begin(OperationKind::Copy, 1), Some(TraceRun::new(1)));
        assert!(folder(&tree).join("000001.jsonl").is_file());

        fs::write(folder(&tree).join("000007.jsonl"), b"").unwrap();

        assert_eq!(journal.begin(OperationKind::Copy, 1), Some(TraceRun::new(8)));
        assert!(folder(&tree).join("000008.jsonl").is_file());
    }

    #[test]
    fn the_newest_20_files_are_kept() {
        let (tree, journal) = journal();
        journal.set_on(true).unwrap();

        runs(&journal, 25);

        let expected: Vec<String> = (6..=25).map(|run| format!("{run:06}.jsonl")).collect();
        assert_eq!(names(&folder(&tree)), expected);
        assert_eq!(journal.read(FIRST_PAGE).unwrap().runs, (6..=25).collect::<Vec<u64>>());
    }

    #[test]
    fn a_run_is_read_from_a_line_on() {
        let (tree, journal) = journal();
        journal.set_on(true).unwrap();
        runs(&journal, 1);
        let run = journal.begin(OperationKind::Move, 5).unwrap();
        for _ in 0..5 {
            journal.step(run, step());
        }
        let mut file = OpenOptions::new().append(true).open(folder(&tree).join("000002.jsonl")).unwrap();
        file.write_all(br#"{"n":7,"kind":"st"#).unwrap();

        let newest = journal.read(FIRST_PAGE).unwrap();
        assert_eq!((newest.on, newest.runs, newest.run, newest.next), (true, vec![1, 2], Some(2), None));
        assert_eq!(newest.lines.len(), 6);
        assert_eq!(newest.lines[0], r#"{"n":1,"kind":"begin","run":2,"operation":"move","items":5}"#);

        let middle = journal.read(JournalRead { run: None, from: 3, limit: 2 }).unwrap();
        assert!(middle.lines[0].starts_with(r#"{"n":3,"#) && middle.lines[1].starts_with(r#"{"n":4,"#));
        assert_eq!((middle.lines.len(), middle.next), (2, Some(5)));

        let first = journal.read(JournalRead { run: Some(1), from: 0, limit: 0 }).unwrap();
        assert_eq!((first.run, first.lines.len(), first.next), (Some(1), 1, Some(2)));

        let all = journal.read(JournalRead { run: Some(1), from: 2, limit: 500 }).unwrap();
        assert_eq!((all.lines.len(), all.next), (2, None));
        assert_eq!(all.lines[1], r#"{"n":3,"kind":"end","outcome":"done"}"#);

        journal.set_on(false).unwrap();
        assert_eq!(journal.read(FIRST_PAGE).unwrap().lines.len(), 6);
    }

    #[test]
    fn a_line_holds_a_counter_and_no_time() {
        let (tree, journal) = journal();
        journal.set_on(true).unwrap();
        let run = journal.begin(OperationKind::Copy, 2).unwrap();
        journal.step(run, step());
        journal.step(run, TraceStep { item: Some(1), ..step() });
        journal.end(run, TraceEnd::Failed);

        let lines = lines(&folder(&tree).join("000001.jsonl"));
        assert_eq!(lines[0], r#"{"n":1,"kind":"begin","run":1,"operation":"copy","items":2}"#);
        assert_eq!(lines[3], r#"{"n":4,"kind":"end","outcome":"failed"}"#);
        for (at, line) in lines.iter().enumerate() {
            let value: serde_json::Value = serde_json::from_str(line).unwrap();
            let object = value.as_object().unwrap();
            assert_eq!(object["n"], serde_json::json!(at + 1));
            let own: &[&str] = match object["kind"].as_str().unwrap() {
                "begin" => &["run", "operation", "items"],
                "step" => &["item", "act", "paths", "result"],
                "end" => &["outcome"],
                _ => &[],
            };
            assert!(!own.is_empty(), "{line}");
            assert!(object.keys().all(|key| key == "n" || key == "kind" || own.contains(&key.as_str())), "{line}");
        }
    }

    #[test]
    fn the_folder_is_0700_and_each_file_0600() {
        let (tree, journal) = journal();
        journal.set_on(true).unwrap();
        runs(&journal, 1);

        let mode = |path: &Path| fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&folder(&tree)), 0o700);
        assert_eq!(mode(&folder(&tree).join("000001.jsonl")), 0o600);
    }
}
