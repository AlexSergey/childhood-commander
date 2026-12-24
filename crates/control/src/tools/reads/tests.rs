use std::sync::Arc;

use commander_core::{
    Align, Block, BrowseView, Document, FactView, FindHow, FindQuery, FindState, FindView, HexBody, HexRow, Inline,
    LineEndings, OutlineItem, PanelId, TableBody, TableColumn, TableRow, Text, TextArg, TextBody, TextKey, TextRow,
    TreeBody, TreeKind, TreeRow, ViewerBody, ViewerId, ViewerMode, ViewerView,
};
use serde_json::{Value, json};

use super::viewer_of;
use crate::words::Words;

/// A word that stands in every place of a view an agent must not read.
const WORD: &str = "quokkazil";

const ENGLISH: &str = r#"{
    "core.test.note": "“{name}” is a link.",
    "core.test.failed": "Nothing is shown.",
    "core.test.said": "{word}"
}"#;

fn words() -> Words {
    Words::of_english(ENGLISH)
}

fn text(key: &str, name: &str, value: &str) -> Text {
    Text::new(TextKey::new(key).unwrap()).with(name, TextArg::Text(value.to_owned()))
}

/// A view whose name is `a.txt` and whose every other text is the word, but its note.
fn view(body: ViewerBody) -> ViewerView {
    let word = WORD.to_owned();
    ViewerView {
        viewer: ViewerId::new(7),
        panel: PanelId::Left,
        name: "a.txt".to_owned(),
        modes: vec![ViewerMode::Text, ViewerMode::Info],
        mode: ViewerMode::Text,
        facts: vec![FactView {
            label: text("core.test.said", "word", WORD),
            value: text("core.test.said", "word", WORD),
        }],
        body,
        notes: vec![text("core.test.note", "name", "a.txt")],
        browse: Some(BrowseView { at: 2, of: 3, marked: true }),
        find: Some(FindView {
            query: FindQuery { text: word, how: FindHow::Text, match_case: false, whole_words: false },
            state: FindState::Invalid { reason: text("core.test.said", "word", WORD) },
        }),
        said: Some(text("core.test.said", "word", WORD)),
        can_go_back: true,
        origin: ViewerId::new(7),
    }
}

/// One body of each kind that holds something, the word in every text of it.
fn bodies() -> Vec<ViewerBody> {
    let word = || WORD.to_owned();
    let address = || format!("view://localhost/{WORD}/a.txt");
    let inlines = || vec![Inline::Text { text: word() }];
    vec![
        ViewerBody::Opening,
        ViewerBody::Info { preview: Some(address()), quick_look: true },
        ViewerBody::Image { address: address(), width: Some(1), height: Some(1), next: Some(address()) },
        ViewerBody::Text(TextBody {
            rows: vec![TextRow { offset: 0, end: 9, text: word(), line: Some(1), marks: Vec::new(), start: None }],
            size: 9,
            anchor: 0,
            encoding: word(),
            guessed: false,
            endings: LineEndings::Lf,
            encodings: vec![word()],
            answers: 0,
            gone: 0,
            read: 0,
            language: Some(word()),
            whole: true,
        }),
        ViewerBody::Hex(HexBody {
            rows: vec![HexRow { offset: 0, bytes: WORD.as_bytes().to_vec(), text: word(), marks: Vec::new() }],
            size: 9,
            anchor: 0,
            answers: 0,
            gone: 0,
            read: 0,
        }),
        ViewerBody::Table(TableBody {
            columns: vec![TableColumn { name: word(), width: 9, numeric: false }],
            first: 0,
            rows: vec![TableRow { row: 0, cells: vec![word()], marked: false }],
            total: 1,
            sort: None,
            answers: 0,
            gone: 0,
            read: 0,
        }),
        ViewerBody::Tree(TreeBody {
            first: 0,
            rows: vec![TreeRow {
                node: 0,
                depth: 0,
                parent: None,
                at: 1,
                of: 1,
                name: Some(word()),
                value: word(),
                kind: TreeKind::Text,
                children: 0,
                open: false,
                marked: false,
            }],
            total: 1,
            folds: 0,
            answers: 0,
            gone: 0,
            read: 0,
        }),
        ViewerBody::Markdown {
            document: Arc::new(Document {
                front_matter: vec![[word(), word()]],
                blocks: vec![
                    Block::Paragraph { inlines: inlines() },
                    Block::Table { align: vec![Align::Centre], head: vec![inlines()], rows: vec![vec![inlines()]] },
                ],
                outline: vec![OutlineItem { level: 1, text: word(), block: 0 }],
                cut: false,
            }),
            read: 0,
        },
        ViewerBody::Html { address: address() },
    ]
}

fn read(view: &ViewerView) -> Value {
    serde_json::to_value(viewer_of(&words(), view)).unwrap()
}

/// What is read of `view(..)`, `failed` as given.
fn expected(failed: Option<&str>) -> Value {
    json!({
        "name": "a.txt",
        "mode": "text",
        "modes": ["text", "info"],
        "notes": ["“a.txt” is a link."],
        "failed": failed,
        "at": 2,
        "of": 3,
    })
}

mod negative {
    use super::*;

    #[test]
    fn viewer_of_takes_nothing_of_a_body() {
        for body in bodies() {
            let view = view(body);

            let read = read(&view);

            assert_eq!(read, expected(None), "{:?}", view.body);
            assert!(!read.to_string().contains(WORD), "{read}");
        }
    }

    #[test]
    fn a_file_that_is_no_picture_has_no_place() {
        let view = ViewerView { browse: None, ..view(ViewerBody::Opening) };

        let read = read(&view);

        assert_eq!((&read["at"], &read["of"]), (&Value::Null, &Value::Null));
    }
}

mod positive {
    use super::*;

    #[test]
    fn why_nothing_is_shown_is_told_in_words() {
        let reason = Text::new(TextKey::new("core.test.failed").unwrap());

        assert_eq!(read(&view(ViewerBody::Failed { reason })), expected(Some("Nothing is shown.")));
    }
}
