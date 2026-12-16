use std::ffi::OsStr;
use std::fs::{self, File, FileTimes};
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use commander_core::{
    ByteSize, CancelToken, EntryKind, Leftover, NewFile, NullTrace, Placing, SANDBOX_MARKER, Timestamp, VolumeError,
    VolumeFacts, Volumes, Why, WriteFailure, ZoneError, ZoneFacts, ZoneFiles, ZoneItem,
};
use commander_testing::{
    CopierCall, FakeCopier, FakeTrash, FakeVolumes, TreeSnapshot, apfs_volume, fat_volume, remove_item, rename_item,
    swap_items,
};

use rustix::fs::{AtFlags, CWD, Timespec, Timestamps, utimensat};
use rustix::io::Errno;

use super::{DiskFiles, LEFT_UNLOCKED, LOCKED, items_of, listed, made_folder, renamed_item};
use crate::deletion::Renames;
use crate::deletion::plain::Plain;
use crate::executor::walk::Itself;
use crate::system::watched::{Watched, well};
use crate::system::{MacSystem, System};
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{DiskCopier, DiskPorts, Reach};

/// The sandbox's disk: `home/a.txt`, `home/docs/b.txt` and what a test adds.
struct Disk {
    files: DiskFiles,
    copier: Arc<FakeCopier>,
    sandbox: TestSandbox,
}

/// `home/docs` has facts of its own, so they tell which folder was asked about; it lies on the device of `home`, which
/// the disk's acts are made in.
fn disk() -> Disk {
    let sandbox = test_sandbox();
    let copier = Arc::new(FakeCopier::new(Arc::new(DiskCopier)));
    let docs = VolumeFacts { read_only: true, free: Some(ByteSize::new(7)), ..apfs_volume(1) };
    let volumes = FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)).with(&sandbox.path("home/docs"), docs);
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::<FakeCopier>::clone(&copier),
        volumes: Arc::new(volumes),
        trace: Arc::new(NullTrace),
    };
    let files = DiskFiles::new(Reach::Sandbox(sandbox.root.clone()), Arc::new(ports), sandbox.path("home/docs"));
    Disk { files, copier, sandbox }
}

impl Disk {
    fn path(&self, relative: &str) -> PathBuf {
        self.sandbox.path(relative)
    }

    fn look(&self, relative: &str) -> ZoneItem {
        self.files.look(&self.path(relative), &CancelToken::new()).unwrap().unwrap()
    }

    /// A file of `text`, its date `secs`; what was there is written over in place.
    fn file(&self, relative: &str, text: &str, secs: u64) -> ZoneItem {
        fs::write(self.path(relative), text).unwrap();
        let date = FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
        File::options().write(true).open(self.path(relative)).unwrap().set_times(date).unwrap();
        self.look(relative)
    }

    fn write(&self, relative: &str, size: u64, bytes: &mut dyn Read) -> Result<ZoneItem, WriteFailure> {
        let new = NewFile { size: ByteSize::new(size), modified: None };
        self.files.write_new(&self.path(relative), &new, bytes, &CancelToken::new(), &mut |_| {})
    }

    fn text(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).unwrap()
    }

    /// The error of opening `item`.
    fn not_opened(&self, item: &ZoneItem) -> ZoneError {
        self.files.open(item, &CancelToken::new()).err().unwrap()
    }

    /// Puts a link to `to` where `relative` was; that is at `aside` then.
    fn link_instead(&self, relative: &str, aside: &str) {
        self.sandbox.tree.rename(&format!("sandbox/{relative}"), &format!("sandbox/{aside}")).unwrap();
        symlink(self.path(aside), self.path(relative)).unwrap();
    }

    /// The user locks it; unlocked again at the end, as the tree could not be removed.
    fn lock(&self, relative: &str) -> Unlock {
        set_flags(&self.path(relative), commander_macos::UF_IMMUTABLE);
        Unlock(self.path("home"))
    }

    fn is_locked(&self, relative: &str) -> bool {
        commander_macos::is_locked(fs::symlink_metadata(self.path(relative)).unwrap().st_flags())
    }
}

fn set_flags(path: &Path, flags: u32) {
    commander_macos::set_flags(File::open(path).unwrap().as_fd(), flags).unwrap();
}

/// Unlocks every file of the folder when dropped, wherever a swap left it.
struct Unlock(PathBuf);

impl Drop for Unlock {
    fn drop(&mut self) {
        for entry in fs::read_dir(&self.0).into_iter().flatten().flatten() {
            if let Ok(file) = File::open(entry.path()) {
                let _ = commander_macos::set_flags(file.as_fd(), 0);
            }
        }
    }
}

fn failed<T>(kind: &str) -> Result<T, ZoneError> {
    Err(ZoneError::Failed { kind: kind.to_owned() })
}

fn refused(error: ZoneError) -> WriteFailure {
    WriteFailure { error, left: Leftover::Nothing }
}

fn left(failure: WriteFailure) -> ZoneItem {
    match failure.left {
        Leftover::Item(item) => *item,
        other => unreachable!("{other:?}"),
    }
}

/// The Mac's system, but for what a test makes fail; it remembers what was synced.
#[derive(Default)]
struct FakeSystem {
    /// What a full and a plain sync answer.
    full: Option<Errno>,
    plain: Option<Errno>,
    no_restore: bool,
    /// Runs right after a lock was taken off.
    unlocked: Option<Box<dyn Fn() + Send + Sync>>,
    /// Runs right before a lock is taken off.
    before_unlock: Option<Box<dyn Fn() + Send + Sync>>,
    synced: Mutex<Vec<String>>,
}

impl FakeSystem {
    fn sync(&self, how: &str, file: &File, error: Option<Errno>) -> io::Result<()> {
        let metadata = file.metadata()?;
        self.synced.lock().unwrap().push(format!("{how}: {} bytes @{}", metadata.len(), metadata.mtime()));
        error.map_or(Ok(()), |errno| Err(errno.into()))
    }

    fn synced(&self) -> Vec<String> {
        self.synced.lock().unwrap().clone()
    }
}

impl System for FakeSystem {
    fn full_sync(&self, file: &File) -> io::Result<()> {
        self.sync("full", file, self.full)
    }

    fn plain_sync(&self, file: &File) -> io::Result<()> {
        self.sync("plain", file, self.plain)
    }

    fn clear_lock(&self, path: &Path, was: &Itself) -> io::Result<Option<u32>> {
        self.before_unlock.iter().for_each(|act| act());
        let flags = MacSystem.clear_lock(path, was)?;
        self.unlocked.iter().for_each(|act| act());
        Ok(flags)
    }

    fn restore_flags(&self, path: &Path, flags: u32) -> io::Result<()> {
        if self.no_restore { Err(Errno::IO.into()) } else { MacSystem.restore_flags(path, flags) }
    }
}

