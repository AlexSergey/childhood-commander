//! The pickers: one overlay that lists the panel's history, the recent folders, the places or the favourites; what is
//! listed, its order, its letters and its filter are the core's.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::favourites::FavouriteId;
use crate::ids::{PanelId, PickerItemId};
use crate::names::search_key;
use crate::place::Place;
use crate::text::Text;
use crate::texts::{
    PICKER_FAVOURITES, PICKER_HISTORY, PICKER_PLACES, PICKER_RECENT, PLACE_APPLICATIONS, PLACE_DESKTOP,
    PLACE_DOCUMENTS, PLACE_DOWNLOADS, PLACE_HOME, PLACE_ROOT, core_text,
};

/// The most items a picker shows.
pub const PICKER_ITEMS: usize = 500;

/// The letters of the places' zones, in turn, the Mac's folders' own skipped.
pub const ZONE_LETTERS: &str = "abcefgijklmnqrstuvxyz";

/// Which list a picker shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PickerKind {
    /// The favourite folders: the top level, or a group's.
    Favourites,
    /// The panel's back and forward, one line of time.
    History,
    /// Both panels' folders, newest first.
    Recent,
    /// The zones, then the Mac's folders.
    Places,
}

impl PickerKind {
    /// The picker's title: `core.picker.<kind>`.
    pub fn title(self) -> Text {
        core_text(match self {
            Self::Favourites => PICKER_FAVOURITES,
            Self::History => PICKER_HISTORY,
            Self::Recent => PICKER_RECENT,
            Self::Places => PICKER_PLACES,
        })
    }
}

/// Where a pick opens its item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PickTarget {
    /// The picker's panel, made active.
    ThisPanel,
    /// The other panel; the active one stays.
    OtherPanel,
}

/// What `picker` does.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum PickerRequest {
    /// Opens `list` for `panel` (another picker open is closed).
    Open {
        /// The panel the picker is for.
        panel: PanelId,
        /// The list it shows.
        list: PickerKind,
    },
    /// The whole text typed. While nothing was typed before, one character that is an item's letter picks it for
    /// `target`; otherwise the items are filtered (a name or a detail holding the text, case folded).
    Typed {
        /// The text typed.
        text: String,
        /// Where a letter's item opens.
        target: PickTarget,
    },
    /// A group's items; `None`: back to the top level.
    Enter {
        /// The group.
        group: Option<PickerItemId>,
    },
    /// Opens an item shown.
    Pick {
        /// The item.
        item: PickerItemId,
        /// Where it opens.
        target: PickTarget,
    },
    /// Closes the picker.
    Close,
}

/// The open picker as the UI draws it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PickerView {
    /// Which list.
    pub kind: PickerKind,
    /// The panel it is for.
    pub panel: PanelId,
    /// `core.picker.<kind>`.
    pub title: Text,
    /// The group shown, its name; `None` at the top level.
    pub group: Option<String>,
    /// The group shown, its favourite's id, for the edits made in it; `None` at the top level.
    pub group_favourite: Option<FavouriteId>,
    /// The text typed.
    pub typed: String,
    /// After the filter, in order; at most `PICKER_ITEMS`.
    pub items: Vec<PickerItemView>,
    /// The favourites picker while its file may be written: the UI offers the edits.
    pub editable: bool,
}

/// One item of the open picker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PickerItemView {
    /// The item, valid while its picker is open.
    pub id: PickerItemId,
    /// What it is.
    pub kind: PickerItemKind,
    /// A folder's or a zone's name as `core.picker.name` (`{name}`), a place's own text (`core.place.<place>`).
    pub label: Text,
    /// Where it leads: `~/Documents/Work`, `/Library`, `STICK/Photos`; `None` for a zone and a group.
    pub detail: Option<String>,
    /// The letter that picks it.
    pub letter: Option<char>,
    /// Whether it can be opened now.
    pub state: PlaceState,
    /// The folder (a zone: the zone) the panel shows.
    pub current: bool,
    /// The favourite (or group) the item is, for the edits; `None` in the other lists.
    pub favourite: Option<FavouriteId>,
}

/// What a picker's item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PickerItemKind {
    /// A folder.
    Folder,
    /// A favourite of both panels.
    Both,
    /// A group of favourites: picked, it is entered.
    Group,
    /// A zone: opened as its tab is.
    Zone,
    /// A folder of the Mac's.
    Place,
}

/// Shown, never removed silently: `Missing` once a look found nothing at all there (`is_folder` answered
/// `NotFound`), `ZoneAbsent` while its zone is not listed or not mounted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum PlaceState {
    /// It can be opened.
    Here,
    /// Nothing is there now.
    Missing,
    /// Its zone is not here.
    ZoneAbsent,
}

impl Place {
    /// `core.place.<place>`.
    pub fn text(self) -> Text {
        core_text(match self {
            Self::Root => PLACE_ROOT,
            Self::Home => PLACE_HOME,
            Self::Desktop => PLACE_DESKTOP,
            Self::Documents => PLACE_DOCUMENTS,
            Self::Downloads => PLACE_DOWNLOADS,
            Self::Applications => PLACE_APPLICATIONS,
        })
    }

    /// The letter in the places list: `h`, `d`, `o`, `w`, `p`; none for `Root`.
    pub fn letter(self) -> Option<char> {
        match self {
            Self::Root => None,
            Self::Home => Some('h'),
            Self::Desktop => Some('d'),
            Self::Documents => Some('o'),
            Self::Downloads => Some('w'),
            Self::Applications => Some('p'),
        }
    }
}

