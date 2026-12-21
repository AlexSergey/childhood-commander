//! The user's favourites kept between launches: `favourites.json` in the data folder, apart from the session.

use commander_core::{Favourite, FavouriteId, FavouriteItem, FavouritePlace, Favourites, StoreError};
use serde_json::{Map, Value};

use crate::atomic::read_file;
use crate::data_folder::DataFolder;
use crate::kept_json::{kept_from_json, kept_to_json};
use crate::session_file::FileNavigationStore;
use crate::versioned::{Versioned, read_versioned, write_versioned};

/// The file's name in the data folder.
pub const FAVOURITES_FILE: &str = "favourites.json";

/// The stem of the names a broken file is kept aside under.
const STEM: &str = "favourites";
const FORMAT: &str = "favourites";
const VERSION: u32 = 1;
const NEXT: &str = "next";
const ITEMS: &str = "items";
const ID: &str = "id";
const KIND: &str = "kind";
const NAME: &str = "name";
const LETTER: &str = "letter";
const FOLDER: &str = "folder";
const BOTH: &str = "both";
const GROUP: &str = "group";
const LEFT: &str = "left";
const RIGHT: &str = "right";

/// `NavigationStore::load_favourites` of `FileNavigationStore`: a missing file is the empty list.
pub(crate) fn load_favourites(folder: &DataFolder) -> Result<Favourites, StoreError> {
    match read_file(folder, FAVOURITES_FILE)? {
        Some(bytes) => decode(&bytes),
        None => Ok(Favourites::default()),
    }
}

/// `NavigationStore::save_favourites` of `FileNavigationStore`: through the store's one serial save.
pub(crate) fn save_favourites(store: &FileNavigationStore, favourites: &Favourites) -> Result<(), StoreError> {
    let bytes = write_versioned(FORMAT, VERSION, &encode(favourites))?;
    store.save_kept(FAVOURITES_FILE, STEM, |bytes| decode(bytes).map(drop), &bytes)
}

fn decode(bytes: &[u8]) -> Result<Favourites, StoreError> {
    // Version 1 is the first, so no older body exists.
    let Versioned::Current(mut body) = read_versioned(bytes, FORMAT, VERSION)? else {
        return Err(StoreError::Broken);
    };
    let next = body.remove(NEXT).as_ref().and_then(number).ok_or(StoreError::Broken)?;
    let Some(Value::Array(items)) = body.remove(ITEMS) else {
        return Err(StoreError::Broken);
    };
    let items = items.into_iter().map(decode_item).collect::<Result<Vec<_>, _>>()?;
    Favourites::from_kept(items, next).map_err(|_| StoreError::Broken)
}

/// A folder, a both-panels favourite or a group of them.
fn decode_item(value: Value) -> Result<FavouriteItem, StoreError> {
    let Value::Object(mut object) = value else {
        return Err(StoreError::Broken);
    };
    let kind = object.remove(KIND);
    match kind.as_ref().and_then(Value::as_str) {
        Some(GROUP) => {
            let (id, name, letter) = decode_head(&mut object)?;
            let Some(Value::Array(items)) = object.remove(ITEMS) else {
                return Err(StoreError::Broken);
            };
            let items = items.into_iter().map(decode_favourite).collect::<Result<Vec<_>, _>>()?;
            Ok(FavouriteItem::Group { id, name, letter, items })
        }
        Some(kind) => decode_folder(kind, object).map(FavouriteItem::Folder),
        None => Err(StoreError::Broken),
    }
}

/// A folder or a both-panels favourite; a group is `Broken` here.
fn decode_favourite(value: Value) -> Result<Favourite, StoreError> {
    let Value::Object(mut object) = value else {
        return Err(StoreError::Broken);
    };
    let kind = object.remove(KIND);
    let kind = kind.as_ref().and_then(Value::as_str).ok_or(StoreError::Broken)?;
    decode_folder(kind, object)
}

fn decode_folder(kind: &str, mut object: Map<String, Value>) -> Result<Favourite, StoreError> {
    let (id, name, letter) = decode_head(&mut object)?;
    let mut half = |key: &str| object.remove(key).map_or(Err(StoreError::Broken), kept_from_json);
    let place = match kind {
        FOLDER => FavouritePlace::One(half(FOLDER)?),
        BOTH => FavouritePlace::Both { left: half(LEFT)?, right: half(RIGHT)? },
        _ => return Err(StoreError::Broken),
    };
    Ok(Favourite { id, name, letter, place })
}

