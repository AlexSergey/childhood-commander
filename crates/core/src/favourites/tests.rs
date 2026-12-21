use super::*;
use crate::answer::AnswerKey;
use crate::form::{AnswerError, FieldAnswer, FieldValue, FieldViewKind, TextRange};
use crate::ids::{PanelId, QuestionId};
use crate::question::QuestionBody;
use crate::zone::ZoneKey;

const ONE: &str = "6F9619FF-8B86-D011-B42D-00C04FC964FF";
const OTHER: &str = "0E984725-C51C-4BF4-9960-E1C80E27ABA0";

fn kept(path: &str) -> KeptFolder {
    KeptFolder { zone: ZoneKey::new("/"), volume: None, path: path.into() }
}

fn on_stick(volume: &str, path: &str) -> KeptFolder {
    KeptFolder { zone: ZoneKey::new("/Volumes/STICK"), volume: Some(volume.to_owned()), path: path.into() }
}

fn one(path: &str) -> FavouritePlace {
    FavouritePlace::One(kept(path))
}

fn id(number: u32) -> FavouriteId {
    FavouriteId::new(number)
}

fn folder(number: u32, name: &str, letter: Option<char>, place: FavouritePlace) -> Favourite {
    Favourite { id: id(number), name: name.to_owned(), letter, place }
}

/// `Projects` (1, `p`) and the group `Work` (2, `w`) holding `Papers` (3, `p`).
fn sample() -> Favourites {
    let mut list = Favourites::default();
    list.add("Projects", one("/p"), None).unwrap();
    let work = list.group("Work").unwrap();
    list.add("Papers", one("/w/papers"), Some(work)).unwrap();
    list
}

fn top_ids(list: &Favourites) -> Vec<u32> {
    list.items().iter().map(|item| item.id().get()).collect()
}

fn group_items(list: &Favourites, group: u32) -> Vec<u32> {
    list.items()
        .iter()
        .find_map(|item| match item {
            FavouriteItem::Group { id, items, .. } if id.get() == group => {
                Some(items.iter().map(|favourite| favourite.id.get()).collect())
            }
            _ => None,
        })
        .unwrap_or_default()
}

mod negative {
    use super::*;

    #[test]
    fn an_empty_name_is_refused() {
        let mut list = sample();
        assert_eq!(list.add("", one("/a"), None), Err(FavouriteProblem::EmptyName));
        assert_eq!(list.add("  \t ", one("/a"), None), Err(FavouriteProblem::EmptyName));
        assert_eq!(list.group(" "), Err(FavouriteProblem::EmptyName));
        assert_eq!(list.rename(id(1), "   "), Err(FavouriteProblem::EmptyName));
    }

    #[test]
    fn a_name_past_255_characters_is_refused() {
        let mut list = Favourites::default();
        let long = "é".repeat(FAVOURITE_NAME_LIMIT + 1);
        assert_eq!(list.add(&long, one("/a"), None), Err(FavouriteProblem::NameTooLong));
        let at_limit = format!("  {}  ", "é".repeat(FAVOURITE_NAME_LIMIT));
        assert!(list.add(&at_limit, one("/a"), None).is_ok());
    }

    #[test]
    fn a_line_break_is_refused() {
        let mut list = sample();
        assert_eq!(list.add("one\ntwo", one("/a"), None), Err(FavouriteProblem::LineBreak));
        assert_eq!(list.rename(id(1), "one\rtwo"), Err(FavouriteProblem::LineBreak));
        assert_eq!(list.group("a\nb"), Err(FavouriteProblem::LineBreak));
    }

    #[test]
    fn a_taken_letter_is_refused() {
        let mut list = sample();
        let other = list.add("Other", one("/o"), None).unwrap();
        assert_eq!(list.set_letter(other, Some('p')), Err(FavouriteProblem::LetterTaken { letter: 'p' }));
        assert_eq!(list.set_letter(other, Some('W')), Err(FavouriteProblem::LetterTaken { letter: 'w' }));
        // The same letter in a group is free: `Papers` (in `Work`) already has `p`, as `Projects` at the top.
        let inner = list.add("Inside", one("/w/i"), Some(id(2))).unwrap();
        assert_eq!(list.set_letter(inner, Some('p')), Err(FavouriteProblem::LetterTaken { letter: 'p' }));
        assert_eq!(list.set_letter(inner, Some('w')), Ok(()));
    }

    #[test]
    fn a_group_never_enters_a_group() {
        let mut list = sample();
        let other = list.group("Other").unwrap();
        assert_eq!(list.move_to(other, Some(id(2)), 0), Err(FavouriteProblem::GroupInGroup));
        assert_eq!(list.move_to(id(2), Some(id(2)), 0), Err(FavouriteProblem::GroupInGroup));
    }