/// `new`, dated 1 000 000, written as `home/new.txt` over `system`.
fn written_over(disk: &mut Disk, system: &Arc<FakeSystem>) -> Result<ZoneItem, WriteFailure> {
    disk.files.system = Arc::<FakeSystem>::clone(system);
    let new = NewFile { size: ByteSize::new(3), modified: Some(Timestamp::from_secs(1_000_000)) };
    disk.files.write_new(&disk.path("home/new.txt"), &new, &mut &b"new"[..], &CancelToken::new(), &mut |_| {})
}

/// A source that does `act` at its first read.
struct Meanwhile<F>(Option<F>, &'static [u8]);

impl<F: FnOnce()> Read for Meanwhile<F> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if let Some(act) = self.0.take() {
            act();
        }
        self.1.read(into)
    }
}

/// The sandbox's disk as FAT, `._` files and all.
fn fat_disk() -> Disk {
    let sandbox = test_sandbox();
    let copier = Arc::new(FakeCopier::new(Arc::new(DiskCopier)));
    let volumes = FakeVolumes::new().with(sandbox.root.path(), fat_volume(1));
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::<FakeCopier>::clone(&copier),
        volumes: Arc::new(volumes),
        trace: Arc::new(NullTrace),
    };
    let files = DiskFiles::new(Reach::Sandbox(sandbox.root.clone()), Arc::new(ports), sandbox.path("home"))
        .renaming(Renames::Plain(Arc::new(Plain::fat())));
    Disk { files, copier, sandbox }
}

/// The volumes of the sandbox, FAT through and through, counting how often the facts of a folder are read.
struct Counting {
    inner: FakeVolumes,
    facts: AtomicUsize,
}

impl Volumes for Counting {
    fn device(&self, path: &Path) -> Result<u64, VolumeError> {
        self.inner.device(path)
    }

    fn is_mounted_at(&self, folder: &Path, device: u64, above: u64) -> bool {
        self.inner.is_mounted_at(folder, device, above)
    }

    fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError> {
        self.facts.fetch_add(1, Ordering::SeqCst);
        self.inner.facts(path)
    }
}

/// The sandbox's disk on `volumes`, renaming as FAT does.
fn disk_on(volumes: Arc<dyn Volumes>) -> Disk {
    let sandbox = test_sandbox();
    let copier = Arc::new(FakeCopier::new(Arc::new(DiskCopier)));
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::<FakeCopier>::clone(&copier),
        volumes,
        trace: Arc::new(NullTrace),
    };
    let files = DiskFiles::new(Reach::Sandbox(sandbox.root.clone()), Arc::new(ports), sandbox.path("home"))
        .renaming(Renames::Plain(Arc::new(Plain::fat())));
    Disk { files, copier, sandbox }
}

mod negative {
    use super::*;

    #[test]
    fn a_disk_that_went_answers_gone() {
        let volumes = Arc::new(FakeVolumes::new().with(Path::new("/"), apfs_volume(1)));
        let disk = disk_on(Arc::<FakeVolumes>::clone(&volumes));
        fs::write(disk.path("home/old.txt"), "old").unwrap();
        let (item, old) = (disk.look("home/a.txt"), disk.look("home/old.txt"));
        // Made for a folder whose device could not be read.
        let lost = disk.files.at(&disk.path("home/none"));
        fs::create_dir(disk.path("home/none")).unwrap();
        let before = TreeSnapshot::take(disk.sandbox.tree.root()).unwrap();

        volumes.now_on(&disk.path("home"), 9);

        assert_eq!(disk.write("home/new", 1, &mut &b"n"[..]), Err(refused(ZoneError::Gone)));
        assert_eq!(disk.files.make_folder(&disk.path("home/new")), Err(ZoneError::Gone));
        assert_eq!(rename_item(&disk.files, &item, OsStr::new("b.txt")), Err(ZoneError::Gone));
        assert_eq!(swap_items(&disk.files, &item, &old), Err(ZoneError::Gone));
        assert_eq!(lost.make_folder(&disk.path("home/none/new")), Err(ZoneError::Gone));
        assert_eq!(before.diff(&TreeSnapshot::take(disk.sandbox.tree.root()).unwrap()), "");
    }

    #[test]
    fn a_disk_mounted_anew_on_the_same_device_answers_gone() {
        let volumes = Arc::new(FakeVolumes::new().with(Path::new("/"), apfs_volume(1)));
        volumes.set_epoch(1, 7);
        let disk = disk_on(Arc::<FakeVolumes>::clone(&volumes));
        let item = disk.look("home/a.txt");

        volumes.set_epoch(1, 8);

        assert_eq!(disk.write("home/new", 1, &mut &b"n"[..]), Err(refused(ZoneError::Gone)));
        assert_eq!(disk.files.make_folder(&disk.path("home/new")), Err(ZoneError::Gone));
        assert_eq!(rename_item(&disk.files, &item, OsStr::new("b.txt")), Err(ZoneError::Gone));
        assert!(!disk.path("home/new").exists());
        assert!(!disk.path("home/b.txt").exists());
    }

    #[test]
    fn a_volume_that_cannot_be_read_is_taken_for_one_with_sidecars() {
        let disk = disk_on(Arc::new(FakeVolumes::new()));
        fs::write(disk.path("home/a.txt"), "a").unwrap();
        fs::write(disk.path("home/._a.txt"), "mine").unwrap();
        fs::write(disk.path("home/._new"), "alone").unwrap();
        let item = disk.look("home/a.txt");

        assert_eq!(remove_item(&disk.files, &item), Err(ZoneError::BesideSidecar { sidecar: "._a.txt".to_owned() }));
        assert_eq!(
            disk.files.make_folder(&disk.path("home/._docs")),
            Err(ZoneError::SidecarOf { of: "docs".to_owned() })
        );
        assert_eq!(disk.text("home/a.txt"), "a");
    }

    #[test]
    fn nothing_outside_the_sandbox_is_written_renamed_removed_or_swapped() {
        let disk = disk();
        fs::create_dir_all(disk.path("../outside/empty")).unwrap();
        let outside = disk.sandbox.tree.root().canonicalize().unwrap().join("outside");
        fs::write(outside.join("x.txt"), "x").unwrap();
        fs::write(outside.join("y.txt"), "y").unwrap();
        let at = |path: &Path| disk.files.look(path, &CancelToken::new()).unwrap().unwrap();
        let inside = disk.look("home/a.txt");
        let before = TreeSnapshot::take(disk.sandbox.tree.root()).unwrap();

        // Outside of it, and what is the sandbox's own.
        for item in
            [at(&outside.join("x.txt")), at(&outside.join("empty")), disk.look("EXPECTED.md"), disk.look("home/.Trash")]
        {
            assert_eq!(rename_item(&disk.files, &item, OsStr::new("z")), Err(ZoneError::PermissionDenied), "{item:?}");
            assert_eq!(remove_item(&disk.files, &item), Err(ZoneError::PermissionDenied), "{item:?}");
        }
        for item in [at(&outside.join("y.txt")), disk.look("EXPECTED.md")] {
            assert_eq!(swap_items(&disk.files, &item, &inside), Err(ZoneError::PermissionDenied));
            assert_eq!(swap_items(&disk.files, &inside, &item), Err(ZoneError::PermissionDenied));
            assert_eq!(disk.not_opened(&item), ZoneError::PermissionDenied);
        }
        for path in [outside.join("new"), disk.path("new"), disk.path("home/../new")] {
            let new = NewFile { size: ByteSize::new(1), modified: None };
            let written = disk.files.write_new(&path, &new, &mut &b"n"[..], &CancelToken::new(), &mut |_| {});
            assert_eq!(written, Err(refused(ZoneError::PermissionDenied)), "{path:?}");
            assert_eq!(disk.files.make_folder(&path), Err(ZoneError::PermissionDenied), "{path:?}");
        }

        assert_eq!(before.diff(&TreeSnapshot::take(disk.sandbox.tree.root()).unwrap()), "");
    }

