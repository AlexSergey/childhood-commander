//! The navigation kept between launches: what of the state goes to `session.json`, and how a kept folder is found in
//! this session's zones.

use std::path::{Path, PathBuf};

use commander_core::{
    History, KEEP_HISTORY_SETTING, KeptFolder, KeptPanel, KeptSession, Location, NamePattern, PanelFilter, ZoneId,
    ZoneInfo,
};

use crate::engine::{Inner, PANELS};
use crate::state::State;
use crate::zones::ZoneTable;

/// `location` as it is kept: its zone's key, its volume's UUID, its path; `None` when its zone is not listed.
pub(crate) fn kept_of(zones: &ZoneTable, location: &Location) -> Option<KeptFolder> {
    let info = zones.info(location.zone)?;
    let volume = info.volume.as_ref().and_then(|volume| volume.uuid.clone());
    Some(KeptFolder { zone: info.key.clone(), volume, path: location.path.clone() })
}

/// The kept folder in this session: the zone of its volume's UUID, the path moved under that zone's root; else the
/// zone listed under its key, unless that zone's volume has another UUID (one not known yet matches by the key: the
/// descriptions come after the mount table). Then mounted (a root that is not empty) and, when the zone is on the disk,
/// the disk zone that holds the path (`ZoneTable::zone_at`: not a volume mounted below its root); `None` otherwise.
pub(crate) fn location_of(zones: &ZoneTable, kept: &KeptFolder) -> Option<Location> {
    let (zone, info, by_uuid) = zone_of(zones, kept)?;
    let path = if by_uuid { below(&info.root, kept.inner_path()) } else { kept.path.clone() };
    let is_mounted = !info.root.as_os_str().is_empty();
    let is_inside = !info.kind.is_on_disk() || zones.zone_at(&path) == Some(zone);
    (is_mounted && is_inside).then_some(Location { zone, path })
}

/// The zone of a kept folder in this session, mounted or not: the zone of its volume's UUID (`true`: the path moves
/// under that zone's root; of two that say the same UUID, as a clone does, the one listed under its key); else the zone
/// listed under its key (`false`), unless that zone's volume has another UUID (ruling C17: one not known yet matches by
/// the key).
pub(crate) fn zone_of<'a>(zones: &'a ZoneTable, kept: &KeptFolder) -> Option<(ZoneId, &'a ZoneInfo, bool)> {
    let uuid_of = |info: &ZoneInfo| info.volume.as_ref().and_then(|volume| volume.uuid.clone());
    let at_key = zones.find(&kept.zone);
    if let Some(uuid) = &kept.volume {
        let is_it = |(_, info): &(ZoneId, &ZoneInfo)| uuid_of(info).as_ref() == Some(uuid);
        if let Some((zone, info)) = at_key.filter(is_it).or_else(|| zones.with_volume(uuid)) {
            return Some((zone, info, true));
        }
    }
    let (zone, info) = at_key?;
    let uuid = uuid_of(info);
    (kept.volume.is_none() || uuid.is_none()).then_some((zone, info, false))
}

/// `inner` under `root`; `root` itself, with no separator added, for an empty `inner`.
fn below(root: &Path, inner: &Path) -> PathBuf {
    if inner.as_os_str().is_empty() { root.to_path_buf() } else { root.join(inner) }
}

/// Where the start lists a panel kept as `kept`: its folder found in this session (`location_of`, `true`: it is
/// restored, and walks up when it is not there), else `home` (`false`: a failure fails as ever); with its zone. `None`
/// when that zone is not listed.
pub(crate) fn start_folder<'a>(
    zones: &'a ZoneTable,
    kept: &KeptPanel,
    home: &Location,
) -> Option<(Location, &'a ZoneInfo, bool)> {
    let found = kept.folder.as_ref().and_then(|folder| location_of(zones, folder));
    let is_kept = found.is_some();
    let location = found.unwrap_or_else(|| home.clone());
    let info = zones.info(location.zone)?;
    Some((location, info, is_kept))
}

/// The filter the start gives a panel kept as `kept`: hidden entries as the setting says, the kept mask when its text
/// parses (dropped otherwise), no quick text.
pub(crate) fn start_filter(kept: &KeptPanel, show_hidden: bool) -> PanelFilter {
    let mask = kept.mask.as_ref().and_then(|text| Some((text.clone(), NamePattern::parse(text).ok()?)));
    PanelFilter { quick: None, mask, show_hidden }
}

