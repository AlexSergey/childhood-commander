//! The zone table: the port's zones under the engine's session ids.

use std::collections::BTreeMap;

use commander_core::{CommandError, Text, ZoneId, ZoneInfo, ZoneKey, ZoneKind, ZonePlace, ZoneView};

use crate::ids::IdCounter;

/// The zones that are connected now, each with the `ZoneId` it was given.
#[derive(Debug, Default)]
pub(crate) struct ZoneTable {
    zones: BTreeMap<ZoneKey, (ZoneId, ZoneInfo)>,
}

/// What a refresh of the table changed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Refreshed {
    /// The ids of the zones that are gone.
    pub(crate) gone: Vec<ZoneId>,
    /// Whether the zones as the UI draws them differ: one came, went, or changed its name, space or notice.
    pub(crate) changed: bool,
}

impl ZoneTable {
    /// Gives each key a `ZoneId` the first time it is seen, keeps it while the zone stays, never reuses one.
    /// Returns the zones that are gone and whether a view changed. On an error the table stays as it was.
    pub(crate) fn refresh(&mut self, zones: Vec<ZoneInfo>, ids: &mut IdCounter) -> Result<Refreshed, CommandError> {
        let before = self.views();
        let mut next = BTreeMap::new();
        for info in zones {
            let id = match self.zones.get(&info.key) {
                Some((id, _)) => *id,
                None => ZoneId::new(ids.next()?),
            };
            next.insert(info.key.clone(), (id, info));
        }
        let gone = self.zones.iter().filter(|(key, _)| !next.contains_key(*key)).map(|(_, (id, _))| *id).collect();
        self.zones = next;
        Ok(Refreshed { gone, changed: self.views() != before })
    }

    /// The zones as the UI draws them, ordered by kind, then name.
    pub(crate) fn views(&self) -> Vec<ZoneView> {
        let mut zones: Vec<&(ZoneId, ZoneInfo)> = self.zones.values().collect();
        zones.sort_by(|(_, left), (_, right)| {
            (left.kind, &left.name, &left.key).cmp(&(right.kind, &right.name, &right.key))
        });
        zones
            .into_iter()
            .map(|(id, info)| ZoneView {
                id: *id,
                kind: info.kind,
                name: info.name.clone(),
                parts: info.parts.clone(),
                space: info.space,
                notice: info.state.refusal().map(|refusal| Text::new(refusal.text())),
            })
            .collect()
    }

    /// The zone with this id, as the port reported it.
    pub(crate) fn info(&self, zone: ZoneId) -> Option<&ZoneInfo> {
        self.zones.values().find(|(id, _)| *id == zone).map(|(_, info)| info)
    }

    /// The zone as an operation names it; `None` when it is gone.
    pub(crate) fn place(&self, zone: ZoneId) -> Option<ZonePlace> {
        self.info(zone).map(|info| ZonePlace { key: info.key.clone(), kind: info.kind, name: info.name.clone() })
    }

    /// Whether the zone of `key` is listed and can be used now.
    pub(crate) fn is_ready(&self, key: &ZoneKey) -> bool {
        self.zones.get(key).is_some_and(|(_, info)| info.state.refusal().is_none())
    }

    /// Whether the zone is listed and on the disk.
    pub(crate) fn is_on_disk(&self, zone: ZoneId) -> bool {
        self.info(zone).is_some_and(|info| info.kind.is_on_disk())
    }

    /// The startup disk, when it is listed.
    pub(crate) fn startup_disk(&self) -> Option<ZoneId> {
        self.zones.values().find(|(_, info)| info.kind == ZoneKind::StartupDisk).map(|(id, _)| *id)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use commander_core::{ByteSize, Space, ZoneParts, ZoneState};

    use super::*;

    fn zone(key: &str, kind: ZoneKind, name: &str) -> ZoneInfo {
        ZoneInfo {
            key: ZoneKey::new(key),
            kind,
            name: name.to_owned(),
            root: PathBuf::from(key),
            space: None,
            state: ZoneState::Ready,
            parts: None,
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_zone_id_is_never_reused_after_its_zone_is_gone() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            table.refresh(vec![zone("/Volumes/A", ZoneKind::Volume, "A")], &mut ids).unwrap();
            let first = table.views()[0].id;

            let refreshed = table.refresh(vec![], &mut ids).unwrap();
            assert_eq!(refreshed, Refreshed { gone: vec![first], changed: true });
            assert!(table.info(first).is_none());

            table.refresh(vec![zone("/Volumes/A", ZoneKind::Volume, "A")], &mut ids).unwrap();
            assert_ne!(table.views()[0].id, first);
        }

        #[test]
        fn a_phone_and_a_zone_that_is_gone_are_not_on_the_disk() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            table.refresh(vec![zone("phone:1:1", ZoneKind::Phone, "My phone")], &mut ids).unwrap();
            let phone = table.views()[0].id;
            let place =
                ZonePlace { key: ZoneKey::new("phone:1:1"), kind: ZoneKind::Phone, name: "My phone".to_owned() };
            assert_eq!(table.place(phone), Some(place));
            assert!(!table.is_on_disk(phone));

            table.refresh(vec![], &mut ids).unwrap();
            assert_eq!(table.place(phone), None);
            assert!(!table.is_on_disk(phone));
        }

        #[test]
        fn the_same_zones_are_no_change() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            table.refresh(vec![zone("/", ZoneKind::StartupDisk, "Disk")], &mut ids).unwrap();
            let refreshed = table.refresh(vec![zone("/", ZoneKind::StartupDisk, "Disk")], &mut ids).unwrap();
            assert_eq!(refreshed, Refreshed { gone: Vec::new(), changed: false });
        }