/// The id, the name and the letter (`null` or one character) every item has.
fn decode_head(object: &mut Map<String, Value>) -> Result<(FavouriteId, String, Option<char>), StoreError> {
    let id = object.remove(ID).as_ref().and_then(number).ok_or(StoreError::Broken)?;
    let Some(Value::String(name)) = object.remove(NAME) else {
        return Err(StoreError::Broken);
    };
    let letter = match object.remove(LETTER) {
        Some(Value::Null) => None,
        Some(Value::String(letter)) => {
            let mut characters = letter.chars();
            match (characters.next(), characters.next()) {
                (Some(one), None) => Some(one),
                _ => return Err(StoreError::Broken),
            }
        }
        _ => return Err(StoreError::Broken),
    };
    Ok((FavouriteId::new(id), name, letter))
}

fn number(value: &Value) -> Option<u32> {
    value.as_u64().and_then(|number| u32::try_from(number).ok())
}

fn encode(favourites: &Favourites) -> Map<String, Value> {
    let mut body = Map::new();
    body.insert(NEXT.to_owned(), Value::from(favourites.next()));
    body.insert(ITEMS.to_owned(), Value::Array(favourites.items().iter().filter_map(encode_item).collect()));
    body
}

/// `None` for a favourite with a half whose path is not valid UTF-8: left out of the file.
fn encode_item(item: &FavouriteItem) -> Option<Value> {
    match item {
        FavouriteItem::Folder(favourite) => encode_favourite(favourite),
        FavouriteItem::Group { id, name, letter, items } => {
            let mut object = encode_head(*id, name, *letter);
            object.insert(KIND.to_owned(), Value::String(GROUP.to_owned()));
            object.insert(ITEMS.to_owned(), Value::Array(items.iter().filter_map(encode_favourite).collect()));
            Some(Value::Object(object))
        }
    }
}

fn encode_favourite(favourite: &Favourite) -> Option<Value> {
    let mut object = encode_head(favourite.id, &favourite.name, favourite.letter);
    let kind = match &favourite.place {
        FavouritePlace::One(folder) => {
            object.insert(FOLDER.to_owned(), kept_to_json(folder)?);
            FOLDER
        }
        FavouritePlace::Both { left, right } => {
            object.insert(LEFT.to_owned(), kept_to_json(left)?);
            object.insert(RIGHT.to_owned(), kept_to_json(right)?);
            BOTH
        }
    };
    object.insert(KIND.to_owned(), Value::String(kind.to_owned()));
    Some(Value::Object(object))
}

