use commander_core::CancelToken;

use super::*;

/// 0 the root, 1 `a`, 2 and 3 its items, 4 `b`, 5 its member `c`, 6 the item in it, 7 `d`.
const TEXT: &str = r#"{"a": [1, 2], "b": {"c": [ "x" ]}, "d": 4.0}"#;

fn read(text: &str) -> Tree {
    Tree::json(text.to_owned(), &CancelToken::new()).unwrap()
}

fn shown(tree: &Tree) -> Vec<u32> {
    (0..tree.shown()).filter_map(|at| tree.node_at(at)).collect()
}

mod negative {
    use super::*;

    #[test]
    fn a_leaf_does_not_fold() {
        let mut tree = read(r#"{"a": 1, "b": [], "c": {}}"#);

        for node in 1..4 {
            assert!(!tree.fold(node, true), "{node}");
            assert_eq!((tree.is_open(node), tree.node(node, 9).unwrap().open), (None, false), "{node}");
        }
        assert_eq!(shown(&tree), [0, 1, 2, 3]);
        let mut empty = read("[]");
        assert_eq!((empty.fold(0, false), empty.shown()), (false, 1));
    }

    #[test]
    fn a_node_that_is_not_there_is_none() {
        let mut tree = read(TEXT);
        let before = shown(&tree);

        for node in [8, u32::MAX] {
            assert_eq!((tree.node(node, 9), tree.source(node), tree.place_of(node)), (None, None, None));
            assert!(!tree.fold(node, true));
            tree.reveal(node);
        }
        assert_eq!((tree.node_at(4), tree.node_at(u32::MAX)), (None, None));
        assert_eq!(shown(&tree), before);
    }

    #[test]
    fn a_folded_node_has_no_place() {
        let tree = read(TEXT);

        assert_eq!((tree.place_of(4), tree.place_of(5), tree.place_of(6)), (Some(2), None, None));
        assert_eq!((4..8).map(|node| tree.nearest_place(node)).collect::<Vec<_>>(), [2, 2, 2, 3]);
    }

    #[test]
    fn the_deepest_tree_is_dropped() {
        let deep = usize::from(TREE_DEPTH);
        let mut tree = read(&format!("{}{}", "[".repeat(deep), "]".repeat(deep)));
        tree.reveal(511);
        assert_eq!(tree.shown(), 512);

        drop(tree.clone());
        drop(tree);
    }

    #[test]
    fn nothing_of_the_file_is_printed() {
        let tree = read(r#"{"secret": "secret"}"#);

        assert_eq!(format!("{tree:?}"), "Tree { nodes: 2, shown: 2, .. }");
        assert_eq!(
            format!("{:?}", tree.node(1, 99).unwrap()),
            "TreeNode { depth: 1, name: Some(6), value: 6, kind: Text, children: 0, open: false, .. }"
        );
    }

    #[test]
    fn a_long_text_is_read_no_further_than_asked() {
        let tree = read(&format!(r#"{{"{0}": "{0}"}}"#, r"\u00e9".repeat(9)));

        let node = tree.node(1, 4).unwrap();

        assert_eq!((node.name.as_deref(), node.value.as_str()), (Some("éééé"), "éééé"));
        assert_eq!(tree.texts(1, &CancelToken::new()), ["ééééééééé"; 2]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_root_alone_is_open_at_first() {
        let tree = read(TEXT);

        assert_eq!((tree.nodes(), shown(&tree)), (8, vec![0, 1, 4, 7]));
        let open: Vec<bool> = (0..8).map(|node| tree.node(node, 9).unwrap().open).collect();
        assert_eq!(open, [true, false, false, false, false, false, false, false]);
    }

    #[test]
    fn a_node_knows_where_it_is() {
        let tree = read(TEXT);
        let places: Vec<_> =
            (0..8).filter_map(|node| tree.node(node, 9)).map(|node| (node.parent, node.place, node.siblings)).collect();

        assert_eq!(
            places,
            [
                (None, 0, 1),
                (Some(0), 0, 3),
                (Some(1), 0, 2),
                (Some(1), 1, 2),
                (Some(0), 1, 3),
                (Some(4), 0, 1),
                (Some(5), 0, 1),
                (Some(0), 2, 3),
            ]
        );
    }

    #[test]
    fn folding_hides_all_below() {
        let mut tree = read(TEXT);
        assert!(tree.fold(4, true) && tree.fold(5, true));
        assert_eq!(shown(&tree), [0, 1, 4, 5, 6, 7]);

        assert!(tree.fold(4, false));
        assert_eq!(shown(&tree), [0, 1, 4, 7]);
        assert!(tree.fold(0, false));

        assert_eq!(shown(&tree), [0]);
    }

    #[test]
    fn a_branch_opened_again_is_as_it_was() {
        let mut tree = read(TEXT);
        tree.fold(4, true);
        tree.fold(5, true);
        let before = shown(&tree);

        tree.fold(4, false);
        tree.fold(4, true);

        assert_eq!(shown(&tree), before);
    }

    #[test]
    fn a_clone_folds_by_itself() {
        let tree = read(TEXT);
        let mut other = tree.clone();

        other.fold(1, true);

        assert_eq!((tree.shown(), other.shown()), (4, 6));
    }

    #[test]
    fn reveal_opens_every_node_above() {
        let mut tree = read(TEXT);
        tree.fold(0, false);

        tree.reveal(6);

        assert_eq!((shown(&tree), tree.place_of(6)), (vec![0, 1, 4, 5, 6, 7], Some(4)));
        // The node itself stays as it was.
        tree.reveal(1);
        assert_eq!(tree.is_open(1), Some(false));
    }

    #[test]
    fn source_is_the_file_s_own_text() {
        let tree = read(TEXT);

        assert_eq!(tree.source(0), Some(TEXT));
        assert_eq!((tree.source(1), tree.source(4)), (Some("[1, 2]"), Some(r#"{"c": [ "x" ]}"#)));
        assert_eq!((tree.source(6), tree.source(7)), (Some("\"x\""), Some("4.0")));
    }
}

type Named = (&'static str, fn() -> String);

#[test]
#[ignore = "a measurement, run by hand in release: the peak of each alone tells what it takes"]
fn measures_hostile_texts() {
    let only = std::env::var("ONLY").unwrap_or_default();
    let texts: [Named; 6] = [
        ("nodes", || format!("[{}0]", "0,".repeat(TREE_NODES as usize - 2))),
        ("branches", || format!("[{}0]", "[0],".repeat(TREE_NODES as usize / 2 - 1))),
        ("brackets", || "[".repeat(50_000_000)),
        ("name", || format!("{{\"{}\":1}}", "n".repeat(49_000_000))),
        ("escapes", || format!("[\"{}\"]", r"\u00e9".repeat(8_000_000))),
        ("lines", || format!("[{}", "\n".repeat(50_000_000))),
    ];
    for (name, text) in texts.into_iter().filter(|(name, _)| only.is_empty() || *name == only) {
        let text = text();
        let bytes = text.len();
        let started = std::time::Instant::now();
        let tree = Tree::json(text, &CancelToken::new());
        println!("{name}, {bytes} bytes: {:?} in {:?}", tree.as_ref().map(Tree::nodes), started.elapsed());
        let Ok(mut tree) = tree else { continue };
        let last = tree.nodes() - 1;
        let started = std::time::Instant::now();
        tree.fold(0, false);
        tree.reveal(last);
        println!("  folded and revealed in {:?}", started.elapsed());
        let started = std::time::Instant::now();
        let characters: usize =
            (0..=last).flat_map(|node| tree.texts(node, &CancelToken::new())).map(|text| text.len()).sum();
        println!("  every text, {characters} bytes, in {:?}", started.elapsed());
        let started = std::time::Instant::now();
        assert!(tree.node(last, 1025).is_some());
        println!("  a node cut in {:?}", started.elapsed());
        let started = std::time::Instant::now();
        assert_eq!(tree.clone().shown(), tree.shown());
        println!("  cloned in {:?}", started.elapsed());
    }
}
