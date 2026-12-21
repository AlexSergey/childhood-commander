//! What a panel leaves out of its listing: the quick text, the mask and the hidden entries; the changes asked of it
//! and the mask filter's dialog. No IO.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::answer::{Answer, AnswerKey, cancel_answer};
use crate::entry::EntryKind;
use crate::form::{Field, FieldId, FieldKind, Selection, TextRule};
use crate::mask_question::MASK_FIELD;
use crate::name_pattern::NamePattern;
use crate::names::search_key;
use crate::panel::EntryView;
use crate::question::{CancelShown, Question, QuestionBody, QuestionParts};
use crate::texts::{ANSWER_FILTER_LABEL, FIELD_MASK_HINT, FIELD_MASK_LABEL, QUESTION_FILTER_BY_MASK_TITLE, core_text};
use crate::view::Tone;

/// What a panel leaves out: entries whose name the quick text or the mask refuses, and hidden ones while
/// `core.panels.show-hidden` is off. `..` is always shown; folders are always shown under a mask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelFilter {
    /// The quick filter's text, while one is typed.
    pub quick: Option<String>,
    /// The mask's text and the pattern read from it, while one filters.
    pub mask: Option<(String, NamePattern)>,
    /// Whether hidden entries are shown.
    pub show_hidden: bool,
}

/// Open: no quick text, no mask, hidden entries shown (written by hand: a derived default would hide them).
impl Default for PanelFilter {
    fn default() -> Self {
        Self { quick: None, mask: None, show_hidden: true }
    }
}

impl PanelFilter {
    /// The rule for the entries of one listing, the quick text read once for all of them.
    pub fn rule(&self) -> FilterRule<'_> {
        let quick = self.quick.as_deref().map(|quick| {
            if quick.contains(['*', '?']) {
                QuickRule::Mask(NamePattern::parse(quick).ok())
            } else {
                QuickRule::Part(search_key(quick))
            }
        });
        FilterRule { filter: self, quick }
    }

    /// No quick text, no mask, hidden shown.
    pub fn is_open(&self) -> bool {
        self.quick.is_none() && self.mask.is_none() && self.show_hidden
    }

    /// The view of it, with `left_out` rows not shown.
    pub fn view(&self, left_out: u32) -> FilterView {
        FilterView { quick: self.quick.clone(), mask: self.mask.as_ref().map(|(text, _)| text.clone()), left_out }
    }
}

/// A panel's filter as it is asked of each entry.
#[derive(Debug)]
pub struct FilterRule<'a> {
    filter: &'a PanelFilter,
    quick: Option<QuickRule>,
}

/// The quick text, read.
#[derive(Debug)]
enum QuickRule {
    /// A part of a name, by its `search_key`.
    Part(String),
    /// A text with `*` or `?` is a mask; `None`: it does not parse and keeps nothing.
    Mask(Option<NamePattern>),
}

impl FilterRule<'_> {
    /// Pure. The parent row: always. Hidden: `entry.hidden && !show_hidden` leaves it out. The quick text: a name
    /// holding it, both through `search_key`; a text with `*` or `?` is a mask (`NamePattern::parse`, then `matches`),
    /// and one that does not parse keeps nothing but `..`. The mask: `NamePattern::matches` for a file and a link, a
    /// folder always kept. An entry is shown when all three keep it.
    pub fn shows(&self, entry: &EntryView) -> bool {
        if entry.kind == EntryKind::Parent {
            return true;
        }
        let hidden_kept = self.filter.show_hidden || !entry.hidden;
        let quick_kept = || match &self.quick {
            None => true,
            Some(QuickRule::Part(part)) => search_key(&entry.name).contains(part),
            Some(QuickRule::Mask(mask)) => mask.as_ref().is_some_and(|mask| mask.matches(&entry.name, entry.kind)),
        };
        let mask = self.filter.mask.as_ref();
        let mask_kept =
            || mask.is_none_or(|(_, mask)| entry.kind == EntryKind::Folder || mask.matches(&entry.name, entry.kind));
        hidden_kept && quick_kept() && mask_kept()
    }
}

/// The filter as the panel's view carries it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FilterView {
    /// The quick filter's text, while one is typed.
    pub quick: Option<String>,
    /// The mask's text, while one filters.
    pub mask: Option<String>,
    /// The rows the filter or the hidden setting leaves out; never `..`.
    pub left_out: u32,
}

