//! The startup disk and the mounted volumes as zones.

mod names;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use commander_core::{
    CancelToken, DiskError, DiskInfo, Disks, FolderSource, Space, SpaceProbe, VolumeInfo, VolumeKind, ZoneAct,
    ZoneInfo, ZoneKey, ZoneKind, ZoneState, Zones, ZonesWatcher,
};

use crate::local_source::{LocalFolderSource, Pages};
use crate::slow_source::{Answers, LimitedSource, SlowLimits};
use crate::spaces::{Mounted, Spaces, Told, locked};
use names::{names_of, names_of_not_mounted};

/// Small pages, so that a slow server's rows come soon, and no folder read in part.
const NETWORK_PAGES: Pages = Pages { size: 32, strict: true };

/// The startup disk, then every other mounted volume of `Disks`, each with the last space the probe said (`Spaces`).
/// Neither the list nor a source ever waits for a disk.
///
/// Key and root are the mount point, wherever it is; the name is the label (`names_of`). A volume mounted anew at its
/// path has another epoch. One that is not mounted comes after them, keyed `unmounted:<DiskId>`, with an empty root no
/// path is ever looked for under: no source, no files, no space, and Mount its one act.
pub struct LocalZones {
    disks: Arc<dyn Disks>,
    spaces: Arc<Spaces>,
    /// Whether each network volume answers, with the epoch of its mount.
    answers: Mutex<BTreeMap<ZoneKey, (u64, Arc<Answers>)>>,
    limits: SlowLimits,
    /// Called by the disks, by the spaces and by the answers.
    told: Told,
}

impl LocalZones {
    /// Zones over `disks`, asking `probe` about their space, a network volume waited for as `limits` say; the app passes
    /// `MacDisks` and the `SystemSpace`.
    pub fn new(disks: Arc<dyn Disks>, probe: Arc<dyn SpaceProbe>, limits: SlowLimits) -> Self {
        let told = Told::default();
        Self { disks, spaces: Spaces::new(probe, told.clone()), answers: Mutex::default(), limits, told }
    }

    /// The disks that are mounted, the startup disk first, and those that are not, in the order of the disks.
    fn disks(&self) -> (Vec<DiskInfo>, Vec<DiskInfo>) {
        let mut disks = self.disks.list();
        disks.sort_by_key(|disk| !disk.startup);
        disks.into_iter().partition(|disk| disk.root.is_some())
    }

    /// The disks that are mounted, the startup disk first.
    fn mounted(&self) -> Vec<DiskInfo> {
        self.disks().0
    }

    /// Whether the mount `epoch` of the network volume `key` answers: the same one for each of its listings. Should an
    /// older list of the disks come after a newer one, a silent mount may be taken for a new one, and is asked once more.
    fn answers(&self, key: &ZoneKey, epoch: u64) -> Arc<Answers> {
        let mut known = locked(&self.answers);
        if let Some((_, answers)) = known.get(key).filter(|(mount, _)| *mount == epoch) {
            return Arc::clone(answers);
        }
        let answers = Arc::new(Answers::new(self.told.clone()));
        known.insert(key.clone(), (epoch, Arc::clone(&answers)));
        answers
    }

    /// The state of each of `mounted`, in order: `Ready` until a listing was not answered. A mount that is not among
    /// them is forgotten.
    fn states(&self, mounted: &[DiskInfo]) -> Vec<ZoneState> {
        let network = |disk: &DiskInfo| {
            let root = disk.root.as_deref().filter(|_| disk.kind == VolumeKind::Network)?;
            Some((key_of(root), disk.epoch))
        };
        let mounts: Vec<_> = mounted.iter().map(network).collect();
        let mut known = locked(&self.answers);
        known.retain(|key, (epoch, _)| mounts.iter().flatten().any(|(listed, mount)| listed == key && mount == epoch));
        let answers: Vec<_> = mounts
            .iter()
            .map(|mount| {
                let (key, epoch) = mount.as_ref()?;
                known.get(key).filter(|(known, _)| known == epoch).map(|(_, answers)| Arc::clone(answers))
            })
            .collect();
        drop(known);
        answers.into_iter().map(|answers| answers.map_or(ZoneState::Ready, |answers| answers.state())).collect()
    }
}

fn key_of(root: &Path) -> ZoneKey {
    ZoneKey::new(root.to_string_lossy())
}

/// The key of the zone of `disk`: its mount point, or `unmounted:<DiskId>` for one that is not mounted. Neither meets a
/// phone's `phone:`, nor one another: a mount point is a whole path.
fn key_of_disk(disk: &DiskInfo) -> ZoneKey {
    disk.root.as_deref().map_or_else(|| ZoneKey::new(format!("unmounted:{}", disk.id.as_str())), key_of)
}

