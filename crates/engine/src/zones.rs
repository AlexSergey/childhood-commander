//! The zone table: the port's zones under the engine's session ids.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use commander_core::{
    CommandError, SourceError, Text, VolumeInfo, VolumeKind, VolumeView, ZoneAct, ZoneId, ZoneInfo, ZoneKey, ZoneKind,
    ZonePlace, ZoneState, ZoneView,
};

use crate::ids::IdCounter;

/// The zones that are connected now, each with the `ZoneId` it was given, and what is being done to them.
#[derive(Debug, Default)]
pub(crate) struct ZoneTable {
    zones: BTreeMap<ZoneKey, (ZoneId, ZoneInfo)>,
    doing: BTreeMap<ZoneId, Doing>,
}

/// What is being done to a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doing {
    /// The system was asked or will be.
    Now(ZoneAct),
    /// It said yes; the next look at the zones shows it.
    Done(ZoneAct),
}

/// What a refresh of the table changed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Refreshed {
    /// The ids of the zones that are gone.
    pub(crate) gone: Vec<ZoneId>,
    /// Whether the zones as the UI draws them differ: one came, went, or changed its name, space, notice or volume.
    pub(crate) changed: bool,
    /// The zones new to the table, and those whose volume's UUID became known: the favourites' look asks of them.
    pub(crate) came: Vec<ZoneId>,
}

