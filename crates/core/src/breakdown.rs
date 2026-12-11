//! The breakdown: where the space of a folder goes, line by line; the order, the shares and the cut are the core's.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::entry::EntryKind;
use crate::ids::PanelId;
use crate::size::ByteSize;
use crate::size_view::SizeView;
use crate::text::{Text, TextArg};
use crate::texts::{BREAKDOWN_EMPTY, BREAKDOWN_OTHERS, BREAKDOWN_TITLE, BREAKDOWN_UNREADABLE, core_text};

/// The most lines a breakdown shows; the lines past it are summed in `others`.
pub const BREAKDOWN_LINES: usize = 500;

/// What `breakdown` does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BreakdownRequest {
    /// Opens the breakdown of the cursor's folder in `panel` (`NotAFolder` for anything else).
    Show {
        /// The panel whose cursor names the folder.
        panel: PanelId,
    },
    /// Goes into the folder of line `line`: `NotAFolder` for a file's or a link's line, `UnknownLine` for a line not
    /// shown (or no breakdown open).
    Into {
        /// The line's id.
        line: u32,
    },
    /// Back to the folder it came from; at the first folder, or with none open, nothing.
    Back,
    /// Closes it; its walk is cancelled. With none open, nothing.
    Close,
}

/// The open breakdown as the UI draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownView {
    /// The panel it was opened from.
    pub panel: PanelId,
    /// `core.breakdown.title` with `name`: the last segment.
    pub title: Text,
    /// The folder's names from the one it was opened on (`segments[0]`) down to the one shown.
    pub segments: Vec<String>,
    /// The whole: `Counting` until every line is counted, then `Counted`.
    pub total: SizeView,
    /// The largest first; a line still counting after every counted one; ties by name. At most `BREAKDOWN_LINES`.
    pub lines: Vec<BreakdownLine>,
    /// The lines past the 500th, summed.
    pub others: Option<BreakdownOthers>,
    /// Why there is no line: `core.breakdown.unreadable` for a folder that could not be listed, `core.breakdown.empty`
    /// for an empty one; `None` while its listing comes in and when it has lines.
    pub note: Option<Text>,
}

/// One child of the folder a breakdown shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownLine {
    /// The line's id within this folder's breakdown: its index in the listing as the engine keeps it.
    pub line: u32,
    /// The name.
    pub name: String,
    /// What it is.
    pub kind: EntryKind,
    /// Its size.
    pub size: SizeView,
    /// Its share of the counted whole so far, in per mille.
    pub share: u16,
}

/// The lines past the `BREAKDOWN_LINES`th, summed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownOthers {
    /// How many lines.
    pub count: u32,
    /// Their sizes, summed.
    pub bytes: ByteSize,
    /// Their share of the counted whole so far, in per mille.
    pub share: u16,
    /// `core.breakdown.others` with `count` (plural).
    pub text: Text,
}

/// One child of the folder a breakdown shows, as the engine keeps it; its line id is its index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreakdownItem {
    /// The name.
    pub name: String,
    /// What it is.
    pub kind: EntryKind,
    /// Its size.
    pub size: SizeView,
}

/// How far the folder a breakdown shows was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelState {
    /// Its listing has not come in yet.
    Listing,
    /// Listed: its items are known.
    Listed,
    /// It could not be listed.
    Unreadable,
}

/// Pure: the view of the folder `segments` names, whose children are `items` (ids their indexes).
pub fn breakdown_view(
    panel: PanelId,
    segments: Vec<String>,
    items: &[BreakdownItem],
    state: LevelState,
) -> BreakdownView {
    let bytes_of = |item: &BreakdownItem| item.size.sort_bytes().map_or(0, ByteSize::get);
    let whole = items.iter().fold(0_u64, |sum, item| sum.saturating_add(bytes_of(item)));
    let total = match state {
        LevelState::Listing => SizeView::Counting,
        LevelState::Unreadable => SizeView::Counted { bytes: ByteSize::new(0), partial: true },
        LevelState::Listed if items.iter().any(|item| item.size == SizeView::Counting) => SizeView::Counting,
        LevelState::Listed => SizeView::Counted {
            bytes: ByteSize::new(whole),
            partial: items.iter().any(|item| matches!(item.size, SizeView::Counted { partial: true, .. })),
        },
    };
    let title = core_text(BREAKDOWN_TITLE).with("name", TextArg::Text(segments.last().cloned().unwrap_or_default()));
    let (lines, others) = if state == LevelState::Listed { lines_of(items, whole) } else { (Vec::new(), None) };
    let note = match state {
        LevelState::Unreadable => Some(core_text(BREAKDOWN_UNREADABLE)),
        LevelState::Listed if items.is_empty() => Some(core_text(BREAKDOWN_EMPTY)),
        LevelState::Listing | LevelState::Listed => None,
    };
    BreakdownView { panel, title, segments, total, lines, others, note }
}

