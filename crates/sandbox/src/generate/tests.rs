use std::fs;
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use commander_core::{MarkerError, SANDBOX_MARKER, SandboxMarker, Timestamp};
use commander_testing::{FixtureTree, Node, tree_report};

use super::*;

fn now() -> Timestamp {
    Timestamp::from_secs(1_700_000_000)
}

fn case_file(feature: &str, body: &str) -> CaseFile {
    let text =
        format!("feature = \"{feature}\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{body}\n[case.expect]\n");
    CaseFile::parse(feature, &text).unwrap()
}

fn notes(feature: &str) -> CaseFile {
    case_file(feature, "[[case.file]]\npath = \"home/notes.txt\"\ntext = \"notes\"\n")
}

fn tree() -> FixtureTree {
    FixtureTree::build(&[]).unwrap()
}

fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap()
}

fn paths(items: &[&str]) -> Vec<PathBuf> {
    items.iter().map(PathBuf::from).collect()
}

/// Gives a folder its owner's access back when dropped, so a failed assertion cannot leave a closed folder.
struct GiveBack(PathBuf);

impl Drop for GiveBack {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o700));
    }
}

/// Clears the `uchg` flag of a file when dropped, so the temporary folder can be removed.
struct Unlock(PathBuf);

impl Drop for Unlock {
    fn drop(&mut self) {
        if let Ok(file) = fs::File::open(&self.0) {
            let _ = commander_macos::set_flags(std::os::fd::AsFd::as_fd(&file), 0);
        }
    }
}

mod negative {
    use super::*;

    #[test]
    fn refuses_a_folder_that_is_not_empty_and_has_no_marker() {
        let tree = FixtureTree::build(&[Node::File("sb/notes.txt", 3)]).unwrap();
        let folder = tree.root().join("sb");
        let before = tree_report(&folder).unwrap();
        let error = generate(&notes("demo"), &folder, now()).unwrap_err();
        assert!(matches!(error, GenerateError::NotASandbox { .. }), "{error}");
        assert_eq!(tree_report(&folder).unwrap(), before);
    }

    #[test]
    fn refuses_a_damaged_marker() {
        let tree = tree();
        fs::write(tree.root().join(SANDBOX_MARKER), "hello\n").unwrap();
        let error = generate(&notes("demo"), tree.root(), now()).unwrap_err();
        assert!(matches!(error, GenerateError::Marker { error: MarkerError::Signature, .. }), "{error}");
        assert_eq!(tree_report(tree.root()).unwrap(), "file .commander-sandbox 6\n");
    }

    #[test]
    fn refuses_a_sandbox_of_another_feature() {
        let tree = tree();
        generate(&notes("demo"), tree.root(), now()).unwrap();
        let error = generate(&notes("panels"), tree.root(), now()).unwrap_err();
        assert!(
            matches!(&error, GenerateError::OtherFeature { feature, features, .. }
                if feature == "panels" && features == &["demo".to_owned()]),
            "{error}"
        );
    }

    #[test]
    fn refuses_a_folder_that_is_a_link() {
        let tree = FixtureTree::build(&[Node::Folder("target")]).unwrap();
        let link = tree.root().join("link");
        symlink(tree.root().join("target"), &link).unwrap();
        let error = generate(&notes("demo"), &link, now()).unwrap_err();
        assert!(matches!(&error, GenerateError::ThroughLink { path } if path == &link), "{error}");
        assert_eq!(tree_report(&tree.root().join("target")).unwrap(), "");
    }

    #[test]
    fn refuses_a_marker_that_is_a_link() {
        let tree = FixtureTree::build(&[Node::File("elsewhere", 3)]).unwrap();
        let folder = tree.root().join("sb");
        fs::create_dir(&folder).unwrap();
        symlink(tree.root().join("elsewhere"), folder.join(SANDBOX_MARKER)).unwrap();
        let error = generate(&notes("demo"), &folder, now()).unwrap_err();
        assert!(matches!(error, GenerateError::NotASandbox { .. }), "{error}");
    }

