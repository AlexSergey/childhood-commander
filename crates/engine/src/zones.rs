//! The zone table: the port's zones under the engine's session ids.

use std::collections::BTreeMap;

use commander_core::{CommandError, ZoneId, ZoneInfo, ZoneKey, ZoneKind, ZoneView};

use crate::ids::IdCounter;

/// The zones that are connected now, each with the `ZoneId` it was given.
#[derive(Debug, Default)]
pub(crate) struct ZoneTable {
    zones: BTreeMap<ZoneKey, (ZoneId, ZoneInfo)>,
}

impl ZoneTable {
    /// Gives each key a `ZoneId` the first time it is seen, keeps it while the zone stays, never reuses one.
    /// Returns the ids of the zones that are gone. On an error the table stays as it was.
    pub(crate) fn refresh(&mut self, zones: Vec<ZoneInfo>, ids: &mut IdCounter) -> Result<Vec<ZoneId>, CommandError> {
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
        Ok(gone)
    }

    /// The zones as the UI draws them, ordered by kind, then name.
    pub(crate) fn views(&self) -> Vec<ZoneView> {
        let mut zones: Vec<&(ZoneId, ZoneInfo)> = self.zones.values().collect();
        zones.sort_by(|(_, left), (_, right)| {
            (left.kind, &left.name, &left.key).cmp(&(right.kind, &right.name, &right.key))
        });
        zones
            .into_iter()
            .map(|(id, info)| ZoneView { id: *id, kind: info.kind, name: info.name.clone(), space: info.space })
            .collect()
    }

    /// The zone with this id, as the port reported it.
    pub(crate) fn info(&self, zone: ZoneId) -> Option<&ZoneInfo> {
        self.zones.values().find(|(id, _)| *id == zone).map(|(_, info)| info)
    }

    /// The startup disk, when it is listed.
    pub(crate) fn startup_disk(&self) -> Option<ZoneId> {
        self.zones.values().find(|(_, info)| info.kind == ZoneKind::StartupDisk).map(|(id, _)| *id)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn zone(key: &str, kind: ZoneKind, name: &str) -> ZoneInfo {
        ZoneInfo { key: ZoneKey::new(key), kind, name: name.to_owned(), root: PathBuf::from(key), space: None }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_zone_id_is_never_reused_after_its_zone_is_gone() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            table.refresh(vec![zone("/Volumes/A", ZoneKind::Volume, "A")], &mut ids).unwrap();
            let first = table.views()[0].id;

            let gone = table.refresh(vec![], &mut ids).unwrap();
            assert_eq!(gone, vec![first]);
            assert!(table.info(first).is_none());

            table.refresh(vec![zone("/Volumes/A", ZoneKind::Volume, "A")], &mut ids).unwrap();
            assert_ne!(table.views()[0].id, first);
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
            let gone = table.refresh(both, &mut ids).unwrap();
            assert_eq!(gone, Vec::<ZoneId>::new());
            assert_eq!(table.startup_disk(), Some(id));
            assert_eq!(table.info(id).map(|info| info.name.as_str()), Some("Disk"));
            assert_eq!(table.views().len(), 2);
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
