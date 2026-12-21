//! Masks of names: which names to take, which to leave out. No IO.

use crate::entry::EntryKind;
use crate::names::search_key;
use crate::text::Text;
use crate::texts::{
    FIELD_PROBLEM_PATTERN_EMPTY, FIELD_PROBLEM_PATTERN_EMPTY_MASK, FIELD_PROBLEM_PATTERN_TWO_BARS, core_text,
};

/// One mask: its lowercased text, and whether it matches folders only.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Mask {
    text: Vec<char>,
    folders_only: bool,
}

impl Mask {
    fn parse(text: &str) -> Mask {
        let (text, folders_only) = match text.strip_suffix('/') {
            Some(rest) => (rest, true),
            None => (text, false),
        };
        let mut chars: Vec<char> = search_key(text).chars().collect();
        if !chars.iter().any(|c| matches!(c, '*' | '?')) {
            chars.insert(0, '*');
            chars.push('*');
        }
        Mask { text: chars, folders_only }
    }

    fn matches(&self, name: &[char], kind: EntryKind) -> bool {
        (!self.folders_only || kind == EntryKind::Folder) && glob(&self.text, name)
    }
}

/// `*` matches any run of characters, `?` exactly one; iterative, with one backtrack point.
fn glob(mask: &[char], name: &[char]) -> bool {
    let (mut m, mut n) = (0, 0);
    let mut backtrack: Option<(usize, usize)> = None;
    while n < name.len() {
        match mask.get(m) {
            Some('*') => {
                backtrack = Some((m, n));
                m += 1;
            }
            Some(c) if *c == '?' || *c == name[n] => {
                m += 1;
                n += 1;
            }
            _ => match backtrack {
                Some((star, from)) => {
                    backtrack = Some((star, from + 1));
                    m = star + 1;
                    n = from + 1;
                }
                None => return false,
            },
        }
    }
    mask[m..].iter().all(|c| *c == '*')
}

/// Which names a mask takes: `include` masks (none means everything) and `exclude` masks, written as
/// `*.txt;*.md|*.tmp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamePattern {
    include: Vec<Mask>,
    exclude: Vec<Mask>,
}

impl NamePattern {
    /// Reads the text a user typed.
    pub fn parse(text: &str) -> Result<NamePattern, PatternProblem> {
        let text = text.trim();
        if text.is_empty() {
            return Err(PatternProblem::Empty);
        }
        let mut parts = text.split('|');
        let (include, exclude) = (parts.next().unwrap_or_default(), parts.next());
        if parts.next().is_some() {
            return Err(PatternProblem::TwoBars);
        }
        let include = if exclude.is_some() && include.trim().is_empty() { Vec::new() } else { masks(include)? };
        let exclude = exclude.map(masks).transpose()?.unwrap_or_default();
        Ok(NamePattern { include, exclude })
    }

    /// Whether a name of this kind is taken.
    pub fn matches(&self, name: &str, kind: EntryKind) -> bool {
        let name: Vec<char> = search_key(name).chars().collect();
        (self.include.is_empty() || self.include.iter().any(|mask| mask.matches(&name, kind)))
            && !self.excluded(&name, kind)
    }

    /// Whether a selection by this pattern takes an entry: a file or a link when `matches` takes its name, a folder
    /// only when a folders-only mask (`…/`) of the includes matches it and no exclusion does; the parent row never.
    /// An exclusion alone (`|*.tmp`) takes every file it does not exclude and no folder.
    pub fn selects(&self, name: &str, kind: EntryKind) -> bool {
        match kind {
            EntryKind::Parent => false,
            EntryKind::Folder => {
                let name: Vec<char> = search_key(name).chars().collect();
                self.include.iter().any(|mask| mask.folders_only && mask.matches(&name, kind))
                    && !self.excluded(&name, kind)
            }
            EntryKind::File | EntryKind::Link => self.matches(name, kind),
        }
    }

    /// `selects` when `folders` is off; with `folders` a folder is taken as `matches` takes it (by any include mask,
    /// not only a `…/` one, and no exclusion refusing it; an exclusion alone takes every folder it does not exclude);
    /// the parent row never.
    pub fn selects_with(&self, name: &str, kind: EntryKind, folders: bool) -> bool {
        match kind {
            EntryKind::Folder if folders => self.matches(name, kind),
            _ => self.selects(name, kind),
        }
    }