    #[test]
    fn refuses_a_link_inside_on_a_written_path() {
        let tree = FixtureTree::build(&[Node::Folder("outside")]).unwrap();
        let folder = tree.root().join("sb");
        generate(&notes("demo"), &folder, now()).unwrap();
        symlink(tree.root().join("outside"), folder.join("home/photos")).unwrap();
        let grown = case_file(
            "demo",
            "[[case.file]]\npath = \"home/notes.txt\"\ntext = \"notes\"\n[[case.file]]\npath = \"home/photos/a.jpg\"\n",
        );
        let error = generate(&grown, &folder, now()).unwrap_err();
        let expected = canonical(&folder).join("home/photos");
        assert!(matches!(&error, GenerateError::ThroughLink { path } if path == &expected), "{error}");
        assert_eq!(tree_report(&tree.root().join("outside")).unwrap(), "");
    }

    #[test]
    fn refuses_a_file_where_a_folder_goes() {
        let tree = tree();
        generate(&notes("demo"), tree.root(), now()).unwrap();
        fs::write(tree.root().join("home/photos"), "x").unwrap();
        let grown = case_file("demo", "[[case.file]]\npath = \"home/photos/a.jpg\"\n");
        let error = generate(&grown, tree.root(), now()).unwrap_err();
        assert!(matches!(error, GenerateError::NotAFolder { .. }), "{error}");
        assert_eq!(fs::read_to_string(tree.root().join("home/photos")).unwrap(), "x");
    }

    #[test]
    fn never_overwrites_a_changed_file_when_topping_up() {
        let tree = tree();
        generate(&notes("demo"), tree.root(), now()).unwrap();
        fs::write(tree.root().join("home/notes.txt"), "mine").unwrap();
        fs::write(tree.root().join("EXPECTED.md"), "by hand").unwrap();
        let again = generate(&notes("demo"), tree.root(), now()).unwrap();
        assert_eq!(fs::read_to_string(tree.root().join("home/notes.txt")).unwrap(), "mine");
        assert_eq!(fs::read_to_string(tree.root().join("EXPECTED.md")).unwrap(), "by hand");
        assert_eq!(again.written, Vec::<PathBuf>::new());
        assert!(again.kept.contains(&PathBuf::from("home/notes.txt")));
        assert!(again.kept.contains(&PathBuf::from("EXPECTED.md")));
    }

    #[test]
    fn never_removes_an_entry_it_did_not_make() {
        let tree = tree();
        generate(&notes("demo"), tree.root(), now()).unwrap();
        fs::write(tree.root().join("home/extra.txt"), "extra").unwrap();
        generate(&notes("demo"), tree.root(), now()).unwrap();
        assert_eq!(fs::read_to_string(tree.root().join("home/extra.txt")).unwrap(), "extra");
    }

    #[test]
    fn a_name_that_differs_only_by_case_never_replaces_the_other() {
        let tree = tree();
        let lower = case_file("demo", "[[case.file]]\npath = \"home/a\"\ntext = \"lower\"\n");
        generate(&lower, tree.root(), now()).unwrap();
        let both = case_file(
            "demo",
            "[[case.file]]\npath = \"home/a\"\ntext = \"lower\"\n[[case.file]]\npath = \"home/A\"\ntext = \"upper\"\n",
        );
        let result = generate(&both, tree.root(), now());
        assert_eq!(fs::read_to_string(tree.root().join("home/a")).unwrap(), "lower");
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn a_locked_file_is_locked_after_its_content() {
        let tree = tree();
        let folder = tree.root().join("sb");
        let sandbox = case_file("demo", "[[case.file]]\npath = \"home/a.txt\"\ntext = \"notes\"\nlocked = true\n");
        generate(&sandbox, &folder, now()).unwrap();
        let path = folder.join("home/a.txt");
        let _unlock = Unlock(path.clone());
        assert_eq!(fs::read_to_string(&path).unwrap(), "notes");
        assert!(commander_macos::is_locked(fs::symlink_metadata(&path).unwrap().st_flags()));
    }
}

mod positive {
    use super::*;

