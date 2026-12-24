//! A document as the UI draws it: typed nodes, never markup. A file is untrusted, so there is no variant that holds HTML.

use std::fmt;

use serde::Serialize;
use ts_rs::TS;

/// A Markdown file read into blocks.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// The names and values between the `---` at its start.
    pub front_matter: Vec<[String; 2]>,
    /// The blocks from the top.
    pub blocks: Vec<Block>,
    /// The headings in their order.
    pub outline: Vec<OutlineItem>,
    /// Whether the file has more than is here.
    pub cut: bool,
}

/// A heading: its level, its text without styles, and the place of its block among `Document::blocks`: a heading inside
/// a quote or a list has the place of that block.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OutlineItem {
    /// From 1 to 6.
    pub level: u8,
    /// Its text without styles.
    pub text: String,
    /// The place of the block it is in.
    pub block: u32,
}

/// A part of a document that stands on its own.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Block {
    /// A heading.
    Heading {
        /// From 1 to 6.
        level: u8,
        /// What it says.
        inlines: Vec<Inline>,
        /// The name a link of the document goes to it by; no other heading has it.
        anchor: String,
    },
    /// A paragraph.
    Paragraph {
        /// What it says.
        inlines: Vec<Inline>,
    },
    /// A quote.
    Quote {
        /// What is quoted.
        blocks: Vec<Block>,
    },
    /// A list.
    List {
        /// The number of its first item; `None` for a list without numbers.
        #[ts(type = "number | null")]
        start: Option<u64>,
        /// Its items.
        items: Vec<DocumentItem>,
    },
    /// A block of code.
    Code {
        /// The word after its fence.
        language: Option<String>,
        /// The code without its last line end.
        text: String,
    },
    /// A table.
    Table {
        /// How each column is aligned.
        align: Vec<Align>,
        /// The cells of its head.
        head: Vec<Vec<Inline>>,
        /// The cells of each row.
        rows: Vec<Vec<Vec<Inline>>>,
    },
    /// The text of a footnote.
    Footnote {
        /// The name its marks have.
        label: String,
        /// What it says.
        blocks: Vec<Block>,
    },
    /// Blocks that open by a press.
    Details {
        /// What is shown while they are closed.
        summary: Vec<Inline>,
        /// What opens.
        blocks: Vec<Block>,
    },
    /// A line across the page.
    Rule,
}

/// An item of a list.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DocumentItem {
    /// Whether the task is done; `None` for an item that is no task.
    pub task: Option<bool>,
    /// What it says.
    pub blocks: Vec<Block>,
}

/// How a column of a table is aligned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Align {
    /// As the language is written.
    None,
    /// To the left.
    Left,
    /// To the middle.
    Centre,
    /// To the right.
    Right,
}

/// A part of a line.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Inline {
    /// Plain text, markup in it included.
    Text {
        /// As it is shown.
        text: String,
    },
    /// Code.
    Code {
        /// As it is shown.
        text: String,
    },
    /// The line ends here.
    Break,
    /// A text with a style.
    Styled {
        /// Its style.
        style: InlineStyle,
        /// What has it.
        inlines: Vec<Inline>,
    },
    /// A link; its address stays in the engine.
    Link {
        /// Its number, by which it is followed.
        link: u32,
        /// The anchor of a link into this very document; the engine sets it.
        here: Option<String>,
        /// What it says.
        inlines: Vec<Inline>,
    },
    /// A picture.
    Image {
        /// The address the web view loads it from; `None` for one that is not shown.
        address: Option<String>,
        /// What it shows, in words.
        alt: String,
    },
    /// The mark of a footnote.
    FootnoteRef {
        /// The name of the footnote.
        label: String,
    },
}

/// A style of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum InlineStyle {
    /// Strong.
    Strong,
    /// Emphasised.
    Emphasis,
    /// Struck through.
    Strikethrough,
    /// Lowered.
    Sub,
    /// Raised.
    Sup,
    /// A key of the keyboard.
    Key,
}