/// The zone of a volume that is not mounted: an empty root, no space, Mount alone.
fn not_mounted_zone(disk: DiskInfo, name: String) -> ZoneInfo {
    let key = key_of_disk(&disk);
    let volume = VolumeInfo {
        kind: disk.kind,
        read_only: false,
        device: disk.device,
        acts: vec![ZoneAct::Mount],
        uuid: disk.uuid,
    };
    ZoneInfo {
        key,
        kind: ZoneKind::Volume,
        name,
        root: PathBuf::new(),
        space: None,
        state: ZoneState::NotMounted,
        parts: None,
        epoch: disk.epoch,
        volume: Some(volume),
    }
}

impl fmt::Debug for LocalZones {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalZones").finish_non_exhaustive()
    }
}

impl Zones for LocalZones {
    /// From memory: the disks, the last space of each and whether it answers; the space of a volume not seen before
    /// comes later.
    fn list(&self) -> Vec<ZoneInfo> {
        let (mounted, not_mounted) = self.disks();
        let all: Vec<DiskInfo> = mounted.iter().chain(&not_mounted).cloned().collect();
        let others = names_of_not_mounted(&not_mounted, &all);
        let names = names_of(&mounted);
        let volumes = mounted.iter().filter_map(|disk| {
            let root = disk.root.as_deref()?;
            Some(Mounted { key: key_of(root), epoch: disk.epoch, root })
        });
        let spaces = self.spaces.of(&volumes.collect::<Vec<_>>());
        let states = self.states(&mounted);
        let zone = |(((disk, name), space), state): (((DiskInfo, String), Option<Space>), ZoneState)| {
            let root = disk.root?;
            let volume = VolumeInfo {
                kind: disk.kind,
                read_only: disk.read_only,
                device: disk.device,
                acts: disk.kind.acts().to_vec(),
                uuid: disk.uuid,
            };
            Some(ZoneInfo {
                key: key_of(&root),
                kind: if disk.startup { ZoneKind::StartupDisk } else { ZoneKind::Volume },
                name,
                space,
                root,
                state,
                parts: None,
                epoch: disk.epoch,
                // The startup disk is no volume to lock or eject, whatever is said of it.
                volume: (!disk.startup).then_some(volume),
            })
        };
        let zones = mounted.into_iter().zip(names).zip(spaces).zip(states).filter_map(zone);
        let others = not_mounted.into_iter().zip(others).map(|(disk, name)| not_mounted_zone(disk, name));
        zones.chain(others).collect()
    }

