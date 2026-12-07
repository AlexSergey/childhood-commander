use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use commander_core::SANDBOX_MARKER;

use super::{Reach, ReachError, Role};
use crate::test_sandbox::{TestSandbox, test_sandbox};

fn reach_of(sandbox: &TestSandbox) -> Reach {
    Reach::Sandbox(sandbox.root.clone())
}

fn refusal(sandbox: &TestSandbox, path: &Path, role: Role) -> ReachError {
    reach_of(sandbox).admit(path, role).unwrap_err()
}

fn own(path: PathBuf) -> ReachError {
    ReachError::SandboxOwn { path }
}

mod negative {
    use super::*;

    #[test]
    fn a_relative_path_is_not_plain() {
        let sandbox = test_sandbox();
        let path = Path::new("home/a.txt");

        assert_eq!(refusal(&sandbox, path, Role::Existing), ReachError::NotPlain { path: path.into() });
    }

    #[test]
    fn a_path_with_dot_dot_is_not_plain() {
        let sandbox = test_sandbox();

        for spelling in ["home/../home/a.txt", "home/./a.txt", "home//a.txt", "home/docs/"] {
            let path = PathBuf::from(format!("{}/{spelling}", sandbox.root.path().display()));
            assert_eq!(refusal(&sandbox, &path, Role::Existing), ReachError::NotPlain { path });
        }
    }

    #[test]
    fn the_root_itself_is_outside() {
        let sandbox = test_sandbox();
        let path = sandbox.root.path().to_path_buf();

        assert_eq!(refusal(&sandbox, &path, Role::Existing), ReachError::OutsideSandbox { path });
    }

    #[test]
    fn a_sibling_with_the_roots_name_as_prefix_is_outside() {
        let sandbox = test_sandbox();
        let sibling = sandbox.root.path().with_file_name("sandbox-old");
        fs::create_dir(&sibling).unwrap();
        fs::write(sibling.join("a.txt"), "a").unwrap();
        let path = sibling.join("a.txt");

        assert_eq!(refusal(&sandbox, &path, Role::Existing), ReachError::OutsideSandbox { path });
    }

    #[test]
    fn another_spelling_of_the_root_is_outside() {
        let sandbox = test_sandbox();
        let alias = sandbox.tree.root().join("alias");
        symlink(sandbox.tree.root().join("sandbox"), &alias).unwrap();
        let path = alias.join("home/a.txt");

        assert_eq!(refusal(&sandbox, &path, Role::Existing), ReachError::OutsideSandbox { path });
    }

    #[test]
    fn home_itself_is_the_sandboxs_own() {
        let sandbox = test_sandbox();
        let path = sandbox.path("home");

        assert_eq!(refusal(&sandbox, &path, Role::Existing), own(path));
    }

    #[test]
    fn the_marker_is_the_sandboxs_own() {
        let sandbox = test_sandbox();
        let path = sandbox.path(SANDBOX_MARKER);

        assert_eq!(refusal(&sandbox, &path, Role::Existing), own(path));
    }

    #[test]
    fn expected_md_is_the_sandboxs_own() {
        let sandbox = test_sandbox();
        let path = sandbox.path("EXPECTED.md");

        assert_eq!(refusal(&sandbox, &path, Role::Existing), own(path));
    }

    #[test]
    fn the_data_folder_is_the_sandboxs_own() {
        let sandbox = test_sandbox();
        let folder = sandbox.path(".commander-data");
        let below = sandbox.path(".commander-data/settings.json");

        assert_eq!(refusal(&sandbox, &folder, Role::Existing), own(folder));
        assert_eq!(refusal(&sandbox, &below, Role::New), own(below));
    }

    #[test]
    fn anything_else_at_the_top_is_the_sandboxs_own() {
        let sandbox = test_sandbox();
        let new = sandbox.path("new.txt");
        let lookalike = sandbox.path("home2/x");

        assert_eq!(refusal(&sandbox, &new, Role::New), own(new));
        assert_eq!(refusal(&sandbox, &lookalike, Role::Existing), own(lookalike));
    }

    #[test]
    fn the_trash_itself_is_the_sandboxs_own() {
        let sandbox = test_sandbox();
        let path = sandbox.path("home/.Trash");

        assert_eq!(refusal(&sandbox, &path, Role::Existing), own(path));
    }

