//! A kept folder to and from its JSON object.

use std::path::PathBuf;

use commander_core::{KeptFolder, StoreError, ZoneKey};
use serde_json::{Map, Value};

const ZONE: &str = "zone";
const VOLUME: &str = "volume";
const PATH: &str = "path";

/// `{ "zone": "/Volumes/STICK", "volume": "1F2E…", "path": "/Volumes/STICK/Photos" }`; `volume` only when known.
/// `None` for a path that is not valid UTF-8.
pub(crate) fn kept_to_json(folder: &KeptFolder) -> Option<Value> {
    let path = folder.path.to_str()?;
    let mut object = Map::new();
    object.insert(ZONE.to_owned(), Value::String(folder.zone.as_str().to_owned()));
    if let Some(volume) = &folder.volume {
        object.insert(VOLUME.to_owned(), Value::String(volume.clone()));
    }
    object.insert(PATH.to_owned(), Value::String(path.to_owned()));
    Some(Value::Object(object))
}

/// `Err(Broken)` for anything but an object with a string `zone`, a string `path` and, when present, a string or
/// `null` `volume`; other keys are ignored.
pub(crate) fn kept_from_json(value: Value) -> Result<KeptFolder, StoreError> {
    let Value::Object(mut object) = value else {
        return Err(StoreError::Broken);
    };
    let (Some(Value::String(zone)), Some(Value::String(path))) = (object.remove(ZONE), object.remove(PATH)) else {
        return Err(StoreError::Broken);
    };
    let volume = match object.remove(VOLUME) {
        None | Some(Value::Null) => None,
        Some(Value::String(volume)) => Some(volume),
        Some(_) => return Err(StoreError::Broken),
    };
    Ok(KeptFolder { zone: ZoneKey::new(zone), volume, path: PathBuf::from(path) })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn kept(volume: Option<&str>) -> KeptFolder {
        KeptFolder {
            zone: ZoneKey::new("/Volumes/STICK"),
            volume: volume.map(str::to_owned),
            path: "/Volumes/STICK/Photos".into(),
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_kept_folder_without_a_zone_or_a_path_is_broken() {
            for value in [
                json!({ "path": "/p" }),
                json!({ "zone": "/" }),
                json!({ "zone": 1, "path": "/p" }),
                json!({ "zone": "/", "path": null }),
                json!({ "zone": "/", "path": "/p", "volume": 7 }),
                json!(["/", "/p"]),
            ] {
                assert_eq!(kept_from_json(value.clone()), Err(StoreError::Broken), "{value}");
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_volume_is_written_only_when_known() {
            let with = json!({ "zone": "/Volumes/STICK", "volume": "1F2E", "path": "/Volumes/STICK/Photos" });
            let without = json!({ "zone": "/Volumes/STICK", "path": "/Volumes/STICK/Photos" });
            assert_eq!(kept_to_json(&kept(Some("1F2E"))), Some(with.clone()));
            assert_eq!(kept_to_json(&kept(None)), Some(without.clone()));
            assert_eq!(kept_from_json(with), Ok(kept(Some("1F2E"))));
            assert_eq!(kept_from_json(without), Ok(kept(None)));
            let null = json!({ "zone": "/Volumes/STICK", "volume": null, "path": "/Volumes/STICK/Photos", "x": 1 });
            assert_eq!(kept_from_json(null), Ok(kept(None)));
        }
    }
}