/// Prints how large it is, never a word of it.
impl fmt::Debug for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Document")
            .field("front_matter", &self.front_matter.len())
            .field("blocks", &self.blocks.len())
            .field("outline", &self.outline.len())
            .field("cut", &self.cut)
            .finish()
    }
}

/// Prints the length of the text, never the text.
impl fmt::Debug for OutlineItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OutlineItem")
            .field("level", &self.level)
            .field("text", &self.text.len())
            .field("block", &self.block)
            .finish()
    }
}

/// Prints the kind and sizes, never what it says.
impl fmt::Debug for Block {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Heading { level, inlines, anchor } => f
                .debug_struct("Heading")
                .field("level", level)
                .field("inlines", &inlines.len())
                .field("anchor", &anchor.len())
                .finish(),
            Self::Paragraph { inlines } => f.debug_struct("Paragraph").field("inlines", &inlines.len()).finish(),
            Self::Quote { blocks } => f.debug_struct("Quote").field("blocks", &blocks.len()).finish(),
            Self::List { start, items } => {
                f.debug_struct("List").field("start", start).field("items", &items.len()).finish()
            }
            Self::Code { language, text } => f
                .debug_struct("Code")
                .field("language", &language.as_ref().map(String::len))
                .field("text", &text.len())
                .finish(),
            Self::Table { align, head, rows } => f
                .debug_struct("Table")
                .field("align", &align.len())
                .field("head", &head.len())
                .field("rows", &rows.len())
                .finish(),
            Self::Footnote { label, blocks } => {
                f.debug_struct("Footnote").field("label", &label.len()).field("blocks", &blocks.len()).finish()
            }
            Self::Details { summary, blocks } => {
                f.debug_struct("Details").field("summary", &summary.len()).field("blocks", &blocks.len()).finish()
            }
            Self::Rule => f.write_str("Rule"),
        }
    }
}

/// Prints how many blocks it has, never one of them.
impl fmt::Debug for DocumentItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DocumentItem").field("task", &self.task).field("blocks", &self.blocks.len()).finish()
    }
}

