use commander_core::{CancelToken, TreeKind};
use proptest::prelude::*;
use serde::de::IgnoredAny;
use serde_json::Value;

use super::{LOOK, Scanner};
use crate::tree::{NoTree, TREE_DEPTH, TREE_NODES, Tree};

fn read(text: &str) -> Result<Tree, NoTree> {
    Tree::json(text.to_owned(), &CancelToken::new())
}

/// The line of the fault; 0 for a text that is valid.
fn line_of_fault(text: &str) -> u64 {
    match read(text) {
        Ok(_) => 0,
        Err(NoTree::Invalid { line }) => line,
        Err(other) => unreachable!("{other:?}: {text:?}"),
    }
}

/// The names and the values in the order of the text.
fn texts(text: &str) -> Vec<(Option<String>, String)> {
    let tree = read(text).unwrap();
    let nodes = (0..tree.nodes()).filter_map(|node| tree.node(node, usize::MAX));
    nodes.map(|node| (node.name, node.value)).collect()
}

/// The value of a text alone, `written` between its quotes.
fn value(written: &str) -> String {
    texts(&format!("\"{written}\"")).remove(0).1
}

fn is_valid(text: &str) -> bool {
    serde_json::from_str::<IgnoredAny>(text).is_ok()
}

fn any_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        any::<f64>().prop_map(Value::from),
        any::<String>().prop_map(Value::from),
        "[\"\\\\/\u{0}-\u{1f}a😀]{0,6}".prop_map(Value::from),
    ];
    leaf.prop_recursive(6, 48, 6, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..6).prop_map(Value::from),
            prop::collection::btree_map(any::<String>(), inner, 0..6)
                .prop_map(|members| Value::Object(members.into_iter().collect())),
        ]
    })
}

mod negative {
    use super::*;

    #[test]
    fn each_of_these_is_refused_at_its_line() {
        let faults = [
            ("[1,]", 1),
            ("{\"a\":1,}", 1),
            ("{a:1}", 1),
            ("// x", 1),
            ("01", 1),
            ("\"\\x\"", 1),
            ("\"a\nb\"", 1),
            ("[1] [2]", 1),
            ("[1", 1),
            ("\"a", 1),
            ("nul", 1),
            ("", 1),
            (" \n ", 2),
            ("[\n1,\n]", 3),
            ("[\r\n1,\r\n\r\n]", 4),
            ("[\r1,\r]", 3),
            ("{\n\"a\": 1\n\"b\": 2}", 3),
            ("[1]\n\n x", 3),
            ("[1\n", 2),
            ("[1}", 1),
            ("{\"a\":1]", 1),
            ("{\"a\"}", 1),
            ("{\"a\",1}", 1),
            ("{1:1}", 1),
            ("[,1]", 1),
            ("[1 2]", 1),
            ("[:]", 1),
            ("]", 1),
            ("-", 1),
            ("+1", 1),
            ("-01", 1),
            (".5", 1),
            ("1.", 1),
            ("1.e2", 1),
            ("1e", 1),
            ("1e+", 1),
            ("0x1", 1),
            ("NaN", 1),
            ("True", 1),
            ("truex", 1),
            ("'a'", 1),
            ("\"\\u12g4\"", 1),
            ("\"\\u123\"", 1),
            ("\"\\u123é\"", 1),
            ("\"\\", 1),
            ("\"\t\"", 1),
            ("\u{feff}1", 1),
            ("\u{a0}1", 1),
        ];
        for (text, line) in faults {
            assert_eq!(line_of_fault(text), line, "{text:?}");
        }
    }

    #[test]
    fn level_513_is_refused() {
        let deep = usize::from(TREE_DEPTH) + 1;
        let nested = format!("{}{}", "[".repeat(deep), "]".repeat(deep));
        assert_eq!(read(&nested).err(), Some(NoTree::TooDeep));

        let mixed = format!("{}{{}}{}", "{\"a\":".repeat(deep - 1), "}".repeat(deep - 1));
        assert_eq!(read(&mixed).err(), Some(NoTree::TooDeep));
    }