    #[test]
    fn the_trash_in_another_case_is_refused() {
        let sandbox = test_sandbox();

        for spelling in ["home/.TRASH", "home/.trash", "home/.tRaSh"] {
            let path = sandbox.path(spelling);
            assert_eq!(refusal(&sandbox, &path, Role::Existing), own(path.clone()));
            assert_eq!(refusal(&sandbox, &path, Role::New), own(path));
        }
    }

    #[test]
    fn the_trash_under_a_unicode_case_fold_is_refused() {
        let sandbox = test_sandbox();
        // U+017F LATIN SMALL LETTER LONG S folds to `s`: a case-insensitive volume finds the Trash under this name.
        let path = sandbox.path("home/.Tra\u{17f}h");

        assert_eq!(refusal(&sandbox, &path, Role::Existing), own(path.clone()));
        assert_eq!(refusal(&sandbox, &path, Role::New), own(path));
    }

    #[test]
    fn check_refuses_the_file_system_root() {
        let sandbox = test_sandbox();
        let path = PathBuf::from("/");

        assert_eq!(reach_of(&sandbox).check(&path, Role::Existing), Err(ReachError::NotPlain { path }));
    }

    #[test]
    fn a_link_on_the_way_is_refused() {
        let sandbox = test_sandbox();
        symlink(sandbox.path("home/docs"), sandbox.path("home/via")).unwrap();
        let path = sandbox.path("home/via/b.txt");

        assert_eq!(
            refusal(&sandbox, &path, Role::Existing),
            ReachError::ThroughLink { path, link: sandbox.path("home/via") }
        );
    }

    #[test]
    fn a_file_on_the_way_is_refused() {
        let sandbox = test_sandbox();
        let path = sandbox.path("home/a.txt/x");

        assert_eq!(
            refusal(&sandbox, &path, Role::New),
            ReachError::Unreadable { path: sandbox.path("home/a.txt"), kind: std::io::ErrorKind::NotADirectory }
        );
    }

    #[test]
    fn a_missing_item_is_refused() {
        let sandbox = test_sandbox();
        let path = sandbox.path("home/none.txt");

        assert_eq!(refusal(&sandbox, &path, Role::Existing), ReachError::Missing { path });
    }

    #[test]
    fn a_new_path_without_its_folder_is_refused() {
        let sandbox = test_sandbox();

        assert_eq!(
            refusal(&sandbox, &sandbox.path("home/none/x"), Role::New),
            ReachError::Missing { path: sandbox.path("home/none") }
        );
    }

    #[test]
    fn a_marker_removed_since_opening_refuses_every_act() {
        let sandbox = test_sandbox();
        fs::rename(sandbox.path(SANDBOX_MARKER), sandbox.tree.root().join("moved-marker")).unwrap();

        assert_eq!(refusal(&sandbox, &sandbox.path("home/a.txt"), Role::Existing), ReachError::Marker);
        assert_eq!(refusal(&sandbox, &sandbox.path("home/docs/new.txt"), Role::New), ReachError::Marker);
    }

    #[test]
    fn a_marker_damaged_since_opening_refuses_every_act() {
        let sandbox = test_sandbox();
        fs::write(sandbox.path(SANDBOX_MARKER), "broken").unwrap();

        assert_eq!(refusal(&sandbox, &sandbox.path("home/a.txt"), Role::Existing), ReachError::Marker);
        assert_eq!(refusal(&sandbox, &sandbox.path("home/docs/new.txt"), Role::New), ReachError::Marker);
    }
}

mod positive {
    use commander_core::TextArg;

    use super::*;

    #[test]
    fn an_item_inside_is_admitted() {
        let sandbox = test_sandbox();
        let path = sandbox.path("home/a.txt");

        let admitted = reach_of(&sandbox).admit(&path, Role::Existing).unwrap();

        assert_eq!(admitted.path(), path);
    }

    #[test]
    fn a_link_itself_is_admitted_as_itself() {
        let sandbox = test_sandbox();
        let path = sandbox.path("home/out");
        symlink("/etc", &path).unwrap();

        let admitted = reach_of(&sandbox).admit(&path, Role::Existing).unwrap();

        assert_eq!(admitted.path(), path);
    }

    #[test]
    fn a_new_path_in_an_existing_folder_is_admitted() {
        let sandbox = test_sandbox();
        let path = sandbox.path("home/docs/new.txt");

        let admitted = reach_of(&sandbox).admit(&path, Role::New).unwrap();

        assert_eq!(admitted.path(), path);
    }