fn encode_head(id: FavouriteId, name: &str, letter: Option<char>) -> Map<String, Value> {
    let mut object = Map::new();
    object.insert(ID.to_owned(), Value::from(id.get()));
    object.insert(NAME.to_owned(), Value::String(name.to_owned()));
    object.insert(LETTER.to_owned(), letter.map_or(Value::Null, |letter| Value::String(letter.to_string())));
    object
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::io::ErrorKind;
    use std::os::unix::ffi::OsStrExt;
    use std::path::PathBuf;

    use commander_core::{
        Favourite, FavouriteId, FavouriteItem, FavouritePlace, Favourites, KeptFolder, NavigationStore, StoreError,
        ZoneKey,
    };
    use commander_testing::FixtureTree;
    use serde_json::{Value, json};

    use super::*;
    use crate::data_folder::DataFolder;
    use crate::session_file::{FileNavigationStore, SESSION_FILE};

    /// The design's example, as the store writes it: `format` and `version` first, then every key in order.
    const DOCUMENTED: &str = r#"{
  "format": "favourites",
  "version": 1,
  "items": [
    {
      "folder": {
        "path": "/p",
        "zone": "/"
      },
      "id": 1,
      "kind": "folder",
      "letter": "p",
      "name": "Projects"
    },
    {
      "id": 2,
      "kind": "both",
      "left": {
        "path": "/a",
        "zone": "/"
      },
      "letter": null,
      "name": "Compare",
      "right": {
        "path": "/Volumes/STICK/b",
        "volume": "1F2E",
        "zone": "/Volumes/STICK"
      }
    },
    {
      "id": 3,
      "items": [
        {
          "folder": {
            "path": "/w/papers",
            "zone": "/"
          },
          "id": 4,
          "kind": "folder",
          "letter": "p",
          "name": "Papers"
        }
      ],
      "kind": "group",
      "letter": "w",
      "name": "Work"
    }
  ],
  "next": 5
}
"#;

    fn data(tree: &FixtureTree) -> PathBuf {
        tree.root().join("data")
    }

    fn store(tree: &FixtureTree) -> FileNavigationStore {
        FileNavigationStore::new(DataFolder::open(data(tree)).unwrap())
    }

    fn file(tree: &FixtureTree) -> PathBuf {
        data(tree).join(FAVOURITES_FILE)
    }

    fn read(tree: &FixtureTree, name: &str) -> String {
        fs::read_to_string(data(tree).join(name)).unwrap()
    }

    fn kept(path: impl Into<PathBuf>) -> KeptFolder {
        KeptFolder { zone: ZoneKey::new("/"), volume: None, path: path.into() }
    }

    fn favourite(id: u32, name: &str, letter: Option<char>, place: FavouritePlace) -> Favourite {
        Favourite { id: FavouriteId::new(id), name: name.to_owned(), letter, place }
    }

    /// The design's example.
    fn documented() -> Favourites {
        let stick = KeptFolder {
            zone: ZoneKey::new("/Volumes/STICK"),
            volume: Some("1F2E".to_owned()),
            path: "/Volumes/STICK/b".into(),
        };
        let items = vec![
            FavouriteItem::Folder(favourite(1, "Projects", Some('p'), FavouritePlace::One(kept("/p")))),
            FavouriteItem::Folder(favourite(
                2,
                "Compare",
                None,
                FavouritePlace::Both { left: kept("/a"), right: stick },
            )),
            FavouriteItem::Group {
                id: FavouriteId::new(3),
                name: "Work".to_owned(),
                letter: Some('w'),
                items: vec![favourite(4, "Papers", Some('p'), FavouritePlace::One(kept("/w/papers")))],
            },
        ];
        Favourites::from_kept(items, 5).unwrap()
    }

    /// A file of the current version holding `items`, `next` 9.
    fn with_items(items: &Value) -> String {
        json!({ "format": "favourites", "version": 1, "next": 9, "items": items }).to_string()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_broken_file_is_kept_aside_before_the_next_save() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            fs::write(file(&tree), "not json").unwrap();
            assert_eq!(store.load_favourites(), Err(StoreError::Broken));
            store.save_favourites(&documented()).unwrap();
            assert_eq!(read(&tree, "favourites.broken.json"), "not json");
            assert_eq!(store.load_favourites(), Ok(documented()));
        }

        #[test]
        fn a_second_broken_file_is_kept_aside_beside_the_first() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            fs::write(file(&tree), "not json").unwrap();
            store.save_favourites(&documented()).unwrap();
            fs::write(file(&tree), "broken again").unwrap();
            store.save_favourites(&documented()).unwrap();
            assert_eq!(read(&tree, "favourites.broken.json"), "not json");
            assert_eq!(read(&tree, "favourites.broken-2.json"), "broken again");

            for number in 3..=9 {
                fs::write(data(&tree).join(format!("favourites.broken-{number}.json")), "older").unwrap();
            }
            fs::write(file(&tree), "a tenth").unwrap();
            let refused = store.save_favourites(&documented());
            assert_eq!(refused, Err(StoreError::Io { kind: ErrorKind::AlreadyExists }));
            assert_eq!(fs::read_to_string(file(&tree)).unwrap(), "a tenth");
        }

        #[test]
        fn a_newer_file_is_read_only() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let newer = r#"{"format":"favourites","version":2,"items":"later"}"#;
            fs::write(file(&tree), newer).unwrap();
            assert_eq!(store.load_favourites(), Err(StoreError::NewerVersion { found: 2 }));
            assert_eq!(store.save_favourites(&documented()), Err(StoreError::NewerVersion { found: 2 }));
            assert_eq!(fs::read_to_string(file(&tree)).unwrap(), newer);
            assert!(!data(&tree).join("favourites.broken.json").exists());
        }

        #[test]
        fn each_malformed_item_is_broken() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let at = json!({ "zone": "/", "path": "/a" });
            let folder = |id: u32| json!({ "id": id, "kind": "folder", "name": "A", "letter": null, "folder": at });
            let group = |items: Value| json!({ "id": 1, "kind": "group", "name": "G", "letter": null, "items": items });
            let mut no_next: Value = serde_json::from_str(&with_items(&json!([]))).unwrap();
            no_next.as_object_mut().unwrap().remove("next");
            for body in [
                "not json".to_owned(),
                with_items(&json!([])).replace(r#""format":"favourites""#, r#""format":"session""#),
                no_next.to_string(),
                with_items(&json!({})),
                with_items(&json!([7])),
                with_items(&json!([{ "id": 1, "kind": "tab", "name": "A", "letter": null, "folder": at }])),
                with_items(&json!([{ "id": 1, "name": "A", "letter": null, "folder": at }])),
                with_items(&json!([{ "kind": "folder", "name": "A", "letter": null, "folder": at }])),
                with_items(&json!([{ "id": -1, "kind": "folder", "name": "A", "letter": null, "folder": at }])),
                with_items(&json!([{ "id": 1, "kind": "folder", "letter": null, "folder": at }])),
                with_items(&json!([{ "id": 1, "kind": "folder", "name": "A", "folder": at }])),
                with_items(&json!([{ "id": 1, "kind": "folder", "name": "A", "letter": "ab", "folder": at }])),
                with_items(&json!([{ "id": 1, "kind": "folder", "name": "A", "letter": "", "folder": at }])),
                with_items(&json!([{ "id": 1, "kind": "folder", "name": "A", "letter": 7, "folder": at }])),
                with_items(&json!([{ "id": 1, "kind": "folder", "name": "A", "letter": null }])),
                with_items(
                    &json!([{ "id": 1, "kind": "folder", "name": "A", "letter": null, "folder": { "zone": "/" } }]),
                ),
                with_items(&json!([{ "id": 1, "kind": "both", "name": "A", "letter": null, "left": at }])),
                with_items(&json!([group(json!({}))])),
                with_items(&json!([group(json!([group(json!([]))]))])),
                with_items(&json!([folder(1), folder(1)])),
                with_items(&json!([folder(9)])),
                with_items(&json!([{ "id": 1, "kind": "folder", "name": " ", "letter": null, "folder": at }])),
                with_items(&json!([{ "id": 1, "kind": "folder", "name": "A", "letter": " ", "folder": at }])),
            ] {
                fs::write(file(&tree), &body).unwrap();
                assert_eq!(store.load_favourites(), Err(StoreError::Broken), "{body}");
            }
        }

        #[test]
        fn a_broken_session_never_costs_the_favourites() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            fs::write(data(&tree).join(SESSION_FILE), "not json").unwrap();
            store.save_favourites(&documented()).unwrap();
            assert_eq!(store.load_favourites(), Ok(documented()));
            assert_eq!(store.load_session(), Err(StoreError::Broken));
            assert!(!data(&tree).join("session.broken.json").exists());

            fs::write(file(&tree), "not json").unwrap();
            store.save_session(&commander_core::KeptSession::default()).unwrap();
            assert_eq!(read(&tree, FAVOURITES_FILE), "not json");
            assert!(!data(&tree).join("favourites.broken.json").exists());
            assert_eq!(read(&tree, "session.broken.json"), "not json");
        }

        #[test]
        fn a_favourite_with_a_path_not_utf8_is_left_out() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let mut list = documented();
            let bad = FavouritePlace::Both { left: kept("/a"), right: kept(OsStr::from_bytes(b"/x/\xff")) };
            list.add("Bad", bad, None).unwrap();
            list.add("Bad inside", FavouritePlace::One(kept(OsStr::from_bytes(b"/y/\xff"))), Some(FavouriteId::new(3)))
                .unwrap();
            store.save_favourites(&list).unwrap();
            let loaded = store.load_favourites().unwrap();
            assert_eq!(loaded.items(), documented().items());
            assert_eq!(loaded.next(), 7);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_missing_file_is_the_empty_list() {
            let tree = FixtureTree::build(&[]).unwrap();
            assert_eq!(store(&tree).load_favourites(), Ok(Favourites::default()));
            assert!(!file(&tree).exists());
        }

        #[test]
        fn the_list_round_trips() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let mut list = documented();
            list.add("Élan", FavouritePlace::One(kept("/é")), None).unwrap();
            list.group("Empty").unwrap();
            list.remove(FavouriteId::new(1)).unwrap();
            store.save_favourites(&list).unwrap();
            assert_eq!(store.load_favourites(), Ok(list));
        }

        #[test]
        fn the_file_is_the_documented_json() {
            let tree = FixtureTree::build(&[]).unwrap();
            store(&tree).save_favourites(&documented()).unwrap();
            assert_eq!(fs::read_to_string(file(&tree)).unwrap(), DOCUMENTED);
        }

        #[test]
        fn other_keys_are_ignored() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let mut text: Value = serde_json::from_str(DOCUMENTED).unwrap();
            text["later"] = json!(1);
            text["items"][0]["later"] = json!([]);
            text["items"][2]["items"][0]["later"] = json!({});
            fs::write(file(&tree), text.to_string()).unwrap();
            assert_eq!(store.load_favourites(), Ok(documented()));
        }
    }
}
