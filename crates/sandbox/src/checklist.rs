//! `EXPECTED.md`: the checklist of a run by hand, written from the case file.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use commander_core::{KeyChord, Locale, core_dictionary};

use crate::case_file::{
    Case, CaseFile, CaseKind, CaseValue, Expected, Side, Step, ViewerExpected, VolumeSpec, setting_words,
};
use crate::disk_spec::DiskAct;
use crate::phone_spec::PhoneExpected;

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
    lines.extend(layout_lines(case).into_iter().map(|line| format!("  - {line}")));
    lines.extend(case.steps.iter().map(|step| format!("  - {}", step_line(step))));
    let negative = case.kind == CaseKind::Negative;
    lines.extend(
        case.expect
            .after
            .iter()
            .filter_map(|expected| expected_line(expected, negative))
            .map(|line| format!("  - {line}")),
    );
    lines.extend(case.expect.phone.iter().filter_map(phone_expected_line).map(|line| format!("  - {line}")));
    let viewers = [("The viewer", &case.expect.viewer), ("The quick view", &case.expect.quick_view)];
    for (who, expected) in viewers {
        lines.extend(expected.as_ref().map(|expected| format!("  - {}", viewer_line(who, expected))));
    }
    if negative {
        lines.push("  - Nothing in the sandbox changed.".to_owned());
    }
    lines.join("\n")
}

/// What a person must know about the case's phones, its volume and its locked files and FIFOs, before the steps.
fn layout_lines(case: &Case) -> Vec<String> {
    let mut lines = Vec::new();
    if !case.phones.is_empty() {
        lines.push(
            "Proved by the runner on a simulated phone. By hand it needs your own phone: a development build only reads it; changing it needs a release build."
                .to_owned(),
        );
    }
    if !case.disks.is_empty() {
        lines.push(
            "Proved by the runner on a simulated disk. By hand it needs a disk of your own; a development build ejects disk images only."
                .to_owned(),
        );
    }
    if let Some(volume) = &case.volume {
        lines.push(volume_line(volume));
        if volume.trash == Some(false) {
            lines.push(
                "On such a disk, check by hand that the system's Trash refuses the item and the no-Trash question is asked: no test reaches a real volume without a Trash."
                    .to_owned(),
            );
        }
    }
    for file in case.files.iter().filter(|file| file.locked == Some(true)) {
        let path = &file.path;
        lines.push(format!("`{path}` is locked: to remove it, run `chflags nouchg {path}` first."));
    }
    for link in &case.links {
        let path = &link.path;
        lines.push(format!(
            "`{path}` is a link: if an action sends it to the Trash, check by hand that the Trash takes the link itself and that its target stays where it was."
        ));
    }
    for fifo in &case.fifos {
        lines.push(format!("`{}` is a FIFO: never open it.", fifo.path));
    }
    lines
}

fn volume_line(volume: &VolumeSpec) -> String {
    let mut kind = Vec::new();
    if let Some(file_system) = &volume.file_system {
        kind.push(format!("`{file_system}`"));
    }
    if let Some(sensitive) = volume.case_sensitive {
        kind.push(format!("case {}", if sensitive { "sensitive" } else { "insensitive" }));
    }
    if let Some(max) = volume.name_max {
        kind.push(format!("names up to `{max}`"));
    }
    if let Some(bits) = volume.file_size_bits {
        kind.push(format!("files up to `{}`", size_of_bits(bits)));
    }
    if let Some(read_only) = volume.read_only {
        kind.push(if read_only { "read only" } else { "writable" }.to_owned());
    }
    if let Some(trash) = volume.trash {
        kind.push(if trash { "with a Trash" } else { "no Trash" }.to_owned());
    }
    let kind = if kind.is_empty() { "the sandbox's own".to_owned() } else { kind.join(", ") };
    format!("Proved by the runner; trying it by hand needs a disk of this kind: {kind}.")
}