    #[test]
    fn a_name_that_is_a_path_moves_nothing() {
        let disk = disk();
        let item = disk.look("home/a.txt");

        for name in ["docs/a.txt", "..", ".", "", "c.txt/", "/c.txt"] {
            assert_eq!(rename_item(&disk.files, &item, OsStr::new(name)), failed("name"), "{name:?}");
        }
        assert_eq!(disk.look("home/a.txt"), item);
    }

    #[test]
    fn nothing_is_made_beside_its_file_as_a_sidecar_for_a_phone() {
        let disk = fat_disk();
        let of = |of: &str| ZoneError::SidecarOf { of: of.to_owned() };

        assert_eq!(disk.write("home/._a.txt", 1, &mut &b"n"[..]), Err(refused(of("a.txt"))));
        assert_eq!(disk.files.make_folder(&disk.path("home/._docs")), Err(of("docs")));
        assert!(!disk.path("home/._a.txt").exists() && !disk.path("home/._docs").exists());
    }

    #[test]
    fn a_file_of_its_own_beside_an_item_is_never_removed_or_replaced_with_it() {
        let disk = fat_disk();
        fs::write(disk.path("home/._a.txt"), "mine").unwrap();
        let old = disk.file("home/a.txt", "old", 1);
        let new = disk.file("home/new.txt", "new", 1);
        let beside = || ZoneError::BesideSidecar { sidecar: "._a.txt".to_owned() };

        assert_eq!(remove_item(&disk.files, &old), Err(beside()));
        assert_eq!(swap_items(&disk.files, &new, &old), Err(beside()));
        assert_eq!((disk.text("home/a.txt"), disk.text("home/._a.txt")), ("old".to_owned(), "mine".to_owned()));
    }

    #[test]
    fn a_marker_lost_between_two_acts_refuses_the_next() {
        let disk = disk();
        disk.write("home/one.txt", 1, &mut &b"1"[..]).unwrap();
        let item = disk.look("home/one.txt");
        disk.sandbox.tree.rename(&format!("sandbox/{SANDBOX_MARKER}"), "marker").unwrap();

        assert_eq!(disk.write("home/two.txt", 1, &mut &b"2"[..]), Err(refused(ZoneError::PermissionDenied)));
        assert_eq!(remove_item(&disk.files, &item), Err(ZoneError::PermissionDenied));
        assert_eq!(disk.look("home/one.txt"), item);
        assert!(!disk.path("home/two.txt").exists());
    }

    #[test]
    fn a_link_on_the_way_is_never_followed() {
        let disk = disk();
        let item = disk.look("home/docs/b.txt");
        // The very same file is still there by its path, through the link.
        disk.link_instead("home/docs", "home/aside");

        assert_eq!(disk.write("home/docs/new.txt", 1, &mut &b"n"[..]), Err(refused(ZoneError::PermissionDenied)));
        assert_eq!(disk.files.make_folder(&disk.path("home/docs/new")), Err(ZoneError::PermissionDenied));
        assert_eq!(remove_item(&disk.files, &item), Err(ZoneError::PermissionDenied));
        assert_eq!(rename_item(&disk.files, &item, OsStr::new("c.txt")), Err(ZoneError::PermissionDenied));
        assert_eq!(disk.not_opened(&item), ZoneError::PermissionDenied);
        assert_eq!(disk.files.open_written(&item).err(), Some(ZoneError::PermissionDenied));
        let names: Vec<_> =
            fs::read_dir(disk.path("home/aside")).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(names, ["b.txt"]);
    }

    #[test]
    fn a_link_is_never_opened() {
        let disk = disk();
        symlink(disk.path("home/docs/b.txt"), disk.path("home/link")).unwrap();
        let link = disk.look("home/link");
        assert_eq!(link.kind, EntryKind::Link);
        let file = disk.look("home/a.txt");
        disk.link_instead("home/a.txt", "home/aside.txt");

        assert_eq!(disk.not_opened(&link), ZoneError::Changed);
        assert_eq!(disk.not_opened(&file), ZoneError::Changed);
        assert_eq!(disk.files.open_written(&file).err(), Some(ZoneError::Changed));
    }

    #[test]
    fn a_fifo_is_never_opened() {
        let disk = disk();
        let file = disk.file("home/pipe", "x", 1);
        disk.sandbox.tree.rename("sandbox/home/pipe", "sandbox/home/aside").unwrap();
        disk.sandbox.tree.fifo("sandbox/home/pipe").unwrap();

        // Nobody writes into it: an open that waited would never end.
        assert_eq!(disk.not_opened(&file), ZoneError::Changed);
        assert_eq!(Err(disk.not_opened(&disk.look("home/pipe"))), failed::<()>("special"));
        assert!(disk.files.is_special(&disk.path("home/pipe")));
        for other in ["home/a.txt", "home/docs", "home/none"] {
            assert!(!disk.files.is_special(&disk.path(other)), "{other}");
        }
    }

    #[test]
    fn a_file_rewritten_in_the_same_second_is_changed() {
        let disk = disk();
        let planned = disk.file("home/c.txt", "one", 1_000_000);
        let other = disk.look("home/a.txt");

        let now = disk.file("home/c.txt", "two", 1_000_000);

        assert_eq!((now.size, now.modified), (planned.size, planned.modified));
        assert_eq!(disk.not_opened(&planned), ZoneError::Changed);
        assert_eq!(disk.files.open_written(&planned).err(), Some(ZoneError::Changed));
        assert_eq!(remove_item(&disk.files, &planned), Err(ZoneError::Changed));
        assert_eq!(rename_item(&disk.files, &planned, OsStr::new("d.txt")), Err(ZoneError::Changed));
        assert_eq!(swap_items(&disk.files, &planned, &other), Err(ZoneError::Changed));
        assert_eq!(swap_items(&disk.files, &other, &planned), Err(ZoneError::Changed));
        assert_eq!(disk.look("home/c.txt"), now);
    }