impl ZoneTable {
    /// Gives each key a `ZoneId` the first time it is seen, keeps it while the zone stays with the same epoch, never
    /// reuses one: a key with another epoch is a gone zone and a new one. Returns the zones that are gone and whether a
    /// view changed. On an error the table stays as it was.
    pub(crate) fn refresh(&mut self, zones: Vec<ZoneInfo>, ids: &mut IdCounter) -> Result<Refreshed, CommandError> {
        let before = self.views();
        let mut next = BTreeMap::new();
        for info in zones {
            let id = match self.zones.get(&info.key) {
                Some((id, before)) if before.epoch == info.epoch => *id,
                _ => ZoneId::new(ids.next()?),
            };
            next.insert(info.key.clone(), (id, info));
        }
        let stays = |key: &ZoneKey, id: ZoneId| next.get(key).is_some_and(|(kept, _)| *kept == id);
        let gone: Vec<ZoneId> =
            self.zones.iter().filter(|(key, (id, _))| !stays(key, *id)).map(|(_, (id, _))| *id).collect();
        let has_come = |key: &ZoneKey, id: ZoneId, info: &ZoneInfo| match self.zones.get(key) {
            Some((was, before)) if *was == id => uuid_of(info).is_some() && uuid_of(info) != uuid_of(before),
            _ => true,
        };
        let came = next.iter().filter(|(key, (id, info))| has_come(key, *id, info)).map(|(_, (id, _))| *id).collect();
        self.zones = next;
        // After a success the zone keeps its notice until this look, which shows it gone.
        self.doing.retain(|zone, doing| !gone.contains(zone) && matches!(doing, Doing::Now(_)));
        Ok(Refreshed { gone, changed: self.views() != before, came })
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
                notice: self.closed(*id).or(info.state.refusal()).map(|refusal| Text::new(refusal.text())),
                volume: info.volume.as_ref().map(|volume| volume_view(volume, info.state)),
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

    /// Whether the zone is listed and can be used now.
    pub(crate) fn is_ready(&self, zone: ZoneId) -> bool {
        self.closed(zone).is_none() && self.info(zone).is_some_and(|info| info.state.refusal().is_none())
    }

    /// The zones `act` on `zone` takes: an eject every zone of its `device`, the others `zone` alone.
    pub(crate) fn taken_by(&self, zone: ZoneId, act: ZoneAct) -> Vec<ZoneId> {
        let device = self.info(zone).and_then(|info| info.volume.as_ref()).map(|volume| volume.device.as_str());
        match (act, device) {
            (ZoneAct::Eject, Some(device)) => {
                let of_the_device =
                    |info: &ZoneInfo| info.volume.as_ref().is_some_and(|volume| volume.device == device);
                let mut taken: Vec<ZoneId> =
                    self.zones.values().filter(|(_, info)| of_the_device(info)).map(|(id, _)| *id).collect();
                taken.sort_unstable();
                taken
            }
            _ => vec![zone],
        }
    }

    /// The system will be asked for `act` on `zones`.
    pub(crate) fn begin_act(&mut self, zones: &[ZoneId], act: ZoneAct) {
        for zone in zones {
            self.doing.insert(*zone, Doing::Now(act));
        }
    }

    /// The system refused, or did not answer: the zones are as before the act.
    pub(crate) fn act_failed(&mut self, zones: &[ZoneId]) {
        for zone in zones {
            self.doing.remove(zone);
        }
    }

    /// The system said yes; the mark stays until the next look at the zones.
    pub(crate) fn act_done(&mut self, zones: &[ZoneId]) {
        for zone in zones {
            if let Some(Doing::Now(act)) = self.doing.get(zone).copied() {
                self.doing.insert(*zone, Doing::Done(act));
            }
        }
    }

    /// What is being done to the zone, asked or already said yes to.
    pub(crate) fn running_act(&self, zone: ZoneId) -> Option<ZoneAct> {
        self.doing.get(&zone).map(|(Doing::Now(act) | Doing::Done(act))| *act)
    }

    /// Why nothing of the zone may be opened or read, whatever its source would say: `Leaving` from an eject's or an
    /// unmount's start until the zone is gone or the act failed; `NotMounted` for a volume that is not mounted, whose
    /// empty root joined with a name would be a path beside the app's own folder.
    pub(crate) fn closed(&self, zone: ZoneId) -> Option<SourceError> {
        let leaving = match self.doing.get(&zone) {
            Some(Doing::Now(ZoneAct::Eject | ZoneAct::Unmount) | Doing::Done(ZoneAct::Eject | ZoneAct::Unmount)) => {
                Some(SourceError::Leaving)
            }
            Some(Doing::Now(ZoneAct::Mount) | Doing::Done(ZoneAct::Mount)) | None => None,
        };
        let not_mounted = || self.info(zone).filter(|info| info.state == ZoneState::NotMounted);
        leaving.or_else(|| not_mounted().map(|_| SourceError::NotMounted))
    }

    /// The mounted zone of the disk whose root is the longest above `path`. A zone without a root is never it.
    pub(crate) fn zone_at(&self, path: &Path) -> Option<ZoneId> {
        let holds = |info: &ZoneInfo| is_mounted_disk(info) && path.starts_with(&info.root);
        let holding = self.zones.values().filter(|(_, info)| holds(info));
        holding.max_by_key(|(_, info)| info.root.components().count()).map(|(id, _)| *id)
    }

    /// The roots of the disk zones, mounted (`is_on_disk`, a root not empty).
    pub(crate) fn disk_roots(&self) -> Vec<PathBuf> {
        self.zones.values().filter(|(_, info)| is_mounted_disk(info)).map(|(_, info)| info.root.clone()).collect()
    }

    /// Whether the zone is listed and on the disk.
    pub(crate) fn is_on_disk(&self, zone: ZoneId) -> bool {
        self.info(zone).is_some_and(|info| info.kind.is_on_disk())
    }

    /// Whether the zone is listed and a network volume.
    pub(crate) fn is_network(&self, zone: ZoneId) -> bool {
        self.info(zone).and_then(|info| info.volume.as_ref()).is_some_and(|volume| volume.kind == VolumeKind::Network)
    }

    /// The zone listed under `key`, with its id.
    pub(crate) fn find(&self, key: &ZoneKey) -> Option<(ZoneId, &ZoneInfo)> {
        self.zones.get(key).map(|(id, info)| (*id, info))
    }

    /// The zone whose volume has this UUID, with its id; the first in key order when two say the same.
    pub(crate) fn with_volume(&self, uuid: &str) -> Option<(ZoneId, &ZoneInfo)> {
        let has_it = |info: &ZoneInfo| uuid_of(info) == Some(uuid);
        self.zones.values().find(|(_, info)| has_it(info)).map(|(id, info)| (*id, info))
    }

    /// The startup disk, when it is listed.
    pub(crate) fn startup_disk(&self) -> Option<ZoneId> {
        self.zones.values().find(|(_, info)| info.kind == ZoneKind::StartupDisk).map(|(id, _)| *id)
    }
}

/// The UUID of the zone's volume, when it is known.
fn uuid_of(info: &ZoneInfo) -> Option<&str> {
    info.volume.as_ref().and_then(|volume| volume.uuid.as_deref())
}

/// Whether the zone is on the disk and mounted. `Path::starts_with("")` is true of every path: an empty root is left
/// out by name.
fn is_mounted_disk(info: &ZoneInfo) -> bool {
    info.kind.is_on_disk() && !info.root.as_os_str().is_empty()
}

fn volume_view(volume: &VolumeInfo, state: ZoneState) -> VolumeView {
    VolumeView {
        kind: volume.kind,
        read_only: volume.read_only,
        can_eject: volume.acts.contains(&ZoneAct::Eject),
        what: volume.kind.text(),
        mounted: state != ZoneState::NotMounted,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use commander_core::{ByteSize, SourceError, Space, TextKey, ZoneParts, ZoneState};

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
            epoch: 0,
            volume: None,
        }
    }

