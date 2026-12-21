//! Go to folder: the path typed or pasted, expanded without the disk, and its dialog.

use std::path::{Component, Path, PathBuf};

use crate::answer::{Answer, AnswerKey, cancel_answer};
use crate::form::{Field, FieldId, FieldKind, Selection, TextRule};
use crate::names::{composed, search_key};
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::text::Text;
use crate::texts::{
    ANSWER_GO_LABEL, FIELD_GO_TO_LABEL, FIELD_GO_TO_PLACEHOLDER, FIELD_PROBLEM_GO_TO_EMPTY,
    FIELD_PROBLEM_GO_TO_OTHER_USER, FIELD_PROBLEM_GO_TO_OUTSIDE_ZONES, FIELD_PROBLEM_GO_TO_URL, QUESTION_GO_TO_TITLE,
    core_text,
};
use crate::view::Tone;

/// The id of the Go to folder question's text field.
pub const GO_TO_FIELD: &str = "folder";

/// How many recent folders the dialog suggests.
const SUGGESTIONS: usize = 10;

/// The most completions sent for one text.
pub const COMPLETIONS: usize = 50;

/// Why a typed path is refused in the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoToProblem {
    /// Nothing typed.
    Empty,
    /// `~name`: another user's home folder.
    OtherUser,
    /// An address of a server (`smb://…`).
    Url,
    /// No disk of the Mac holds the path.
    OutsideZones,
}

impl GoToProblem {
    /// `core.field.problem.go-to.<empty|other-user|url|outside-zones>`.
    pub fn text(self) -> Text {
        core_text(match self {
            Self::Empty => FIELD_PROBLEM_GO_TO_EMPTY,
            Self::OtherUser => FIELD_PROBLEM_GO_TO_OTHER_USER,
            Self::Url => FIELD_PROBLEM_GO_TO_URL,
            Self::OutsideZones => FIELD_PROBLEM_GO_TO_OUTSIDE_ZONES,
        })
    }
}

/// Pure, never touches the disk: trims; `~` and `~/…` from `home`; a relative text from `folder`; `.` and `..` folded
/// (never above `/`); a trailing `/` dropped. `Url` for a text holding `://`; `OtherUser` for `~name`; `Empty` for a
/// blank text. The result is absolute.
pub fn expand_path(text: &str, folder: &Path, home: &Path) -> Result<PathBuf, GoToProblem> {
    let text = text.trim();
    if text.is_empty() {
        return Err(GoToProblem::Empty);
    }
    if text.contains("://") {
        return Err(GoToProblem::Url);
    }
    let (base, rest) = match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => (home, rest),
        Some(_) => return Err(GoToProblem::OtherUser),
        None if text.starts_with('/') => (Path::new("/"), text),
        None => (folder, text),
    };
    Ok(folded(base.components().chain(Path::new(rest).components())))
}

/// The path of `parts` from `/`: `.` and every root left out, `..` taking off the last name (none above `/`).
fn folded<'a>(parts: impl Iterator<Item = Component<'a>>) -> PathBuf {
    let mut path = PathBuf::from("/");
    for part in parts {
        match part {
            Component::Normal(name) => path.push(name),
            Component::ParentDir => {
                path.pop();
            }
            Component::RootDir | Component::CurDir | Component::Prefix(_) => {}
        }
    }
    path
}

/// `expand_path`, then `OutsideZones` unless a root of `roots` is above the path: the rule of the dialog's field.
pub(crate) fn check_folder(text: &str, folder: &Path, home: &Path, roots: &[PathBuf]) -> Result<PathBuf, GoToProblem> {
    let path = expand_path(text, folder, home)?;
    if roots.iter().any(|root| path.starts_with(root)) { Ok(path) } else { Err(GoToProblem::OutsideZones) }
}

/// Pure: the text before and after its last `/`, the `/` kept with the first (`("", text)` without one).
pub fn split_completion(text: &str) -> (&str, &str) {
    text.rfind('/').map_or(("", text), |slash| text.split_at(slash + 1))
}