    #[test]
    fn a_source_that_shrank_fails_the_write_and_leaves_its_item() {
        let disk = disk();
        let source = disk.file("home/c.txt", "six by", 1);
        let cancel = CancelToken::new();
        let mut reader = disk.files.open(&source, &cancel).unwrap();
        File::options().write(true).open(disk.path("home/c.txt")).unwrap().set_len(4).unwrap();

        let failure = disk.write("home/new.txt", 6, &mut reader).unwrap_err();

        assert_eq!(failure.error, ZoneError::Changed);
        let left = left(failure);
        assert_eq!(left, disk.look("home/new.txt"));
        assert_eq!(disk.text("home/new.txt"), "six ");
        // What the failure names is what the deletion point can remove.
        assert_eq!(remove_item(&disk.files, &left), Ok(()));
    }

    #[test]
    fn a_source_that_grew_gives_only_the_size_planned() {
        let disk = disk();
        let source = disk.file("home/c.txt", "four", 1);
        let cancel = CancelToken::new();
        let mut reader = disk.files.open(&source, &cancel).unwrap();
        File::options().append(true).open(disk.path("home/c.txt")).unwrap().write_all(b" and more").unwrap();

        let mut read = String::new();
        reader.read_to_string(&mut read).unwrap();

        assert_eq!(read, "four");
    }

    #[test]
    fn a_cancelled_read_stops() {
        let disk = disk();
        let cancel = CancelToken::new();
        let mut reader = disk.files.open(&disk.look("home/a.txt"), &cancel).unwrap();
        cancel.cancel();

        let error = reader.read(&mut [0; 8]).unwrap_err();

        assert_eq!(ZoneError::of(&error), ZoneError::Cancelled);
        assert_eq!(disk.files.look(&disk.path("home"), &cancel), Err(ZoneError::Cancelled));
        assert_eq!(disk.files.children(&disk.look("home"), &cancel), Err(ZoneError::Cancelled));
    }

    #[test]
    fn a_folder_that_another_took_the_place_of_since_it_was_looked_at_is_never_listed() {
        let disk = disk();
        fs::create_dir(disk.path("home/m")).unwrap();
        fs::create_dir(disk.path("home/other")).unwrap();
        fs::write(disk.path("home/other/intruder.txt"), "x").unwrap();
        let folder = disk.look("home/m");
        // As a volume mounted on it between the look and the listing.
        disk.sandbox.tree.rename("sandbox/home/m", "sandbox/home/covered").unwrap();
        disk.sandbox.tree.rename("sandbox/home/other", "sandbox/home/m").unwrap();

        assert_eq!(listed(&folder), Err(ZoneError::Changed));
    }

    #[test]
    fn a_failed_source_keeps_its_own_error() {
        struct Unplugged;
        impl Read for Unplugged {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(ZoneError::Gone.into_io())
            }
        }
        let disk = disk();

        let failure = disk.write("home/new.txt", 6, &mut (&b"two"[..]).chain(Unplugged)).unwrap_err();