        #[test]
        fn a_refresh_that_runs_out_of_ids_leaves_the_table_as_it_was() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            table.refresh(vec![zone("/", ZoneKind::StartupDisk, "Disk")], &mut ids).unwrap();
            let before = table.views();

            let mut spent = IdCounter::starting_at(u32::MAX);
            let more = vec![zone("/", ZoneKind::StartupDisk, "Disk"), zone("/Volumes/B", ZoneKind::Volume, "B")];
            assert_eq!(table.refresh(more, &mut spent), Err(CommandError::Internal));
            assert_eq!(table.views(), before);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_kept_zone_keeps_its_id() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            table.refresh(vec![zone("/", ZoneKind::StartupDisk, "Disk")], &mut ids).unwrap();
            let id = table.views()[0].id;

            let both = vec![zone("/", ZoneKind::StartupDisk, "Disk"), zone("/Volumes/B", ZoneKind::Volume, "B")];
            let refreshed = table.refresh(both, &mut ids).unwrap();
            assert_eq!(refreshed, Refreshed { gone: Vec::new(), changed: true });
            assert_eq!(table.startup_disk(), Some(id));
            assert_eq!(table.info(id).map(|info| info.name.as_str()), Some("Disk"));
            assert_eq!(table.views().len(), 2);
        }

        #[test]
        fn a_changed_space_is_a_change() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            table.refresh(vec![zone("/", ZoneKind::StartupDisk, "Disk")], &mut ids).unwrap();
            let space = Space { free: ByteSize::new(1), total: ByteSize::new(2) };
            let fuller = ZoneInfo { space: Some(space), ..zone("/", ZoneKind::StartupDisk, "Disk") };
            let refreshed = table.refresh(vec![fuller], &mut ids).unwrap();
            assert_eq!(refreshed, Refreshed { gone: Vec::new(), changed: true });
            assert_eq!(table.views()[0].space, Some(space));
        }

        #[test]
        fn a_storages_view_has_the_halves_of_its_name() {
            let mut table = ZoneTable::default();
            let parts = Some(ZoneParts { device: "One".to_owned(), storage: "Card".to_owned() });
            let card = ZoneInfo { parts: parts.clone(), ..zone("phone:1:1", ZoneKind::Phone, "One — Card") };
            table.refresh(vec![card], &mut IdCounter::new()).unwrap();
            assert_eq!(table.views()[0].parts, parts);
        }

        #[test]
        fn a_changed_state_is_a_change_and_gives_its_notice() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            let phone = |state| vec![ZoneInfo { state, ..zone("phone:1", ZoneKind::Phone, "My phone") }];
            table.refresh(phone(ZoneState::Ready), &mut ids).unwrap();
            assert_eq!(table.views()[0].notice, None);

            for (state, key) in [(ZoneState::Locked, "core.source.locked"), (ZoneState::Busy, "core.source.busy")] {
                let refreshed = table.refresh(phone(state), &mut ids).unwrap();
                assert_eq!(refreshed, Refreshed { gone: Vec::new(), changed: true });
                assert_eq!(table.views()[0].notice.as_ref().map(|notice| notice.key().as_str()), Some(key));
            }
        }

        #[test]
        fn zone_views_put_the_startup_disk_first() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            let zones = vec![
                zone("/Volumes/Z", ZoneKind::Volume, "Zed"),
                zone("/Volumes/A", ZoneKind::Volume, "Alpha"),
                zone("/", ZoneKind::StartupDisk, "Macintosh HD"),
            ];
            table.refresh(zones, &mut ids).unwrap();
            let names: Vec<String> = table.views().into_iter().map(|view| view.name).collect();
            assert_eq!(names, ["Macintosh HD", "Alpha", "Zed"]);
        }
    }
}