/// `2^bits` bytes in binary units under their usual names: 32 is `4 GB`.
fn size_of_bits(bits: u32) -> String {
    const UNITS: [&str; 7] = ["bytes", "KB", "MB", "GB", "TB", "PB", "EB"];
    let unit = UNITS.get((bits / 10) as usize).copied().unwrap_or("EB");
    format!("{} {unit}", 1_u64 << (bits % 10))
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
        Step::View { panel, name } => format!("Put the cursor on `{name}` in the {} panel and press F3.", side(*panel)),
        Step::Cursor { panel, name } => format!("In the {} panel, put the cursor on `{name}`.", side(*panel)),
        Step::Select { panel, names } => {
            let names: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            format!("In the {} panel, select {}.", side(*panel), names.join(", "))
        }
        Step::Activate { panel } => format!("Make the {} panel active.", side(*panel)),
        Step::Run { panel, action } => format!("In the {} panel, run `{action}`.", side(*panel)),
        Step::Filter { panel, text } if text.is_empty() => {
            format!("In the {} panel, clear the quick filter.", side(*panel))
        }
        Step::Filter { panel, text } => format!("In the {} panel, type `{text}` in the quick filter.", side(*panel)),
        Step::QuickSearch { panel, text } => format!("In the {} panel, type `{text}` (quick search).", side(*panel)),
        Step::Pick { label, other: false } => format!("Pick “{label}”."),
        Step::Pick { label, other: true } => format!("Pick “{label}” (in the other panel)."),
        Step::SelectByMask { panel } => format!("In the {} panel, press `+` (select by mask).", side(*panel)),
        Step::UnselectByMask { panel } => format!("In the {} panel, press `-` (unselect by mask).", side(*panel)),
        Step::Key { panel, key, modifiers } => {
            let chord = KeyChord::new(key, modifiers).map_or_else(|_| key.clone(), |chord| chord.label());
            format!("In the {} panel, press `{chord}`.", side(*panel))
        }
        Step::Setting { key, value } => {
            format!("Open the settings (⌘,) and set `{key}` to `{}`.", setting_words(value))
        }
        Step::Bind { chord, command } => {
            format!("Open the settings (⌘,), choose “Keys” and add `{}` to `{command}`.", chord.label())
        }
        Step::Unbind { chord } => format!("Open the settings (⌘,), choose “Keys” and remove `{}`.", chord.label()),
        Step::ResetKeys {} => "Open the settings (⌘,), choose “Keys” and press “Reset to the layout”.".to_owned(),
        Step::SaveCommand { name, program, args, .. } => {
            let with = if args.is_empty() { String::new() } else { format!(" with `{}`", args.join(" ")) };
            format!("Open the settings (⌘,), choose “Commands” and add the command `{name}` running `{program}`{with}.")
        }
        Step::RunCommand { panel, name } => {
            format!("In the {} panel, run your command `{name}` (F2, then choose it).", side(*panel))
        }
        Step::Command { panel, command } => {
            format!("In the {} panel, choose “{}” from the menu.", side(*panel), command_name(command))
        }
        Step::Answer { answer, for_all, values } => answer_line(answer, *for_all, values),
        Step::OpenZone { panel, zone } => format!("In the {} panel, open the tab “{zone}”.", side(*panel)),
        Step::Unplug { phone } => format!("Pull out the cable of “{phone}”."),
        Step::Plug { phone } => format!("Plug “{phone}” in again."),
        Step::Unlock { phone } | Step::AllowAccess { phone } => {
            format!("On “{phone}”, unlock the screen and allow access to its files.")
        }
        Step::ZoneAct { panel, zone, act } => {
            let act = match act {
                DiskAct::Eject => "eject",
                DiskAct::Unmount => "unmount",
                DiskAct::Mount => "mount",
            };
            format!("In the {} panel, {act} “{zone}”.", side(*panel))
        }
        Step::UnplugDisk { disk } => format!("Pull out “{disk}”."),
        Step::PlugDisk { disk } => format!("Plug “{disk}” in again."),
    }
}