    fn mtime(path: &Path) -> i64 {
        fs::symlink_metadata(path).unwrap().mtime()
    }

    #[test]
    fn makes_the_layout_with_marker_home_and_trash() {
        let tree = tree();
        let case_file = notes("demo");
        let made = generate(&case_file, tree.root(), now()).unwrap();
        assert!(made.fresh);
        assert_eq!(
            made.written,
            paths(&[".commander-sandbox", "home", "home/.Trash", "EXPECTED.md", "home/notes.txt"])
        );
        assert_eq!(made.kept, Vec::<PathBuf>::new());
        let marker = fs::read_to_string(tree.root().join(SANDBOX_MARKER)).unwrap();
        assert_eq!(marker, SandboxMarker::new(now(), ["demo".to_owned()]).unwrap().render());
        assert_eq!(fs::read_to_string(tree.root().join("EXPECTED.md")).unwrap(), checklist(&case_file));
        assert!(!tree.root().join(".commander-data").exists());
        assert!(tree.root().join("home/.Trash").is_dir());
    }

    #[test]
    fn writes_texts_sizes_as_sparse_files_and_links() {
        let tree = tree();
        let body = "[[case.file]]\npath = \"home/t.txt\"\ntext = \"hello\"\n\
                    [[case.file]]\npath = \"home/big.bin\"\nsize = 2147483648\n\
                    [[case.file]]\npath = \"home/empty\"\n\
                    [[case.link]]\npath = \"home/l\"\ntarget = \"../x\"\n";
        generate(&case_file("demo", body), tree.root(), now()).unwrap();
        let home = tree.root().join("home");
        assert_eq!(fs::read_to_string(home.join("t.txt")).unwrap(), "hello");
        let big = fs::metadata(home.join("big.bin")).unwrap();
        assert_eq!(big.len(), 2_147_483_648);
        assert!(big.blocks() * 512 < 1024 * 1024);
        assert_eq!(fs::metadata(home.join("empty")).unwrap().len(), 0);
        assert_eq!(fs::read_link(home.join("l")).unwrap(), PathBuf::from("../x"));
        assert!(fs::symlink_metadata(home.join("l")).unwrap().is_symlink());
    }

    #[test]
    fn a_hex_file_is_written_byte_for_byte() {
        let tree = tree();
        let body = "[[case.file]]\npath = \"home/list.txt\"\nhex = \"ff fe 61 0a\"\n";
        generate(&case_file("demo", body), tree.root(), now()).unwrap();
        assert_eq!(fs::read(tree.root().join("home/list.txt")).unwrap(), [0xff, 0xfe, 0x61, 0x0a]);
    }

    #[test]
    fn sets_ages_from_now_and_modes_last() {
        let tree = tree();
        let body = "[[case.file]]\npath = \"home/docs/old.txt\"\ntext = \"x\"\nage = \"3d\"\n\
                    [[case.dir]]\npath = \"home/locked\"\nmode = 0o000\n\
                    [[case.dir]]\npath = \"home/ro\"\nmode = 0o555\n\
                    [[case.file]]\npath = \"home/ro/a.txt\"\ntext = \"a\"\n";
        generate(&case_file("demo", body), tree.root(), now()).unwrap();
        let home = tree.root().join("home");
        let _locked = GiveBack(home.join("locked"));
        let _read_only = GiveBack(home.join("ro"));
        assert_eq!(mtime(&home.join("docs/old.txt")), 1_699_740_800);
        assert_eq!(mtime(&home.join("docs")), 1_700_000_000);
        assert_eq!(mtime(&home), 1_700_000_000);
        assert_eq!(fs::metadata(home.join("locked")).unwrap().permissions().mode() & 0o777, 0);
        assert_eq!(fs::metadata(home.join("ro")).unwrap().permissions().mode() & 0o777, 0o555);
        assert_eq!(fs::read_to_string(home.join("ro/a.txt")).unwrap(), "a");
    }

