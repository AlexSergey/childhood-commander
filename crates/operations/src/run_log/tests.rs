use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::symlink;

use commander_core::Timestamp;
use commander_testing::{FixtureTree, Node};

use super::{JsonlRunLog, RunId, RunLogError};

fn run() -> RunId {
    RunId::new(Timestamp::from_secs(1), 1)
}

fn tree() -> (FixtureTree, std::path::PathBuf) {
    let tree = FixtureTree::build(&[Node::Folder("home"), Node::File("plain.txt", 1)]).unwrap();
    let root = fs::canonicalize(tree.root()).unwrap();
    (tree, root)
}

mod negative {
    use super::*;

    #[test]
    fn a_log_that_cannot_be_made_is_refused() {
        let (_tree, root) = tree();

        let error = JsonlRunLog::create(&root.join("plain.txt").join("logs"), &run()).unwrap_err();

        assert!(matches!(error, RunLogError::Write { .. }));
    }

    #[test]
    fn an_existing_log_is_never_overwritten() {
        let (_tree, root) = tree();
        let folder = root.join("logs");
        let first = JsonlRunLog::create(&folder, &run()).unwrap();
        fs::write(first.path(), "first bytes").unwrap();

        let error = JsonlRunLog::create(&folder, &run()).unwrap_err();

        let RunLogError::Write { source, .. } = error;
        assert_eq!(source.kind(), ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(first.path()).unwrap(), "first bytes");
    }

    #[test]
    fn a_log_folder_through_a_link_is_refused() {
        let (_tree, root) = tree();
        fs::create_dir(root.join("behind")).unwrap();
        symlink(root.join("behind"), root.join("link")).unwrap();

        let error = JsonlRunLog::create(&root.join("link").join("logs"), &run()).unwrap_err();

        assert!(matches!(error, RunLogError::Write { .. }));
        assert!(!root.join("behind").join("logs").exists());
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_run_id_is_run_seconds_pid() {
        assert_eq!(RunId::new(Timestamp::from_secs(1_700_000_000), 42).as_str(), "run-1700000000-42");
    }

    #[test]
    fn a_missing_folder_chain_is_made_and_the_log_named_after_the_run() {
        let (_tree, root) = tree();

        let log = JsonlRunLog::create(&root.join("a").join("b"), &run()).unwrap();

        assert_eq!(log.path(), root.join("a").join("b").join("run-1-1.jsonl"));
        assert!(log.path().is_file());
    }
}