/// A change to a panel's filter, as the UI and the agent ask it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FilterRequest {
    /// The quick filter's text; an empty one clears it.
    Quick {
        /// The text typed.
        text: String,
    },
    /// The quick filter cleared.
    ClearQuick,
    /// The mask cleared.
    ClearMask,
    /// Both cleared; "Show hidden files" is a setting and stays.
    ClearAll,
}

/// The mask filter's dialog: title `core.question.filter-by-mask.title`, a text field `mask` (`MASK_FIELD`, label
/// `FIELD_MASK_LABEL`, hint `FIELD_MASK_HINT`, `proposal` all selected, rule `TextRule::Pattern`, suggestions `recent`),
/// Filter (Confirm, `core.answer.filter.label`) and Cancel, the default Filter. No check box: folders are always shown.
/// No confirmation: no setting skips it.
pub fn filter_question(proposal: &str, recent: &[String]) -> Question {
    let confirm =
        Answer { key: AnswerKey::Confirm, label: core_text(ANSWER_FILTER_LABEL), letter: None, tone: Tone::Normal };
    let field = Field {
        id: FieldId::core(MASK_FIELD),
        label: core_text(FIELD_MASK_LABEL),
        hint: Some(core_text(FIELD_MASK_HINT)),
        kind: FieldKind::Text {
            value: proposal.to_owned(),
            placeholder: None,
            select: Selection::All,
            rule: TextRule::Pattern,
            suggestions: recent.to_vec(),
        },
    };
    Question::built(QuestionParts {
        body: QuestionBody::Form,
        title: core_text(QUESTION_FILTER_BY_MASK_TITLE),
        message: None,
        danger: None,
        answers: vec![confirm, cancel_answer()],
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
    use crate::ids::{EntryId, QuestionId};
    use crate::size_view::SizeView;

    /// `й`, `ё` and `é`, each composed and as its letter with the mark after it.
    const BOTH_FORMS: [(&str, &str); 3] =
        [("\u{439}", "\u{438}\u{306}"), ("\u{451}", "\u{435}\u{308}"), ("\u{e9}", "e\u{301}")];

    fn entry(name: &str, kind: EntryKind, hidden: bool) -> EntryView {
        EntryView {
            id: EntryId::new(1),
            name: name.to_owned(),
            kind,
            size: SizeView::Unknown,
            extension: None,
            modified: None,
            hidden,
            selected: false,
        }
    }

    fn file(name: &str) -> EntryView {
        entry(name, EntryKind::File, false)
    }

    fn quick(text: &str) -> PanelFilter {
        PanelFilter { quick: Some(text.to_owned()), ..PanelFilter::default() }
    }

    fn mask(text: &str) -> PanelFilter {
        let pattern = NamePattern::parse(text).unwrap();
        PanelFilter { mask: Some((text.to_owned(), pattern)), ..PanelFilter::default() }
    }

    fn hidden_off() -> PanelFilter {
        PanelFilter { show_hidden: false, ..PanelFilter::default() }
    }

    mod negative {
        use super::*;

        #[test]
        fn the_parent_row_is_always_shown() {
            let parent = entry("..", EntryKind::Parent, true);
            for filter in [quick("zzz"), mask("*.md"), hidden_off()] {
                assert!(filter.rule().shows(&parent), "{filter:?}");
            }
        }

        #[test]
        fn a_hidden_entry_is_left_out_while_hidden_is_off() {
            assert!(!hidden_off().rule().shows(&entry(".git", EntryKind::Folder, true)));
            assert!(!hidden_off().rule().shows(&entry("Icon", EntryKind::File, true)));
            assert!(hidden_off().rule().shows(&file("notes.txt")));
        }

        #[test]
        fn a_quick_text_that_is_a_broken_mask_keeps_only_the_parent() {
            let filter = quick("*|a|b");
            assert!(!filter.rule().shows(&file("a")));
            assert!(!filter.rule().shows(&entry("b", EntryKind::Folder, false)));
            assert!(filter.rule().shows(&entry("..", EntryKind::Parent, false)));
        }

        #[test]
        fn filter_question_has_no_folders_box() {
            let view = filter_question("*.txt", &[]).view(QuestionId::new(1));
            let ids: Vec<&str> = view.fields.iter().map(|field| field.id.as_str()).collect();
            assert_eq!(ids, [MASK_FIELD]);
            assert!(!view.fields.iter().any(|field| matches!(field.kind, FieldViewKind::Check { .. })));
        }

        #[test]
        fn a_mask_never_leaves_a_folder_out() {
            let filter = mask("*.md");
            assert!(filter.rule().shows(&entry("src", EntryKind::Folder, false)));
            assert!(!filter.rule().shows(&file("main.rs")));
            assert!(!filter.rule().shows(&entry("link.rs", EntryKind::Link, false)));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_quick_text_keeps_names_holding_it_case_folded() {
            let filter = quick("ÄB");
            assert!(filter.rule().shows(&file("xäbx")));
            assert!(!filter.rule().shows(&file("xab")));
        }

        #[test]
        fn a_letter_with_a_mark_is_found_in_both_its_forms() {
            for (composed, apart) in BOTH_FORMS {
                for (typed, there) in [(composed, apart), (apart, composed)] {
                    let named = file(&format!("Ma{there}.pdf"));
                    assert!(quick(&format!("a{typed}")).rule().shows(&named), "{typed:?} in {there:?}");
                    assert!(quick(&format!("ma{typed}.*")).rule().shows(&named), "a mask, {typed:?} in {there:?}");
                    assert!(mask(&format!("ma{typed}.pdf")).rule().shows(&named), "{typed:?} in {there:?}");
                }
                assert!(mask("ma?.pdf").rule().shows(&file(&format!("Ma{apart}.pdf"))), "one letter");
            }
        }

        #[test]
        fn a_quick_text_with_a_star_is_a_mask() {
            let filter = quick("*.MD");
            assert!(filter.rule().shows(&file("readme.md")));
            assert!(!filter.rule().shows(&file("md.txt")));
        }

        #[test]
        fn filter_question_proposes_and_suggests() {
            let recent = ["*.md".to_owned(), "*.jpg".to_owned()];
            let view = filter_question("*.rs", &recent).view(QuestionId::new(1));
            assert_eq!(view.title, core_text(QUESTION_FILTER_BY_MASK_TITLE));
            assert_eq!(view.body, QuestionBody::Form);
            let field = &view.fields[0];
            assert_eq!(field.label, core_text(FIELD_MASK_LABEL));
            assert_eq!(field.hint, Some(core_text(FIELD_MASK_HINT)));
            assert_eq!(
                field.kind,
                FieldViewKind::Text {
                    value: "*.rs".to_owned(),
                    placeholder: None,
                    selection: TextRange { start: 0, end: 4 },
                    suggestions: recent.to_vec(),
                    completes: false,
                }
            );
            let answers: Vec<(AnswerKey, &str)> =
                view.answers.iter().map(|answer| (answer.key, answer.label.key().as_str())).collect();
            assert_eq!(
                answers,
                [(AnswerKey::Confirm, "core.answer.filter.label"), (AnswerKey::Cancel, "core.answer.cancel.label")]
            );
            assert_eq!(view.default, AnswerKey::Confirm);
        }

        #[test]
        fn filter_requests_are_tagged_on_the_wire() {
            let read = |json: &str| serde_json::from_str::<FilterRequest>(json).unwrap();
            assert_eq!(read(r#"{"kind":"quick","text":"rep"}"#), FilterRequest::Quick { text: "rep".to_owned() });
            assert_eq!(read(r#"{"kind":"clear-quick"}"#), FilterRequest::ClearQuick);
            assert_eq!(read(r#"{"kind":"clear-mask"}"#), FilterRequest::ClearMask);
            assert_eq!(read(r#"{"kind":"clear-all"}"#), FilterRequest::ClearAll);
        }

        #[test]
        fn the_default_is_open_and_shows_everything() {
            let filter = PanelFilter::default();
            assert!(filter.is_open());
            assert!(filter.rule().shows(&entry(".git", EntryKind::Folder, true)));
            assert_eq!(filter.view(0), FilterView::default());
            assert_eq!(mask("*.md").view(3), FilterView { quick: None, mask: Some("*.md".to_owned()), left_out: 3 });
        }
    }
}