    #[test]
    fn tops_up_what_is_missing() {
        let tree = FixtureTree::build(&[Node::Folder("aside")]).unwrap();
        let folder = tree.root().join("sb");
        generate(&notes("demo"), &folder, now()).unwrap();
        tree.rename("sb/home/notes.txt", "aside/notes.txt").unwrap();
        let grown = case_file(
            "demo",
            "[[case.file]]\npath = \"home/notes.txt\"\ntext = \"notes\"\n[[case.file]]\npath = \"home/new.txt\"\n",
        );
        let again = generate(&grown, &folder, now()).unwrap();
        assert!(!again.fresh);
        assert_eq!(again.written, paths(&["home/notes.txt", "home/new.txt"]));
        assert_eq!(again.kept, paths(&["home", "home/.Trash", "EXPECTED.md"]));
    }

    #[test]
    fn keeps_the_markers_now_when_topping_up() {
        let tree = tree();
        generate(&notes("demo"), tree.root(), now()).unwrap();
        let marker = fs::read(tree.root().join(SANDBOX_MARKER)).unwrap();
        let grown = case_file(
            "demo",
            "[[case.file]]\npath = \"home/notes.txt\"\ntext = \"notes\"\n[[case.file]]\npath = \"home/new.txt\"\n",
        );
        generate(&grown, tree.root(), Timestamp::from_secs(1_800_000_000)).unwrap();
        assert_eq!(mtime(&tree.root().join("home/new.txt")), 1_700_000_000);
        assert_eq!(fs::read(tree.root().join(SANDBOX_MARKER)).unwrap(), marker);
    }

    #[test]
    fn a_top_up_keeps_an_existing_link_at_a_links_path() {
        let tree = tree();
        let body = "[[case.link]]\npath = \"home/l\"\ntarget = \"../x\"\n";
        generate(&case_file("demo", body), tree.root(), now()).unwrap();
        let again = generate(&case_file("demo", body), tree.root(), now()).unwrap();
        assert_eq!(fs::read_link(tree.root().join("home/l")).unwrap(), PathBuf::from("../x"));
        assert!(again.kept.contains(&PathBuf::from("home/l")));
        assert_eq!(again.written, Vec::<PathBuf>::new());
    }

    #[test]
    fn makes_a_missing_folder_and_its_parent() {
        let tree = tree();
        let folder = tree.root().join("sandbox/demo");
        let made = generate(&notes("demo"), &folder, now()).unwrap();
        assert!(made.fresh);
        assert!(folder.join(SANDBOX_MARKER).is_file());
    }

    #[test]
    fn a_link_above_the_folder_is_resolved() {
        let tree = FixtureTree::build(&[Node::Folder("real")]).unwrap();
        symlink(tree.root().join("real"), tree.root().join("via")).unwrap();
        generate(&notes("demo"), &tree.root().join("via/demo"), now()).unwrap();
        assert!(tree.root().join("real/demo").join(SANDBOX_MARKER).is_file());
    }

    #[test]
    fn makes_a_fifo_never_opening_it() {
        let tree = tree();
        let folder = tree.root().join("sb");
        let sandbox = case_file("demo", "[[case.fifo]]\npath = \"home/pipe\"\n");
        let report = generate(&sandbox, &folder, now()).unwrap();
        assert!(report.written.contains(&PathBuf::from("home/pipe")));
        let meta = fs::symlink_metadata(folder.join("home/pipe")).unwrap();
        assert!(meta.file_type().is_fifo());
        assert_eq!(meta.mode() & 0o777, 0o644);
    }
}
