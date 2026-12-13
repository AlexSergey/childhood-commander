use std::ffi::OsStr;
use std::fs::{self, File, FileTimes};
use std::io::{self, Read, Write};
use std::os::fd::AsFd;
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use commander_core::{
    ByteSize, CancelToken, EntryKind, Leftover, NewFile, Placing, SANDBOX_MARKER, Timestamp, VolumeFacts, Why,
    WriteFailure, ZoneError, ZoneFacts, ZoneFiles, ZoneItem,
};
use commander_testing::{
    CopierCall, FakeCopier, FakeTrash, FakeVolumes, TreeSnapshot, apfs_volume, remove_item, rename_item, swap_items,
};

use rustix::io::Errno;

use super::system::{MacSystem, System};
use super::{DiskFiles, LEFT_UNLOCKED, LOCKED, items_of, made_folder, renamed_item};
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::{DiskCopier, DiskPorts, Reach};

/// The sandbox's disk: `home/a.txt`, `home/docs/b.txt` and what a test adds.
struct Disk {
    files: DiskFiles,
    copier: Arc<FakeCopier>,
    sandbox: TestSandbox,
}

/// `home/docs` lies on another volume, so the facts tell which folder was asked about.
fn disk() -> Disk {
    let sandbox = test_sandbox();
    let copier = Arc::new(FakeCopier::new(Arc::new(DiskCopier)));
    let docs = VolumeFacts { read_only: true, free: Some(ByteSize::new(7)), ..apfs_volume(2) };
    let volumes = FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1)).with(&sandbox.path("home/docs"), docs);
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::<FakeCopier>::clone(&copier),
        volumes: Arc::new(volumes),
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

    fn clear_lock(&self, path: &Path) -> io::Result<u32> {
        let flags = MacSystem.clear_lock(path)?;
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

mod negative {
    use super::*;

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
            assert_eq!(renamed_item(&item, &disk.path(path)), Err(ZoneError::OnlySaid), "{path}");
            assert_eq!(made_folder(&disk.path(path)), Err(ZoneError::OnlySaid), "{path}");
        }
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