/// Prints the kind and sizes: never a text, nor an address, which holds its session's token.
impl fmt::Debug for Inline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text { text } => f.debug_struct("Text").field("text", &text.len()).finish(),
            Self::Code { text } => f.debug_struct("Code").field("text", &text.len()).finish(),
            Self::Break => f.write_str("Break"),
            Self::Styled { style, inlines } => {
                f.debug_struct("Styled").field("style", style).field("inlines", &inlines.len()).finish()
            }
            Self::Link { link, here, inlines } => f
                .debug_struct("Link")
                .field("link", link)
                .field("here", &here.is_some())
                .field("inlines", &inlines.len())
                .finish(),
            Self::Image { address, alt } => {
                f.debug_struct("Image").field("address", &address.is_some()).field("alt", &alt.len()).finish()
            }
            Self::FootnoteRef { label } => f.debug_struct("FootnoteRef").field("label", &label.len()).finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Vec<Inline> {
        vec![Inline::Text { text: text.to_owned() }]
    }

    fn paragraph(said: &str) -> Vec<Block> {
        vec![Block::Paragraph { inlines: text(said) }]
    }

    /// One of each variant of `Inline`, `word` in every text.
    fn inlines(word: &str) -> Vec<Inline> {
        let word = word.to_owned();
        vec![
            Inline::Text { text: word.clone() },
            Inline::Code { text: word.clone() },
            Inline::Break,
            Inline::Styled { style: InlineStyle::Key, inlines: text(&word) },
            Inline::Link { link: 3, here: Some(word.clone()), inlines: text(&word) },
            Inline::Image { address: Some(word.clone()), alt: word.clone() },
            Inline::FootnoteRef { label: word },
        ]
    }

    /// One of each variant of `Block`, `word` in every text.
    fn blocks(word: &str) -> Vec<Block> {
        let owned = word.to_owned();
        vec![
            Block::Heading { level: 2, inlines: text(word), anchor: owned.clone() },
            Block::Paragraph { inlines: text(word) },
            Block::Quote { blocks: paragraph(word) },
            Block::List { start: Some(7), items: vec![DocumentItem { task: Some(true), blocks: paragraph(word) }] },
            Block::Code { language: Some(owned.clone()), text: owned.clone() },
            Block::Table { align: vec![Align::Centre], head: vec![text(word)], rows: vec![vec![text(word)]] },
            Block::Footnote { label: owned, blocks: paragraph(word) },
            Block::Details { summary: text(word), blocks: paragraph(word) },
            Block::Rule,
        ]
    }

    fn document(word: &str) -> Document {
        Document {
            front_matter: vec![[word.to_owned(), word.to_owned()]],
            blocks: blocks(word),
            outline: vec![OutlineItem { level: 2, text: word.to_owned(), block: 0 }],
            cut: true,
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_document_never_prints_what_it_holds() {
            let document = document("secret");

            assert_eq!(format!("{document:?}"), "Document { front_matter: 1, blocks: 9, outline: 1, cut: true }");
            assert_eq!(format!("{:?}", document.outline), "[OutlineItem { level: 2, text: 6, block: 0 }]");
            assert_eq!(
                format!("{:?}", document.blocks),
                "[Heading { level: 2, inlines: 1, anchor: 6 }, Paragraph { inlines: 1 }, Quote { blocks: 1 }, \
                 List { start: Some(7), items: 1 }, Code { language: Some(6), text: 6 }, \
                 Table { align: 1, head: 1, rows: 1 }, Footnote { label: 6, blocks: 1 }, \
                 Details { summary: 1, blocks: 1 }, Rule]"
            );
            assert_eq!(
                format!("{:?}", DocumentItem { task: Some(true), blocks: paragraph("secret") }),
                "DocumentItem { task: Some(true), blocks: 1 }"
            );
        }

        #[test]
        fn a_part_of_a_line_never_prints_what_it_holds() {
            assert_eq!(
                format!("{:?}", inlines("secret")),
                "[Text { text: 6 }, Code { text: 6 }, Break, Styled { style: Key, inlines: 1 }, \
                 Link { link: 3, here: true, inlines: 1 }, Image { address: true, alt: 6 }, FootnoteRef { label: 6 }]"
            );
        }
    }

    mod positive {
        use serde_json::json;

        use super::*;

        #[test]
        fn a_document_is_tagged() {
            let said = json!([{ "kind": "text", "text": "a" }]);
            let paragraph = json!([{ "kind": "paragraph", "inlines": said }]);

            assert_eq!(
                serde_json::to_value(document("a")).unwrap(),
                json!({
                    "frontMatter": [["a", "a"]],
                    "blocks": [
                        { "kind": "heading", "level": 2, "inlines": said, "anchor": "a" },
                        { "kind": "paragraph", "inlines": said },
                        { "kind": "quote", "blocks": paragraph },
                        { "kind": "list", "start": 7, "items": [{ "task": true, "blocks": paragraph }] },
                        { "kind": "code", "language": "a", "text": "a" },
                        { "kind": "table", "align": ["centre"], "head": [said], "rows": [[said]] },
                        { "kind": "footnote", "label": "a", "blocks": paragraph },
                        { "kind": "details", "summary": said, "blocks": paragraph },
                        { "kind": "rule" },
                    ],
                    "outline": [{ "level": 2, "text": "a", "block": 0 }],
                    "cut": true,
                })
            );
            assert_eq!(
                serde_json::to_value(inlines("a")).unwrap(),
                json!([
                    { "kind": "text", "text": "a" },
                    { "kind": "code", "text": "a" },
                    { "kind": "break" },
                    { "kind": "styled", "style": "key", "inlines": said },
                    { "kind": "link", "link": 3, "here": "a", "inlines": said },
                    { "kind": "image", "address": "a", "alt": "a" },
                    { "kind": "footnote-ref", "label": "a" },
                ])
            );
        }
    }
}