/// Pure: whether an item named `name` with `detail` is kept by the typed `text` (folded, `search_key`; empty keeps
/// all).
pub fn picker_keeps(text: &str, name: &str, detail: Option<&str>) -> bool {
    let text = search_key(text);
    text.is_empty()
        || search_key(name).contains(&text)
        || detail.is_some_and(|detail| search_key(detail).contains(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn a_typed_text_held_by_no_name_keeps_nothing() {
            assert!(!picker_keeps("zz", "Documents", Some("~/Documents")));
            assert!(!picker_keeps("work", "Stick", None));
        }

        #[test]
        fn the_zone_letters_never_take_a_folders_letter() {
            let places = [Place::Home, Place::Desktop, Place::Documents, Place::Downloads, Place::Applications];
            for place in places {
                let letter = place.letter().unwrap();
                assert!(!ZONE_LETTERS.contains(letter), "{letter}");
            }
            assert_eq!(Place::Root.letter(), None);
            let mut letters: Vec<char> = ZONE_LETTERS.chars().collect();
            letters.dedup();
            assert_eq!(letters.len(), 21);
        }
    }

    mod positive {
        use super::*;
        use crate::text::TextArg;
        use crate::texts::PICKER_NAME;

        #[test]
        fn an_empty_text_keeps_all() {
            assert!(picker_keeps("", "Documents", None));
            assert!(picker_keeps("", "", Some("/Library")));
        }

        #[test]
        fn a_text_is_held_by_a_name_or_a_detail_case_folded() {
            assert!(picker_keeps("DOC", "Documents", None));
            assert!(picker_keeps("work", "Projects", Some("~/Documents/Work/Projects")));
            assert!(picker_keeps("Stick/", "Photos", Some("STICK/Photos")));
        }

        #[test]
        fn a_letter_with_a_mark_is_found_in_both_its_forms() {
            for (composed, apart) in
                [("\u{439}", "\u{438}\u{306}"), ("\u{451}", "\u{435}\u{308}"), ("\u{e9}", "e\u{301}")]
            {
                for (typed, there) in [(composed, apart), (apart, composed)] {
                    assert!(picker_keeps(typed, &format!("Ma{there}"), None), "{typed:?} in {there:?}");
                    assert!(picker_keeps(typed, "x", Some(&format!("~/Ma{there}"))), "{typed:?} in {there:?}");
                }
            }
        }

        #[test]
        fn the_requests_are_kebab_case_on_the_wire() {
            let open: PickerRequest =
                serde_json::from_str(r#"{"kind":"open","panel":"left","list":"places"}"#).unwrap();
            let pick: PickerRequest =
                serde_json::from_str(r#"{"kind":"pick","item":3,"target":"other-panel"}"#).unwrap();
            let typed: PickerRequest =
                serde_json::from_str(r#"{"kind":"typed","text":"h","target":"this-panel"}"#).unwrap();
            let enter: PickerRequest = serde_json::from_str(r#"{"kind":"enter","group":null}"#).unwrap();
            let close: PickerRequest = serde_json::from_str(r#"{"kind":"close"}"#).unwrap();

            assert_eq!(open, PickerRequest::Open { panel: PanelId::Left, list: PickerKind::Places });
            assert_eq!(pick, PickerRequest::Pick { item: PickerItemId::new(3), target: PickTarget::OtherPanel });
            assert_eq!(typed, PickerRequest::Typed { text: "h".to_owned(), target: PickTarget::ThisPanel });
            assert_eq!(enter, PickerRequest::Enter { group: None });
            assert_eq!(close, PickerRequest::Close);
        }

        #[test]
        fn the_view_is_camel_case() {
            let view = PickerView {
                kind: PickerKind::History,
                panel: PanelId::Right,
                title: PickerKind::History.title(),
                group: None,
                typed: "do".to_owned(),
                items: vec![PickerItemView {
                    id: PickerItemId::new(7),
                    kind: PickerItemKind::Folder,
                    label: core_text(PICKER_NAME).with("name", TextArg::Text("Documents".to_owned())),
                    detail: Some("~/Documents".to_owned()),
                    letter: Some('o'),
                    state: PlaceState::ZoneAbsent,
                    current: true,
                    favourite: Some(FavouriteId::new(4)),
                }],
                editable: false,
                group_favourite: Some(FavouriteId::new(2)),
            };

            let wire = serde_json::to_value(&view).unwrap();

            assert_eq!(wire["kind"], "history");
            assert_eq!(wire["panel"], "right");
            assert_eq!(wire["title"]["key"], "core.picker.history");
            assert_eq!(wire["group"], serde_json::Value::Null);
            assert_eq!(wire["typed"], "do");
            assert_eq!(wire["editable"], false);
            assert_eq!(wire["groupFavourite"], 2);
            let item = &wire["items"][0];
            assert_eq!(item["id"], 7);
            assert_eq!(item["kind"], "folder");
            assert_eq!(item["label"]["key"], "core.picker.name");
            assert_eq!(item["detail"], "~/Documents");
            assert_eq!(item["letter"], "o");
            assert_eq!(item["state"], "zone-absent");
            assert_eq!(item["current"], true);
            assert_eq!(item["favourite"], 4);
        }

        #[test]
        fn each_place_has_its_text() {
            assert_eq!(Place::Home.text().key().as_str(), "core.place.home");
            assert_eq!(Place::Root.text().key().as_str(), "core.place.root");
        }
    }
}