    fn volume(kind: VolumeKind, read_only: bool, acts: &[ZoneAct]) -> ZoneInfo {
        let info = VolumeInfo { kind, read_only, device: "disk4".to_owned(), acts: acts.to_vec(), uuid: None };
        ZoneInfo { volume: Some(info), ..zone("/Volumes/A", ZoneKind::Volume, "A") }
    }

    /// A removable volume of the disk `device`, mounted at `root`.
    fn on(device: &str, root: &str) -> ZoneInfo {
        let acts = VolumeKind::Removable.acts().to_vec();
        let info =
            VolumeInfo { kind: VolumeKind::Removable, read_only: false, device: device.to_owned(), acts, uuid: None };
        ZoneInfo { volume: Some(info), ..zone(root, ZoneKind::Volume, root) }
    }

    /// The table of `zones` and the id of each, in the order given.
    fn table_of(zones: Vec<ZoneInfo>) -> (ZoneTable, Vec<ZoneId>) {
        let keys: Vec<ZoneKey> = zones.iter().map(|info| info.key.clone()).collect();
        let mut table = ZoneTable::default();
        table.refresh(zones, &mut IdCounter::new()).unwrap();
        let ids = keys.iter().map(|key| table.zones[key].0).collect();
        (table, ids)
    }

    /// The disk with a startup disk at `/`, two volumes of `disk4` and one of `disk5`.
    fn two_disks() -> Vec<ZoneInfo> {
        vec![
            zone("/", ZoneKind::StartupDisk, "Disk"),
            on("disk4", "/Volumes/A"),
            on("disk4", "/Volumes/B"),
            on("disk5", "/Volumes/C"),
        ]
    }

    const ONE: &str = "6F9619FF-8B86-D011-B42D-00C04FC964FF";
    const OTHER: &str = "0E984725-C51C-4BF4-9960-E1C80E27ABA0";

    /// A removable volume of `disk4` whose UUID is `uuid`.
    fn volume_with(uuid: Option<&str>) -> VolumeInfo {
        let acts = VolumeKind::Removable.acts().to_vec();
        let device = "disk4".to_owned();
        VolumeInfo { kind: VolumeKind::Removable, read_only: false, device, acts, uuid: uuid.map(str::to_owned) }
    }

    fn notice(table: &ZoneTable, zone: ZoneId) -> Option<String> {
        let view = table.views().into_iter().find(|view| view.id == zone).unwrap();
        view.notice.map(|notice| notice.key().as_str().to_owned())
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
            assert_eq!(refreshed, Refreshed { gone: vec![first], changed: true, came: Vec::new() });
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
            assert_eq!(refreshed, Refreshed { gone: Vec::new(), changed: false, came: Vec::new() });
        }