    #[test]
    fn an_unknown_id_is_refused() {
        let mut list = sample();
        let before = list.clone();
        let missing = id(99);
        assert_eq!(list.rename(missing, "x"), Err(FavouriteProblem::Unknown));
        assert_eq!(list.set_letter(missing, Some('x')), Err(FavouriteProblem::Unknown));
        assert_eq!(list.move_to(missing, None, 0), Err(FavouriteProblem::Unknown));
        assert_eq!(list.move_to(id(1), Some(missing), 0), Err(FavouriteProblem::Unknown));
        assert_eq!(list.remove(missing), Err(FavouriteProblem::Unknown));
        assert_eq!(list.add("x", one("/x"), Some(missing)), Err(FavouriteProblem::Unknown));
        assert_eq!(list.favourite(missing), None);
        assert_eq!(list.name_of(missing), None);
        assert!(!list.is_group(missing));
        assert_eq!(list, before);
    }

    #[test]
    fn adding_into_a_folder_is_refused() {
        let mut list = sample();
        assert_eq!(list.add("x", one("/x"), Some(id(1))), Err(FavouriteProblem::Unknown));
        assert_eq!(list.add("x", one("/x"), Some(id(3))), Err(FavouriteProblem::Unknown));
        assert_eq!(list.move_to(id(3), Some(id(1)), 0), Err(FavouriteProblem::Unknown));
    }

    #[test]
    fn a_letter_that_is_not_one_letter_is_refused() {
        let mut list = sample();
        assert_eq!(list.set_letter(id(1), Some(' ')), Err(FavouriteProblem::InvalidLetter));
        assert_eq!(list.set_letter(id(1), Some('\u{7}')), Err(FavouriteProblem::InvalidLetter));
    }

    #[test]
    fn gone_removes_both_halves() {
        let mut list = Favourites::default();
        let both = FavouritePlace::Both { left: kept("/a"), right: kept("/b/c") };
        list.add("Compare", both.clone(), None).unwrap();
        list.add("Mirror", FavouritePlace::Both { left: kept("/z"), right: kept("/a/x") }, None).unwrap();
        list.add("Stays", one("/bb"), None).unwrap();
        assert_eq!(list.gone(&kept("/b")), ["Compare"]);
        assert_eq!(list.gone(&kept("/a")), ["Mirror"]);
        assert_eq!(top_ids(&list), [3]);
    }

    #[test]
    fn a_refused_change_leaves_the_list_as_it_was() {
        let mut list = sample();
        let before = list.clone();
        assert!(list.add("", one("/a"), None).is_err());
        assert!(list.rename(id(1), "a\nb").is_err());
        assert!(list.set_letter(id(2), Some('p')).is_err());
        assert!(list.move_to(id(2), Some(id(2)), 0).is_err());
        assert!(list.group("").is_err());
        assert_eq!(list, before);
        assert_eq!(list.next(), 4);
    }

    #[test]
    fn from_kept_refuses_two_items_of_one_id() {
        let items = vec![
            FavouriteItem::Folder(folder(1, "A", None, one("/a"))),
            FavouriteItem::Group {
                id: id(2),
                name: "G".to_owned(),
                letter: None,
                items: vec![folder(1, "B", None, one("/b"))],
            },
        ];
        assert_eq!(Favourites::from_kept(items, 5), Err(FavouriteProblem::Unknown));
    }

    #[test]
    fn from_kept_refuses_an_id_not_below_next() {
        let items = vec![FavouriteItem::Folder(folder(5, "A", None, one("/a")))];
        assert_eq!(Favourites::from_kept(items.clone(), 5), Err(FavouriteProblem::Unknown));
        assert!(Favourites::from_kept(items, 6).is_ok());
    }

    #[test]
    fn from_kept_refuses_what_add_would_refuse() {
        let read = |name: &str, letters: [Option<char>; 2]| {
            let items = vec![
                FavouriteItem::Folder(folder(1, name, letters[0], one("/a"))),
                FavouriteItem::Folder(folder(2, "B", letters[1], one("/b"))),
            ];
            Favourites::from_kept(items, 3)
        };
        assert_eq!(read(" ", [None, None]), Err(FavouriteProblem::EmptyName));
        assert_eq!(read("a\nb", [None, None]), Err(FavouriteProblem::LineBreak));
        assert_eq!(read(&"x".repeat(256), [None, None]), Err(FavouriteProblem::NameTooLong));
        assert_eq!(read("A", [Some('a'), Some('A')]), Err(FavouriteProblem::LetterTaken { letter: 'a' }));
        assert_eq!(read("A", [Some(' '), None]), Err(FavouriteProblem::InvalidLetter));
    }

