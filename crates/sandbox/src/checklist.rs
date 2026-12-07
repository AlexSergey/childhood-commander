//! `EXPECTED.md`: the checklist of a run by hand, written from the case file.

use std::collections::BTreeMap;

use crate::case_file::{Case, CaseFile, CaseKind, CaseValue, Expected, Side, Step};

/// The checklist of a run by hand: `EXPECTED.md`.
pub fn checklist(case_file: &CaseFile) -> String {
    let feature = &case_file.feature;
    let cases: Vec<String> =
        case_file.cases.iter().enumerate().map(|(index, case)| case_block(index + 1, case)).collect();
    format!(
        "# Sandbox: {feature}\n\nNegative cases first. Nothing outside this folder may change.\n\n{}\n\n{}\n",
        cases.join("\n"),
        restart(case_file)
    )
}

fn case_block(number: usize, case: &Case) -> String {
    let kind = match case.kind {
        CaseKind::Negative => "negative",
        CaseKind::Positive => "positive",
    };
    let mut lines = vec![format!("- [ ] **{number}. {}** ({kind})", case.name)];
    lines.extend(case.steps.iter().map(|step| format!("  - {}", step_line(step))));
    let negative = case.kind == CaseKind::Negative;
    lines.extend(
        case.expect
            .after
            .iter()
            .filter_map(|expected| expected_line(expected, negative))
            .map(|line| format!("  - {line}")),
    );
    if negative {
        lines.push("  - Nothing in the sandbox changed.".to_owned());
    }
    lines.join("\n")
}

fn side(side: Side) -> &'static str {
    match side {
        Side::Left => "left",
        Side::Right => "right",
    }
}

fn step_line(step: &Step) -> String {
    match step {
        Step::Open { panel, name } => format!("In the {} panel, open `{name}`.", side(*panel)),
        Step::Parent { panel } => format!("In the {} panel, go up.", side(*panel)),
        Step::Cursor { panel, name } => format!("In the {} panel, put the cursor on `{name}`.", side(*panel)),
        Step::Select { panel, names } => {
            let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            format!("In the {} panel, select {}.", side(*panel), names.join(", "))
        }
        Step::Activate { panel } => format!("Make the {} panel active.", side(*panel)),
        Step::Run { panel, action } => format!("In the {} panel, run `{action}`.", side(*panel)),
        Step::Answer { answer, for_all, values } => answer_line(answer, *for_all, values),
    }
}

fn answer_line(answer: &str, for_all: bool, values: &BTreeMap<String, CaseValue>) -> String {
    let all = if for_all { " for all" } else { "" };
    let values: Vec<String> = values
        .iter()
        .map(|(field, value)| match value {
            CaseValue::Text(text) if text.is_empty() => format!("{field} left empty"),
            CaseValue::Text(text) => format!("{field} `{text}`"),
            CaseValue::Check(on) => format!("{field} `{on}`"),
        })
        .collect();
    let with = if values.is_empty() { String::new() } else { format!(" with {}", values.join(", ")) };
    format!("Answer `{answer}`{all}{with}.")
}

fn expected_line(expected: &Expected, negative: bool) -> Option<String> {
    let path = &expected.path;
    if let Some(text) = &expected.text {
        let verb = if negative { "still holds" } else { "holds" };
        Some(format!("`{path}` {verb} “{text}”."))
    } else if let Some(size) = expected.size {
        Some(format!("`{path}` is {}.", bytes(size)))
    } else if let Some(target) = &expected.link {
        Some(format!("`{path}` is a link to `{target}`."))
    } else if expected.folder == Some(true) {
        Some(format!("`{path}` is a folder."))
    } else if expected.absent == Some(true) {
        Some(format!("`{path}` is gone."))
    } else {
        None
    }
}

/// A size with its digits grouped in threes by a space: `2 048 bytes`, `1 byte`.
fn bytes(size: u64) -> String {
    let digits = size.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(' ');
        }
        grouped.push(digit);
    }
    let unit = if size == 1 { "byte" } else { "bytes" };
    format!("{grouped} {unit}")
}

fn restart(case_file: &CaseFile) -> String {
    let feature = &case_file.feature;
    let closed = case_file
        .cases
        .iter()
        .flat_map(|case| &case.dirs)
        .any(|dir| dir.mode.is_some_and(|mode| mode & 0o700 != 0o700));
    if closed {
        format!(
            "To start again: `chmod -R u+rwx sandbox/{feature}`, then `rm -rf sandbox/{feature}`, then `npm run sandbox -- {feature}`."
        )
    } else {
        format!("To start again: `rm -rf sandbox/{feature}`, then `npm run sandbox -- {feature}`.")
    }
}