/// Pure: of `names` (the folders of the listed folder), those whose `search_key` starts with that of `rest`, a name
/// starting with `.` only when `rest` does, in name order (by the key, then exact), the first `COMPLETIONS`, each
/// written `head` + name + `/`; and `head` with the longest common start of all those names, each with its `/`, when it
/// is longer than `rest` (in composed chars).
pub fn completion_of(head: &str, rest: &str, names: &[String]) -> (Vec<String>, Option<String>) {
    let typed = composed(rest).chars().count();
    let rest = search_key(rest);
    let dotted = rest.starts_with('.');
    let mut matching: Vec<(String, &str)> = names
        .iter()
        .filter(|name| dotted || !name.starts_with('.'))
        .map(|name| (search_key(name), name.as_str()))
        .filter(|(key, _)| key.starts_with(&rest))
        .collect();
    matching.sort();
    let whole: Vec<String> = matching.iter().map(|(_, name)| format!("{name}/")).collect();
    let longer = |start: &String| composed(start).chars().count() > typed;
    let common = common_start(&whole).filter(longer).map(|start| format!("{head}{start}"));
    (whole.iter().take(COMPLETIONS).map(|name| format!("{head}{name}")).collect(), common)
}

/// The longest start, in composed chars and case ignored, that every text of `texts` has: the first text itself when
/// that is all of it, else as the first writes it, composed; `None` without a text.
fn common_start(texts: &[String]) -> Option<String> {
    let (first, others) = texts.split_first()?;
    let start = composed(first);
    let whole = start.chars().count();
    let common = others.iter().fold(whole, |length, other| {
        let is_same = |(a, b): &(char, char)| a.to_lowercase().eq(b.to_lowercase());
        length.min(start.chars().zip(composed(other).chars()).take_while(is_same).count())
    });
    Some(if common == whole { first.clone() } else { start.chars().take(common).collect() })
}

/// A folder as the field writes it: `~` for `home`, `~/…` below it when `on_startup`, else the whole path (lossy UTF-8).
pub fn field_folder(path: &Path, home: &Path, on_startup: bool) -> String {
    match path.strip_prefix(home) {
        Ok(below) if on_startup && below.as_os_str().is_empty() => "~".to_owned(),
        Ok(below) if on_startup => format!("~/{}", below.to_string_lossy()),
        _ => path.to_string_lossy().into_owned(),
    }
}