/// With `core.panels.keep-history` on, each panel's back and forward and the recent folders of `session`, those found
/// in this session (`location_of`) alone; off, nothing.
pub(crate) fn restore_history(state: &mut State, session: &KeptSession) {
    if !state.settings.is_on(KEEP_HISTORY_SETTING) {
        return;
    }
    let found = |folders: &[KeptFolder]| -> Vec<Location> {
        folders.iter().filter_map(|folder| location_of(&state.zones, folder)).collect()
    };
    let history = PANELS.map(|panel| {
        let kept = &session.panel(panel).history;
        History::from_lists(found(kept.back_list()), found(kept.forward_list()))
    });
    let recent = found(&session.recent);
    state.navigation.history = history;
    state.navigation.recent = recent;
}

/// What `state` keeps: each panel's folder (the one it shows), mask (`Panel::filter().mask`), and with
/// `core.panels.keep-history` on its back and forward and the recent folders; off, those are empty. A location
/// `kept_of` cannot keep is left out.
pub(crate) fn session_of(state: &State) -> KeptSession {
    let keeps_history = state.settings.is_on(KEEP_HISTORY_SETTING);
    let kept_all = |locations: &[Location]| -> Vec<KeptFolder> {
        if !keeps_history {
            return Vec::new();
        }
        locations.iter().filter_map(|location| kept_of(&state.zones, location)).collect()
    };
    let [left, right] = PANELS.map(|panel| {
        let shown = state.panels.get(panel);
        let history = state.navigation.history(panel);
        KeptPanel {
            folder: kept_of(&state.zones, shown.location()),
            history: History::from_lists(kept_all(history.back_list()), kept_all(history.forward_list())),
            mask: shown.filter().mask.as_ref().map(|(text, _)| text.clone()),
        }
    });
    KeptSession { left, right, active: state.panels.active(), recent: kept_all(&state.navigation.recent) }
}