    #[test]
    fn a_folder_of_another_volume_is_not_carried() {
        let mut list = Favourites::default();
        list.add("Photos", FavouritePlace::One(on_stick(OTHER, "/Volumes/STICK/Photos")), None).unwrap();
        let before = list.clone();
        let from = on_stick(ONE, "/Volumes/STICK/Photos");
        let to = on_stick(ONE, "/Volumes/STICK/Pictures");
        assert!(!list.moved(&from, &to, &[]));
        assert_eq!(list.gone(&from), Vec::<String>::new());
        assert_eq!(list, before);
    }

    #[test]
    fn a_volume_without_a_uuid_is_never_one_that_has_it() {
        let unknown =
            |path: &str| KeptFolder { zone: ZoneKey::new("/Volumes/STICK"), volume: None, path: PathBuf::from(path) };
        for (kept, from) in [
            (on_stick(ONE, "/Volumes/STICK/Photos"), unknown("/Volumes/STICK/Photos")),
            (unknown("/Volumes/STICK/Photos"), on_stick(ONE, "/Volumes/STICK/Photos")),
        ] {
            let mut list = Favourites::default();
            list.add("Photos", FavouritePlace::One(kept), None).unwrap();
            let before = list.clone();

            assert!(!list.moved(&from, &unknown("/Volumes/STICK/Pictures"), &[]), "{from:?}");
            assert_eq!(list.gone(&from), Vec::<String>::new(), "{from:?}");
            assert_eq!(list, before);
        }
    }

    #[test]
    fn a_sibling_with_a_longer_name_is_not_below() {
        let mut list = Favourites::default();
        list.add("Ab", one("/ab"), None).unwrap();
        assert!(!list.moved(&kept("/a"), &kept("/x"), &[]));
        assert_eq!(list.gone(&kept("/a")), Vec::<String>::new());
    }

    #[test]
    fn a_folder_kept_beside_is_not_carried() {
        let mut list = Favourites::default();
        list.add("Docs", one("/docs"), None).unwrap();
        list.add("Deep", one("/docs/deep"), None).unwrap();
        list.add("Below", one("/docs/deep/below"), None).unwrap();

        assert!(list.moved(&kept("/docs"), &kept("/work/docs"), &[kept("/docs/deep")]));

        assert_eq!(list.favourite(id(1)).map(|favourite| &favourite.place), Some(&one("/work/docs")));
        assert_eq!(list.favourite(id(2)).map(|favourite| &favourite.place), Some(&one("/docs/deep")));
        assert_eq!(list.favourite(id(3)).map(|favourite| &favourite.place), Some(&one("/docs/deep/below")));
        assert!(!list.moved(&kept("/docs/deep"), &kept("/x"), &[kept("/docs")]), "kept beside, all of it");
    }

