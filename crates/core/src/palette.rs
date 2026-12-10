//! The command palette's matching: which commands a typed query finds, and which letters it marks.

use serde::Serialize;
use ts_rs::TS;

use crate::keymap::{KeyChord, KeyCommand};
use crate::text::Text;

/// What a full match scores before runs and position are counted.
const BASE: i64 = 1000;
/// What each run that starts a word adds.
const WORD_START: i64 = 15;
/// What each run takes away.
const RUN: i64 = 10;
/// How far into the name the first match takes score away.
const POSITION_LIMIT: usize = 50;

/// One line of the palette.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PaletteEntry {
    /// The command it runs.
    pub command: KeyCommand,
    /// Its title.
    pub title: Text,
    /// The first chord the merged keymap binds to the command.
    pub chord: Option<KeyChord>,
    /// The titles of the menu and submenu it sits in, outermost first; empty when it has no menu place.
    pub place: Vec<Text>,
    /// Whether the active panel lets it run now.
    pub enabled: bool,
    /// The matched runs of the resolved title, `[start, end)` in characters (Unicode scalar values).
    pub marks: Vec<(u32, u32)>,
}

/// How well a query matches a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranked {
    /// The higher the better.
    pub score: u32,
    /// The matched runs, `[start, end)` in characters.
    pub marks: Vec<(u32, u32)>,
}

/// Pure: whether `query`'s letters appear in `name` in order, and how well; `None` when they do not.
///
/// Both are compared a character at a time in lower case (the first character of `char::to_lowercase`, so the
/// indices stay those of `name`); the query's whitespace is ignored. An empty query matches with score 0 and no marks.
/// Each query character, in order, takes the character right after the previous match when it is the same (the run
/// goes on); else the first word start after the previous match that is the same; else the first such character after
/// the previous match; else there is no match. A word start is index 0 or a character after one that is not
/// alphanumeric. The score is `1000 + 15 x (runs starting a word) - 10 x runs - min(first match's index, 50)`,
/// saturating at 0.
pub fn rank(query: &str, name: &str) -> Option<Ranked> {
    let wanted: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).map(lower).collect();
    if wanted.is_empty() {
        return Some(Ranked { score: 0, marks: Vec::new() });
    }
    let letters: Vec<char> = name.chars().collect();
    let lowered: Vec<char> = letters.iter().copied().map(lower).collect();
    let word_start = |at: usize| at == 0 || letters.get(at - 1).is_some_and(|before| !before.is_alphanumeric());
    let mut taken: Vec<usize> = Vec::with_capacity(wanted.len());
    for &letter in &wanted {
        let from = taken.last().map_or(0, |last| last + 1);
        let continues = taken.last().is_some() && lowered.get(from) == Some(&letter);
        let at = if continues {
            from
        } else {
            let after = || (from..lowered.len()).filter(|&at| lowered[at] == letter);
            after().find(|&at| word_start(at)).or_else(|| after().next())?
        };
        taken.push(at);
    }
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &at in &taken {
        match runs.last_mut() {
            Some((_, end)) if *end == at => *end = at + 1,
            _ => runs.push((at, at + 1)),
        }
    }
    let count = |n: usize| i64::try_from(n).unwrap_or(i64::MAX);
    let at_word_starts = runs.iter().filter(|(start, _)| word_start(*start)).count();
    let first = taken.first().copied().unwrap_or(0).min(POSITION_LIMIT);
    let score = BASE + WORD_START * count(at_word_starts) - RUN * count(runs.len()) - count(first);
    let marks = runs.iter().map(|&(start, end)| (index(start), index(end))).collect();
    Some(Ranked { score: u32::try_from(score.max(0)).unwrap_or(u32::MAX), marks })
}

fn lower(character: char) -> char {
    character.to_lowercase().next().unwrap_or(character)
}

fn index(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(query: &str, name: &str) -> Vec<(u32, u32)> {
        rank(query, name).unwrap().marks
    }

    fn score(query: &str, name: &str) -> u32 {
        rank(query, name).unwrap().score
    }

    mod negative {
        use super::*;

        #[test]
        fn letters_out_of_order_do_not_match() {
            assert_eq!(rank("fn", "New folder"), None);
        }

        #[test]
        fn a_letter_the_name_lacks_does_not_match() {
            assert_eq!(rank("nz", "New folder"), None);
        }

        #[test]
        fn a_query_longer_than_the_name_does_not_match() {
            assert_eq!(rank("new folders", "New folder"), None);
        }
    }

    mod positive {
        use super::*;
        use crate::keymap::KeyChord;
        use crate::texts::{self, core_text};

        #[test]
        fn an_empty_query_matches_with_no_marks() {
            assert_eq!(rank("", "New folder"), Some(Ranked { score: 0, marks: Vec::new() }));
            assert_eq!(rank("  ", "New folder"), Some(Ranked { score: 0, marks: Vec::new() }));
        }

        #[test]
        fn case_is_ignored() {
            assert_eq!(rank("NF", "new Folder"), rank("nf", "New folder"));
            assert_eq!(marks("NF", "new Folder"), vec![(0, 1), (4, 5)]);
        }

        #[test]
        fn whitespace_in_the_query_is_ignored() {
            assert_eq!(rank("n f", "New folder"), rank("nf", "New folder"));
        }

        #[test]
        fn a_run_at_word_starts_scores_above_one_inside_a_word() {
            assert_eq!(score("nf", "New folder"), 1010);
            assert_eq!(score("nf", "Unfold"), 989);
        }

        #[test]
        fn fewer_runs_score_above_more() {
            assert_eq!(score("new", "New folder"), 1005);
            assert_eq!(score("nwl", "New folder"), 985);
        }

        #[test]
        fn a_run_goes_on_before_it_jumps_to_a_word_start() {
            assert_eq!(marks("nn", "Nn n"), vec![(0, 2)]);
        }

        #[test]
        fn the_marks_are_the_runs_in_characters() {
            assert_eq!(marks("nf", "New folder"), vec![(0, 1), (4, 5)]);
        }

        #[test]
        fn marks_count_characters_not_bytes() {
            assert_eq!(marks("ü", "Über ü"), vec![(0, 1)]);
            assert_eq!(marks("üü", "Über ü"), vec![(0, 1), (5, 6)]);
        }

        #[test]
        fn the_entry_is_camel_case_with_marks_as_pairs() {
            let entry = PaletteEntry {
                command: KeyCommand::Open,
                title: core_text(texts::COMMAND_OPEN_NAME),
                chord: Some(KeyChord::new("Enter", &[]).unwrap()),
                place: Vec::new(),
                enabled: true,
                marks: vec![(0, 1), (4, 5)],
            };
            let json = serde_json::to_value(&entry).unwrap();
            assert_eq!(json["marks"], serde_json::json!([[0, 1], [4, 5]]));
            assert_eq!(json["enabled"], serde_json::json!(true));
            assert!(json.get("chord").is_some() && json.get("place").is_some());
        }
    }
}