/// The session of now handed to the saver; nothing after shutdown. It is put under the lock, which only replaces the
/// session waiting (no write), so the sessions reach the saver in the order they were built.
pub(crate) fn remember(inner: &Inner) {
    let state = inner.state.lock_lenient();
    if !state.shut_down {
        inner.session.put(session_of(&state));
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use commander_core::{VolumeInfo, VolumeKind, ZoneId, ZoneInfo, ZoneKey, ZoneKind, ZoneState};

    use super::*;
    use crate::ids::IdCounter;
    use crate::testing::zone_info;

    fn table(zones: Vec<ZoneInfo>) -> ZoneTable {
        let mut table = ZoneTable::default();
        table.refresh(zones, &mut IdCounter::new()).unwrap();
        table
    }

    fn disk() -> ZoneInfo {
        zone_info("/", ZoneKind::StartupDisk, "/".into())
    }

    fn stick() -> ZoneInfo {
        let volume = VolumeInfo {
            kind: VolumeKind::Removable,
            read_only: false,
            device: "disk4".to_owned(),
            acts: Vec::new(),
            uuid: None,
        };
        ZoneInfo { volume: Some(volume), ..zone_info("/Volumes/STICK", ZoneKind::Volume, "/Volumes/STICK".into()) }
    }

    fn kept(zone: &str, path: &str) -> KeptFolder {
        KeptFolder { zone: ZoneKey::new(zone), volume: None, path: PathBuf::from(path) }
    }

    const ONE: &str = "6F9619FF-8B86-D011-B42D-00C04FC964FF";
    const OTHER: &str = "0E984725-C51C-4BF4-9960-E1C80E27ABA0";

    /// A stick mounted at `root` whose volume says `uuid`.
    fn stick_at(root: &str, uuid: Option<&str>) -> ZoneInfo {
        let base = stick();
        let volume = base.volume.map(|volume| VolumeInfo { uuid: uuid.map(str::to_owned), ..volume });
        ZoneInfo { volume, ..zone_info(root, ZoneKind::Volume, root.into()) }
    }

    fn kept_on(uuid: &str, path: &str) -> KeptFolder {
        KeptFolder { volume: Some(uuid.to_owned()), ..kept("/Volumes/STICK", path) }
    }

    fn id_of(table: &ZoneTable, key: &str) -> ZoneId {
        table.find(&ZoneKey::new(key)).unwrap().0
    }

    mod negative {
        use super::*;

        #[test]
        fn a_folder_of_a_zone_not_listed_is_not_found() {
            let table = table(vec![disk()]);
            assert_eq!(location_of(&table, &kept("/Volumes/STICK", "/Volumes/STICK/Photos")), None);
            let gone = Location { zone: ZoneId::new(99), path: "/Users/me".into() };
            assert_eq!(kept_of(&table, &gone), None);
        }

        #[test]
        fn a_folder_outside_its_disk_zones_root_is_not_found() {
            let table = table(vec![disk(), stick()]);
            assert_eq!(location_of(&table, &kept("/Volumes/STICK", "/Users/me")), None);
            assert_eq!(location_of(&table, &kept("/Volumes/STICK", "/Volumes/STICKY")), None);
            assert_eq!(location_of(&table, &kept("/", "/Volumes/STICK/Photos")), None, "under another volume's mount");
        }

        #[test]
        fn a_zone_not_mounted_finds_nothing() {
            let unmounted = ZoneInfo { root: PathBuf::new(), state: ZoneState::NotMounted, ..stick() };
            let table = table(vec![disk(), unmounted]);
            assert_eq!(location_of(&table, &kept("/Volumes/STICK", "/Volumes/STICK/Photos")), None);
            assert_eq!(location_of(&table, &kept("/Volumes/STICK", "Photos")), None);
        }

        #[test]
        fn a_kept_folder_of_another_volume_at_the_same_mount_point_is_not_found() {
            let table = table(vec![disk(), stick_at("/Volumes/STICK", Some(OTHER))]);

            assert_eq!(location_of(&table, &kept_on(ONE, "/Volumes/STICK/Photos")), None);
        }

        #[test]
        fn a_kept_folder_on_a_volume_not_mounted_is_not_found() {
            let unmounted = ZoneInfo {
                key: ZoneKey::new("unmounted:disk4s1"),
                root: PathBuf::new(),
                state: ZoneState::NotMounted,
                ..stick_at("/Volumes/STICK", Some(ONE))
            };
            let table = table(vec![disk(), unmounted, stick_at("/Volumes/STICK", None)]);

            assert_eq!(location_of(&table, &kept_on(ONE, "/Volumes/STICK/Photos")), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn kept_of_then_location_of_is_the_folder() {
            let phone = zone_info("phone:1", ZoneKind::Phone, "/".into());
            let table = table(vec![disk(), stick(), phone]);
            for (key, path) in [("/", "/Users/me"), ("/Volumes/STICK", "/Volumes/STICK/Photos"), ("phone:1", "/DCIM")] {
                let location = Location { zone: id_of(&table, key), path: path.into() };
                let folder = kept_of(&table, &location).unwrap();
                assert_eq!(folder, kept(key, path));
                assert_eq!(location_of(&table, &folder), Some(location));
            }
        }

        #[test]
        fn a_volume_mounted_elsewhere_is_found_by_its_uuid() {
            let zones = vec![disk(), stick_at("/Volumes/STICK", Some(OTHER)), stick_at("/Volumes/STICK 1", Some(ONE))];
            let table = table(zones);

            let found = location_of(&table, &kept_on(ONE, "/Volumes/STICK/Photos"));

            let expected = Location { zone: id_of(&table, "/Volumes/STICK 1"), path: "/Volumes/STICK 1/Photos".into() };
            assert_eq!(found, Some(expected));
            let root = location_of(&table, &kept_on(ONE, "/Volumes/STICK")).unwrap();
            assert_eq!(root.path.as_os_str(), "/Volumes/STICK 1");
        }

        #[test]
        fn of_two_volumes_with_one_uuid_the_one_at_the_kept_key_is_found() {
            let table =
                table(vec![disk(), stick_at("/Volumes/CLONE", Some(ONE)), stick_at("/Volumes/STICK", Some(ONE))]);

            let found = location_of(&table, &kept_on(ONE, "/Volumes/STICK/Photos"));

            let expected = Location { zone: id_of(&table, "/Volumes/STICK"), path: "/Volumes/STICK/Photos".into() };
            assert_eq!(found, Some(expected));
        }

        #[test]
        fn a_zone_whose_uuid_is_not_known_yet_is_found_by_its_key() {
            let table = table(vec![disk(), stick_at("/Volumes/STICK", None)]);

            let found = location_of(&table, &kept_on(ONE, "/Volumes/STICK/Photos"));

            let expected = Location { zone: id_of(&table, "/Volumes/STICK"), path: "/Volumes/STICK/Photos".into() };
            assert_eq!(found, Some(expected));
        }

        #[test]
        fn kept_of_keeps_the_volumes_uuid() {
            let table = table(vec![disk(), stick_at("/Volumes/STICK", Some(ONE))]);
            let location = Location { zone: id_of(&table, "/Volumes/STICK"), path: "/Volumes/STICK/Photos".into() };

            assert_eq!(kept_of(&table, &location), Some(kept_on(ONE, "/Volumes/STICK/Photos")));
        }
    }
}