/// The lines in order, and the sum of those past the cut.
fn lines_of(items: &[BreakdownItem], whole: u64) -> (Vec<BreakdownLine>, Option<BreakdownOthers>) {
    let mut ordered: Vec<(u32, &BreakdownItem)> =
        items.iter().enumerate().map(|(index, item)| (u32::try_from(index).unwrap_or(u32::MAX), item)).collect();
    // A size without bytes last, then the largest first, then by name.
    ordered.sort_by(|(_, a), (_, b)| {
        (a.size.sort_bytes().is_none(), b.size.sort_bytes(), &a.name).cmp(&(
            b.size.sort_bytes().is_none(),
            a.size.sort_bytes(),
            &b.name,
        ))
    });
    let rest = ordered.split_off(ordered.len().min(BREAKDOWN_LINES));
    let lines = ordered
        .into_iter()
        .map(|(line, item)| BreakdownLine {
            line,
            name: item.name.clone(),
            kind: item.kind,
            size: item.size,
            share: share(item.size.sort_bytes().map_or(0, ByteSize::get), whole),
        })
        .collect();
    let others = (!rest.is_empty()).then(|| {
        let count = u32::try_from(rest.len()).unwrap_or(u32::MAX);
        let bytes = rest
            .iter()
            .fold(0_u64, |sum, (_, item)| sum.saturating_add(item.size.sort_bytes().map_or(0, ByteSize::get)));
        BreakdownOthers {
            count,
            bytes: ByteSize::new(bytes),
            share: share(bytes, whole),
            text: core_text(BREAKDOWN_OTHERS).with("count", TextArg::Count(u64::from(count))),
        }
    });
    (lines, others)
}

