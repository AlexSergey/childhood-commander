//! The navigation kept between launches: `session.json` in the data folder.

use std::io::ErrorKind;
use std::sync::{Arc, Mutex, PoisonError};

use commander_core::{
    Favourites, History, KeptFolder, KeptPanel, KeptSession, NavigationStore, PanelId, RECENT_FOLDERS, StoreError,
};
use serde_json::{Map, Value};

use crate::aside::{free_aside, keep_aside};
use crate::atomic::{read_file, write_atomic};
use crate::data_folder::DataFolder;
use crate::favourites_file::{load_favourites, save_favourites};
use crate::kept_json::{kept_from_json, kept_to_json};
use crate::versioned::{Versioned, read_versioned, write_versioned};

/// The file's name in the data folder.
pub const SESSION_FILE: &str = "session.json";

/// The stem of the names a broken file is kept aside under.
const STEM: &str = "session";
const FORMAT: &str = "session";
const VERSION: u32 = 1;
const ACTIVE: &str = "active";
const PANELS: &str = "panels";
const RECENT: &str = "recent";
const LEFT: &str = "left";
const RIGHT: &str = "right";
const FOLDER: &str = "folder";
const MASK: &str = "mask";
const BACK: &str = "back";
const FORWARD: &str = "forward";

/// `session.json` (format `session`, version 1) and `favourites.json` (`crate::favourites_file`), each written
/// atomically and read apart, so one failing never stops the other. Their saves are serial: one at a time, whatever
/// file and whatever thread saves (its clones share the lock).
#[derive(Debug, Clone)]
pub struct FileNavigationStore {
    folder: DataFolder,
    /// Held by each save from its look at the file to its write, so a broken file is kept aside once.
    saves: Arc<Mutex<()>>,
}

impl FileNavigationStore {
    /// The store of the files in `folder`; nothing is read or written yet.
    pub fn new(folder: DataFolder) -> Self {
        Self { folder, saves: Arc::default() }
    }

    /// Writes `bytes` as `name`, refusing to replace a file `check` finds newer; a file `check` finds broken is kept
    /// aside first, at the first free name of `stem`. Serial with every other save.
    pub(crate) fn save_kept(
        &self,
        name: &str,
        stem: &str,
        check: impl Fn(&[u8]) -> Result<(), StoreError>,
        bytes: &[u8],
    ) -> Result<(), StoreError> {
        // A save that panicked left no state behind the lock: the file is looked at again.
        let _one_at_a_time = self.saves.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(old) = read_file(&self.folder, name)? {
            match check(&old) {
                Ok(()) => {}
                Err(StoreError::Broken) => {
                    let aside =
                        free_aside(&self.folder, stem).ok_or(StoreError::Io { kind: ErrorKind::AlreadyExists })?;
                    keep_aside(&self.folder, name, &aside)?;
                }
                Err(error) => return Err(error),
            }
        }
        write_atomic(&self.folder, name, bytes)
    }
}

impl NavigationStore for FileNavigationStore {
    fn load_session(&self) -> Result<KeptSession, StoreError> {
        match read_file(&self.folder, SESSION_FILE)? {
            Some(bytes) => decode(&bytes),
            None => Ok(KeptSession::default()),
        }
    }

    /// Refuses to replace a file from a newer version; a broken file is kept aside first, at the first free name.
    fn save_session(&self, session: &KeptSession) -> Result<(), StoreError> {
        let bytes = write_versioned(FORMAT, VERSION, &encode(session))?;
        self.save_kept(SESSION_FILE, STEM, |old| decode(old).map(drop), &bytes)
    }

    fn load_favourites(&self) -> Result<Favourites, StoreError> {
        load_favourites(&self.folder)
    }

    fn save_favourites(&self, favourites: &Favourites) -> Result<(), StoreError> {
        save_favourites(self, favourites)
    }
}

