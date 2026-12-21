use commander_core::{Dictionary, PanelId, PickerItemKind, PickerKind, PlaceState, Text, TextArg, TextKey};
use serde_json::json;

use super::{FilterRead, PickerItemRead, PickerRead, Words};

/// A small English: a plain text, a text with a name, and one with plural forms only.
fn words() -> Words {
    let english = r#"{
        "core.test.title": "Copy",
        "core.test.named": "“{name}” was skipped.",
        "core.test.items.one": "{count} item, {selected} selected",
        "core.test.items.other": "{count} items, {selected} selected"
    }"#;
    Words { dictionary: Dictionary::parse("core", english).unwrap() }
}

fn text(key: &str) -> Text {
    Text::new(TextKey::new(key).unwrap())
}

mod negative {
    use super::*;

    #[test]
    fn a_key_the_dictionary_lacks_is_its_key() {
        let words = words();

        assert_eq!(words.text(&text("core.test.missing")), "core.test.missing");
        assert_eq!(words.text(&text("core.test.missing").with("count", TextArg::Count(1))), "core.test.missing");
    }

    #[test]
    fn an_object_that_is_not_a_text_is_left_as_it_is() {
        let words = words();
        let value = json!({
            "key": "core.test.title",
            "args": {},
            "more": 1,
            "list": [{ "key": "Not a key", "args": {} }, { "key": "core.test.title", "args": [] }],
        });

        assert_eq!(words.value(value.clone()), value);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_panels_filter_is_read_in_its_own_words() {
        let filter = FilterRead { quick: Some("rep".to_owned()), mask: None, left_out: 12 };

        assert_eq!(serde_json::to_value(filter).unwrap(), json!({ "quick": "rep", "mask": null, "leftOut": 12 }));
    }

    #[test]
    fn a_picker_is_read_with_its_items_in_words() {
        let picker = PickerRead {
            kind: PickerKind::Places,
            panel: PanelId::Left,
            title: "Places".to_owned(),
            group: None,
            typed: "h".to_owned(),
            items: vec![PickerItemRead {
                label: "Home".to_owned(),
                detail: Some("~".to_owned()),
                letter: Some('h'),
                state: PlaceState::ZoneAbsent,
                kind: PickerItemKind::Place,
                current: true,
            }],
        };

        assert_eq!(
            serde_json::to_value(picker).unwrap(),
            json!({
                "kind": "places",
                "panel": "left",
                "title": "Places",
                "group": null,
                "typed": "h",
                "items": [{
                    "label": "Home",
                    "detail": "~",
                    "letter": "h",
                    "state": "zone-absent",
                    "kind": "place",
                    "current": true,
                }],
            })
        );
    }

    #[test]
    fn a_plural_key_takes_the_form_of_its_count() {
        let words = words();
        let items =
            |count| text("core.test.items").with("count", TextArg::Count(count)).with("selected", TextArg::Count(0));

        assert_eq!(words.text(&items(1)), "1 item, 0 selected");
        assert_eq!(words.text(&items(0)), "0 items, 0 selected");
        assert_eq!(words.text(&items(4)), "4 items, 0 selected");
    }

    #[test]
    fn a_plural_key_in_a_list_takes_the_form_of_its_count() {
        let words = words();
        let items = text("core.test.items").with("count", TextArg::Count(1)).with("selected", TextArg::Count(1));
        let named = text("core.test.named").with("name", TextArg::List(vec![items]));

        assert_eq!(words.text(&named), "“1 item, 1 selected” was skipped.");
    }

    #[test]
    fn the_texts_of_a_value_are_worded() {
        let words = words();
        let named = text("core.test.named").with("name", TextArg::Text("a.txt".to_owned()));
        let value = json!({
            "kind": "conflict",
            "title": serde_json::to_value(text("core.test.title")).unwrap(),
            "items": [serde_json::to_value(&named).unwrap(), 3],
        });

        assert_eq!(
            words.value(value),
            json!({ "kind": "conflict", "title": "Copy", "items": ["“a.txt” was skipped.", 3] })
        );
    }
}