/// `bytes` of `whole` in per mille, rounded; 0 for an empty whole.
fn share(bytes: u64, whole: u64) -> u16 {
    if whole == 0 {
        return 0;
    }
    let rounded = (u128::from(bytes) * 1000 + u128::from(whole) / 2) / u128::from(whole);
    u16::try_from(rounded.min(1000)).unwrap_or(1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, bytes: u64) -> BreakdownItem {
        BreakdownItem {
            name: name.to_owned(),
            kind: EntryKind::File,
            size: SizeView::Bytes { bytes: ByteSize::new(bytes) },
        }
    }

    fn folder(name: &str, size: SizeView) -> BreakdownItem {
        BreakdownItem { name: name.to_owned(), kind: EntryKind::Folder, size }
    }

    fn view(items: &[BreakdownItem]) -> BreakdownView {
        breakdown_view(PanelId::Left, vec!["docs".to_owned()], items, LevelState::Listed)
    }

    fn counted(bytes: u64, partial: bool) -> SizeView {
        SizeView::Counted { bytes: ByteSize::new(bytes), partial }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_folder_being_listed_has_no_lines_and_counts() {
            let view = breakdown_view(PanelId::Left, vec!["docs".to_owned()], &[file("a", 1)], LevelState::Listing);
            assert_eq!((view.lines.len(), view.others, view.total), (0, None, SizeView::Counting));
        }

        #[test]
        fn an_unreadable_folder_is_empty_zero_and_partial() {
            let view = breakdown_view(PanelId::Left, vec!["docs".to_owned()], &[], LevelState::Unreadable);
            assert_eq!((view.lines.len(), view.others, view.total), (0, None, counted(0, true)));
        }

        #[test]
        fn an_unreadable_folder_says_so_and_an_empty_one_says_it_is_empty() {
            let unreadable = breakdown_view(PanelId::Left, vec!["docs".to_owned()], &[], LevelState::Unreadable);
            assert_eq!(unreadable.note, Some(core_text(BREAKDOWN_UNREADABLE)));
            assert_eq!(view(&[]).note, Some(core_text(BREAKDOWN_EMPTY)));
        }

        #[test]
        fn a_folder_with_lines_or_being_listed_has_no_note() {
            assert_eq!(view(&[file("a", 1)]).note, None);
            let listing = breakdown_view(PanelId::Left, vec!["docs".to_owned()], &[], LevelState::Listing);
            assert_eq!(listing.note, None);
        }

        #[test]
        fn shares_of_an_empty_whole_are_zero() {
            let view = view(&[file("a", 0), file("b", 0), file("c", 0)]);
            assert_eq!(view.total, counted(0, false));
            assert!(view.lines.iter().all(|line| line.share == 0));
        }

        #[test]
        fn a_counting_line_keeps_the_total_counting_and_comes_last() {
            let view = view(&[folder("busy", SizeView::Counting), file("a", 1), folder("done", counted(0, false))]);
            assert_eq!(view.total, SizeView::Counting);
            let names: Vec<&str> = view.lines.iter().map(|line| line.name.as_str()).collect();
            assert_eq!(names, ["a", "done", "busy"]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn lines_are_largest_first_and_ties_go_by_name() {
            let view = view(&[file("b", 5), file("a", 5), file("c", 9)]);
            let order: Vec<(&str, u32)> = view.lines.iter().map(|line| (line.name.as_str(), line.line)).collect();
            assert_eq!(order, [("c", 2), ("a", 1), ("b", 0)]);
        }

        #[test]
        fn shares_are_per_mille_of_the_counted_whole_rounded() {
            let thirds = view(&[file("a", 1), file("b", 1), file("c", 1)]);
            assert!(thirds.lines.iter().all(|line| line.share == 333));
            let split = view(&[file("a", 2), file("b", 1)]);
            assert_eq!(split.lines.iter().map(|line| line.share).collect::<Vec<_>>(), [667, 333]);
        }

        #[test]
        fn a_partial_line_makes_the_total_partial() {
            let view = view(&[file("a", 10), folder("locked", counted(5, true))]);
            assert_eq!(view.total, counted(15, true));
        }

        #[test]
        fn past_five_hundred_lines_the_rest_is_one_others_line() {
            let items: Vec<BreakdownItem> = (0..502).map(|index| file(&format!("f{index:03}"), 1)).collect();
            let view = view(&items);
            let others = view.others.unwrap();
            assert_eq!((view.lines.len(), others.count, others.bytes, others.share), (500, 2, ByteSize::new(2), 4));
            assert_eq!(others.text, core_text(BREAKDOWN_OTHERS).with("count", TextArg::Count(2)));
        }

        #[test]
        fn the_title_names_the_last_segment() {
            let view =
                breakdown_view(PanelId::Left, vec!["docs".to_owned(), "inner".to_owned()], &[], LevelState::Listed);
            assert_eq!(view.title, core_text(BREAKDOWN_TITLE).with("name", TextArg::Text("inner".to_owned())));
        }

        #[test]
        fn requests_are_tagged_on_the_wire() {
            let forms = [
                (BreakdownRequest::Show { panel: PanelId::Left }, r#"{"kind":"show","panel":"left"}"#),
                (BreakdownRequest::Into { line: 3 }, r#"{"kind":"into","line":3}"#),
                (BreakdownRequest::Back, r#"{"kind":"back"}"#),
                (BreakdownRequest::Close, r#"{"kind":"close"}"#),
            ];
            for (request, json) in forms {
                assert_eq!(serde_json::to_string(&request).unwrap(), json);
                assert_eq!(serde_json::from_str::<BreakdownRequest>(json).unwrap(), request);
            }
        }

        #[test]
        fn the_view_is_camel_case_on_the_wire() {
            let json = serde_json::to_value(view(&[file("a", 1)])).unwrap();
            assert_eq!(json["panel"], "left");
            assert_eq!(json["segments"][0], "docs");
            assert_eq!(json["total"]["kind"], "counted");
            assert_eq!(json["lines"][0]["share"], 1000);
            assert!(json["others"].is_null());
            assert!(json["title"].is_object());
        }
    }
}