fn decode(bytes: &[u8]) -> Result<KeptSession, StoreError> {
    // Version 1 is the first, so no older body exists.
    let Versioned::Current(mut body) = read_versioned(bytes, FORMAT, VERSION)? else {
        return Err(StoreError::Broken);
    };
    let active = match body.remove(ACTIVE).as_ref().and_then(Value::as_str) {
        Some(LEFT) => PanelId::Left,
        Some(RIGHT) => PanelId::Right,
        _ => return Err(StoreError::Broken),
    };
    let Some(Value::Object(mut panels)) = body.remove(PANELS) else {
        return Err(StoreError::Broken);
    };
    let left = decode_panel(panels.remove(LEFT))?;
    let right = decode_panel(panels.remove(RIGHT))?;
    let mut recent = decode_list(body.remove(RECENT))?;
    recent.truncate(RECENT_FOLDERS);
    Ok(KeptSession { left, right, active, recent })
}

fn decode_panel(value: Option<Value>) -> Result<KeptPanel, StoreError> {
    let Some(Value::Object(mut panel)) = value else {
        return Err(StoreError::Broken);
    };
    let folder = match panel.remove(FOLDER) {
        Some(Value::Null) => None,
        Some(folder) => Some(kept_from_json(folder)?),
        None => return Err(StoreError::Broken),
    };
    let mask = match panel.remove(MASK) {
        Some(Value::Null) => None,
        Some(Value::String(mask)) => Some(mask),
        _ => return Err(StoreError::Broken),
    };
    let back = decode_list(panel.remove(BACK))?;
    let forward = decode_list(panel.remove(FORWARD))?;
    Ok(KeptPanel { folder, history: History::from_lists(back, forward), mask })
}

fn decode_list(value: Option<Value>) -> Result<Vec<KeptFolder>, StoreError> {
    let Some(Value::Array(items)) = value else {
        return Err(StoreError::Broken);
    };
    items.into_iter().map(kept_from_json).collect()
}

fn encode(session: &KeptSession) -> Map<String, Value> {
    let active = match session.active {
        PanelId::Left => LEFT,
        PanelId::Right => RIGHT,
    };
    let mut panels = Map::new();
    panels.insert(LEFT.to_owned(), encode_panel(&session.left));
    panels.insert(RIGHT.to_owned(), encode_panel(&session.right));
    let mut body = Map::new();
    body.insert(ACTIVE.to_owned(), Value::String(active.to_owned()));
    body.insert(PANELS.to_owned(), Value::Object(panels));
    body.insert(RECENT.to_owned(), encode_list(&session.recent));
    body
}

fn encode_panel(panel: &KeptPanel) -> Value {
    let mut object = Map::new();
    object.insert(FOLDER.to_owned(), panel.folder.as_ref().and_then(kept_to_json).unwrap_or(Value::Null));
    object.insert(MASK.to_owned(), panel.mask.clone().map_or(Value::Null, Value::String));
    object.insert(BACK.to_owned(), encode_list(panel.history.back_list()));
    object.insert(FORWARD.to_owned(), encode_list(panel.history.forward_list()));
    Value::Object(object)
}

