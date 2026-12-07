//! The binary's logic: which sandboxes to make, and what to say about them.

use std::fs;
use std::path::{Path, PathBuf};

use commander_core::Timestamp;

use crate::{CaseFile, checklist, generate};

const CASE_FILES: &str = "fixtures/sandboxes";
const SANDBOXES: &str = "sandbox";
const EXPECTED: &str = "EXPECTED.md";

/// One line the binary prints.
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    /// To the standard output.
    Out(String),
    /// To the standard error.
    Err(String),
}

/// What a run prints and its exit status.
#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    /// The lines, in order.
    pub lines: Vec<Line>,
    /// 0 when every sandbox was made, 1 otherwise.
    pub status: u8,
}

impl Run {
    fn refused(message: String) -> Run {
        Run { lines: vec![Line::Err(message)], status: 1 }
    }
}

/// `npm run sandbox -- <feature|all>` in the working folder `root`, at `now`.
pub fn run(args: &[String], root: &Path, now: Timestamp) -> Run {
    let [wanted] = args else {
        return Run::refused("usage: npm run sandbox -- <feature|all>".to_owned());
    };
    let case_files = root.join(CASE_FILES);
    if !case_files.is_dir() {
        return Run::refused(format!("run it at the repository's root: {} has no {CASE_FILES}/", root.display()));
    }
    let known = match CaseFile::features(&case_files) {
        Ok(known) => known,
        Err(error) => return Run::refused(error.to_string()),
    };
    let chosen: Vec<&String> = if wanted == "all" {
        known.iter().collect()
    } else if let Some(one) = known.iter().find(|name| *name == wanted) {
        vec![one]
    } else {
        return Run::refused(format!("unknown feature `{wanted}`; the known ones: {}", known.join(", ")));
    };

    let mut loaded = Vec::new();
    for feature in chosen {
        match CaseFile::read(&case_files, feature) {
            Ok(case_file) => loaded.push(case_file),
            Err(error) => return Run::refused(format!("{feature}: {error}")),
        }
    }

    let mut lines = Vec::new();
    for case_file in &loaded {
        if let Err(message) = make(case_file, root, now, &mut lines) {
            lines.push(Line::Err(message));
            return Run { lines, status: 1 };
        }
    }
    Run { lines, status: 0 }
}