        assert_eq!(failure.error, ZoneError::Gone);
        assert_eq!(left(failure), disk.look("home/new.txt"));
    }

    #[test]
    fn a_written_file_taken_away_is_not_known_where() {
        for size in [3, 4] {
            let disk = disk();
            // Another file is in the place of the one that is written.
            let act = || {
                disk.sandbox.tree.rename("sandbox/home/new.txt", "sandbox/home/taken.txt").unwrap();
                fs::write(disk.path("home/new.txt"), "of the user").unwrap();
            };

            let failure = disk.write("home/new.txt", size, &mut Meanwhile(Some(act), b"new")).unwrap_err();

            assert_eq!(failure.left, Leftover::Unknown, "{size}");
            assert_eq!((disk.text("home/new.txt"), disk.text("home/taken.txt")), ("of the user".into(), "new".into()));
        }
    }

    #[test]
    fn a_written_file_whose_folder_was_renamed_is_not_known_where() {
        for (size, error) in [(3, ZoneError::Failed { kind: "not-as-sent".to_owned() }), (4, ZoneError::Changed)] {
            let disk = disk();
            let act = || disk.sandbox.tree.rename("sandbox/home/docs", "sandbox/home/other").unwrap();

            let failure = disk.write("home/docs/new.txt", size, &mut Meanwhile(Some(act), b"new")).unwrap_err();

            assert_eq!(failure, WriteFailure { error, left: Leftover::Unknown });
            assert_eq!(disk.text("home/other/new.txt"), "new");
        }
    }

    #[test]
    fn only_a_written_file_that_is_deleted_leaves_nothing() {
        let disk = disk();
        let act = || remove_item(&disk.files, &disk.look("home/new.txt")).unwrap();

        let failure = disk.write("home/new.txt", 3, &mut Meanwhile(Some(act), b"new")).unwrap_err();

        assert_eq!(failure, refused(ZoneError::Failed { kind: "not-as-sent".to_owned() }));
    }

    #[test]
    fn a_write_that_is_not_synced_is_not_written() {
        // An error of the disk is no missing ability: no weaker sync hides it.
        for (full, plain, synced) in
            [(Errno::IO, None, 1), (Errno::NOSPC, None, 1), (Errno::NOTSUP, Some(Errno::IO), 2)]
        {
            let mut disk = disk();
            let system = Arc::new(FakeSystem { full: Some(full), plain, ..FakeSystem::default() });

            let failure = written_over(&mut disk, &system).unwrap_err();

            assert_eq!(left(failure), disk.look("home/new.txt"));
            assert_eq!(system.synced().len(), synced, "{full:?}");
            assert!(disk.files.settle(&disk.path("home/docs")).is_err(), "{full:?}");
        }
    }

    #[test]
    fn a_lock_that_cannot_be_set_back_is_said() {
        let mut disk = disk();
        disk.files.system = Arc::new(FakeSystem { no_restore: true, ..FakeSystem::default() });
        disk.file("home/c.txt", "new", 1);
        let _unlock = disk.lock("home/a.txt");
        let _unlock_new = disk.lock("home/c.txt");

        let swapped = swap_items(&disk.files, &disk.look("home/c.txt"), &disk.look("home/a.txt"));

        assert_eq!(swapped, failed(LEFT_UNLOCKED));
    }

    #[test]
    fn a_lock_taken_off_an_item_written_to_right_after_is_given_back() {
        let mut disk = disk();
        disk.file("home/c.txt", "new", 1);
        let _unlock = disk.lock("home/a.txt");
        let _unlock_new = disk.lock("home/c.txt");
        let path = disk.path("home/a.txt");
        let write = move || fs::write(&path, "written right after").unwrap();
        disk.files.system = Arc::new(FakeSystem { unlocked: Some(Box::new(write)), ..FakeSystem::default() });

        let swapped = swap_items(&disk.files, &disk.look("home/c.txt"), &disk.look("home/a.txt"));

        assert_eq!(swapped, Err(ZoneError::Changed));
        assert!(disk.is_locked("home/a.txt"));
        assert_eq!(disk.text("home/a.txt"), "written right after");
    }

    #[test]
    fn a_lock_is_never_set_on_another_item() {
        let mut disk = disk();
        disk.file("home/c.txt", "new", 1);
        let _unlock = disk.lock("home/a.txt");
        let _unlock_new = disk.lock("home/c.txt");
        // Another program takes the name right after the lock is off.
        let program = DiskFiles::new(disk.files.reach.clone(), Arc::clone(&disk.files.ports), disk.path("home"));
        let path = disk.path("home/a.txt");
        let act = move || {
            let old = program.look(&path, &CancelToken::new()).unwrap().unwrap();
            rename_item(&program, &old, OsStr::new("aside.txt")).unwrap();
            fs::write(&path, "of the user").unwrap();
        };
        disk.files.system = Arc::new(FakeSystem { unlocked: Some(Box::new(act)), ..FakeSystem::default() });

        let swapped = swap_items(&disk.files, &disk.look("home/c.txt"), &disk.look("home/a.txt"));

        assert_eq!(swapped, failed(LEFT_UNLOCKED));
        assert_eq!(disk.text("home/a.txt"), "of the user");
        assert!(!disk.is_locked("home/a.txt"));
    }

    #[test]
    fn a_lock_is_never_taken_off_another_item() {
        let mut disk = disk();
        disk.file("home/c.txt", "new", 1);
        let _unlock = disk.lock("home/a.txt");
        disk.file("home/his", "his", 2);
        let _unlock_his = disk.lock("home/his");
        // Another program's locked file comes to the name right before the lock is taken off. No program may move a
        // locked one over a name in one call, so it is locked there.
        let (his, name, aside) = (disk.path("home/his"), disk.path("home/a.txt"), disk.path("home/aside"));
        let mv = |from: &Path, to: &Path| {
            assert!(Command::new("/bin/mv").arg(from).arg(to).status().unwrap().success());
        };
        let act = move || {
            set_flags(&name, 0);
            mv(&name, &aside);
            set_flags(&his, 0);
            mv(&his, &name);
            set_flags(&name, commander_macos::UF_IMMUTABLE);
        };
        disk.files.system = Arc::new(FakeSystem { before_unlock: Some(Box::new(act)), ..FakeSystem::default() });

        let swapped = swap_items(&disk.files, &disk.look("home/c.txt"), &disk.look("home/a.txt"));

        assert_eq!(swapped, Err(ZoneError::Changed));
        assert_eq!((disk.text("home/a.txt"), disk.is_locked("home/a.txt")), ("his".to_owned(), true));
    }

    #[test]
    fn what_the_system_refuses_has_its_own_word() {
        let word = |errno: Errno| super::super::refused(&errno.into());

        assert_eq!([Errno::NOSPC, Errno::DQUOT].map(word), [ZoneError::NoSpace, ZoneError::NoSpace]);
        assert_eq!(word(Errno::FBIG), ZoneError::TooLarge);
        assert_eq!([Errno::ACCESS, Errno::PERM].map(word), [ZoneError::PermissionDenied, ZoneError::PermissionDenied]);
        assert_eq!(word(Errno::NOENT), ZoneError::NotFound);
        assert_eq!(Err(word(Errno::ROFS)), failed::<()>("read-only-filesystem"));
    }

    #[test]
    fn a_cancel_between_two_children_stops() {
        let disk = disk();
        let cancel = CancelToken::new();
        let names = ["a.txt", "docs"].into_iter().inspect(|name| {
            if *name == "docs" {
                cancel.cancel();
            }
        });

        let items = items_of(&disk.path("home"), names.map(Into::into), &cancel);

        assert_eq!(items, Err(ZoneError::Cancelled));
    }

    #[test]
    fn an_act_that_was_done_is_never_told_as_not_done() {
        let disk = disk();
        let item = disk.look("home/a.txt");

        for path in ["home/docs/b.txt", "home/none.txt"] {
            assert_eq!(renamed_item(&disk.files, &item, &disk.path(path)), Err(ZoneError::OnlySaid), "{path}");
            assert_eq!(made_folder(&disk.path(path)), Err(ZoneError::OnlySaid), "{path}");
        }
    }

    #[test]
    fn a_rename_that_left_an_empty_file_names_it() {
        let disk = disk();
        let item = disk.file("home/a.txt", "a", 1);
        let plain = Plain::fat().failing(1, Errno::IO).no_removal();
        let files = disk.files.renaming(Renames::Plain(Arc::new(plain)));

        let renamed = rename_item(&files, &item, OsStr::new("new"));

        assert_eq!(renamed, Err(ZoneError::LeftEmpty { name: "new".to_owned() }));
        assert_eq!(fs::read_to_string(&item.path).unwrap(), "a");
    }

    #[test]
    fn a_rename_that_was_done_or_cannot_be_told_is_only_said() {
        for plain in [
            Plain::fat().failing_once_done(1, Errno::IO),
            Plain::hfs().failing_once_done(1, Errno::PERM),
            Plain::as_the_mac().denying(1),
        ] {
            let disk = disk();
            let item = disk.file("home/a.txt", "a", 1);
            let files = disk.files.renaming(Renames::Plain(Arc::new(plain)));

            assert_eq!(rename_item(&files, &item, OsStr::new("new")), Err(ZoneError::OnlySaid));
            assert!(!item.path.exists());
        }
        for (plain, is_done) in [(Plain::as_the_mac().denying(1), true), (Plain::hfs().failing(1, Errno::IO), false)] {
            let disk = disk();
            let item = disk.file("home/docs/a.txt", "a", 1);
            let docs = disk.path("home/docs");
            let mode = |path: &Path, mode| fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
            let path = docs.clone();
            let plain = plain.after(1, move || mode(&path, 0o000));
            let files = disk.files.renaming(Renames::Plain(Arc::new(plain)));

            let renamed = rename_item(&files, &item, OsStr::new("new"));

            mode(&docs, 0o755);
            assert_eq!(renamed, Err(ZoneError::OnlySaid));
            assert_eq!(item.path.exists(), !is_done);
        }
        // One that surely was not done is the disk's refusal.
        let disk = disk();
        let item = disk.file("home/a.txt", "a", 1);
        let files = disk.files.renaming(Renames::Plain(Arc::new(Plain::hfs().failing(1, Errno::PERM))));
        assert_eq!(rename_item(&files, &item, OsStr::new("new")), Err(ZoneError::PermissionDenied));
        assert_eq!(fs::read_to_string(&item.path).unwrap(), "a");
    }

    /// The old `a.txt`, its text `old`, locked or not, replaced by `c.txt` over `plain`; the answer.
    fn stopped(disk: &mut Disk, old: &str, is_locked: bool, plain: Plain) -> Result<(), ZoneError> {
        disk.file("home/c.txt", "new", 2);
        disk.file("home/a.txt", old, 1);
        set_flags(&disk.path("home/a.txt"), if is_locked { commander_macos::UF_IMMUTABLE } else { 0 });
        let renames = Renames::Plain(Arc::new(plain));
        disk.files.system = Watched::on(renames.clone(), disk.path("home"), well());
        disk.files.renames = renames;
        swap_items(&disk.files, &disk.look("home/c.txt"), &disk.look("home/a.txt"))
    }

    const DISKS: [fn() -> Plain; 2] = [Plain::fat, Plain::hfs];

    #[test]
    fn a_stopped_swap_says_where_the_old_one_is() {
        let aside = "home/.a.txt.ccold-0-1";
        for double in DISKS {
            for (plain, placed, left) in [
                (double().failing(2, Errno::IO).failing(3, Errno::IO), false, "home/c.txt"),
                (double().failing(3, Errno::IO), true, "home/a.txt"),
            ] {
                let mut disk = disk();

                let swapped = stopped(&mut disk, "old", false, plain);

                let path = disk.path(aside);
                assert_eq!(swapped, Err(ZoneError::LeftAside { path, placed, empty: None }));
                assert_eq!((disk.text(aside), disk.text(left)), ("old".to_owned(), "new".to_owned()));
            }
        }
        for (nth, placed, empty) in [(2, false, "a.txt"), (3, true, "c.txt")] {
            let mut disk = disk();

            let swapped = stopped(&mut disk, "old", false, Plain::fat().failing(nth, Errno::IO).no_removal());

            let (path, empty) = (disk.path(aside), Some(empty.to_owned()));
            assert_eq!(swapped, Err(ZoneError::LeftAside { path, placed, empty }));
        }
    }

    #[test]
    fn a_swap_whose_last_rename_nobody_could_look_after_says_where_the_old_one_is_now() {
        // FAT: three calls a rename; the third rename is done, then the disk answers nothing.
        for (double, last) in [(Plain::fat as fn() -> Plain, 9), (Plain::hfs, 3)] {
            for is_locked in [false, true] {
                let mut disk = disk();
                let _unlock = Unlock(disk.path("home"));

                let swapped = stopped(&mut disk, "old", is_locked, double().gone_once_done(last));

                let path = disk.path("home/c.txt");
                assert_eq!(swapped, Err(ZoneError::LeftAside { path, placed: true, empty: None }), "{last}");
                assert_eq!((disk.text("home/a.txt"), disk.text("home/c.txt")), ("new".to_owned(), "old".to_owned()));
                assert_eq!(disk.is_locked("home/c.txt"), is_locked);
            }
        }
    }

    #[test]
    fn an_old_one_back_at_its_name_whose_lock_cannot_be_set_back_says_so() {
        // The first rename is not answered, and nothing was done: the old one is at its name, its lock off.
        for double in DISKS {
            let mut disk = disk();
            let _unlock = Unlock(disk.path("home"));
            disk.file("home/c.txt", "new", 2);
            disk.file("home/a.txt", "old", 1);
            set_flags(&disk.path("home/a.txt"), commander_macos::UF_IMMUTABLE);
            disk.files.system = Arc::new(FakeSystem { no_restore: true, ..FakeSystem::default() });
            disk.files.renames = Renames::Plain(Arc::new(double().gone_from(1)));

            let swapped = swap_items(&disk.files, &disk.look("home/c.txt"), &disk.look("home/a.txt"));

            assert_eq!(swapped, failed(LEFT_UNLOCKED));
            assert_eq!((disk.text("home/a.txt"), disk.is_locked("home/a.txt")), ("old".to_owned(), false));
        }
    }

    /// The old file is where the new one was: nobody may take it for a part of the new one.
    #[test]
    fn a_swap_that_was_done_and_answers_an_error_says_where_the_old_one_is() {
        for is_locked in [false, true] {
            let mut disk = disk();
            let _unlock = Unlock(disk.path("home"));

            let swapped = stopped(&mut disk, "old", is_locked, Plain::as_the_mac().denying(1));

            let path = disk.path("home/c.txt");
            assert_eq!(swapped, Err(ZoneError::LeftAside { path, placed: true, empty: None }));
            assert_eq!((disk.text("home/a.txt"), disk.text("home/c.txt")), ("new".to_owned(), "old".to_owned()));
            assert_eq!((disk.is_locked("home/c.txt"), disk.is_locked("home/a.txt")), (is_locked, false));
        }
    }

    #[test]
    fn a_stopped_swap_locks_the_old_one_where_it_lies() {
        for double in DISKS {
            for old in ["old", ""] {
                for (plain, at) in [
                    (double().failing(1, Errno::IO), "home/a.txt"),
                    (double().failing(2, Errno::IO), "home/a.txt"),
                    (double().failing(3, Errno::IO), "home/.a.txt.ccold-0-1"),
                ] {
                    let mut disk = disk();
                    let _unlock = Unlock(disk.path("home"));

                    let swapped = stopped(&mut disk, old, true, plain);

                    assert!(swapped.is_err() && swapped != failed(LEFT_UNLOCKED), "{old:?} {at}: {swapped:?}");
                    assert_eq!((disk.is_locked(at), disk.text(at)), (true, old.to_owned()));
                }
            }
        }
    }

    #[test]
    fn an_item_put_at_the_name_right_before_the_renames_is_not_swapped() {
        for double in DISKS {
            let mut disk = disk();
            fs::write(disk.path("his"), "his").unwrap();
            let (his, name) = (disk.path("his"), disk.path("home/a.txt"));
            let take = move || assert!(Command::new("/bin/mv").arg(&his).arg(&name).status().unwrap().success());

            let swapped = stopped(&mut disk, "old", false, double().before(1, take));

            assert_eq!(swapped, Err(ZoneError::Exists));
            assert_eq!((disk.text("home/a.txt"), disk.text("home/c.txt")), ("his".to_owned(), "new".to_owned()));
        }
    }

    #[test]
    fn a_pipe_is_never_an_empty_file_that_was_renamed() {
        let disk = disk();
        let pipe = disk.sandbox.tree.fifo("sandbox/home/pipe").unwrap();
        let empty = disk.file("home/empty", "", 1);
        let date = Timespec { tv_sec: 1, tv_nsec: 0 };
        let dates = Timestamps { last_access: date, last_modification: date };
        utimensat(CWD, &pipe, &dates, AtFlags::SYMLINK_NOFOLLOW).unwrap();

        assert_eq!(renamed_item(&disk.files, &empty, &pipe), Err(ZoneError::OnlySaid));
    }

    #[test]
    fn a_hard_link_to_the_item_is_a_taken_name() {
        let disk = disk();
        fs::hard_link(disk.path("home/a.txt"), disk.path("home/other.txt")).unwrap();

        let renamed = rename_item(&disk.files, &disk.look("home/a.txt"), OsStr::new("other.txt"));

        assert_eq!(renamed, Err(ZoneError::Exists));
        assert!(disk.path("home/a.txt").exists() && disk.path("home/other.txt").exists());
    }

    #[test]
    fn a_locked_file_is_not_removed_and_stays_locked() {
        let disk = disk();
        let _unlock = disk.lock("home/a.txt");
        let item = disk.look("home/a.txt");

        assert_eq!(item.protected, Some(Why::Locked));
        assert_eq!(remove_item(&disk.files, &item), failed(LOCKED));
        assert_eq!(disk.look("home/a.txt"), item);
    }

    #[test]
    fn a_failed_swap_sets_the_lock_back() {
        let disk = disk();
        disk.file("home/c.txt", "new", 1);
        // Both are locked, and only the old one's lock is taken off: the system refuses the swap.
        let _unlock = disk.lock("home/a.txt");
        let _unlock_new = disk.lock("home/c.txt");
        let (new, old) = (disk.look("home/c.txt"), disk.look("home/a.txt"));

        assert_eq!(swap_items(&disk.files, &new, &old), Err(ZoneError::PermissionDenied));

        assert!(disk.is_locked("home/a.txt") && disk.is_locked("home/c.txt"));
        assert_eq!(disk.text("home/c.txt"), "new");
    }

    #[test]
    fn an_item_locked_since_it_was_asked_about_is_not_swapped() {
        let disk = disk();
        let new = disk.file("home/c.txt", "new", 1);
        let old = disk.look("home/a.txt");
        let _unlock = disk.lock("home/a.txt");

        assert_eq!(swap_items(&disk.files, &new, &old), Err(ZoneError::Changed));

        assert!(disk.is_locked("home/a.txt"));
        assert_eq!(disk.text("home/c.txt"), "new");
    }

    #[test]
    fn only_two_files_are_swapped() {
        let disk = disk();
        symlink("a.txt", disk.path("home/link")).unwrap();
        disk.sandbox.tree.fifo("sandbox/home/pipe").unwrap();
        let file = disk.look("home/a.txt");

        for other in ["home/docs", "home/link", "home/pipe"] {
            let other = disk.look(other);
            assert_eq!(swap_items(&disk.files, &file, &other), Err(ZoneError::Changed), "{other:?}");
            assert_eq!(swap_items(&disk.files, &other, &file), Err(ZoneError::Changed), "{other:?}");
        }
        assert_eq!(disk.look("home/a.txt"), file);
    }

    #[test]
    fn a_folder_that_gained_an_item_stays() {
        let disk = disk();
        let folder = disk.files.make_folder(&disk.path("home/new")).unwrap();
        disk.write("home/new/late.txt", 1, &mut &b"l"[..]).unwrap();

        assert_eq!(remove_item(&disk.files, &folder), Err(ZoneError::NotEmpty));
        assert_eq!(disk.text("home/new/late.txt"), "l");
    }

    #[test]
    fn a_volume_that_cannot_be_read_has_no_facts() {
        let disk = disk();
        let files = DiskFiles { folder: PathBuf::from("/elsewhere"), ..disk.files };

        assert_eq!(files.facts(), failed("volume"));
    }

    #[test]
    fn a_folder_behind_a_link_or_gone_is_not_settled() {
        let disk = disk();
        fs::create_dir(disk.path("home/docs/in")).unwrap();
        disk.link_instead("home/docs", "home/aside");

        for path in ["home/docs", "home/docs/in", "home/none", "../outside"] {
            assert_eq!(disk.files.settle(&disk.path(path)), Err(ZoneError::PermissionDenied), "{path}");
        }
    }
}

