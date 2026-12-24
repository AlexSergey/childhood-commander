use std::collections::BTreeSet;
use std::path::Path;

use commander_markdown::read_markdown;
use serde_json::{Value, json};

mod positive {
    use super::*;

    /// Every kind of a block and of an inline, every style and every alignment, as the wire names them.
    const NAMES: [&str; 26] = [
        "align:centre",
        "align:left",
        "align:none",
        "align:right",
        "kind:break",
        "kind:code",
        "kind:details",
        "kind:footnote",
        "kind:footnote-ref",
        "kind:heading",
        "kind:image",
        "kind:link",
        "kind:list",
        "kind:paragraph",
        "kind:quote",
        "kind:rule",
        "kind:styled",
        "kind:table",
        "kind:text",
        "style:emphasis",
        "style:key",
        "style:strikethrough",
        "style:strong",
        "style:sub",
        "style:sup",
        "text of a line:code",
    ];

    /// Adds the names in `value` to `names`. A `code` without a language is an inline: the two share their kind.
    fn collect(value: &Value, names: &mut BTreeSet<String>) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| collect(item, names)),
            Value::Object(members) => {
                for (key, member) in members {
                    match (key.as_str(), member) {
                        ("kind" | "style", Value::String(name)) => {
                            names.insert(format!("{key}:{name}"));
                        }
                        ("align", Value::Array(align)) => {
                            names.extend(align.iter().map(|name| format!("align:{}", name.as_str().unwrap())));
                        }
                        _ => collect(member, names),
                    }
                }
                if members.get("kind") == Some(&json!("code")) && !members.contains_key("language") {
                    names.insert("text of a line:code".to_owned());
                }
            }
            _ => {}
        }
    }

    #[test]
    fn every_construct_is_as_the_golden() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/viewer/markdown");
        let read = read_markdown(&std::fs::read_to_string(folder.join("every-construct.md")).unwrap());
        let written = json!({ "document": read.document, "images": read.images, "links": read.links });
        let actual = format!("{}\n", serde_json::to_string_pretty(&written).unwrap());
        let golden = folder.join("every-construct.json");
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(&golden, &actual).unwrap();
        }

        assert_eq!(actual, std::fs::read_to_string(&golden).unwrap());
        let mut names = BTreeSet::new();
        collect(&written, &mut names);
        assert_eq!(names.into_iter().collect::<Vec<_>>(), NAMES);
    }
}