/// The English name of a core command, as the menu shows it; the id itself when the dictionary has none.
fn command_name(command: &str) -> String {
    english(&format!("core.command.{command}.name")).unwrap_or_else(|| command.to_owned())
}

/// The core's English of `key`, when it has one.
fn english(key: &str) -> Option<String> {
    let words = core_dictionary(&Locale::english()).ok().flatten()?;
    words.get(key).map(str::to_owned)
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
    } else if let Some(mode) = expected.mode {
        Some(format!("`{path}` has the permissions `{}`.", permissions(mode)))
    } else if let Some(locked) = expected.locked {
        let state = if locked { "still locked" } else { "not locked" };
        Some(format!("`{path}` is {state}."))
    } else if expected.folder == Some(true) {
        Some(format!("`{path}` is a folder."))
    } else if expected.absent == Some(true) {
        Some(format!("`{path}` is gone."))
    } else {
        None
    }
}

fn phone_expected_line(expected: &PhoneExpected) -> Option<String> {
    let (zone, path) = (&expected.zone, &expected.path);
    let said = if let Some(text) = &expected.text {
        format!("holds “{text}”")
    } else if let Some(size) = expected.size {
        format!("is {}", bytes(size))
    } else if expected.folder == Some(true) {
        "is a folder".to_owned()
    } else if expected.absent == Some(true) {
        "is not there".to_owned()
    } else {
        return None;
    };
    Some(format!("On “{zone}”, `{path}` {said}."))
}

/// What a person must see of `who`, a viewer.
fn viewer_line(who: &str, expected: &ViewerExpected) -> String {
    if expected.closed == Some(true) {
        let gone = if who == "The viewer" { "is closed" } else { "is off" };
        return format!("{who} {gone}.");
    }
    if let Some(failed) = &expected.failed {
        return format!("{who} says: “{}”", english(failed).unwrap_or_else(|| failed.clone()));
    }
    let name = expected.name.as_ref().map_or_else(|| "the file".to_owned(), |name| format!("`{name}`"));
    let mut said = format!("{who} shows {name}");
    if let Some(mode) = &expected.mode {
        let _ = write!(said, " as {}", mode_word(mode));
    }
    if let (Some(at), Some(of)) = (expected.at, expected.of) {
        let _ = write!(said, ", picture {at} of {of}");
    }
    if let Some(modes) = &expected.modes {
        let modes: Vec<&str> = modes.iter().map(|mode| mode_word(mode)).collect();
        let _ = write!(said, ", offering {}", modes.join(", "));
    }
    match expected.notes.as_deref() {
        Some([]) => said.push_str(", with no note"),
        Some(notes) => {
            let notes: Vec<String> = notes.iter().map(|note| format!("`{note}`")).collect();
            let _ = write!(said, ", with the notes {}", notes.join(", "));
        }
        None => {}
    }
    said.push('.');
    said
}

/// A mode as the window names it.
fn mode_word(mode: &str) -> &str {
    match mode {
        "image" => "Image",
        "markdown" => "Markdown",
        "html" => "HTML",
        "table" => "Table",
        "tree" => "Tree",
        "text" => "Text",
        "hex" => "Hex",
        "info" => "Info",
        other => other,
    }
}