    fn excluded(&self, name: &[char], kind: EntryKind) -> bool {
        self.exclude.iter().any(|mask| mask.matches(name, kind))
    }
}

fn masks(part: &str) -> Result<Vec<Mask>, PatternProblem> {
    part.split(';')
        .map(|mask| match mask.trim() {
            "" => Err(PatternProblem::EmptyMask),
            mask => Ok(Mask::parse(mask)),
        })
        .collect()
}

/// Why a pattern was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PatternProblem {
    /// No mask at all.
    #[error("the pattern is empty")]
    Empty,
    /// More than one `|`.
    #[error("the pattern has more than one bar")]
    TwoBars,
    /// A mask between two `;`, or around `|`, is empty.
    #[error("a mask of the pattern is empty")]
    EmptyMask,
}

impl PatternProblem {
    /// The text to show.
    pub fn text(self) -> Text {
        core_text(match self {
            Self::Empty => FIELD_PROBLEM_PATTERN_EMPTY,
            Self::TwoBars => FIELD_PROBLEM_PATTERN_TWO_BARS,
            Self::EmptyMask => FIELD_PROBLEM_PATTERN_EMPTY_MASK,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::EntryKind;
    use proptest::prelude::*;

    fn parse(text: &str) -> NamePattern {
        NamePattern::parse(text).unwrap()
    }

    mod negative {
        use super::*;

        #[test]
        fn an_empty_pattern_is_refused() {
            assert_eq!(NamePattern::parse(""), Err(PatternProblem::Empty));
            assert_eq!(NamePattern::parse(" "), Err(PatternProblem::Empty));
        }

        #[test]
        fn two_bars_are_refused() {
            assert_eq!(NamePattern::parse("*|a|b"), Err(PatternProblem::TwoBars));
        }

        #[test]
        fn an_empty_mask_is_refused() {
            assert_eq!(NamePattern::parse("*.txt;;*.md"), Err(PatternProblem::EmptyMask));
            assert_eq!(NamePattern::parse("*.txt|"), Err(PatternProblem::EmptyMask));
        }

        #[test]
        fn an_excluded_name_does_not_match() {
            assert!(!parse("*|*.tmp").matches("a.tmp", EntryKind::File));
        }

        #[test]
        fn a_folder_mask_skips_files() {
            assert!(!parse("build/").matches("build", EntryKind::File));
        }

        #[test]
        fn a_question_mark_needs_one_character() {
            assert!(!parse("a?").matches("a", EntryKind::File));
        }

        #[test]
        fn selects_no_folder_without_a_folders_only_mask() {
            assert!(!parse("*.txt").selects("old.txt", EntryKind::Folder));
            assert!(!parse("*").selects("docs", EntryKind::Folder));
        }

        #[test]
        fn selects_never_the_parent_row() {
            assert!(!parse("*").selects("..", EntryKind::Parent));
            assert!(!parse("*/").selects("..", EntryKind::Parent));
        }

        #[test]
        fn with_folders_the_parent_row_is_never_selected() {
            assert!(!parse("*").selects_with("..", EntryKind::Parent, true));
            assert!(!parse("*/").selects_with("..", EntryKind::Parent, true));
        }

        #[test]
        fn with_folders_an_exclusion_still_refuses_a_folder() {
            assert!(!parse("*|tmp").selects_with("tmp", EntryKind::Folder, true));
        }

        #[test]
        fn without_folders_a_file_mask_takes_no_folder() {
            assert!(!parse("*.txt").selects_with("old.txt", EntryKind::Folder, false));
        }

        #[test]
        fn an_exclusion_wins_over_a_folders_only_mask() {
            assert!(!parse("*/|tmp/").selects("tmp", EntryKind::Folder));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn star_matches_everything() {
            let everything = parse("*");
            assert!(everything.matches("", EntryKind::File));
            assert!(everything.matches("any name", EntryKind::Folder));
        }

        #[test]
        fn masks_are_case_insensitive() {
            assert!(parse("*.TXT").matches("a.txt", EntryKind::File));
        }

        #[test]
        fn a_letter_with_a_mark_is_one_letter_in_both_its_forms() {
            for (composed, apart) in
                [("\u{439}", "\u{438}\u{306}"), ("\u{451}", "\u{435}\u{308}"), ("\u{e9}", "e\u{301}")]
            {
                for (typed, there) in [(composed, apart), (apart, composed)] {
                    let pattern = parse(&format!("{typed}*.txt|*{typed}?.txt"));
                    assert!(pattern.selects(&format!("{there}.txt"), EntryKind::File), "{typed:?} in {there:?}");
                    assert!(
                        !pattern.selects(&format!("{there}{there}.txt"), EntryKind::File),
                        "{typed:?} in {there:?}"
                    );
                    assert!(parse(&format!("{typed}/")).selects(there, EntryKind::Folder), "{typed:?} in {there:?}");
                }
            }
        }

        #[test]
        fn a_plain_word_matches_a_part() {
            assert!(parse("port").matches("report.pdf", EntryKind::File));
        }

        #[test]
        fn semicolons_join_masks() {
            let masks = parse("*.txt; *.md");
            assert!(masks.matches("a.txt", EntryKind::File));
            assert!(masks.matches("b.md", EntryKind::File));
            assert!(!masks.matches("c.rs", EntryKind::File));
        }

        #[test]
        fn an_exclusion_alone_means_everything_but() {
            let but = parse("|*.tmp");
            assert!(but.matches("a.txt", EntryKind::File));
            assert!(!but.matches("b.tmp", EntryKind::File));
        }

        #[test]
        fn a_folder_mask_takes_a_folder() {
            assert!(parse("build/").matches("build", EntryKind::Folder));
        }

        #[test]
        fn selects_files_and_links_by_their_masks() {
            let masks = parse("*.txt;*.md");
            assert!(masks.selects("a.txt", EntryKind::File));
            assert!(masks.selects("B.MD", EntryKind::File));
            assert!(masks.selects("l.txt", EntryKind::Link));
            assert!(!masks.selects("c.jpg", EntryKind::File));
            assert!(!parse("*|b*").selects("b.txt", EntryKind::File));
        }

        #[test]
        fn selects_folders_by_a_trailing_slash() {
            assert!(parse("*/").selects("docs", EntryKind::Folder));
            assert!(!parse("*/").selects("docs", EntryKind::File));
        }

        #[test]
        fn an_exclusion_alone_selects_every_other_file() {
            let but = parse("|*.tmp");
            assert!(but.selects("a.txt", EntryKind::File));
            assert!(!but.selects("a.tmp", EntryKind::File));
            assert!(!but.selects("docs", EntryKind::Folder));
        }

        #[test]
        fn with_folders_a_file_mask_takes_a_folder() {
            let txt = parse("*.txt");
            assert!(txt.selects_with("old.txt", EntryKind::Folder, true));
            assert!(txt.selects_with("a.txt", EntryKind::File, true));
        }

        #[test]
        fn with_folders_an_exclusion_alone_takes_every_other_folder() {
            let but = parse("|tmp");
            assert!(but.selects_with("docs", EntryKind::Folder, true));
            assert!(!but.selects_with("tmp", EntryKind::Folder, true));
        }

        #[test]
        fn every_problem_has_its_text() {
            let keys = [
                (PatternProblem::Empty, "core.field.problem.pattern.empty"),
                (PatternProblem::TwoBars, "core.field.problem.pattern.two-bars"),
                (PatternProblem::EmptyMask, "core.field.problem.pattern.empty-mask"),
            ];
            for (problem, key) in keys {
                assert_eq!(problem.text().key().as_str(), key);
            }
        }

        proptest! {
            #[test]
            fn star_matches_any_name(name in proptest::collection::vec(any::<char>(), 0..300), folder in any::<bool>()) {
                let name: String = name.into_iter().collect();
                let kind = if folder { EntryKind::Folder } else { EntryKind::File };
                prop_assert!(parse("*").matches(&name, kind));
            }
        }
    }
}