mod positive {
    use super::*;

    /// macOS removes a `._x` that lies alone, or takes it for the marks of `x`, once `x` is made: as in Finder, it is
    /// in the way of nothing (the user's decision). A temporary folder keeps it.
    #[test]
    fn an_item_is_made_beside_a_lone_sidecar_for_a_phone() {
        for name in ["new", "made", "renamed"] {
            let disk = fat_disk();
            fs::write(disk.path(&format!("home/._{name}")), "alone").unwrap();
            let item = disk.look("home/a.txt");

            match name {
                "new" => assert!(disk.write("home/new", 1, &mut &b"n"[..]).is_ok()),
                "made" => assert!(disk.files.make_folder(&disk.path("home/made")).is_ok()),
                _ => assert!(rename_item(&disk.files, &item, OsStr::new("renamed")).is_ok()),
            }
            assert!(disk.path(&format!("home/{name}")).exists(), "{name}");
        }
    }

    #[test]
    fn the_facts_of_a_volume_are_read_once_for_all_its_files() {
        let fat = FakeVolumes::new().with(Path::new("/"), fat_volume(1));
        let volumes = Arc::new(Counting { inner: fat, facts: AtomicUsize::new(0) });
        let disk = disk_on(Arc::<Counting>::clone(&volumes) as Arc<dyn Volumes>);
        disk.write("home/one", 1, &mut &b"1"[..]).unwrap();
        let once = volumes.facts.load(Ordering::SeqCst);

        for name in ["two", "three"] {
            disk.write(&format!("home/{name}"), 1, &mut &b"n"[..]).unwrap();
            remove_item(&disk.files, &disk.look(&format!("home/{name}"))).unwrap();
        }

        assert_eq!(volumes.facts.load(Ordering::SeqCst), once);
    }