/// Makes or tops up one sandbox, adding what it says to `lines`.
fn make(case_file: &CaseFile, root: &Path, now: Timestamp, lines: &mut Vec<Line>) -> Result<(), String> {
    let feature = &case_file.feature;
    let shown = format!("{SANDBOXES}/{feature}");
    let folder = root.join(SANDBOXES).join(feature);
    let generated = generate(case_file, &folder, now).map_err(|error| format!("{feature}: {error}"))?;

    let mut say = |verb: &str, path: &PathBuf| lines.push(Line::Out(format!("{verb} {shown}/{}", path.display())));
    generated.written.iter().for_each(|path| say("written", path));
    generated.kept.iter().for_each(|path| say("kept", path));

    let kept_expected = generated.kept.iter().any(|path| path == Path::new(EXPECTED));
    if kept_expected && fs::read_to_string(folder.join(EXPECTED)).ok().as_deref() != Some(&checklist(case_file)) {
        lines.push(Line::Out(format!(
            "{shown}/{EXPECTED} differs from the case file; it was kept (remove it and run again to rewrite it)"
        )));
    }
    let end = if generated.fresh { "made" } else { "topped up" };
    lines.push(Line::Out(format!("{shown}: {end}")));
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use commander_core::Timestamp;
    use commander_testing::FixtureTree;

    use super::{Line, Run, run};

    const NOW: u64 = 1_700_000_000;

    const DEMO: &str = r#"
feature = "demo"
[[case]]
name = "one"
kind = "positive"
[[case.file]]
path = "home/notes.txt"
text = "notes"
[case.expect]
"#;

    const PANELS: &str = r#"
feature = "panels"
[[case]]
name = "locked"
kind = "positive"
[[case.dir]]
path = "home/locked"
mode = 0o000
[case.expect]
"#;

    fn repository(files: &[(&str, &str)]) -> FixtureTree {
        let tree = FixtureTree::build(&[]).unwrap();
        let folder = tree.root().join("fixtures/sandboxes");
        fs::create_dir_all(&folder).unwrap();
        for (name, text) in files {
            fs::write(folder.join(format!("{name}.toml")), text).unwrap();
        }
        tree
    }

    fn go(root: &Path, args: &[&str]) -> Run {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        run(&args, root, Timestamp::from_secs(NOW))
    }

    fn out(text: &str) -> Line {
        Line::Out(text.to_owned())
    }

    fn unlock(root: &Path) {
        let locked = root.join("sandbox/panels/home/locked");
        if locked.exists() {
            fs::set_permissions(locked, fs::Permissions::from_mode(0o700)).unwrap();
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn refuses_no_argument_and_two_arguments() {
            let tree = repository(&[("demo", DEMO)]);
            for args in [&[][..], &["demo", "panels"][..]] {
                let made = go(tree.root(), args);
                assert_eq!(made.status, 1);
                assert_eq!(made.lines, vec![Line::Err("usage: npm run sandbox -- <feature|all>".to_owned())]);
            }
            assert!(!tree.root().join("sandbox").exists());
        }

        #[test]
        fn refuses_a_folder_that_is_not_the_repository_root() {
            let tree = FixtureTree::build(&[]).unwrap();
            let made = go(tree.root(), &["demo"]);
            assert_eq!(made.status, 1);
            let expected =
                format!("run it at the repository's root: {} has no fixtures/sandboxes/", tree.root().display());
            assert_eq!(made.lines, vec![Line::Err(expected)]);
            assert!(!tree.root().join("sandbox").exists());
        }

        #[test]
        fn refuses_an_unknown_feature_and_lists_the_known_ones() {
            let tree = repository(&[("demo", DEMO), ("panels", PANELS)]);
            let made = go(tree.root(), &["nope"]);
            assert_eq!(made.status, 1);
            assert_eq!(made.lines, vec![Line::Err("unknown feature `nope`; the known ones: demo, panels".to_owned())]);
            assert!(!tree.root().join("sandbox").exists());
        }

        #[test]
        fn all_with_one_broken_case_file_writes_nothing() {
            let broken = format!("{PANELS}\ncolour = \"red\"\n");
            let tree = repository(&[("demo", DEMO), ("panels", &broken)]);
            let made = go(tree.root(), &["all"]);
            assert_eq!(made.status, 1);
            assert!(matches!(made.lines.as_slice(), [Line::Err(text)] if text.starts_with("panels: ")), "{made:?}");
            assert!(!tree.root().join("sandbox").exists());
        }

        #[test]
        fn a_folder_of_another_feature_is_refused() {
            let tree = repository(&[("demo", DEMO), ("panels", PANELS)]);
            assert_eq!(go(tree.root(), &["panels"]).status, 0);
            fs::rename(tree.root().join("sandbox/panels"), tree.root().join("sandbox/demo")).unwrap();
            fs::set_permissions(tree.root().join("sandbox/demo/home/locked"), fs::Permissions::from_mode(0o700))
                .unwrap();
            let made = go(tree.root(), &["demo"]);
            assert_eq!(made.status, 1);
            assert!(
                matches!(made.lines.as_slice(), [Line::Err(text)] if text.starts_with("demo: ") && text.contains("not `demo`")),
                "{made:?}"
            );
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn makes_a_sandbox_and_says_made() {
            let tree = repository(&[("demo", DEMO)]);
            let made = go(tree.root(), &["demo"]);
            assert_eq!(made.status, 0);
            assert_eq!(made.lines.first(), Some(&out("written sandbox/demo/.commander-sandbox")));
            assert!(made.lines.contains(&out("written sandbox/demo/home/notes.txt")));
            assert_eq!(made.lines.last(), Some(&out("sandbox/demo: made")));
        }

        #[test]
        fn a_second_run_tops_up_and_says_what_was_kept() {
            let tree = repository(&[("demo", DEMO)]);
            go(tree.root(), &["demo"]);
            let again = go(tree.root(), &["demo"]);
            assert_eq!(again.status, 0);
            assert!(again.lines.contains(&out("kept sandbox/demo/home/notes.txt")));
            assert!(!again.lines.iter().any(|line| matches!(line, Line::Out(t) if t.starts_with("written"))));
            assert_eq!(again.lines.last(), Some(&out("sandbox/demo: topped up")));
        }

        #[test]
        fn says_when_the_checklist_differs() {
            let tree = repository(&[("demo", DEMO)]);
            go(tree.root(), &["demo"]);
            let expected = tree.root().join("sandbox/demo/EXPECTED.md");
            fs::write(&expected, "my notes").unwrap();
            let again = go(tree.root(), &["demo"]);
            assert!(again.lines.contains(&out(
                "sandbox/demo/EXPECTED.md differs from the case file; it was kept (remove it and run again to rewrite it)"
            )));
            assert_eq!(fs::read_to_string(&expected).unwrap(), "my notes");
        }

        #[test]
        fn all_makes_one_folder_per_case_file() {
            let tree = repository(&[("demo", DEMO), ("panels", PANELS)]);
            let made = go(tree.root(), &["all"]);
            unlock(tree.root());
            assert_eq!(made.status, 0);
            assert!(made.lines.contains(&out("sandbox/demo: made")));
            assert!(made.lines.contains(&out("sandbox/panels: made")));
            assert!(tree.root().join("sandbox/demo/home/notes.txt").is_file());
            assert!(tree.root().join("sandbox/panels/home/locked").is_dir());
        }
    }
}