    #[test]
    fn ten_million_open_brackets_are_refused_at_once() {
        assert_eq!(read(&"[".repeat(10_000_000)).err(), Some(NoTree::TooDeep));

        // What comes after the 513th is wrong, and was not looked at.
        let wrong = format!("{}\u{1}", "[".repeat(usize::from(TREE_DEPTH) + 1));
        assert_eq!(read(&wrong).err(), Some(NoTree::TooDeep));
    }

    #[test]
    fn a_node_above_the_limit_is_refused() {
        let items = |count: u32| format!("[{}0]", "0,".repeat(count as usize - 1));
        assert_eq!(read(&items(TREE_NODES - 1)).unwrap().nodes(), TREE_NODES);

        assert_eq!(read(&items(TREE_NODES)).err(), Some(NoTree::TooManyNodes));
    }

    #[test]
    fn a_cancelled_read_ends() {
        let cancel = CancelToken::new();
        cancel.cancel();

        assert_eq!(Tree::json("[1]".to_owned(), &cancel).err(), Some(NoTree::Cancelled));
    }

    #[test]
    fn a_read_that_is_cancelled_within_a_value_ends_there() {
        for (text, read) in [
            (format!("\"{}\"", "a".repeat(3 * LOOK)), (|scanner| scanner.string().map(drop)) as Read),
            ("1".repeat(3 * LOOK), |scanner| scanner.number()),
            (" ".repeat(3 * LOOK), |scanner| scanner.white_space()),
        ] {
            let cancel = CancelToken::new();
            let mut scanner = Scanner { text: &text, at: 0, look_at: 0, cancel: &cancel };
            scanner.look().unwrap();
            cancel.cancel();

            assert_eq!(read(&mut scanner), Err(NoTree::Cancelled));
            assert_eq!(scanner.at, LOOK);
        }
    }

    type Read = fn(&mut Scanner<'_>) -> Result<(), NoTree>;

    proptest! {
        #[test]
        fn any_text_is_valid_here_exactly_when_the_oracle_says_so(
            value in any_value(),
            is_pretty in any::<bool>(),
            at in any::<prop::sample::Index>(),
            change in 0..3,
            byte in prop::sample::select(b"[]{},:\"\\ \n\r\tu01-+.eEtfn\x01\x7f".to_vec()),
        ) {
            let text = if is_pretty { serde_json::to_vec_pretty(&value) } else { serde_json::to_vec(&value) };
            let mut text = text.unwrap();
            let at = at.index(text.len());
            match change {
                0 => drop(text.remove(at)),
                1 => text.insert(at, text[at]),
                _ => text[at] = byte,
            }
            if let Ok(text) = String::from_utf8(text) {
                prop_assert_eq!(read(&text).is_ok(), is_valid(&text), "{:?}", text);
            }
        }

        #[test]
        fn any_escapes_are_valid_here_exactly_when_the_oracle_says_so(
            written in "(\\\\u[dD][89a-fA-F][0-9a-f]{2}|\\\\u[0-9a-fA-F]{3,4}|\\\\[\"\\\\/bfnrtux0]|[a\u{7f}é😀\"])*",
        ) {
            let text = format!("[\"{written}\"]");
            prop_assert_eq!(read(&text).is_ok(), is_valid(&text), "{:?}", text);
            // What the oracle reads as a text is the same text here; it reads no half of a pair.
            if let Ok([oracle]) = serde_json::from_str::<[String; 1]>(&text) {
                prop_assert_eq!(&texts(&text)[1].1, &oracle);
            }
        }

        #[test]
        fn any_letters_are_valid_here_exactly_when_the_oracle_says_so(text in "[\\[\\]{},:\"0-1\\-.e nul\n]{0,12}") {
            prop_assert_eq!(read(&text).is_ok(), is_valid(&text), "{:?}", text);
        }
    }
}

mod positive {
    use super::*;