/// A folder whose path is not valid UTF-8 is left out.
fn encode_list(folders: &[KeptFolder]) -> Value {
    Value::Array(folders.iter().filter_map(kept_to_json).collect())
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::sync::Barrier;
    use std::thread;

    use commander_core::{HISTORY_DEPTH, ZoneKey};
    use commander_testing::FixtureTree;
    use serde_json::json;

    use super::*;

    /// The design's example, as the store writes it: `format` and `version` first, then every key in order.
    const DOCUMENTED: &str = r#"{
  "format": "session",
  "version": 1,
  "active": "left",
  "panels": {
    "left": {
      "back": [
        {
          "path": "/Volumes/STICK/Photos",
          "volume": "1F2E",
          "zone": "/Volumes/STICK"
        }
      ],
      "folder": {
        "path": "/Users/me/Documents",
        "zone": "/"
      },
      "forward": [],
      "mask": "*.md"
    },
    "right": {
      "back": [],
      "folder": null,
      "forward": [],
      "mask": null
    }
  },
  "recent": [
    {
      "path": "/Users/me",
      "zone": "/"
    }
  ]
}
"#;

    fn data(tree: &FixtureTree) -> PathBuf {
        tree.root().join("data")
    }

    fn store(tree: &FixtureTree) -> FileNavigationStore {
        FileNavigationStore::new(DataFolder::open(data(tree)).unwrap())
    }

    fn file(tree: &FixtureTree) -> PathBuf {
        data(tree).join(SESSION_FILE)
    }

    fn kept(zone: &str, path: impl Into<PathBuf>) -> KeptFolder {
        KeptFolder { zone: ZoneKey::new(zone), volume: None, path: path.into() }
    }

    fn on_stick(path: &str) -> KeptFolder {
        KeptFolder { volume: Some("1F2E".to_owned()), ..kept("/Volumes/STICK", path) }
    }

    /// The design's example.
    fn documented() -> KeptSession {
        let left = KeptPanel {
            folder: Some(kept("/", "/Users/me/Documents")),
            history: History::from_lists(vec![on_stick("/Volumes/STICK/Photos")], Vec::new()),
            mask: Some("*.md".to_owned()),
        };
        KeptSession { left, recent: vec![kept("/", "/Users/me")], ..KeptSession::default() }
    }

    /// A file of the current version whose left panel is `left`.
    fn with_left(left: &Value) -> String {
        let empty = json!({ "folder": null, "mask": null, "back": [], "forward": [] });
        json!({
            "format": "session", "version": 1, "active": "left",
            "panels": { "left": left, "right": empty }, "recent": []
        })
        .to_string()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_newer_file_is_never_written_over() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let newer = r#"{"format":"session","version":2,"active":"left"}"#;
            fs::write(file(&tree), newer).unwrap();
            assert_eq!(store.load_session(), Err(StoreError::NewerVersion { found: 2 }));
            assert_eq!(store.save_session(&documented()), Err(StoreError::NewerVersion { found: 2 }));
            assert_eq!(fs::read_to_string(file(&tree)).unwrap(), newer);
            assert!(!data(&tree).join("session.broken.json").exists());
        }

        #[test]
        fn a_broken_file_is_refused_broken() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let panel = |back: Value| json!({ "folder": null, "mask": null, "back": back, "forward": [] });
            let middle = with_left(&panel(json!([]))).replace(r#""active":"left""#, r#""active":"middle""#);
            assert!(middle.contains("middle"));
            for body in [
                "not json".to_owned(),
                with_left(&panel(json!([]))).replace(r#""format":"session""#, r#""format":"recent""#),
                middle,
                with_left(&json!({ "folder": null, "mask": null, "forward": [] })),
                with_left(&panel(json!([{ "zone": "/" }]))),
                with_left(&panel(json!([{ "zone": "/", "volume": 7, "path": "/p" }]))),
            ] {
                fs::write(file(&tree), &body).unwrap();
                assert_eq!(store.load_session(), Err(StoreError::Broken), "{body}");
            }
        }

        #[test]
        fn a_broken_file_is_kept_aside_before_the_next_save() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let aside = |name: &str| fs::read_to_string(data(&tree).join(name)).unwrap();
            fs::write(file(&tree), "not json").unwrap();
            store.save_session(&documented()).unwrap();
            assert_eq!(aside("session.broken.json"), "not json");
            assert_eq!(store.load_session(), Ok(documented()));

            fs::write(file(&tree), "broken again").unwrap();
            store.save_session(&documented()).unwrap();
            assert_eq!(aside("session.broken.json"), "not json");
            assert_eq!(aside("session.broken-2.json"), "broken again");

            for number in 3..=9 {
                fs::write(data(&tree).join(format!("session.broken-{number}.json")), "older").unwrap();
            }
            fs::write(file(&tree), "a tenth").unwrap();
            let refused = store.save_session(&documented());
            assert_eq!(refused, Err(StoreError::Io { kind: ErrorKind::AlreadyExists }));
            assert_eq!(fs::read_to_string(file(&tree)).unwrap(), "a tenth");
        }

        #[test]
        fn two_threads_saving_over_a_broken_file_keep_the_broken_copy() {
            for round in 0..50 {
                let tree = FixtureTree::build(&[]).unwrap();
                let store = store(&tree);
                fs::write(file(&tree), "not json").unwrap();
                let start = Barrier::new(2);
                thread::scope(|scope| {
                    for _ in 0..2 {
                        scope.spawn(|| {
                            start.wait();
                            store.save_session(&documented()).unwrap();
                        });
                    }
                });
                let aside = fs::read_to_string(data(&tree).join("session.broken.json")).unwrap();
                assert_eq!(aside, "not json", "round {round}");
                assert!(!data(&tree).join("session.broken-2.json").exists(), "round {round}");
                assert_eq!(store.load_session(), Ok(documented()), "round {round}");
            }
        }

        #[test]
        fn a_path_not_utf8_is_left_out() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let bad = kept("/", OsStr::from_bytes(b"/x/\xff"));
            let good = kept("/", "/x/good");
            let left = KeptPanel {
                folder: Some(bad.clone()),
                history: History::from_lists(vec![bad.clone(), good.clone()], vec![bad.clone()]),
                mask: None,
            };
            let session = KeptSession { left, recent: vec![bad, good.clone()], ..KeptSession::default() };
            store.save_session(&session).unwrap();
            let expected = KeptSession {
                left: KeptPanel {
                    history: History::from_lists(vec![good.clone()], Vec::new()),
                    ..KeptPanel::default()
                },
                recent: vec![good],
                ..KeptSession::default()
            };
            assert_eq!(store.load_session(), Ok(expected));
        }

        #[test]
        fn a_missing_file_is_the_default_session() {
            let tree = FixtureTree::build(&[]).unwrap();
            assert_eq!(store(&tree).load_session(), Ok(KeptSession::default()));
            assert!(!file(&tree).exists());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_session_round_trips() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let right = KeptPanel {
                folder: Some(on_stick("/Volumes/STICK")),
                history: History::from_lists(
                    vec![kept("/", "/a"), kept("/", "/b")],
                    vec![on_stick("/Volumes/STICK/c"), kept("/", "/d")],
                ),
                mask: Some("*.jpg;*.png".to_owned()),
            };
            let session = KeptSession {
                right,
                active: PanelId::Right,
                recent: vec![on_stick("/Volumes/STICK"), kept("/", "/Users/me/Documents")],
                ..documented()
            };
            store.save_session(&session).unwrap();
            assert_eq!(store.load_session(), Ok(session.clone()));
            assert_eq!(store.load_session().unwrap().panel(PanelId::Right), &session.right);
        }

        #[test]
        fn the_file_is_the_documented_json() {
            let tree = FixtureTree::build(&[]).unwrap();
            store(&tree).save_session(&documented()).unwrap();
            assert_eq!(fs::read_to_string(file(&tree)).unwrap(), DOCUMENTED);
        }

        #[test]
        fn other_keys_are_ignored() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let mut text: Value = serde_json::from_str(DOCUMENTED).unwrap();
            text["later"] = json!(1);
            text["panels"]["later"] = json!({});
            text["panels"]["left"]["later"] = json!([]);
            text["panels"]["left"]["folder"]["later"] = json!("x");
            fs::write(file(&tree), text.to_string()).unwrap();
            assert_eq!(store.load_session(), Ok(documented()));
        }

        #[test]
        fn a_list_longer_than_the_limits_is_cut() {
            let tree = FixtureTree::build(&[]).unwrap();
            let store = store(&tree);
            let folder = |number: usize| json!({ "zone": "/", "path": format!("/f{number}") });
            let back: Vec<_> = (0..=HISTORY_DEPTH).map(folder).collect();
            let recent: Vec<_> = (0..=RECENT_FOLDERS).map(folder).collect();
            let left = json!({ "folder": null, "mask": null, "back": back, "forward": [] });
            let mut text: Value = serde_json::from_str(&with_left(&left)).unwrap();
            text["recent"] = json!(recent);
            fs::write(file(&tree), text.to_string()).unwrap();

            let loaded = store.load_session().unwrap();
            let kept_back: Vec<_> = (1..=HISTORY_DEPTH).map(|number| kept("/", format!("/f{number}"))).collect();
            assert_eq!(loaded.left.history.back_list(), kept_back.as_slice());
            let kept_recent: Vec<_> = (0..RECENT_FOLDERS).map(|number| kept("/", format!("/f{number}"))).collect();
            assert_eq!(loaded.recent, kept_recent);
        }
    }
}