/// The dialog: title `core.question.go-to.title`, a text field `folder` (label `core.field.go-to.label`, `proposal`,
/// all selected, placeholder `core.field.go-to.placeholder`, `rule`, suggestions: `recent`, at most 10); Go
/// (`AnswerKey::Confirm`, `core.answer.go.label`) and Cancel, the default Go. No confirmation: no setting skips it.
pub fn go_to_question(proposal: &str, rule: TextRule, recent: &[String]) -> Question {
    let go = Answer { key: AnswerKey::Confirm, label: core_text(ANSWER_GO_LABEL), letter: None, tone: Tone::Normal };
    let field = Field {
        id: FieldId::core(GO_TO_FIELD),
        label: core_text(FIELD_GO_TO_LABEL),
        hint: None,
        kind: FieldKind::Text {
            value: proposal.to_owned(),
            placeholder: Some(core_text(FIELD_GO_TO_PLACEHOLDER)),
            select: Selection::All,
            rule,
            suggestions: recent.iter().take(SUGGESTIONS).cloned().collect(),
        },
    };
    Question::built(QuestionParts {
        body: QuestionBody::Form,
        title: core_text(QUESTION_GO_TO_TITLE),
        message: None,
        danger: None,
        answers: vec![go, cancel_answer()],
        cancel: CancelShown::Button,
        default: AnswerKey::Confirm,
        for_all: None,
        fields: vec![field],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::{FieldViewKind, TextRange};
    use crate::ids::QuestionId;

    const HOME: &str = "/Users/me";
    const FOLDER: &str = "/Users/me/work";

    fn expanded(text: &str) -> Result<PathBuf, GoToProblem> {
        expand_path(text, Path::new(FOLDER), Path::new(HOME))
    }

    fn folder_rule() -> TextRule {
        TextRule::Folder { folder: FOLDER.into(), home: HOME.into(), roots: vec!["/".into()] }
    }

    fn names(of: &[&str]) -> Vec<String> {
        of.iter().map(|name| (*name).to_owned()).collect()
    }

    #[track_caller]
    fn assert_table(table: &[(&str, Result<&str, GoToProblem>)]) {
        for (text, expected) in table {
            assert_eq!(expanded(text), expected.map(PathBuf::from), "{text:?}");
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_empty_text_is_refused() {
            assert_table(&[
                ("", Err(GoToProblem::Empty)),
                ("   ", Err(GoToProblem::Empty)),
                ("\t\n", Err(GoToProblem::Empty)),
            ]);
        }

        #[test]
        fn another_users_home_is_refused() {
            assert_table(&[("~root", Err(GoToProblem::OtherUser)), ("~root/x", Err(GoToProblem::OtherUser))]);
        }

        #[test]
        fn a_url_is_refused() {
            assert_table(&[("smb://s/x", Err(GoToProblem::Url)), ("file:///x", Err(GoToProblem::Url))]);
        }

        #[test]
        fn dots_never_climb_above_the_root() {
            assert_table(&[("/..", Ok("/")), ("/a/../../b", Ok("/b")), ("../../../..", Ok("/"))]);
        }

        #[test]
        fn no_name_starts_with_the_rest_gives_nothing() {
            assert_eq!(completion_of("~/", "x", &names(&["docs", "music"])), (Vec::new(), None));
            assert_eq!(completion_of("~/", "docsx", &names(&["docs"])), (Vec::new(), None));
        }

        #[test]
        fn a_dot_name_is_offered_only_for_a_dot() {
            let all = names(&[".git", "docs", ".cache"]);
            assert_eq!(completion_of("", "", &all).0, ["docs/"]);
            assert_eq!(completion_of("", "d", &all).0, ["docs/"]);
            assert_eq!(completion_of("", ".", &all).0, [".cache/", ".git/"]);
            assert_eq!(completion_of("", ".g", &all).0, [".git/"]);
        }

        #[test]
        fn no_more_than_fifty_are_given() {
            let many: Vec<String> = (0..80).map(|n| format!("d{n:02}")).collect();
            let (items, common) = completion_of("", "d", &many);
            assert_eq!(items.len(), COMPLETIONS);
            assert_eq!((items[0].as_str(), items[49].as_str()), ("d00/", "d49/"));
            assert_eq!(common, None);
        }

        #[test]
        fn a_path_below_no_root_is_outside_the_zones() {
            let roots = [PathBuf::from("/r")];
            let checked = check_folder("/etc", Path::new(FOLDER), Path::new(HOME), &roots);
            assert_eq!(checked, Err(GoToProblem::OutsideZones));
            assert_eq!(check_folder("/rx", Path::new(FOLDER), Path::new(HOME), &roots), Err(GoToProblem::OutsideZones));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn completions_are_written_whole_with_a_slash() {
            let all = names(&["Docs", "docs2", "Music", "dev"]);
            assert_eq!(completion_of("~/", "d", &all).0, ["~/dev/", "~/Docs/", "~/docs2/"]);
            assert_eq!(completion_of("/a/", "", &all).0, ["/a/dev/", "/a/Docs/", "/a/docs2/", "/a/Music/"]);
        }

        #[test]
        fn the_common_start_is_given_when_it_is_longer() {
            let all = names(&["Documents", "Downloads", "dock"]);
            assert_eq!(completion_of("~/", "d", &all).1.as_deref(), Some("~/do"));
            assert_eq!(completion_of("~/", "do", &all).1, None);
            assert_eq!(completion_of("~/", "dow", &all).1.as_deref(), Some("~/Downloads/"));
            assert_eq!(completion_of("~/", "x", &all).1, None);
        }

        #[test]
        fn a_letter_with_a_mark_completes_in_both_its_forms() {
            for (composed, apart) in
                [("\u{439}", "\u{438}\u{306}"), ("\u{451}", "\u{435}\u{308}"), ("\u{e9}", "e\u{301}")]
            {
                for (typed, there) in [(composed, apart), (apart, composed)] {
                    let name = format!("Ma{there} one");
                    let whole = format!("~/{name}/");
                    let found = completion_of("~/", &format!("ma{typed}"), &names(&[&name]));
                    assert_eq!(found, (vec![whole.clone()], Some(whole)), "{typed:?} in {there:?}, as it is written");
                }
                let two = names(&[&format!("Ma{composed} one"), &format!("Ma{apart} two")]);
                assert_eq!(completion_of("~/", "m", &two).1, Some(format!("~/Ma{composed} ")), "the start of both");
                assert_eq!(completion_of("~/", &format!("Ma{apart} "), &two).1, None, "no longer than what is typed");
            }
        }

        #[test]
        fn a_text_without_a_slash_completes_from_the_start() {
            assert_eq!(split_completion("Do"), ("", "Do"));
            assert_eq!(split_completion(""), ("", ""));
            assert_eq!(split_completion("~/Do"), ("~/", "Do"));
            assert_eq!(split_completion("/a/b/"), ("/a/b/", ""));
            assert_eq!(split_completion("/x"), ("/", "x"));
        }

        #[test]
        fn tilde_is_home() {
            assert_table(&[
                ("~", Ok(HOME)),
                ("~/", Ok(HOME)),
                ("~/Documents/", Ok("/Users/me/Documents")),
                (" ~/Documents ", Ok("/Users/me/Documents")),
            ]);
        }

        #[test]
        fn a_relative_text_is_from_the_folder() {
            assert_table(&[
                ("docs", Ok("/Users/me/work/docs")),
                ("./docs", Ok("/Users/me/work/docs")),
                ("../x", Ok("/Users/me/x")),
                (".", Ok(FOLDER)),
            ]);
        }

        #[test]
        fn an_absolute_text_is_itself() {
            assert_table(&[("/Volumes/Stick/", Ok("/Volumes/Stick")), ("//a", Ok("/a")), ("/a/./b", Ok("/a/b"))]);
        }

        #[test]
        fn a_folder_below_home_is_written_with_a_tilde() {
            let home = Path::new(HOME);
            assert_eq!(field_folder(home, home, true), "~");
            assert_eq!(field_folder(Path::new("/Users/me/a"), home, true), "~/a");
            assert_eq!(field_folder(Path::new("/Users/meme"), home, true), "/Users/meme");
            assert_eq!(field_folder(Path::new("/Volumes/Stick"), home, true), "/Volumes/Stick");
            assert_eq!(field_folder(Path::new("/Users/me/a"), home, false), "/Users/me/a");
            assert_eq!(field_folder(home, home, false), HOME);
        }

        #[test]
        fn a_path_below_a_root_is_taken() {
            let roots = [PathBuf::from("/"), PathBuf::from("/Volumes/Stick")];
            let checked = check_folder("~/a", Path::new(FOLDER), Path::new(HOME), &roots);
            assert_eq!(checked, Ok(PathBuf::from("/Users/me/a")));
        }

        #[test]
        fn the_question_holds_the_proposal_all_selected() {
            let recent: Vec<String> = (0..12).map(|n| format!("~/r{n}")).collect();
            let view = go_to_question("~/work", folder_rule(), &recent).view(QuestionId::new(1));
            assert_eq!(view.title, core_text(QUESTION_GO_TO_TITLE));
            assert_eq!(view.body, QuestionBody::Form);
            let field = &view.fields[0];
            assert_eq!((view.fields.len(), field.id.as_str()), (1, GO_TO_FIELD));
            assert_eq!(field.label, core_text(FIELD_GO_TO_LABEL));
            assert_eq!(
                field.kind,
                FieldViewKind::Text {
                    value: "~/work".to_owned(),
                    placeholder: Some(core_text(FIELD_GO_TO_PLACEHOLDER)),
                    selection: TextRange { start: 0, end: 6 },
                    suggestions: recent[..10].to_vec(),
                    completes: true,
                }
            );
            let answers: Vec<(AnswerKey, &str)> =
                view.answers.iter().map(|answer| (answer.key, answer.label.key().as_str())).collect();
            assert_eq!(
                answers,
                [(AnswerKey::Confirm, "core.answer.go.label"), (AnswerKey::Cancel, "core.answer.cancel.label")]
            );
            assert_eq!(view.default, AnswerKey::Confirm);
        }

        #[test]
        fn each_problem_has_its_text() {
            let problems = [GoToProblem::Empty, GoToProblem::OtherUser, GoToProblem::Url, GoToProblem::OutsideZones];
            let keys: Vec<String> = problems.map(|problem| problem.text().key().as_str().to_owned()).to_vec();
            assert_eq!(
                keys,
                [
                    "core.field.problem.go-to.empty",
                    "core.field.problem.go-to.other-user",
                    "core.field.problem.go-to.url",
                    "core.field.problem.go-to.outside-zones",
                ]
            );
        }
    }
}