    /// What the nodes of `value` are, in the order of the text: depth, name, value, kind and children.
    fn nodes_of(value: &Value, depth: u16, name: Option<String>, into: &mut Vec<Seen>) {
        let (text, kind, children) = match value {
            Value::Null => ("null".to_owned(), TreeKind::Null, 0),
            Value::Bool(flag) => (flag.to_string(), TreeKind::Flag, 0),
            Value::Number(number) => (number.to_string(), TreeKind::Number, 0),
            Value::String(text) => (text.clone(), TreeKind::Text, 0),
            Value::Array(items) => (String::new(), TreeKind::Array, items.len()),
            Value::Object(members) => (String::new(), TreeKind::Object, members.len()),
        };
        into.push((depth, name, text, kind, u32::try_from(children).unwrap()));
        match value {
            Value::Array(items) => {
                for (place, item) in items.iter().enumerate() {
                    nodes_of(item, depth + 1, Some(place.to_string()), into);
                }
            }
            Value::Object(members) => {
                for (name, member) in members {
                    nodes_of(member, depth + 1, Some(name.clone()), into);
                }
            }
            _ => {}
        }
    }

    type Seen = (u16, Option<String>, String, TreeKind, u32);

    proptest! {
        #[test]
        fn any_value_is_read_as_the_oracle_reads_it(value in any_value(), is_pretty in any::<bool>()) {
            let text = if is_pretty { serde_json::to_string_pretty(&value) } else { serde_json::to_string(&value) };
            let tree = read(&text.unwrap()).unwrap();
            let read: Vec<Seen> = (0..tree.nodes())
                .filter_map(|node| tree.node(node, usize::MAX))
                .map(|node| (node.depth, node.name, node.value, node.kind, node.children))
                .collect();
            let mut expected = Vec::new();
            nodes_of(&value, 0, None, &mut expected);

            prop_assert_eq!(read, expected);
        }
    }

    #[test]
    fn level_512_is_read() {
        let deep = usize::from(TREE_DEPTH);
        let tree = read(&format!("{}7{}", "[".repeat(deep), "]".repeat(deep))).unwrap();

        let last = tree.node(tree.nodes() - 1, usize::MAX).unwrap();
        assert_eq!((tree.nodes(), last.depth, last.value.as_str()), (513, 512, "7"));
    }

    #[test]
    fn keeps_the_order_and_the_duplicates() {
        let names: Vec<_> = texts(r#"{"b":1,"a":2,"b":3}"#).into_iter().skip(1).collect();

        let expected = [("b", "1"), ("a", "2"), ("b", "3")];
        assert_eq!(names, expected.map(|(name, value)| (Some(name.to_owned()), value.to_owned())));
    }

    #[test]
    fn keeps_a_number_as_it_is_written() {
        for number in ["1.0", "1e999", "-0", "1E+2", "0.10", "1234567890123456789012345678901234567890"] {
            assert_eq!(texts(number), [(None, number.to_owned())]);
        }
    }

    #[test]
    fn reads_every_escape() {
        assert_eq!(value(r#"\"\\\/\b\f\n\r\t"#), "\"\\/\u{8}\u{c}\n\r\t");
        assert_eq!(value(r"\u0041\u00e9\u00E9\u6f22\ud83d\ude00\u0000"), "Aéé漢😀\u{0}");
        assert_eq!(texts(r#"{"\u0061\n":1}"#)[1].0.as_deref(), Some("a\n"));
    }

    #[test]
    fn half_a_pair_is_the_replacement_character() {
        let halves = [
            (r"\ud83d", "\u{fffd}"),
            (r"\ude00", "\u{fffd}"),
            (r"\ude00\ud83d", "\u{fffd}\u{fffd}"),
            (r"\ud83dx", "\u{fffd}x"),
            (r"\ud83d\n", "\u{fffd}\n"),
            (r"\ud83d\u0041", "\u{fffd}A"),
            (r"\ud83d\ud83d\ude00", "\u{fffd}😀"),
        ];
        for (written, expected) in halves {
            assert_eq!(value(written), expected, "{written}");
        }
    }

    #[test]
    fn white_space_about_a_value_is_no_part_of_it() {
        let tree = read(" \t\r\n{ \"a\" : [ 1 , true ] } \n").unwrap();

        assert_eq!(tree.source(1), Some("[ 1 , true ]"));
        assert_eq!(tree.source(3), Some("true"));
    }
}