        #[test]
        fn a_key_with_another_epoch_is_a_gone_zone_and_a_new_one() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            let stick = |epoch| ZoneInfo { epoch, ..zone("/Volumes/A", ZoneKind::Volume, "A") };
            table.refresh(vec![stick(1)], &mut ids).unwrap();
            let first = table.views()[0].id;

            let refreshed = table.refresh(vec![stick(2)], &mut ids).unwrap();

            let new = table.views()[0].id;
            assert_eq!(refreshed, Refreshed { gone: vec![first], changed: true, came: vec![new] });
            assert_eq!(table.views().len(), 1);
            assert_ne!(new, first);
            assert!(table.info(first).is_none());
        }

        #[test]
        fn a_refresh_that_runs_out_of_ids_at_a_new_epoch_leaves_the_table_as_it_was() {
            let mut table = ZoneTable::default();
            let stick = |epoch| ZoneInfo { epoch, ..zone("/Volumes/A", ZoneKind::Volume, "A") };
            table.refresh(vec![stick(1)], &mut IdCounter::new()).unwrap();
            let before = table.views();

            let mut spent = IdCounter::starting_at(u32::MAX);

            assert_eq!(table.refresh(vec![stick(2)], &mut spent), Err(CommandError::Internal));
            assert_eq!(table.views(), before);
            assert_eq!(table.info(before[0].id).map(|info| info.epoch), Some(1));
        }

        #[test]
        fn a_zone_without_a_root_holds_no_path() {
            let (table, _) = table_of(vec![zone("", ZoneKind::Volume, "Rootless")]);

            assert_eq!(table.zone_at(Path::new("/Volumes/A/x")), None);
            assert_eq!(table.zone_at(Path::new("x")), None);
        }

        #[test]
        fn a_phones_root_holds_no_path_of_the_mac() {
            let (table, _) = table_of(vec![zone("/", ZoneKind::Phone, "My phone")]);

            assert_eq!(table.zone_at(Path::new("/Volumes/A/x")), None);
        }

        #[test]
        fn a_phone_and_a_zone_without_a_root_are_no_disk_roots() {
            let (table, _) = table_of(vec![
                zone("/", ZoneKind::StartupDisk, "Disk"),
                zone("", ZoneKind::Volume, "Rootless"),
                zone("/phone", ZoneKind::Phone, "My phone"),
                volume(VolumeKind::Removable, false, &[]),
            ]);

            assert_eq!(table.disk_roots(), [PathBuf::from("/"), PathBuf::from("/Volumes/A")]);
        }

        #[test]
        fn an_unmount_takes_no_other_zone_of_the_disk() {
            let (table, ids) = table_of(two_disks());

            assert_eq!(table.taken_by(ids[1], ZoneAct::Unmount), [ids[1]]);
            assert_eq!(table.taken_by(ids[1], ZoneAct::Mount), [ids[1]]);
        }

        #[test]
        fn a_failed_act_opens_the_zone_again() {
            let (mut table, ids) = table_of(two_disks());
            let taken = table.taken_by(ids[1], ZoneAct::Eject);
            table.begin_act(&taken, ZoneAct::Eject);

            table.act_failed(&taken);

            for zone in taken {
                assert_eq!(table.running_act(zone), None);
                assert_eq!(table.closed(zone), None);
                assert!(table.is_ready(zone));
                assert_eq!(notice(&table, zone), None);
            }
        }

        #[test]
        fn a_mount_closes_nothing() {
            let (mut table, ids) = table_of(two_disks());

            table.begin_act(&[ids[1]], ZoneAct::Mount);

            assert_eq!(table.running_act(ids[1]), Some(ZoneAct::Mount));
            assert_eq!((table.closed(ids[1]), table.is_ready(ids[1])), (None, true));
        }

        #[test]
        fn a_zone_that_stays_has_not_come() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            let known = |uuid: &str| ZoneInfo { volume: Some(volume_with(Some(uuid))), ..on("disk4", "/Volumes/A") };
            table.refresh(vec![known(ONE)], &mut ids).unwrap();
            let gone_uuid = ZoneInfo { volume: Some(volume_with(None)), ..on("disk4", "/Volumes/A") };

            let same = table.refresh(vec![known(ONE)], &mut ids).unwrap();
            let lost = table.refresh(vec![gone_uuid], &mut ids).unwrap();

            assert_eq!(same.came, Vec::new());
            assert_eq!(lost.came, Vec::new(), "a UUID no longer known has not come");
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
        fn an_eject_takes_every_zone_of_the_device() {
            let (table, ids) = table_of(two_disks());

            assert_eq!(table.taken_by(ids[2], ZoneAct::Eject), [ids[1], ids[2]]);
            assert_eq!(table.taken_by(ids[3], ZoneAct::Eject), [ids[3]]);
        }

        #[test]
        fn the_longest_root_wins() {
            let mut zones = two_disks();
            zones.push(on("disk6", "/Volumes/A/inner"));
            let (table, ids) = table_of(zones);

            assert_eq!(table.zone_at(Path::new("/Volumes/A/inner/x")), Some(ids[4]));
            assert_eq!(table.zone_at(Path::new("/Volumes/A/innerer")), Some(ids[1]));
            assert_eq!(table.zone_at(Path::new("/Volumes/B")), Some(ids[2]));
            assert_eq!(table.zone_at(Path::new("/Users/me")), Some(ids[0]));
        }

        #[test]
        fn a_closed_zone_says_it_is_leaving() {
            let mut infos = two_disks();
            infos[1].state = ZoneState::NotAnswering;
            let (mut table, ids) = table_of(infos);
            let taken = table.taken_by(ids[1], ZoneAct::Eject);

            table.begin_act(&taken, ZoneAct::Eject);

            for zone in [ids[1], ids[2]] {
                assert_eq!(table.closed(zone), Some(SourceError::Leaving));
                assert!(!table.is_ready(zone));
                assert_eq!(notice(&table, zone).as_deref(), Some("core.source.leaving"));
            }
            assert_eq!((table.closed(ids[3]), notice(&table, ids[3])), (None, None));
        }

        #[test]
        fn a_volume_not_mounted_is_closed_and_drawn_so() {
            let unmounted = ZoneInfo {
                root: PathBuf::new(),
                state: ZoneState::NotMounted,
                ..volume(VolumeKind::Removable, false, &[ZoneAct::Mount])
            };
            let (mut table, ids) = table_of(vec![unmounted]);
            table.begin_act(&[ids[0]], ZoneAct::Mount);

            assert_eq!(table.closed(ids[0]), Some(SourceError::NotMounted));
            assert!(!table.is_ready(ids[0]));
            let view = table.views().remove(0);
            assert_eq!(
                view.notice.map(|notice| notice.key().as_str().to_owned()).as_deref(),
                Some("core.source.not-mounted")
            );
            assert_eq!(view.volume.map(|volume| (volume.mounted, volume.can_eject)), Some((false, false)));
        }

        #[test]
        fn a_done_act_is_forgotten_at_the_next_look() {
            let infos = two_disks();
            let (mut table, ids) = table_of(infos.clone());
            let taken = table.taken_by(ids[3], ZoneAct::Unmount);
            table.begin_act(&taken, ZoneAct::Unmount);
            table.act_done(&taken);
            assert_eq!(notice(&table, ids[3]).as_deref(), Some("core.source.leaving"), "until the zones are read");

            let mut ids_left = IdCounter::starting_at(100);
            table.refresh(infos, &mut ids_left).unwrap();

            assert_eq!(table.running_act(ids[3]), None);
            assert_eq!((table.closed(ids[3]), notice(&table, ids[3])), (None, None));
        }

        #[test]
        fn a_new_zone_and_a_uuid_that_came_in_are_came() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            let stick = |uuid| ZoneInfo { volume: Some(volume_with(uuid)), ..on("disk4", "/Volumes/A") };
            let first = table.refresh(vec![stick(None)], &mut ids).unwrap();
            let id = table.views()[0].id;

            let known = table.refresh(vec![stick(Some(ONE))], &mut ids).unwrap();
            let other = table.refresh(vec![stick(Some(OTHER))], &mut ids).unwrap();

            assert_eq!(first.came, vec![id]);
            assert_eq!(known.came, vec![id], "the UUID came in: the same id");
            assert_eq!(other.came, vec![id], "another UUID at the same key");
        }

        #[test]
        fn a_kept_zone_keeps_its_id() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            table.refresh(vec![zone("/", ZoneKind::StartupDisk, "Disk")], &mut ids).unwrap();
            let id = table.views()[0].id;

            let both = vec![zone("/", ZoneKind::StartupDisk, "Disk"), zone("/Volumes/B", ZoneKind::Volume, "B")];
            let refreshed = table.refresh(both, &mut ids).unwrap();
            let b = table.find(&ZoneKey::new("/Volumes/B")).unwrap().0;
            assert_eq!(refreshed, Refreshed { gone: Vec::new(), changed: true, came: vec![b] });
            assert_eq!(table.startup_disk(), Some(id));
            assert_eq!(table.info(id).map(|info| info.name.as_str()), Some("Disk"));
            assert_eq!(table.views().len(), 2);
        }

        #[test]
        fn the_same_epoch_keeps_the_id() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            let stick = |name| ZoneInfo { epoch: 7, ..zone("/Volumes/A", ZoneKind::Volume, name) };
            table.refresh(vec![stick("A")], &mut ids).unwrap();
            let id = table.views()[0].id;

            let refreshed = table.refresh(vec![stick("B")], &mut ids).unwrap();

            assert_eq!(refreshed, Refreshed { gone: Vec::new(), changed: true, came: Vec::new() });
            assert_eq!(table.views()[0].id, id);
        }

        #[test]
        fn a_changed_space_is_a_change() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            table.refresh(vec![zone("/", ZoneKind::StartupDisk, "Disk")], &mut ids).unwrap();
            let space = Space { free: ByteSize::new(1), total: ByteSize::new(2) };
            let fuller = ZoneInfo { space: Some(space), ..zone("/", ZoneKind::StartupDisk, "Disk") };
            let refreshed = table.refresh(vec![fuller], &mut ids).unwrap();
            assert_eq!(refreshed, Refreshed { gone: Vec::new(), changed: true, came: Vec::new() });
            assert_eq!(table.views()[0].space, Some(space));
        }

        #[test]
        fn a_volume_that_became_read_only_is_a_change_and_keeps_its_id() {
            let mut table = ZoneTable::default();
            let mut ids = IdCounter::new();
            let card = |read_only| vec![volume(VolumeKind::Removable, read_only, &[])];
            table.refresh(card(false), &mut ids).unwrap();
            let id = table.views()[0].id;

            for read_only in [true, false] {
                let refreshed = table.refresh(card(read_only), &mut ids).unwrap();

                assert_eq!(refreshed, Refreshed { gone: Vec::new(), changed: true, came: Vec::new() });
                let view = table.views().remove(0);
                assert_eq!((view.id, view.volume.map(|volume| volume.read_only)), (id, Some(read_only)));
            }
        }

        #[test]
        fn a_volumes_view_has_its_kind_in_words() {
            let rows: [(VolumeKind, &[ZoneAct], &str, bool); 3] = [
                (VolumeKind::Removable, &[ZoneAct::Eject, ZoneAct::Unmount], "core.volume.removable", true),
                (VolumeKind::External, &[ZoneAct::Unmount], "core.volume.external", false),
                (VolumeKind::Internal, &[], "core.volume.internal", false),
            ];
            for (kind, acts, key, can_eject) in rows {
                let mut table = ZoneTable::default();
                table.refresh(vec![volume(kind, true, acts)], &mut IdCounter::new()).unwrap();

                let what = Text::new(TextKey::new(key).unwrap());
                let view = VolumeView { kind, read_only: true, can_eject, what, mounted: true };
                assert_eq!(table.views()[0].volume, Some(view));
            }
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
                assert_eq!(refreshed, Refreshed { gone: Vec::new(), changed: true, came: Vec::new() });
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