/// The permission bits as `rwxr-xr-x`.
fn permissions(mode: u32) -> String {
    "rwxrwxrwx"
        .chars()
        .enumerate()
        .map(|(index, letter)| if mode & (0o400 >> index) != 0 { letter } else { '-' })
        .collect()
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

/// How to start again: the folder modes opened and the locked flags cleared first when the case file makes them, since
/// `rm -rf` stops at either.
fn restart(case_file: &CaseFile) -> String {
    let feature = &case_file.feature;
    let cases = || case_file.cases.iter();
    let closed = cases().flat_map(|case| &case.dirs).any(|dir| dir.mode.is_some_and(|mode| mode & 0o700 != 0o700));
    let locked = cases().flat_map(|case| &case.files).any(|file| file.locked == Some(true));
    let mut commands = Vec::new();
    if closed {
        commands.push(format!("`chmod -R u+rwx sandbox/{feature}`"));
    }
    if locked {
        commands.push(format!("`chflags -R nouchg sandbox/{feature}`"));
    }
    commands.push(format!("`rm -rf sandbox/{feature}`"));
    commands.push(format!("`npm run sandbox -- {feature}`"));
    format!("To start again: {}.", commands.join(", then "))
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

    mod negative {
        use super::super::*;

        #[test]
        fn a_case_without_a_volume_has_no_runner_mark() {
            let text = checklist(
                &CaseFile::parse(
                    "demo",
                    "feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n[case.expect]\n",
                )
                .unwrap(),
            );
            assert!(!text.contains("Proved by the runner"), "{text}");
            assert!(!text.contains("Trash refuses"), "{text}");
        }
    }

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
        fn a_key_step_names_its_chord() {
            let text = checklist(&one_case(
                "positive",
                "[[case.step]]\ndo = \"key\"\npanel = \"left\"\nkey = \"F6\"\nmodifiers = [\"shift\"]\n",
            ));
            assert!(text.contains("  - In the left panel, press `⇧F6`.\n"), "{text}");
        }

        #[test]
        fn a_setting_step_names_its_key_and_value() {
            let text = checklist(&one_case(
                "positive",
                "[[case.step]]\ndo = \"setting\"\nkey = \"hotkeys.preset\"\nvalue = \"mac\"\n",
            ));
            assert!(text.contains("  - Open the settings (⌘,) and set `hotkeys.preset` to `mac`.\n"), "{text}");
        }

        #[test]
        fn bind_unbind_and_reset_keys_say_where_to_press() {
            let body = "[[case.step]]\ndo = \"bind\"\nchord = { key = \"F5\", modifiers = [] }\n\
                        command = \"file-operations.make-folder\"\n\
                        [[case.step]]\ndo = \"unbind\"\nchord = { key = \"F8\", modifiers = [] }\n\
                        [[case.step]]\ndo = \"reset-keys\"\n";
            let text = checklist(&one_case("positive", body));
            let keys = "Open the settings (⌘,), choose “Keys” and";
            assert!(text.contains(&format!("  - {keys} add `F5` to `file-operations.make-folder`.\n")), "{text}");
            assert!(text.contains(&format!("  - {keys} remove `F8`.\n")), "{text}");
            assert!(text.contains(&format!("  - {keys} press “Reset to the layout”.\n")), "{text}");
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
        fn a_view_step_says_to_press_f3() {
            let body = "[[case.step]]\ndo = \"view\"\npanel = \"left\"\nname = \"a.txt\"\n";

            let text = checklist(&one_case("positive", body));

            let line = "  - Put the cursor on `a.txt` in the left panel and press F3.";
            assert!(text.lines().any(|found| found == line), "{text}");
        }

        #[test]
        fn what_a_viewer_is_expected_to_show_has_its_sentence() {
            let shown = |expect: &str| {
                checklist(&parse(&format!(
                    "feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n[case.expect]\n{expect}\n"
                )))
            };
            for (expect, line) in [
                ("viewer = { name = \"a.md\", mode = \"text\" }", "The viewer shows `a.md` as Text."),
                ("quick-view = { mode = \"html\" }", "The quick view shows the file as HTML."),
                (
                    "viewer = { name = \"a.md\", notes = [\"scripts\", \"link\"], at = 2, of = 3 }",
                    "The viewer shows `a.md`, picture 2 of 3, with the notes `scripts`, `link`.",
                ),
                (
                    "viewer = { failed = \"core.viewer.failed.permission\" }",
                    "The viewer says: “You have no permission to read this file.”",
                ),
                ("viewer = { closed = true }", "The viewer is closed."),
                ("quick-view = { closed = true }", "The quick view is off."),
            ] {
                let text = shown(expect);
                assert!(text.lines().any(|found| found == format!("  - {line}")), "{line}\n{text}");
            }
        }

        #[test]
        fn a_command_step_names_the_command_in_english() {
            let steps = "[[case.step]]\ndo = \"command\"\npanel = \"left\"\ncommand = \"compare-panels\"\n";
            let text = checklist(&parse(&format!(
                "feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{steps}[case.expect]\n"
            )));
            assert!(
                text.lines().any(|line| line == "  - In the left panel, choose “Compare the panels…” from the menu."),
                "{text}"
            );
        }

        #[test]
        fn save_command_and_run_command_say_where_to_go() {
            let steps = "[[case.step]]\ndo = \"save-command\"\nname = \"Write\"\nprogram = \"/x/w.sh\"\nargs = [\"{cursor-name}\", \"-n\"]\n\
                         [[case.step]]\ndo = \"run-command\"\npanel = \"left\"\nname = \"Write\"\n";
            let text = checklist(&one_case("positive", steps));
            for line in [
                "  - Open the settings (⌘,), choose “Commands” and add the command `Write` running `/x/w.sh` with `{cursor-name} -n`.",
                "  - In the left panel, run your command `Write` (F2, then choose it).",
            ] {
                assert!(text.lines().any(|found| found == line), "{line}\n{text}");
            }
        }

        #[test]
        fn the_mask_steps_say_which_key() {
            let steps = "[[case.step]]\ndo = \"select-by-mask\"\npanel = \"left\"\n\
                         [[case.step]]\ndo = \"unselect-by-mask\"\npanel = \"right\"\n";
            let text = checklist(&one_case("positive", steps));
            for line in [
                "  - In the left panel, press `+` (select by mask).",
                "  - In the right panel, press `-` (unselect by mask).",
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

        const VOLUME: &str = r#"[case.volume]
file-system = "msdos"
case-sensitive = false
name-max = 255
file-size-bits = 32
read-only = false
trash = false
"#;

        #[test]
        fn a_case_with_a_volume_is_marked_runner_only() {
            let text = checklist(&one_case("positive", VOLUME));
            let mark = "  - Proved by the runner; trying it by hand needs a disk of this kind: `msdos`, case insensitive, names up to `255`, files up to `4 GB`, writable, no Trash.";
            let trash = "  - On such a disk, check by hand that the system's Trash refuses the item and the no-Trash question is asked: no test reaches a real volume without a Trash.";
            let lines: Vec<&str> = text.lines().collect();
            let at = lines.iter().position(|line| *line == mark).expect(&text);
            assert_eq!(lines[at + 1], trash, "{text}");
        }

        #[test]
        fn a_volume_with_a_trash_has_no_by_hand_check_of_it() {
            let text = checklist(&one_case("positive", "[case.volume]\nfile-system = \"exfat\"\n"));
            assert!(text.contains("a disk of this kind: `exfat`."), "{text}");
            assert!(!text.contains("Trash refuses"), "{text}");
        }

        #[test]
        fn a_locked_file_clears_its_flag_before_starting_again() {
            let locked = "[[case.file]]\npath = \"home/a.txt\"\nlocked = true\n";
            let text = checklist(&one_case("positive", locked));
            let both =
                checklist(&one_case("positive", &format!("{locked}[[case.dir]]\npath = \"home/c\"\nmode = 0o000\n")));
            assert!(text.ends_with(
                "To start again: `chflags -R nouchg sandbox/demo`, then `rm -rf sandbox/demo`, then `npm run sandbox -- demo`.\n"
            ), "{text}");
            assert!(both.ends_with(
                "To start again: `chmod -R u+rwx sandbox/demo`, then `chflags -R nouchg sandbox/demo`, then `rm -rf sandbox/demo`, then `npm run sandbox -- demo`.\n"
            ), "{both}");
        }

        #[test]
        fn a_locked_file_says_how_to_remove_it() {
            let text = checklist(&one_case(
                "positive",
                "[[case.file]]\npath = \"home/a.txt\"\nlocked = true\n[[case.fifo]]\npath = \"home/pipe\"\n",
            ));
            assert!(
                text.contains("  - `home/a.txt` is locked: to remove it, run `chflags nouchg home/a.txt` first.\n"),
                "{text}"
            );
            assert!(text.contains("  - `home/pipe` is a FIFO: never open it.\n"), "{text}");
        }

        #[test]
        fn a_link_says_it_goes_to_the_trash_as_itself() {
            let text = checklist(&one_case("positive", "[[case.link]]\npath = \"home/l\"\ntarget = \"t\"\n"));
            assert!(
                text.contains("  - `home/l` is a link: if an action sends it to the Trash, check by hand that the Trash takes the link itself and that its target stays where it was.\n"),
                "{text}"
            );
        }

        #[test]
        fn mode_and_locked_have_their_sentences() {
            let text = checklist(&parse(
                "feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n[case.expect]\n\
                 [[case.expect.after]]\npath = \"home/a\"\nmode = 0o640\n\
                 [[case.expect.after]]\npath = \"home/b\"\nlocked = true\n",
            ));
            assert!(text.contains("  - `home/a` has the permissions `rw-r-----`.\n"), "{text}");
            assert!(text.contains("  - `home/b` is still locked.\n"), "{text}");
        }

        #[test]
        fn a_phones_case_says_what_it_needs_by_hand() {
            let body = r#"
[[case.phone]]
name = "My phone"
state = "locked"
[[case.phone.storage]]
name = "Internal"
[[case.step]]
do = "unlock"
phone = "My phone"
[[case.step]]
do = "open-zone"
panel = "left"
zone = "My phone — Internal"
[[case.step]]
do = "unplug"
phone = "My phone"
[[case.step]]
do = "plug"
phone = "My phone"
[[case.step]]
do = "allow-access"
phone = "My phone"
[case.expect]
phone = [
  { zone = "My phone — Internal", path = "DCIM/a.jpg", size = 3 },
  { zone = "My phone — Internal", path = "DCIM/l.txt", text = "x" },
  { zone = "My phone — Internal", path = "DCIM", folder = true },
  { zone = "My phone — Internal", path = "DCIM/b.jpg", absent = true },
]
"#;
            let text = checklist(&parse(&format!(
                "feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{body}"
            )));
            let lines = "  - Proved by the runner on a simulated phone. By hand it needs your own phone: a development build only reads it; changing it needs a release build.
  - On “My phone”, unlock the screen and allow access to its files.
  - In the left panel, open the tab “My phone — Internal”.
  - Pull out the cable of “My phone”.
  - Plug “My phone” in again.
  - On “My phone”, unlock the screen and allow access to its files.
  - On “My phone — Internal”, `DCIM/a.jpg` is 3 bytes.
  - On “My phone — Internal”, `DCIM/l.txt` holds “x”.
  - On “My phone — Internal”, `DCIM` is a folder.
  - On “My phone — Internal”, `DCIM/b.jpg` is not there.
";
            assert!(text.contains(lines), "{text}");
        }

        #[test]
        fn a_disks_case_says_what_it_needs_by_hand() {
            let body = r#"
[[case.dir]]
path = "home/c/CARD"
[[case.disk]]
name = "CARD"
kind = "removable"
root = "c/CARD"
[[case.step]]
do = "zone-act"
panel = "left"
zone = "CARD"
act = "eject"
[[case.step]]
do = "zone-act"
panel = "right"
zone = "CARD"
act = "unmount"
[[case.step]]
do = "zone-act"
panel = "left"
zone = "CARD"
act = "mount"
[[case.step]]
do = "unplug-disk"
disk = "CARD"
[[case.step]]
do = "plug-disk"
disk = "CARD"
[case.expect]
"#;
            let text = checklist(&parse(&format!(
                "feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{body}"
            )));
            let lines = "  - Proved by the runner on a simulated disk. By hand it needs a disk of your own; a development build ejects disk images only.
  - In the left panel, eject “CARD”.
  - In the right panel, unmount “CARD”.
  - In the left panel, mount “CARD”.
  - Pull out “CARD”.
  - Plug “CARD” in again.
";
            assert!(text.contains(lines), "{text}");
        }
    }
}