    #[test]
    fn a_replace_without_a_swap_reads_the_facts_of_its_volume_once() {
        let fat = FakeVolumes::new().with(Path::new("/"), fat_volume(1));
        let volumes = Arc::new(Counting { inner: fat, facts: AtomicUsize::new(0) });
        let disk = disk_on(Arc::<Counting>::clone(&volumes) as Arc<dyn Volumes>);
        let replace = |name: &str| {
            let new = disk.file(&format!("home/new-{name}"), "new", 1);
            let old = disk.file(&format!("home/{name}"), "old", 1);
            swap_items(&disk.files, &new, &old).unwrap();
        };
        replace("one");
        let once = volumes.facts.load(Ordering::SeqCst);

        replace("two");
        replace("three");

        assert_eq!(volumes.facts.load(Ordering::SeqCst), once);
        assert_eq!(disk.text("home/three"), "new");
    }

    #[test]
    fn the_date_is_set_and_read_back() {
        let disk = disk();
        let date = Some(Timestamp::from_secs(1_000_000));
        let new = NewFile { size: ByteSize::new(3), modified: date };

        let item =
            disk.files.write_new(&disk.path("home/new.txt"), &new, &mut &b"new"[..], &CancelToken::new(), &mut |_| {});

        let item = item.unwrap();
        assert_eq!(item.modified, date);
        assert_eq!(fs::metadata(disk.path("home/new.txt")).unwrap().mtime(), 1_000_000);
        assert_eq!(disk.look("home/new.txt"), item);
    }

    #[test]
    fn a_file_without_a_date_keeps_the_disks_own() {
        let disk = disk();

        let item = disk.write("home/new.txt", 3, &mut &b"new"[..]).unwrap();

        let on_disk = fs::metadata(disk.path("home/new.txt")).unwrap().mtime();
        assert_eq!(item.modified.map(Timestamp::secs), u64::try_from(on_disk).ok());
        assert!(on_disk > 1_000_000, "{on_disk}");
    }

    #[test]
    fn a_new_file_follows_the_umask() {
        let disk = disk();
        let mode = |relative: &str| fs::metadata(disk.path(relative)).unwrap().permissions().mode();
        fs::create_dir(disk.path("home/made")).unwrap();

        disk.write("home/new.txt", 3, &mut &b"new"[..]).unwrap();
        disk.files.make_folder(&disk.path("home/new")).unwrap();

        // What the standard library makes follows it too.
        assert_eq!(mode("home/new.txt"), mode("home/a.txt"));
        assert_eq!(mode("home/new"), mode("home/made"));
    }

