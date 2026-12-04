//! The smoke test of the harness: a fixture tree is built and its report matches `fixtures/golden/smoke.txt`.
//! `UPDATE_GOLDEN=1 cargo nextest run -p commander-e2e` rewrites the golden file; the diff is reviewed before commit.

#[cfg(test)]
mod positive {
    use std::path::PathBuf;

    use commander_testing::{FixtureTree, Node};

    const SMOKE: &[Node<'static>] = &[
        Node::Folder("Applications"),
        Node::File("Documents/notes.txt", 1_024),
        Node::File("Documents/Projects/readme.md", 12),
        Node::File("Downloads/installer.dmg", 734_003_200),
        Node::File(".hidden", 1),
        Node::File("Zebra.png", 2_048),
    ];

    fn golden() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden/smoke.txt")
    }

    #[test]
    fn the_smoke_tree_matches_its_golden_report() {
        let tree = FixtureTree::build(SMOKE).unwrap();

        let report = commander_testing::tree_report(tree.root()).unwrap();

        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(golden(), &report).unwrap();
        }
        assert_eq!(report, std::fs::read_to_string(golden()).unwrap());
    }
}