    /// From memory: no path is read. Only a network volume has a limit: a disk on a cable may need ten seconds to wake.
    fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
        let is_zone = |disk: &DiskInfo| disk.root.as_deref().is_some_and(|root| key_of(root) == *zone);
        let disk = self.mounted().into_iter().find(is_zone)?;
        if disk.kind != VolumeKind::Network {
            return Some(Arc::new(LocalFolderSource));
        }
        let answers = self.answers(zone, disk.epoch);
        Some(Arc::new(LimitedSource::new(Arc::new(NETWORK_PAGES), answers, self.limits.listing)))
    }

    /// By the disks' list alone: no space is read and no network mount's answers are dropped, whichever thread asks.
    fn has(&self, zone: &ZoneKey) -> bool {
        self.disks.list().iter().any(|disk| key_of_disk(disk) == *zone)
    }

    fn look_again(&self, zone: &ZoneKey) {
        self.spaces.look_again(zone);
    }

    /// The disk whose zone has the key, by the one function that makes the keys, acted on with no lock held; `Gone`
    /// when no disk has it. The list the disks act by must still have that disk with `epoch`, else `Gone`: a disk
    /// mounted anew at the key is never acted on. What may be done to which disk is the disks' to say.
    fn act(&self, zone: &ZoneKey, epoch: u64, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError> {
        let disk = self.disks.list().into_iter().find(|disk| key_of_disk(disk) == *zone).ok_or(DiskError::Gone)?;
        let is_the_one = |list: &[DiskInfo]| {
            let same = list.iter().any(|listed| listed.id == disk.id && listed.epoch == epoch);
            if same { Ok(()) } else { Err(DiskError::Gone) }
        };
        self.disks.act_if(&disk.id, act, cancel, &is_the_one)
    }

    fn watch(&self, watcher: ZonesWatcher) {
        self.told.set(watcher);
        let told = self.told.clone();
        self.disks.watch(Box::new(move || told.tell()));
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::channel;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use commander_core::{
        ByteSize, CancelToken, DiskError, DiskId, DiskInfo, DiskJudge, Disks, DisksWatcher, Entry, FolderSource,
        ListingSink, SourceError, Space, VolumeInfo, VolumeKind, ZoneAct, ZoneInfo, ZoneKey, ZoneKind, ZoneState,
        Zones,
    };
    use commander_testing::{FakeDisks, FakeFolderSource, FakeSpace, FixtureTree, Gate, Node, disk, startup_volume};

    use super::{LocalZones, key_of};
    use crate::SlowLimits;
    use crate::slow_source::LimitedSource;

    const NO_LIMIT: SlowLimits = SlowLimits { listing: Duration::MAX };

    const GUARD: Duration = Duration::from_secs(10);

    fn startup() -> DiskInfo {
        startup_volume(Path::new("/"), "Macintosh HD")
    }

    fn stick() -> DiskInfo {
        disk(Path::new("/Volumes/STICK"), "STICK", VolumeKind::Removable)
    }

    /// A volume `label` of the disk `disk4` that nobody mounted, its short name `id`.
    fn not_mounted(id: &str, label: &str) -> DiskInfo {
        let card = disk(Path::new("/Volumes/unused"), label, VolumeKind::Removable);
        DiskInfo { id: DiskId::new(id), device: "disk4".to_owned(), root: None, ..card }
    }

    /// The zones over `disks`, no volume with a space. Nothing here reads a path.
    fn zones_of(disks: FakeDisks) -> (LocalZones, Arc<FakeDisks>) {
        let disks = Arc::new(disks);
        (LocalZones::new(Arc::clone(&disks) as _, Arc::new(FakeSpace::new()), NO_LIMIT), disks)
    }

    /// Disks that list the stick of epoch 1, while the list an act resolves on has it mounted anew, epoch 2.
    #[derive(Default)]
    struct Lagging {
        acted: Mutex<bool>,
    }

    impl Disks for Lagging {
        fn list(&self) -> Vec<DiskInfo> {
            vec![startup(), stick()]
        }

        fn watch(&self, _: DisksWatcher) {}

        fn act(&self, disk: &DiskId, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError> {
            self.act_if(disk, act, cancel, &|_| Ok(()))
        }

        fn act_if(&self, _: &DiskId, _: ZoneAct, _: &CancelToken, judge: &DiskJudge<'_>) -> Result<(), DiskError> {
            judge(&[startup(), DiskInfo { epoch: 2, ..stick() }])?;
            *self.acted.lock().unwrap() = true;
            Ok(())
        }
    }

    fn names(zones: &LocalZones) -> Vec<String> {
        zones.list().into_iter().map(|zone| zone.name).collect()
    }

    /// The network volume `SHARE` mounted at `root`.
    fn share(root: &Path) -> DiskInfo {
        disk(root, "SHARE", VolumeKind::Network)
    }

    /// Has a listing of `disk` hang past its limit, until the gate opens.
    fn silence(zones: &LocalZones, disk: &DiskInfo) -> Arc<Gate> {
        let root = disk.root.as_deref().unwrap();
        let (hanging, gate) = FakeFolderSource::new(root, &[]).unwrap().held();
        let answers = zones.answers(&key_of(root), disk.epoch);
        let limited = LimitedSource::new(Arc::new(hanging), answers, Duration::ZERO);
        assert_eq!(limited.list(root, &CancelToken::new(), &mut Vec::new()), Err(SourceError::NotAnswering));
        gate
    }

    fn states(zones: &LocalZones) -> Vec<ZoneState> {
        zones.list().into_iter().map(|zone| zone.state).collect()
    }

    struct PageSizes(Vec<usize>);

    impl ListingSink for PageSizes {
        fn page(&mut self, entries: Vec<Entry>) {
            self.0.push(entries.len());
        }
    }

    /// A folder of 40 files.
    fn forty_files() -> FixtureTree {
        let names: Vec<String> = (0..40).map(|n| format!("f{n}")).collect();
        FixtureTree::build(&names.iter().map(|name| Node::File(name, 0)).collect::<Vec<_>>()).unwrap()
    }

    /// The pages in which the source of the zone at `root` lists it.
    fn pages_of(zones: &LocalZones, root: &Path) -> Vec<usize> {
        let mut pages = PageSizes(Vec::new());
        let source = zones.source(&key_of(root)).unwrap();
        source.list(root, &CancelToken::new(), &mut pages).unwrap();
        pages.0
    }

    /// The names listed at each call of the zones' watcher, read by the watcher itself.
    fn heard(zones: &Arc<LocalZones>) -> Arc<Mutex<Vec<Vec<String>>>> {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (reader, lists) = (Arc::downgrade(zones), Arc::clone(&heard));
        zones.watch(Box::new(move || {
            let listed = names(&reader.upgrade().unwrap());
            lists.lock().unwrap().push(listed);
        }));
        heard
    }

    /// Lists `zones` until each has its space, told by their watcher.
    fn listed_with_spaces(zones: &LocalZones) -> Vec<ZoneInfo> {
        let (tell, told) = channel();
        zones.watch(Box::new(move || tell.send(()).unwrap_or_default()));
        loop {
            let listed = zones.list();
            if listed.iter().all(|zone| zone.space.is_some()) {
                return listed;
            }
            told.recv_timeout(GUARD).expect("a space within the guard");
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_act_on_an_unknown_zone_is_gone() {
            let (zones, disks) = zones_of(FakeDisks::new().with(startup()).with(stick()));

            let acted = zones.act(&ZoneKey::new("/Volumes/OTHER"), 1, ZoneAct::Eject, &CancelToken::new());

            assert_eq!(acted, Err(DiskError::Gone));
            assert_eq!(disks.acts(), []);
        }

        #[test]
        fn an_act_accepted_on_one_epoch_never_reaches_the_next() {
            let (zones, disks) = zones_of(FakeDisks::new().with(startup()).with(stick()));
            let accepted = zones.list().remove(1);
            disks.remount(&stick().id);

            for act in [ZoneAct::Eject, ZoneAct::Unmount, ZoneAct::Mount] {
                let acted = zones.act(&accepted.key, accepted.epoch, act, &CancelToken::new());

                assert_eq!(acted, Err(DiskError::Gone), "{act:?}");
            }
            assert_eq!(disks.acts(), []);
        }

        #[test]
        fn a_key_no_disk_has_is_not_a_zone_and_asks_the_spaces_nothing() {
            let (zones, _) = zones_of(FakeDisks::new().with(startup()).with(stick()));

            assert!(!zones.has(&key_of(Path::new("/Volumes/OTHER"))));
            assert!(!zones.has(&ZoneKey::new("phone:1")));
        }

        #[test]
        fn the_epoch_is_judged_on_the_list_the_act_resolves_on() {
            let disks = Arc::new(Lagging::default());
            let zones = LocalZones::new(Arc::clone(&disks) as _, Arc::new(FakeSpace::new()), NO_LIMIT);

            let acted = zones.act(&key_of(Path::new("/Volumes/STICK")), 1, ZoneAct::Eject, &CancelToken::new());

            assert_eq!(acted, Err(DiskError::Gone));
            assert!(!*disks.acted.lock().unwrap());
        }

        #[test]
        fn an_act_on_the_startup_disk_is_the_disks_to_refuse() {
            let disks = FakeDisks::new().with(startup()).refusing(ZoneAct::Eject, DiskError::Unsupported);
            let (zones, disks) = zones_of(disks);

            let acted = zones.act(&key_of(Path::new("/")), 1, ZoneAct::Eject, &CancelToken::new());

            assert_eq!(acted, Err(DiskError::Unsupported));
            assert_eq!(disks.acts(), [(startup().id, ZoneAct::Eject)]);
            disks.assert_kept();
        }

        #[test]
        fn the_list_comes_while_every_space_hangs() {
            let disks = FakeDisks::new().with(startup()).with(stick());
            let space = Space { free: ByteSize::new(5), total: ByteSize::new(10) };
            let (spaces, gate) = FakeSpace::new().with(Path::new("/"), space).held(Path::new("/"));
            let zones = LocalZones::new(Arc::new(disks), Arc::new(spaces), NO_LIMIT);

            let listed = zones.list();

            assert!(gate.wait_until_reached());
            let shown: Vec<_> = listed.iter().map(|zone| (zone.name.as_str(), zone.space)).collect();
            assert_eq!(shown, [("Macintosh HD", None), ("STICK", None)]);
            for zone in &listed {
                zones.look_again(&zone.key);
                assert!(zones.source(&zone.key).is_some());
            }
            assert_eq!(zones.list(), listed);

            // The answers are taken however late they come.
            gate.open();
            assert!(listed_with_spaces(&zones).iter().all(|zone| zone.space == Some(space)));
        }

        #[test]
        fn a_disk_on_a_cable_has_no_limit() {
            let tree = forty_files();
            let limits = SlowLimits { listing: Duration::ZERO };
            let cabled = [VolumeKind::Internal, VolumeKind::External, VolumeKind::Removable, VolumeKind::DiskImage]
                .map(|kind| disk(tree.root(), "DISK", kind));
            for disk in cabled.into_iter().chain([startup_volume(tree.root(), "Macintosh HD")]) {
                let kind = disk.kind;
                let zones = LocalZones::new(Arc::new(FakeDisks::new().with(disk)), Arc::new(FakeSpace::new()), limits);

                assert_eq!(pages_of(&zones, tree.root()), [40], "{kind:?}");
                assert_eq!(states(&zones), [ZoneState::Ready]);
            }
        }

        #[test]
        fn an_answer_of_an_earlier_mount_does_not_change_the_new_one() {
            let root = Path::new("/Volumes/SHARE");
            let (zones, disks) = zones_of(FakeDisks::new().with(share(root)));
            let earlier = zones.answers(&key_of(root), 1);
            let late = silence(&zones, &share(root));
            assert_eq!(states(&zones), [ZoneState::NotAnswering]);

            disks.remount(&share(root).id);
            assert_eq!(states(&zones), [ZoneState::Ready], "nothing of the earlier mount is the new one's");
            let _hanging = silence(&zones, &DiskInfo { epoch: 2, ..share(root) });
            let (tell, told) = channel();
            zones.watch(Box::new(move || tell.send(()).unwrap_or_default()));
            late.open();

            told.recv_timeout(GUARD).unwrap();
            assert_eq!((earlier.state(), states(&zones)), (ZoneState::Ready, vec![ZoneState::NotAnswering]));
        }

        #[test]
        fn a_silent_mount_does_not_refuse_the_one_put_in_its_place() {
            let tree = forty_files();
            let (zones, disks) = zones_of(FakeDisks::new().with(share(tree.root())));
            let _hanging = silence(&zones, &share(tree.root()));

            disks.remount(&share(tree.root()).id);

            // Before anybody listed the zones again.
            assert_eq!(pages_of(&zones, tree.root()), [32, 8]);
        }

        #[test]
        fn a_mount_that_is_gone_is_forgotten() {
            let root = Path::new("/Volumes/SHARE");
            let (zones, disks) = zones_of(FakeDisks::new().with(startup()).with(share(root)));
            let _hanging = silence(&zones, &share(root));

            disks.unplug(&share(root).id);

            assert_eq!(states(&zones), [ZoneState::Ready]);
            assert!(zones.answers.lock().unwrap().is_empty());
        }

        #[test]
        fn a_key_no_longer_listed_has_no_source() {
            let (zones, disks) = zones_of(FakeDisks::new().with(startup()).with(stick()));
            let key = ZoneKey::new("/Volumes/STICK");
            assert!(zones.source(&key).is_some());

            disks.unplug(&stick().id);

            assert!(zones.source(&key).is_none());
            assert!(zones.source(&ZoneKey::new("elsewhere")).is_none());
        }

        #[test]
        fn the_space_is_none_when_the_probe_says_none() {
            let (zones, _) = zones_of(FakeDisks::new().with(startup()).with(stick()));

            let listed = zones.list();

            assert_eq!(listed.len(), 2);
            assert!(listed.iter().all(|zone| zone.space.is_none()), "{listed:?}");
        }

        #[test]
        fn the_startup_disk_is_never_read_only() {
            let sealed = DiskInfo { read_only: true, ..startup() };
            let (zones, _) = zones_of(FakeDisks::new().with(sealed).with(stick()));

            let listed = zones.list();

            assert_eq!(listed[0].kind, ZoneKind::StartupDisk);
            assert_eq!(listed[0].volume, None);
            assert_eq!(listed[1].volume.as_ref().map(|volume| volume.read_only), Some(false));
        }

        #[test]
        fn a_list_without_a_startup_disk_lists_the_volumes_alone() {
            let (zones, _) = zones_of(FakeDisks::new().with(stick()));

            let listed = zones.list();

            assert_eq!(listed.len(), 1);
            assert_eq!((listed[0].kind, listed[0].name.as_str()), (ZoneKind::Volume, "STICK"));
        }

        #[test]
        fn an_unplugged_disk_is_gone_from_the_next_list() {
            let (zones, disks) = zones_of(FakeDisks::new().with(startup()).with(stick()));
            assert_eq!(names(&zones), ["Macintosh HD", "STICK"]);

            disks.unplug(&stick().id);

            assert_eq!(names(&zones), ["Macintosh HD"]);
        }

        #[test]
        fn a_disk_not_mounted_has_no_source_no_files_and_no_space() {
            let spaces = Arc::new(
                FakeSpace::new().with(Path::new(""), Space { free: ByteSize::new(1), total: ByteSize::new(2) }),
            );
            let disks = FakeDisks::new().with(not_mounted("disk4s1", "CARD"));
            let zones = LocalZones::new(Arc::new(disks), Arc::clone(&spaces) as _, NO_LIMIT);
            let key = zones.list().remove(0).key;

            zones.look_again(&key);

            assert!(zones.source(&key).is_none());
            assert!(zones.files(&key).is_none());
            assert_eq!(zones.list().remove(0).space, None);
            assert_eq!(spaces.asked(), Vec::<PathBuf>::new(), "its space is never asked for");
        }

        #[test]
        fn it_offers_no_eject() {
            let (zones, disks) = zones_of(FakeDisks::new().with(not_mounted("disk4s1", "CARD")));
            let zone = zones.list().remove(0);

            assert_eq!(zone.volume.map(|volume| volume.acts), Some(vec![ZoneAct::Mount]));
            assert_eq!(zones.act(&zone.key, zone.epoch, ZoneAct::Eject, &CancelToken::new()), Err(DiskError::Gone));
            assert_eq!(disks.acts(), [(DiskId::new("disk4s1"), ZoneAct::Eject)]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_zone_is_told_by_its_key_whether_it_is_mounted_or_not() {
            let card = not_mounted("disk4s1", "CARD");
            let (zones, _) = zones_of(FakeDisks::new().with(startup()).with(stick()).with(card));

            assert!(zones.has(&key_of(Path::new("/Volumes/STICK"))));
            assert!(zones.has(&ZoneKey::new("unmounted:disk4s1")));
        }

        #[test]
        fn an_act_goes_to_the_disk_of_the_zone() {
            let other = disk(Path::new("/Volumes/A"), "A", VolumeKind::External);
            let (zones, disks) = zones_of(FakeDisks::new().with(startup()).with(stick()).with(other));

            let acted = zones.act(&key_of(Path::new("/Volumes/STICK")), 1, ZoneAct::Unmount, &CancelToken::new());

            assert_eq!(acted, Ok(()));
            assert_eq!(disks.acts(), [(stick().id, ZoneAct::Unmount)]);
            let states: Vec<_> = zones.list().into_iter().map(|zone| (zone.name, zone.state)).collect();
            let expected =
                [("Macintosh HD", ZoneState::Ready), ("A", ZoneState::Ready), ("STICK", ZoneState::NotMounted)];
            assert_eq!(states, expected.map(|(name, state)| (name.to_owned(), state)));
        }

        #[test]
        fn the_startup_disk_comes_first_whatever_the_order_of_the_disks() {
            let other = disk(Path::new("/Volumes/A"), "A", VolumeKind::External);
            let disks = FakeDisks::new().with(stick()).with(other).with(startup());
            let space = |free| Space { free: ByteSize::new(free), total: ByteSize::new(10) };
            let spaces = FakeSpace::new().with(Path::new("/"), space(5)).with(Path::new("/Volumes/STICK"), space(3));
            let zones = LocalZones::new(Arc::new(disks), Arc::new(spaces), NO_LIMIT);

            let listed = listed_with_spaces(&zones);

            let shown: Vec<_> = listed.iter().map(|zone| (zone.kind, zone.name.as_str(), zone.space)).collect();
            let expected = [
                (ZoneKind::StartupDisk, "Macintosh HD", Some(space(5))),
                (ZoneKind::Volume, "STICK", Some(space(3))),
                (ZoneKind::Volume, "A", Some(space(5))),
            ];
            assert_eq!(shown, expected);
            assert!(listed.iter().all(|zone| zones.source(&zone.key).is_some()));
        }

        #[test]
        fn a_network_volume_is_listed_in_small_pages() {
            let tree = forty_files();
            let (zones, _) = zones_of(FakeDisks::new().with(share(tree.root())));

            assert_eq!(pages_of(&zones, tree.root()), [32, 8]);
        }

        #[test]
        fn a_silent_network_volume_is_not_answering_in_the_list() {
            let tree = forty_files();
            let (zones, _) = zones_of(FakeDisks::new().with(startup()).with(share(tree.root())));
            let zones = Arc::new(zones);
            let (tell, told) = channel();
            let reader = Arc::downgrade(&zones);
            zones.watch(Box::new(move || {
                let listed = reader.upgrade().map(|zones| states(&zones));
                tell.send(listed).unwrap_or_default();
            }));

            let late = silence(&zones, &share(tree.root()));

            let silent = [ZoneState::Ready, ZoneState::NotAnswering];
            assert_eq!(told.recv_timeout(GUARD).unwrap().unwrap(), silent);
            assert_eq!(states(&zones), silent);
            let source = zones.source(&key_of(tree.root())).unwrap();
            let refused = source.list(tree.root(), &CancelToken::new(), &mut Vec::new());
            assert_eq!(refused, Err(SourceError::NotAnswering), "each listing asks for the source anew");

            late.open();

            assert_eq!(told.recv_timeout(GUARD).unwrap().unwrap(), [ZoneState::Ready, ZoneState::Ready]);
            assert_eq!(pages_of(&zones, tree.root()), [32, 8]);
        }

        #[test]
        fn a_volume_mounted_in_a_folder_of_the_home_is_a_zone() {
            let image = disk(Path::new("/Users/me/mnt"), "Project", VolumeKind::DiskImage);
            let (zones, _) = zones_of(FakeDisks::new().with(startup()).with(image));

            let zone = zones.list().remove(1);

            assert_eq!((zone.kind, zone.name.as_str()), (ZoneKind::Volume, "Project"));
            assert_eq!((zone.key.as_str(), zone.root), ("/Users/me/mnt", PathBuf::from("/Users/me/mnt")));
        }

        #[test]
        fn two_volumes_of_one_label_are_two_zones_told_apart() {
            let second = DiskInfo { root: Some("/Volumes/STICK 1".into()), id: DiskId::new("disk5s1"), ..stick() };
            let (zones, _) = zones_of(FakeDisks::new().with(stick()).with(second));

            assert_eq!(names(&zones), ["STICK", "STICK 1"]);
        }

        #[test]
        fn a_zone_has_the_epoch_of_its_disk() {
            let (zones, disks) = zones_of(FakeDisks::new().with(startup()).with(DiskInfo { epoch: 7, ..stick() }));
            let before = zones.list();

            disks.remount(&stick().id);

            let after = zones.list();
            assert_eq!((before[0].epoch, before[1].epoch), (1, 7));
            assert_eq!((after[0].epoch, after[1].epoch), (1, 8));
            assert_eq!(after[1].key, before[1].key);
        }

        #[test]
        fn a_volume_has_its_kind_its_device_and_its_acts() {
            let second =
                DiskInfo { device: "disk4".to_owned(), ..disk(Path::new("/fake/i"), "I", VolumeKind::Internal) };
            let card = DiskInfo { device: "disk5".to_owned(), ..stick() };
            let (zones, _) = zones_of(FakeDisks::new().with(card).with(second));

            let volumes: Vec<_> = zones.list().into_iter().map(|zone| zone.volume).collect();

            let volume = |kind, device: &str, acts: &[ZoneAct]| {
                Some(VolumeInfo { kind, read_only: false, device: device.to_owned(), acts: acts.to_vec(), uuid: None })
            };
            let expected = [
                volume(VolumeKind::Removable, "disk5", &[ZoneAct::Eject, ZoneAct::Unmount]),
                volume(VolumeKind::Internal, "disk4", &[]),
            ];
            assert_eq!(volumes, expected);
        }

        #[test]
        fn a_volumes_zone_carries_its_uuid() {
            let uuid = |text: &str| Some(text.to_owned());
            let stick = DiskInfo { uuid: uuid("6F9619FF-8B86-D011-B42D-00C04FC964FF"), ..stick() };
            let card =
                DiskInfo { uuid: uuid("0E984725-C51C-4BF4-9960-E1C80E27ABA0"), ..not_mounted("disk5s1", "CARD") };
            let (zones, _) = zones_of(FakeDisks::new().with(startup()).with(stick).with(card));

            let uuids: Vec<_> =
                zones.list().into_iter().map(|zone| zone.volume.and_then(|volume| volume.uuid)).collect();

            let expected =
                [None, uuid("6F9619FF-8B86-D011-B42D-00C04FC964FF"), uuid("0E984725-C51C-4BF4-9960-E1C80E27ABA0")];
            assert_eq!(uuids, expected);
        }

        #[test]
        fn a_read_only_volume_says_so() {
            let (zones, disks) = zones_of(FakeDisks::new().with(DiskInfo { read_only: true, ..stick() }));
            let is_read_only = || zones.list().remove(0).volume.map(|volume| volume.read_only);
            assert_eq!(is_read_only(), Some(true));

            disks.plug(stick());

            assert_eq!(is_read_only(), Some(false));
        }

        #[test]
        fn a_space_looked_at_again_is_told_and_listed() {
            let space = |free| Space { free: ByteSize::new(free), total: ByteSize::new(10) };
            let spaces = Arc::new(FakeSpace::new().with(Path::new("/"), space(5)));
            let zones = LocalZones::new(Arc::new(FakeDisks::new().with(startup())), Arc::clone(&spaces) as _, NO_LIMIT);
            let key = listed_with_spaces(&zones).remove(0).key;
            let (tell, told) = channel();
            zones.watch(Box::new(move || tell.send(()).unwrap_or_default()));

            spaces.set(Path::new("/"), Some(space(4)));
            zones.look_again(&key);

            told.recv_timeout(GUARD).unwrap();
            assert_eq!(zones.list()[0].space, Some(space(4)));
        }

        #[test]
        fn the_watcher_is_called_when_a_disk_comes() {
            let (zones, disks) = zones_of(FakeDisks::new().with(startup()));
            let zones = Arc::new(zones);
            let heard = heard(&zones);

            disks.plug(stick());

            assert_eq!(heard.lock().unwrap().len(), 1);
        }

        #[test]
        fn a_watcher_may_read_the_zones_it_was_called_about() {
            let (zones, disks) = zones_of(FakeDisks::new().with(startup()));
            let zones = Arc::new(zones);
            let heard = heard(&zones);

            disks.plug(stick());
            disks.unplug(&stick().id);

            assert_eq!(*heard.lock().unwrap(), [vec!["Macintosh HD", "STICK"], vec!["Macintosh HD"]]);
        }

        #[test]
        fn a_disk_not_mounted_is_a_zone_that_offers_mount() {
            let card = DiskInfo { epoch: 3, ..not_mounted("disk4s1", "CARD") };
            let (zones, disks) = zones_of(FakeDisks::new().with(card).with(startup()));

            let listed = zones.list();

            let volume = VolumeInfo {
                kind: VolumeKind::Removable,
                read_only: false,
                device: "disk4".to_owned(),
                acts: vec![ZoneAct::Mount],
                uuid: None,
            };
            let expected = ZoneInfo {
                key: ZoneKey::new("unmounted:disk4s1"),
                kind: ZoneKind::Volume,
                name: "CARD".to_owned(),
                root: PathBuf::new(),
                space: None,
                state: ZoneState::NotMounted,
                parts: None,
                epoch: 3,
                volume: Some(volume),
            };
            assert_eq!(listed[0].kind, ZoneKind::StartupDisk);
            assert_eq!(listed[1], expected);
            zones.act(&expected.key, expected.epoch, ZoneAct::Mount, &CancelToken::new()).ok();
            assert_eq!(disks.acts(), [(DiskId::new("disk4s1"), ZoneAct::Mount)]);
        }

        #[test]
        fn an_unmounted_volume_can_be_mounted_again() {
            let (zones, disks) = zones_of(FakeDisks::new().with(startup()).with(stick()));
            let key = key_of(Path::new("/Volumes/STICK"));
            zones.act(&key, 1, ZoneAct::Unmount, &CancelToken::new()).unwrap();
            let unmounted = ZoneKey::new("unmounted:STICK");
            assert_eq!(zones.list()[1].key, unmounted);

            assert_eq!(zones.act(&unmounted, 1, ZoneAct::Mount, &CancelToken::new()), Ok(()));

            let mounted = zones.list().remove(1);
            assert_eq!((mounted.key, mounted.state, mounted.epoch), (key, ZoneState::Ready, 2));
            assert_eq!(disks.acts(), [(stick().id, ZoneAct::Unmount), (stick().id, ZoneAct::Mount)]);
        }

        #[test]
        fn two_of_one_label_show_their_short_names() {
            let disks = FakeDisks::new().with(not_mounted("disk4s1", "CARD")).with(not_mounted("disk4s2", "CARD"));
            let (zones, _) = zones_of(disks.with(not_mounted("disk4s3", "OTHER")));

            assert_eq!(names(&zones), ["CARD (disk4s1)", "CARD (disk4s2)", "OTHER"]);
        }

        #[test]
        fn a_mounted_one_keeps_its_label_beside_one_that_is_not() {
            let second = DiskInfo { root: Some("/Volumes/STICK 1".into()), id: DiskId::new("disk5s1"), ..stick() };
            let disks = FakeDisks::new().with(stick()).with(not_mounted("disk4s1", "STICK")).with(second);
            let (zones, _) = zones_of(disks.with(not_mounted("disk6s1", "CARD")));

            assert_eq!(names(&zones), ["STICK", "STICK 1", "STICK (disk4s1)", "CARD"]);
        }
    }
}