    #[test]
    fn a_locked_item_is_swapped_after_its_answer() {
        let disk = disk();
        let new = disk.file("home/c.txt", "new", 1);
        disk.file("home/a.txt", "old", 1);
        let _unlock = disk.lock("home/a.txt");
        let old = disk.look("home/a.txt");

        assert_eq!(swap_items(&disk.files, &new, &old), Ok(()));

        assert_eq!((disk.text("home/a.txt"), disk.text("home/c.txt")), ("new".to_owned(), "old".to_owned()));
        // The old one can go now.
        assert_eq!(remove_item(&disk.files, &disk.look("home/c.txt")), Ok(()));
    }

    #[test]
    fn a_locked_item_is_swapped_by_renames() {
        for plain in [Plain::fat, Plain::hfs] {
            for old in ["old", ""] {
                let disk = disk();
                let _unlock = Unlock(disk.path("home"));
                let new = disk.file("home/c.txt", "new", 1);
                disk.file("home/a.txt", old, 1);
                set_flags(&disk.path("home/a.txt"), commander_macos::UF_IMMUTABLE);
                let renames = Renames::Plain(Arc::new(plain()));
                let system = Watched::on(renames.clone(), disk.path("home"), well());
                let files = disk.files.over(system).renaming(renames);
                let old_item = files.look(&disk.sandbox.path("home/a.txt"), &CancelToken::new()).unwrap().unwrap();

                assert_eq!(swap_items(&files, &new, &old_item), Ok(()), "{old:?}");

                let text = |path: &str| fs::read_to_string(disk.sandbox.path(path)).unwrap();
                assert_eq!((text("home/a.txt"), text("home/c.txt")), ("new".to_owned(), old.to_owned()));
            }
        }
    }

    #[test]
    fn a_link_is_renamed_and_removed_as_itself() {
        let disk = disk();
        symlink("docs", disk.path("home/link")).unwrap();

        let renamed = rename_item(&disk.files, &disk.look("home/link"), OsStr::new("other")).unwrap();

        assert_eq!(renamed.kind, EntryKind::Link);
        assert_eq!(remove_item(&disk.files, &renamed), Ok(()));
        assert!(disk.path("home/docs/b.txt").exists());
    }

    #[test]
    fn the_written_file_is_read_past_the_cache() {
        let disk = disk();
        let item = disk.write("home/new.txt", 3, &mut &b"new"[..]).unwrap();

        let mut read = String::new();
        disk.files.open_written(&item).unwrap().read_to_string(&mut read).unwrap();

        assert_eq!(read, "new");
        assert_eq!(disk.copier.calls(), [CopierCall::Uncached(disk.path("home/new.txt"))]);
    }

    #[test]
    fn the_facts_are_the_volumes_of_its_folder() {
        assert_eq!(
            disk().files.facts(),
            Ok(ZoneFacts {
                device: None,
                read_only: true,
                free: Some(ByteSize::new(7)),
                limits: apfs_volume(2).limits,
                placing: Placing::Swap,
                moves: false,
                copies_within: false,
                keeps_dates: Some(true),
            })
        );
    }

    #[test]
    fn a_folder_keeps_its_id_when_its_content_changes() {
        let disk = disk();
        let folder = disk.look("home/docs");
        let file = disk.look("home/docs/b.txt");
        // Another date of the folder than the one it was looked at with.
        remove_item(&disk.files, &file).unwrap();
        let date = FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1));
        File::open(disk.path("home/docs")).unwrap().set_times(date).unwrap();

        assert_eq!(disk.look("home/docs").id, folder.id);
        assert_eq!(remove_item(&disk.files, &folder), Ok(()));
    }

    #[test]
    fn the_children_come_in_the_order_of_their_bytes() {
        let disk = disk();
        disk.file("home/B.txt", "", 1);

        let children = disk.files.children(&disk.look("home"), &CancelToken::new()).unwrap();

        let names: Vec<_> = children.iter().map(|item| item.path.file_name().unwrap().to_str().unwrap()).collect();
        assert_eq!(names, [".Trash", "B.txt", "a.txt", "docs"]);
        assert_eq!(children[2], disk.look("home/a.txt"));
    }

    #[test]
    fn a_folder_is_settled() {
        let disk = disk();

        // The sandbox's own folder too: a run's destination may be it.
        for path in ["home/docs", "home"] {
            assert_eq!(disk.files.settle(&disk.path(path)), Ok(()), "{path}");
        }
    }

    #[test]
    fn a_file_is_synced_whole_and_dated_before_it_is_written() {
        let mut disk = disk();
        let system = Arc::new(FakeSystem::default());

        written_over(&mut disk, &system).unwrap();
        disk.files.settle(&disk.path("home/docs")).unwrap();

        let synced = system.synced();
        assert_eq!(synced[0], "full: 3 bytes @1000000");
        assert_eq!(synced.len(), 2);
    }

    #[test]
    fn a_volume_without_a_full_sync_gets_a_plain_one() {
        for full in [Errno::NOTSUP, Errno::INVAL, Errno::NOTTY] {
            let mut disk = disk();
            let system = Arc::new(FakeSystem { full: Some(full), ..FakeSystem::default() });

            written_over(&mut disk, &system).unwrap();

            assert_eq!(system.synced(), ["full: 3 bytes @1000000", "plain: 3 bytes @1000000"]);
            assert_eq!(disk.files.settle(&disk.path("home/docs")), Ok(()));
        }
    }

    #[test]
    fn an_empty_file_is_known_after_its_rename() {
        let disk = disk();
        let (empty, full) = (disk.file("home/empty", "", 1), disk.file("home/full", "1", 1));
        let files = disk.files.renaming(Renames::Plain(Arc::new(Plain::another_inode())));

        let renamed = rename_item(&files, &empty, OsStr::new("new")).unwrap();

        assert!(!files.same_place(&empty, &renamed));
        assert_eq!((renamed.size, renamed.modified), (empty.size, empty.modified));
        let renamed = rename_item(&files, &full, OsStr::new("other")).unwrap();
        assert!(files.same_place(&full, &renamed));
    }

    #[test]
    fn an_item_is_known_again_after_a_swap_a_rename_and_a_touch() {
        let disk = disk();
        let (a, b) = (disk.file("home/a.txt", "a", 1), disk.file("home/b.txt", "b", 1));

        swap_items(&disk.files, &a, &b).unwrap();
        let swapped = disk.look("home/b.txt");
        let renamed = rename_item(&disk.files, &swapped, OsStr::new("c.txt")).unwrap();
        fs::set_permissions(disk.path("home/c.txt"), fs::Permissions::from_mode(0o600)).unwrap();
        let touched = disk.look("home/c.txt");

        for now in [&swapped, &renamed, &touched] {
            assert!(disk.files.same_place(&a, now) && !disk.files.same_place(&b, now), "{now:?}");
        }
        // No longer as it was planned, all the same.
        assert_ne!(a.id, touched.id);
    }
}