    #[test]
    fn no_id_is_given_past_the_last() {
        let mut list = Favourites::from_kept(Vec::new(), u32::MAX).unwrap();
        assert_eq!(list.add("A", one("/a"), None), Err(FavouriteProblem::Unknown));
        assert_eq!(list.group("G"), Err(FavouriteProblem::Unknown));
        assert_eq!(list.items(), []);
    }
    #[test]
    fn the_name_dialog_refuses_an_empty_name() {
        for name in [FavouriteName::Add, FavouriteName::Rename, FavouriteName::Group] {
            let question = favourite_question(name, "");
            let answer = |text: &str| {
                vec![FieldAnswer {
                    field: crate::name_question::name_field(),
                    value: FieldValue::Text(text.to_owned()),
                }]
            };
            assert!(
                matches!(question.check(AnswerKey::Confirm, false, answer("  ")), Err(AnswerError::Fields { .. })),
                "{name:?}"
            );
            assert!(question.check(AnswerKey::Confirm, false, Vec::new()).is_err(), "{name:?}");
            assert!(question.check(AnswerKey::Cancel, false, Vec::new()).is_ok(), "{name:?}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn moved_carries_the_folders_below() {
        let mut list = Favourites::default();
        list.add("Root", FavouritePlace::One(on_stick(ONE, "/Volumes/STICK/Photos")), None).unwrap();
        let group = list.group("G").unwrap();
        let both = FavouritePlace::Both { left: kept("/x"), right: on_stick(ONE, "/Volumes/STICK/Photos/2024") };
        list.add("Deep", both, Some(group)).unwrap();
        list.add("Away", one("/Photos"), None).unwrap();
        // The volume came back mounted elsewhere: the halves are found by their UUID and the inner path.
        let from = on_stick(ONE, "/Volumes/STICK/Photos");
        let to = KeptFolder {
            zone: ZoneKey::new("/Volumes/STICK 1"),
            volume: Some(ONE.to_owned()),
            path: "/Volumes/STICK 1/Pictures".into(),
        };
        assert!(list.moved(&from, &to, &[]));
        assert_eq!(list.favourite(id(1)).map(|favourite| &favourite.place), Some(&FavouritePlace::One(to.clone())));
        let deep = FavouritePlace::Both {
            left: kept("/x"),
            right: KeptFolder { path: "/Volumes/STICK 1/Pictures/2024".into(), ..to.clone() },
        };
        assert_eq!(list.favourite(id(3)).map(|favourite| &favourite.place), Some(&deep));
        assert_eq!(list.favourite(id(4)).map(|favourite| &favourite.place), Some(&one("/Photos")));
    }

    #[test]
    fn ids_are_never_reused() {
        let mut list = Favourites::default();
        assert_eq!(list.next(), 1);
        let first = list.add("A", one("/a"), None).unwrap();
        let second = list.add("B", one("/b"), None).unwrap();
        assert_eq!((first.get(), second.get()), (1, 2));
        list.remove(second).unwrap();
        assert_eq!(list.group("G"), Ok(id(3)));
        assert_eq!(list.next(), 4);
        let read = Favourites::from_kept(list.items().to_vec(), list.next()).unwrap();
        assert_eq!(read, list);
    }

    #[test]
    fn a_new_favourite_takes_the_first_free_letter_of_its_name() {
        let mut list = Favourites::default();
        list.add("Projects", one("/p"), None).unwrap();
        list.add("Pictures", one("/q"), None).unwrap();
        list.add("pi", one("/r"), None).unwrap();
        list.add("Ip", one("/s"), None).unwrap();
        let work = list.group("Work").unwrap();
        list.add("Papers", one("/t"), Some(work)).unwrap();
        let letters: Vec<_> = list.items().iter().map(FavouriteItem::letter).collect();
        assert_eq!(letters, [Some('p'), Some('i'), None, None, Some('w')]);
        assert_eq!(list.favourite(id(6)).and_then(|favourite| favourite.letter), Some('p'));
        assert_eq!(list.add(" Élan ", one("/u"), None), Ok(id(7)));
        assert_eq!(
            list.favourite(id(7)).map(|favourite| (favourite.name.as_str(), favourite.letter)),
            Some(("Élan", Some('é')))
        );
    }

    #[test]
    fn move_to_reorders_and_regroups() {
        let mut list = sample();
        let other = list.add("Other", one("/o"), None).unwrap();
        list.move_to(other, None, 0).unwrap();
        assert_eq!(top_ids(&list), [4, 1, 2]);
        list.move_to(id(1), Some(id(2)), 99).unwrap();
        assert_eq!(top_ids(&list), [4, 2]);
        assert_eq!(group_items(&list, 2), [3, 1]);
        // `Projects` keeps nothing of `p` in the group: `Papers` holds it there.
        assert_eq!(list.favourite(id(1)).and_then(|favourite| favourite.letter), None);
        list.move_to(id(3), None, 1).unwrap();
        assert_eq!(top_ids(&list), [4, 3, 2]);
        assert_eq!(list.favourite(id(3)).and_then(|favourite| favourite.letter), Some('p'));
        list.move_to(id(2), None, 0).unwrap();
        assert_eq!(top_ids(&list), [2, 4, 3]);
    }

    #[test]
    fn removing_a_group_removes_its_items() {
        let mut list = sample();
        assert!(list.is_group(id(2)));
        assert_eq!(list.name_of(id(2)), Some("Work"));
        assert_eq!(list.favourite(id(2)), None);
        list.remove(id(2)).unwrap();
        assert_eq!(top_ids(&list), [1]);
        assert_eq!(list.favourite(id(3)), None);
        list.remove(id(1)).unwrap();
        assert_eq!(list.items(), []);
    }

    #[test]
    fn gone_returns_the_names_in_order() {
        let mut list = Favourites::default();
        list.add("First", one("/a"), None).unwrap();
        let group = list.group("Group").unwrap();
        list.add("Second", one("/a/b"), Some(group)).unwrap();
        list.add("Kept", one("/c"), Some(group)).unwrap();
        list.add("Third", FavouritePlace::Both { left: kept("/c"), right: kept("/a/d") }, None).unwrap();
        assert_eq!(list.gone(&kept("/a")), ["First", "Second", "Third"]);
        assert_eq!(top_ids(&list), [2]);
        assert_eq!(group_items(&list, 2), [4]);
        assert_eq!(list.gone(&kept("/c")), ["Kept"]);
        assert!(list.is_group(group));
    }

    #[test]
    fn rename_and_set_letter_change_one_item() {
        let mut list = sample();
        list.rename(id(2), "  Office ").unwrap();
        assert_eq!(list.name_of(id(2)), Some("Office"));
        list.set_letter(id(1), None).unwrap();
        list.set_letter(id(2), Some('P')).unwrap();
        assert_eq!(list.items()[1].letter(), Some('p'));
        list.set_letter(id(2), Some('p')).unwrap();
    }

    #[test]
    fn each_name_dialog_has_its_title_and_confirm() {
        let cases = [
            (FavouriteName::Add, "core.question.favourite.add.title", "core.answer.add.label", "core.answer.add.key"),
            (
                FavouriteName::Rename,
                "core.question.favourite.rename.title",
                "core.answer.rename.label",
                "core.answer.rename.key",
            ),
            (
                FavouriteName::Group,
                "core.question.favourite.group.title",
                "core.answer.create.label",
                "core.answer.create.key",
            ),
        ];
        for (name, title, label, letter) in cases {
            let view = favourite_question(name, "Photos").view(QuestionId::new(1));
            assert_eq!(view.title.key().as_str(), title);
            assert_eq!(view.body, QuestionBody::Form);
            assert_eq!(view.default, AnswerKey::Confirm);
            assert_eq!(view.answers.len(), 2);
            assert_eq!(view.answers[0].key, AnswerKey::Confirm);
            assert_eq!(view.answers[0].label.key().as_str(), label);
            assert_eq!(view.answers[0].letter.as_ref().map(|text| text.key().as_str()), Some(letter));
            assert_eq!(view.answers[1].key, AnswerKey::Cancel);
            assert_eq!(view.fields.len(), 1);
            assert_eq!(view.fields[0].id, crate::name_question::name_field());
            assert_eq!(view.fields[0].label.key().as_str(), "core.field.name.label");
            assert!(matches!(
                &view.fields[0].kind,
                FieldViewKind::Text { value, selection: TextRange { start: 0, end: 6 }, .. } if value == "Photos"
            ));
            let reply = favourite_question(name, "Photos").check(AnswerKey::Confirm, false, Vec::new()).unwrap();
            assert_eq!(reply.values.text("name"), Some("Photos"));
        }
    }

    #[test]
    fn favourite_edit_reads_its_wire_form() {
        let read = |json: &str| serde_json::from_str::<FavouriteEdit>(json).unwrap();
        assert_eq!(
            read(r#"{"kind":"add","panel":"right","both":true}"#),
            FavouriteEdit::Add { panel: PanelId::Right, both: true }
        );
        assert_eq!(read(r#"{"kind":"rename","favourite":3}"#), FavouriteEdit::Rename { favourite: id(3) });
        assert_eq!(
            read(r#"{"kind":"set-letter","favourite":3,"letter":"p"}"#),
            FavouriteEdit::SetLetter { favourite: id(3), letter: Some('p') }
        );
        assert_eq!(
            read(r#"{"kind":"move","favourite":3,"group":null,"index":0}"#),
            FavouriteEdit::Move { favourite: id(3), group: None, index: 0 }
        );
        assert_eq!(read(r#"{"kind":"new-group"}"#), FavouriteEdit::NewGroup);
        assert_eq!(read(r#"{"kind":"remove","favourite":2}"#), FavouriteEdit::Remove { favourite: id(2) });
        let view = FavouritesView {
            tabs: vec![FavouriteTabView {
                id: id(1),
                name: "Work".to_owned(),
                kind: FavouriteKind::Both,
                available: false,
            }],
            read_only: true,
        };
        assert_eq!(
            serde_json::to_string(&view).unwrap(),
            r#"{"tabs":[{"id":1,"name":"Work","kind":"both","available":false}],"readOnly":true}"#
        );
    }

    #[test]
    fn one_line_name_makes_breaks_spaces_trims_and_cuts() {
        assert_eq!(one_line_name("  a\nb\r\nc  "), "a b  c");
        let long = format!(" {}", "é".repeat(FAVOURITE_NAME_LIMIT + 3));
        assert_eq!(one_line_name(&long).chars().count(), FAVOURITE_NAME_LIMIT);
        assert_eq!(checked_name(&one_line_name("x\ny")), Ok("x y".to_owned()));
    }
}