#[cfg(test)]
mod tests {
    const DEMO: &str = r#"
feature = "demo"

[[case]]
name = "a peek at a file shows that it is not a folder and changes nothing"
kind = "negative"
[[case.file]]
path = "home/notes.txt"
text = "notes"
[[case.step]]
do = "cursor"
panel = "left"
name = "notes.txt"
[[case.step]]
do = "run"
panel = "left"
action = "demo.peek"
[case.expect]
[[case.expect.after]]
path = "home/notes.txt"
text = "notes"

[[case]]
name = "a peek lists a folder's entries with their sizes"
kind = "positive"
[[case.file]]
path = "home/photos/a.jpg"
size = 2048
[[case.step]]
do = "cursor"
panel = "left"
name = "photos"
[[case.step]]
do = "run"
panel = "left"
action = "demo.peek"
[case.expect]
[[case.expect.after]]
path = "home/photos/a.jpg"
size = 2048
"#;

    mod positive {
        use super::super::*;
        use super::DEMO;

        fn parse(text: &str) -> CaseFile {
            CaseFile::parse("demo", text).unwrap()
        }

        fn one_case(kind: &str, body: &str) -> CaseFile {
            parse(&format!("feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"{kind}\"\n{body}\n[case.expect]\n"))
        }

        #[test]
        fn lists_negatives_first_with_steps_and_expectations() {
            let expected = "# Sandbox: demo

Negative cases first. Nothing outside this folder may change.

- [ ] **1. a peek at a file shows that it is not a folder and changes nothing** (negative)
  - In the left panel, put the cursor on `notes.txt`.
  - In the left panel, run `demo.peek`.
  - `home/notes.txt` still holds “notes”.
  - Nothing in the sandbox changed.
- [ ] **2. a peek lists a folder's entries with their sizes** (positive)
  - In the left panel, put the cursor on `photos`.
  - In the left panel, run `demo.peek`.
  - `home/photos/a.jpg` is 2 048 bytes.

To start again: `rm -rf sandbox/demo`, then `npm run sandbox -- demo`.
";
            assert_eq!(checklist(&parse(DEMO)), expected);
        }

        #[test]
        fn a_negative_case_ends_with_nothing_changed() {
            let text = checklist(&one_case("negative", ""));
            assert!(text.contains("(negative)\n  - Nothing in the sandbox changed.\n"), "{text}");
            assert!(!checklist(&one_case("positive", "")).contains("Nothing in the sandbox changed."));
        }

        #[test]
        fn every_step_and_expectation_has_its_sentence() {
            let steps = r#"
[[case.step]]
do = "open"
panel = "left"
name = "a"
[[case.step]]
do = "parent"
panel = "right"
[[case.step]]
do = "cursor"
panel = "left"
name = "b"
[[case.step]]
do = "select"
panel = "left"
names = ["a", "b"]
[[case.step]]
do = "activate"
panel = "right"
[[case.step]]
do = "run"
panel = "left"
action = "demo.peek"
[[case.step]]
do = "answer"
answer = "confirm"
for-all = true
values = { name = "albums", kind = "file", password = "canary-1f3e", open = true }
[[case.step]]
do = "answer"
answer = "confirm"
values = { name = "" }
[[case.step]]
do = "answer"
answer = "cancel"
[case.expect]
[[case.expect.after]]
path = "home/t"
text = "x"
[[case.expect.after]]
path = "home/one"
size = 1
[[case.expect.after]]
path = "home/big"
size = 2147483648
[[case.expect.after]]
path = "home/d"
folder = true
[[case.expect.after]]
path = "home/l"
link = "t"
[[case.expect.after]]
path = "home/g"
absent = true
"#;
            let text = checklist(&parse(&format!(
                "feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{steps}"
            )));
            for line in [
                "  - In the left panel, open `a`.",
                "  - In the right panel, go up.",
                "  - In the left panel, put the cursor on `b`.",
                "  - In the left panel, select `a`, `b`.",
                "  - Make the right panel active.",
                "  - In the left panel, run `demo.peek`.",
                "  - Answer `confirm` for all with kind `file`, name `albums`, open `true`, password `canary-1f3e`.",
                "  - Answer `confirm` with name left empty.",
                "  - Answer `cancel`.",
                "  - `home/t` holds “x”.",
                "  - `home/one` is 1 byte.",
                "  - `home/big` is 2 147 483 648 bytes.",
                "  - `home/d` is a folder.",
                "  - `home/l` is a link to `t`.",
                "  - `home/g` is gone.",
            ] {
                assert!(text.lines().any(|found| found == line), "{line}\n{text}");
            }
        }

        #[test]
        fn a_locked_folder_says_how_to_remove_it() {
            let text = checklist(&one_case("positive", "[[case.dir]]\npath = \"home/locked\"\nmode = 0o000\n"));
            assert!(text.ends_with(
                "To start again: `chmod -R u+rwx sandbox/demo`, then `rm -rf sandbox/demo`, then `npm run sandbox -- demo`.\n"
            ));
        }
    }
}
