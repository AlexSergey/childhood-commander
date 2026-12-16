//! Several `Zones` as one: the disk's and the phones'.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use crate::cancel::CancelToken;
use crate::disks::{DiskError, ZoneAct};
use crate::source::FolderSource;
use crate::zone::{ZoneInfo, ZoneKey, Zones, ZonesWatcher};
use crate::zone_files::ZoneFiles;

/// The zones of several parts, the first part's first. It has no lock of its own and does no IO but its parts'.
pub struct JoinedZones {
    parts: Vec<Arc<dyn Zones>>,
}

impl fmt::Debug for JoinedZones {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("JoinedZones").field("parts", &self.parts.len()).finish()
    }
}

impl JoinedZones {
    /// Joins `parts`. Of a key that two of them list the earlier part's is the zone.
    pub fn new(parts: Vec<Arc<dyn Zones>>) -> Self {
        Self { parts }
    }
}

impl Zones for JoinedZones {
    fn list(&self) -> Vec<ZoneInfo> {
        let mut seen = BTreeSet::new();
        let listed = self.parts.iter().flat_map(|part| part.list());
        listed.filter(|zone| seen.insert(zone.key.clone())).collect()
    }

    fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
        self.parts.iter().find_map(|part| part.source(zone))
    }

    /// Asked of the part whose source the zone has, and of no other: a key of the disk never gets a phone's files.
    fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> {
        self.parts.iter().find(|part| part.source(zone).is_some())?.files(zone)
    }

    /// Asked of the part whose source the zone has, as `files`; a zone that is gone is asked of nobody.
    fn look_again(&self, zone: &ZoneKey) {
        if let Some(part) = self.parts.iter().find(|part| part.source(zone).is_some()) {
            part.look_again(zone);
        }
    }

    /// Asked of the first part that lists the key, and of no other: a phone never gets a disk's eject. `Gone` when no part
    /// lists it.
    fn act(&self, zone: &ZoneKey, epoch: u64, act: ZoneAct, cancel: &CancelToken) -> Result<(), DiskError> {
        self.parts.iter().find(|part| part.has(zone)).ok_or(DiskError::Gone)?.act(zone, epoch, act, cancel)
    }

    fn watch(&self, watcher: ZonesWatcher) {
        let watcher: Arc<dyn Fn() + Send + Sync> = Arc::from(watcher);
        for part in &self.parts {
            let watcher = Arc::clone(&watcher);
            part.watch(Box::new(move || watcher()));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::io::Read;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::{
        CancelToken, Capabilities, DiskError, Leftover, ListingSink, NewFile, SourceError, WriteFailure, ZoneAct,
        ZoneError, ZoneFacts, ZoneItem, ZoneKind, ZoneState,
    };

    /// The folders of one part; it lists by the error it answers, which tells whose it is.
    struct Folders(SourceError);

    impl FolderSource for Folders {
        fn capabilities(&self) -> Capabilities {
            Capabilities::none()
        }

        fn list(&self, _: &Path, _: &CancelToken, _: &mut dyn ListingSink) -> Result<(), SourceError> {
            Err(self.0)
        }
    }

    /// Zones that are all there is of it: their keys, whose they are, and files for every key asked.
    struct Part {
        keys: Vec<&'static str>,
        whose: SourceError,
        files: bool,
        lists: AtomicUsize,
        looks: Mutex<Vec<ZoneKey>>,
        acts: Mutex<Vec<(ZoneKey, ZoneAct)>>,
        watcher: Mutex<Option<ZonesWatcher>>,
    }

    impl Part {
        fn new(keys: &[&'static str], whose: SourceError, files: bool) -> Arc<Self> {
            let (lists, looks, acts, watcher) =
                (AtomicUsize::new(0), Mutex::default(), Mutex::default(), Mutex::new(None));
            Arc::new(Self { keys: keys.to_vec(), whose, files, lists, looks, acts, watcher })
        }

        /// The zones whose space it was asked for.
        fn looks(&self) -> Vec<ZoneKey> {
            self.looks.lock().unwrap().clone()
        }

        /// The acts it was asked for.
        fn acts(&self) -> Vec<(ZoneKey, ZoneAct)> {
            self.acts.lock().unwrap().clone()
        }

        fn change(&self) {
            if let Some(watcher) = &*self.watcher.lock().unwrap() {
                watcher();
            }
        }
    }

    impl Zones for Part {
        fn list(&self) -> Vec<ZoneInfo> {
            self.lists.fetch_add(1, Ordering::SeqCst);
            let zone = |key: &&str| ZoneInfo {
                key: ZoneKey::new(*key),
                kind: ZoneKind::Volume,
                name: format!("{key} {:?}", self.whose),
                root: PathBuf::from("/"),
                space: None,
                state: ZoneState::Ready,
                parts: None,
                epoch: 0,
                volume: None,
            };
            self.keys.iter().map(zone).collect()
        }

        fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
            self.keys.contains(&zone.as_str()).then(|| Arc::new(Folders(self.whose)) as _)
        }

        fn files(&self, _: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> {
            self.files.then(|| Arc::new(NoFiles) as _)
        }

        fn look_again(&self, zone: &ZoneKey) {
            self.looks.lock().unwrap().push(zone.clone());
        }

        /// Every act on a key of its own is done; any other is `Gone`.
        fn act(&self, zone: &ZoneKey, _: u64, act: ZoneAct, _: &CancelToken) -> Result<(), DiskError> {
            self.acts.lock().unwrap().push((zone.clone(), act));
            if self.keys.contains(&zone.as_str()) { Ok(()) } else { Err(DiskError::Gone) }
        }

        fn watch(&self, watcher: ZonesWatcher) {
            *self.watcher.lock().unwrap() = Some(watcher);
        }
    }

    /// Files that do nothing.
    struct NoFiles;

    impl ZoneFiles for NoFiles {
        fn facts(&self) -> Result<ZoneFacts, ZoneError> {
            Err(ZoneError::Unsupported)
        }

        fn look(&self, _: &Path, _: &CancelToken) -> Result<Option<ZoneItem>, ZoneError> {
            Err(ZoneError::Unsupported)
        }

        fn children(&self, _: &ZoneItem, _: &CancelToken) -> Result<Vec<ZoneItem>, ZoneError> {
            Err(ZoneError::Unsupported)
        }

        fn open<'a>(&'a self, _: &ZoneItem, _: &'a CancelToken) -> Result<Box<dyn Read + Send + 'a>, ZoneError> {
            Err(ZoneError::Unsupported)
        }

        fn write_new(
            &self,
            _: &Path,
            _: &NewFile,
            _: &mut dyn Read,
            _: &CancelToken,
            _: &mut dyn FnMut(u64),
        ) -> Result<ZoneItem, WriteFailure> {
            Err(WriteFailure { error: ZoneError::Unsupported, left: Leftover::Nothing })
        }

        fn make_folder(&self, _: &Path) -> Result<ZoneItem, ZoneError> {
            Err(ZoneError::Unsupported)
        }

        fn rename(&self, _: &ZoneItem, _: &OsStr) -> Result<ZoneItem, ZoneError> {
            Err(ZoneError::Unsupported)
        }

        fn move_to(&self, _: &ZoneItem, _: &ZoneItem) -> Result<ZoneItem, ZoneError> {
            Err(ZoneError::Unsupported)
        }

        fn remove(&self, _: &ZoneItem) -> Result<(), ZoneError> {
            Err(ZoneError::Unsupported)
        }
    }

    const DISK: SourceError = SourceError::NotFound;
    const PHONE: SourceError = SourceError::Locked;

    fn joined(parts: &[&Arc<Part>]) -> JoinedZones {
        JoinedZones::new(parts.iter().map(|part| Arc::clone(*part) as _).collect())
    }

    fn names(zones: &JoinedZones) -> Vec<String> {
        zones.list().into_iter().map(|zone| zone.name).collect()
    }

    /// Whose source the key has.
    fn whose(zones: &JoinedZones, key: &str) -> Option<SourceError> {
        let source = zones.source(&ZoneKey::new(key))?;
        source.list(Path::new("/"), &CancelToken::new(), &mut Vec::new()).err()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_key_no_part_lists_has_no_source_and_no_files() {
            let zones = joined(&[&Part::new(&["/"], DISK, true), &Part::new(&["phone:1"], PHONE, true)]);

            assert_eq!(whose(&zones, "phone:2"), None);
            assert!(zones.files(&ZoneKey::new("phone:2")).is_none());
        }

        #[test]
        fn a_key_two_parts_list_is_the_first_ones() {
            let zones = joined(&[&Part::new(&["/", "x"], DISK, false), &Part::new(&["x", "y"], PHONE, true)]);

            assert_eq!(names(&zones), ["/ NotFound", "x NotFound", "y Locked"]);
            assert_eq!(whose(&zones, "x"), Some(DISK));
        }

        #[test]
        fn a_disks_key_never_gets_another_parts_files() {
            let (disk, phone) = (Part::new(&["/"], DISK, false), Part::new(&["phone:1", "/"], PHONE, true));
            let zones = joined(&[&disk, &phone]);

            assert!(zones.files(&ZoneKey::new("/")).is_none());
            assert!(zones.files(&ZoneKey::new("phone:1")).is_some());
            let lists = [&disk, &phone].map(|part| part.lists.load(Ordering::SeqCst));
            assert_eq!(lists, [0, 0], "no part is asked to list for one key");
        }

        #[test]
        fn a_zone_nobody_lists_is_asked_of_nobody() {
            let (disk, phone) = (Part::new(&["/"], DISK, false), Part::new(&["phone:1"], PHONE, true));

            joined(&[&disk, &phone]).look_again(&ZoneKey::new("/Volumes/GONE"));

            assert_eq!([disk.looks(), phone.looks()], [vec![], vec![]]);
        }

        #[test]
        fn an_act_never_reaches_another_part() {
            let (disk, phone) = (Part::new(&["/", "x"], DISK, false), Part::new(&["x", "phone:1"], PHONE, true));

            let acted = joined(&[&disk, &phone]).act(&ZoneKey::new("x"), 1, ZoneAct::Eject, &CancelToken::new());

            assert_eq!(acted, Ok(()));
            assert_eq!(disk.acts(), [(ZoneKey::new("x"), ZoneAct::Eject)]);
            assert_eq!(phone.acts(), []);
        }

        #[test]
        fn an_act_on_a_key_nobody_lists_is_gone() {
            let (disk, phone) = (Part::new(&["/"], DISK, false), Part::new(&["phone:1"], PHONE, true));

            let acted =
                joined(&[&disk, &phone]).act(&ZoneKey::new("/Volumes/GONE"), 1, ZoneAct::Eject, &CancelToken::new());

            assert_eq!(acted, Err(DiskError::Gone));
            assert_eq!([disk.acts(), phone.acts()], [vec![], vec![]]);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_lists_come_in_the_parts_order() {
            let zones = joined(&[&Part::new(&["/", "b"], DISK, false), &Part::new(&["a"], PHONE, true)]);

            assert_eq!(names(&zones), ["/ NotFound", "b NotFound", "a Locked"]);
            assert_eq!((whose(&zones, "b"), whose(&zones, "a")), (Some(DISK), Some(PHONE)));
        }

        #[test]
        fn the_space_is_asked_of_the_part_that_has_the_zone() {
            let (disk, phone) = (Part::new(&["/", "x"], DISK, false), Part::new(&["x", "phone:1"], PHONE, true));
            let zones = joined(&[&disk, &phone]);

            zones.look_again(&ZoneKey::new("phone:1"));
            zones.look_again(&ZoneKey::new("x"));

            assert_eq!(disk.looks(), [ZoneKey::new("x")]);
            assert_eq!(phone.looks(), [ZoneKey::new("phone:1")]);
        }

        #[test]
        fn an_act_goes_to_the_part_that_lists_the_key() {
            let (disk, phone) = (Part::new(&["/"], DISK, false), Part::new(&["phone:1"], PHONE, true));

            let acted =
                joined(&[&disk, &phone]).act(&ZoneKey::new("phone:1"), 1, ZoneAct::Unmount, &CancelToken::new());

            assert_eq!(acted, Ok(()));
            assert_eq!(disk.acts(), []);
            assert_eq!(phone.acts(), [(ZoneKey::new("phone:1"), ZoneAct::Unmount)]);
        }

        /// Counts its calls.
        fn counting(calls: &Arc<AtomicUsize>) -> ZonesWatcher {
            let calls = Arc::clone(calls);
            Box::new(move || {
                calls.fetch_add(1, Ordering::SeqCst);
            })
        }

        #[test]
        fn a_change_in_any_part_calls_the_one_watcher() {
            let (disk, phone) = (Part::new(&["/"], DISK, false), Part::new(&[], PHONE, true));
            let calls = Arc::new(AtomicUsize::new(0));
            joined(&[&disk, &phone]).watch(counting(&calls));

            disk.change();
            phone.change();

            assert_eq!(calls.load(Ordering::SeqCst), 2);
        }

        #[test]
        fn a_later_watcher_replaces_the_earlier_in_every_part() {
            let (disk, phone) = (Part::new(&["/"], DISK, false), Part::new(&[], PHONE, true));
            let zones = joined(&[&disk, &phone]);
            let (first, second) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
            zones.watch(counting(&first));
            zones.watch(counting(&second));

            disk.change();
            phone.change();

            assert_eq!((first.load(Ordering::SeqCst), second.load(Ordering::SeqCst)), (0, 2));
            assert_eq!(Arc::strong_count(&first), 1, "the earlier one is dropped");
        }
    }
}