    #[test]
    fn an_item_in_the_trash_is_admitted() {
        let sandbox = test_sandbox();
        let path = sandbox.path("home/.Trash/old.txt");
        fs::write(&path, "old").unwrap();

        let admitted = reach_of(&sandbox).admit(&path, Role::Existing).unwrap();

        assert_eq!(admitted.path(), path);
    }

    #[test]
    fn each_error_has_its_code_and_text() {
        let path = PathBuf::from("/s/home/a");
        let cases = [
            (ReachError::NotPlain { path: path.clone() }, "not-plain"),
            (ReachError::OutsideSandbox { path: path.clone() }, "outside-sandbox"),
            (ReachError::SandboxOwn { path: path.clone() }, "sandbox-own"),
            (ReachError::ThroughLink { path: path.clone(), link: PathBuf::from("/s/home") }, "through-link"),
            (ReachError::Missing { path: path.clone() }, "missing"),
            (ReachError::Unreadable { path: path.clone(), kind: std::io::ErrorKind::PermissionDenied }, "unreadable"),
        ];
        for (error, code) in cases {
            assert_eq!(error.code(), code);
            let text = error.text();
            assert_eq!(text.key().as_str(), format!("core.operation.refused.{code}"));
            assert_eq!(text.args().get("path"), Some(&TextArg::Path("/s/home/a".to_owned())));
        }
        assert_eq!(ReachError::DryRun.code(), "dry-run");
        assert_eq!(ReachError::DryRun.text().key().as_str(), "core.operation.dry-run");
        assert_eq!(ReachError::Marker.code(), "sandbox-marker");
        assert_eq!(ReachError::Marker.text().key().as_str(), "core.operation.refused.sandbox-marker");
        assert!(ReachError::Marker.text().args().is_empty());
    }

    #[test]
    fn check_accepts_a_path_outside_that_admit_refuses() {
        let sandbox = test_sandbox();
        let outside = fs::canonicalize(sandbox.tree.root()).unwrap().join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("c.txt"), "c").unwrap();
        let path = outside.join("c.txt");

        assert_eq!(reach_of(&sandbox).check(&path, Role::Existing), Ok(()));
        assert_eq!(refusal(&sandbox, &path, Role::Existing), ReachError::OutsideSandbox { path });
    }

    #[test]
    fn check_walks_a_path_inside_from_the_root() {
        let sandbox = test_sandbox();

        assert_eq!(reach_of(&sandbox).check(&sandbox.path("home/docs/b.txt"), Role::Existing), Ok(()));
        assert_eq!(reach_of(&sandbox).check(&sandbox.path(SANDBOX_MARKER), Role::Existing), Ok(()));
    }
}

mod dry_run {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    use commander_testing::{FixtureTree, Node};

    use super::super::{Reach, ReachError, Role};
    use crate::DryRun;

    fn reach() -> Reach {
        Reach::DryRun(DryRun::new(None, |_| {}))
    }

    fn tree() -> (FixtureTree, PathBuf) {
        let tree = FixtureTree::build(&[Node::File("a.txt", 1), Node::Folder("real")]).unwrap();
        let root = fs::canonicalize(tree.root()).unwrap();
        (tree, root)
    }

    mod negative {
        use super::*;

        #[test]
        fn a_dry_run_admits_nothing() {
            let (_tree, root) = tree();

            assert_eq!(reach().admit(&root.join("a.txt"), Role::Existing).unwrap_err(), ReachError::DryRun);
        }

        #[test]
        fn a_dry_run_refuses_what_the_plain_check_refuses() {
            let (_tree, root) = tree();
            symlink(root.join("real"), root.join("link")).unwrap();
            fs::write(root.join("real").join("c.txt"), "c").unwrap();

            assert!(matches!(reach().check(&root.join("gone.txt"), Role::Existing), Err(ReachError::Missing { .. })));
            assert!(matches!(
                reach().check(&root.join("link").join("c.txt"), Role::Existing),
                Err(ReachError::ThroughLink { .. })
            ));
            assert!(matches!(reach().check(Path::new("a.txt"), Role::Existing), Err(ReachError::NotPlain { .. })));
            assert!(matches!(
                reach().check(&root.join("nofolder").join("new"), Role::New),
                Err(ReachError::Missing { .. })
            ));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_dry_run_checks_a_file_like_the_sandbox_without_a_root() {
            let (_tree, root) = tree();

            assert_eq!(reach().check(&root.join("a.txt"), Role::Existing), Ok(()));
        }
    }
}
