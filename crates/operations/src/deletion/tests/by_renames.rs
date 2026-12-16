//! The Replace on a disk without a swap (`deletion/by_renames.rs`), over `Plain::fat()`, `Plain::hfs()` and
//! `Plain::ntfs()`: every line of the table in `docs/restrictions/deletion-safety.md`. After every stop the whole tree
//! is read: the old bytes are at their name, or where the answer says.

use std::fs::{self, File, FileTimes};
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use rustix::io::Errno;

use super::*;
use crate::deletion::plain::Call::{self, Exclusive, Swap};
use crate::system::watched::files;

/// The name whose item is replaced, below `home`.
const NAME: &str = "docs/name";
const NEW: &str = "new";
const ASIDE: &str = "docs/.name.ccold-1-1";

/// A disk without a swap: its double, how many calls one rename onto a free name takes, and how many come before the
/// first: the swap the disk refuses, where it is asked.
type Disk = (&'static str, fn() -> Plain, usize, usize);

const FAT: Disk = ("fat", Plain::fat, 3, 0);
const HFS: Disk = ("hfs", Plain::hfs, 1, 0);
const EXFAT: Disk = ("exfat", || Plain::named("exfat"), 3, 0);
const NTFS: Disk = ("ntfs", Plain::ntfs, 3, 1);
const DISKS: [Disk; 4] = [FAT, EXFAT, HFS, NTFS];
/// Those never asked for a swap: on FAT a refused one makes the next of the same name hang in the kernel for good.
const NEVER_ASKED: [Disk; 3] = [FAT, EXFAT, HFS];

/// Whether the disk `plain` stands for keeps marks in `._` files, as FAT and exFAT do.
fn has_sidecars(plain: &Plain) -> bool {
    matches!(plain.file_system(), Ok("msdos" | "exfat"))
}

/// The first call of the `nth` rename, from 1.
fn first((_, _, calls, asks): Disk, nth: usize) -> usize {
    1 + asks + calls * (nth - 1)
}

/// The calls before the first rename.
fn asked(disk: Disk) -> usize {
    first(disk, 1) - 1
}

/// Its last call.
fn last(disk: Disk, nth: usize) -> usize {
    first(disk, nth + 1) - 1
}

/// `home` with the old file at `NAME` and the new one at `NEW`, and `his` beside it.
struct Ground {
    sandbox: Arc<TestSandbox>,
    answered: Itself,
}

fn ground_of(old: &str, new: &str) -> Ground {
    let sandbox = test_sandbox();
    for (from, to) in [("sandbox/home/a.txt", "sandbox/a.txt"), ("sandbox/home/docs/b.txt", "sandbox/b.txt")] {
        sandbox.tree.rename(from, to).unwrap();
    }
    for (path, text, secs) in [(NAME, old, 1000), (NEW, new, 2000), ("../his", "his", 3000)] {
        fs::write(sandbox.path("home").join(path), text).unwrap();
        dated(&sandbox.path("home").join(path), secs);
    }
    let answered = Itself::at(&sandbox.path("home").join(NAME)).unwrap();
    Ground { sandbox: Arc::new(sandbox), answered }
}

fn ground() -> Ground {
    ground_of("old", "new")
}

fn dated(path: &Path, secs: u64) {
    let date = FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
    File::options().write(true).open(path).unwrap().set_times(date).unwrap();
}

fn mv(from: &Path, to: &Path) {
    assert!(Command::new("/bin/mv").arg("-f").arg(from).arg(to).status().unwrap().success());
}

impl Ground {
    fn at(&self, relative: &str) -> PathBuf {
        self.sandbox.path("home").join(relative)
    }

    fn files(&self) -> Vec<String> {
        files(&self.sandbox.path("home"))
    }

    /// `his` comes to `relative`, over what is there.
    fn his(&self, relative: &str) -> impl Fn() + Send + Sync + 'static {
        let (his, to) = (self.sandbox.path("his"), self.at(relative));
        move || mv(&his, &to)
    }

    fn admitted(&self, relative: &str, role: Role) -> Admitted {
        admitted(&self.sandbox, &format!("home/{relative}"), role)
    }

    /// The Replace, and what the disk was asked.
    fn replace(&self, plain: Plain) -> (Result<Swapped, RenameError>, Vec<Call>) {
        self.replace_beside(plain, || Some(self.admitted(ASIDE, Role::New)))
    }

    fn replace_beside(
        &self,
        plain: Plain,
        aside: impl FnOnce() -> Option<Admitted>,
    ) -> (Result<Swapped, RenameError>, Vec<Call>) {
        let sidecars = has_sidecars(&plain);
        let plain = Arc::new(plain);
        let renames = Renames::Plain(Arc::clone(&plain));
        let (new, old) = (self.admitted(NEW, Role::Existing), self.admitted(NAME, Role::Existing));
        let answer = swap(&renames, &RunTrace::off(), &new, &old, &self.answered, sidecars, aside);
        (answer, plain.calls())
    }

    /// The old item is aside, and the answer says so and why.
    fn assert_aside(&self, answer: &Result<Swapped, RenameError>, is_placed: bool, left: Option<&str>, why: Errno) {
        let Err(RenameError::LeftAside { path, placed, empty, error, .. }) = answer else { unreachable!("{answer:?}") };
        assert_eq!((path, *placed, empty), (&self.at(ASIDE), is_placed, &left.map(|left| self.at(left))));
        assert_eq!(Errno::from_io_error(error), Some(why));
    }
}

/// The other place the old item may be at, below `home`, as the answer names it.
fn or_at(answer: &Result<Swapped, RenameError>) -> Option<PathBuf> {
    let Err(RenameError::LeftAside { or_at, .. }) = answer else { unreachable!("{answer:?}") };
    or_at.clone()
}

fn is_io(answer: &Result<Swapped, RenameError>, errno: Errno) -> bool {
    let is = |error: &io::Error| Errno::from_io_error(error) == Some(errno);
    matches!(answer, Err(RenameError::Io(error)) if is(error))
}

/// Nothing was changed.
const BEFORE: [&str; 2] = ["docs/name=old", "new=new"];
/// As a swap leaves it.
const DONE: [&str; 2] = ["docs/name=new", "new=old"];

mod negative {
    use super::*;

    #[test]
    fn the_first_rename_fails_and_both_are_where_they_were() {
        for disk in DISKS {
            let ground = ground();

            let (answer, calls) = ground.replace(disk.1().failing(1, Errno::IO));

            assert!(is_io(&answer, Errno::IO), "{}: {answer:?}", disk.0);
            assert_eq!(calls.len(), last(disk, 1));
            assert_eq!(ground.files(), BEFORE);
        }
        let ground = ground();

        let (answer, _) = ground.replace(Plain::fat().failing(1, Errno::IO).no_removal());

        assert!(matches!(&answer, Err(RenameError::LeftEmpty { path, .. }) if *path == ground.at(ASIDE)), "{answer:?}");
        assert_eq!(ground.files(), ["docs/.name.ccold-1-1=", "docs/name=old", "new=new"]);
    }

    /// The `nth` rename is done and answers an error.
    fn goes_on_after(nth: usize) {
        for disk in DISKS {
            for (old, new) in [("old", "new"), ("", "new"), ("old", "")] {
                let ground = ground_of(old, new);

                let (answer, calls) = ground.replace(disk.1().failing_once_done(nth, Errno::IO));

                assert!(matches!(answer, Ok(Swapped::ByRenames)), "{} {old:?} {new:?}: {answer:?}", disk.0);
                assert_eq!(calls.len(), last(disk, 3));
                assert_eq!(ground.files(), [format!("docs/name={new}"), format!("new={old}")]);
            }
        }
    }

    #[test]
    fn the_first_rename_fails_once_done_and_the_replace_goes_on() {
        goes_on_after(1);
    }

    #[test]
    fn the_second_rename_fails_once_done_and_the_replace_goes_on() {
        goes_on_after(2);
    }

    #[test]
    fn the_third_rename_fails_once_done_and_the_replace_is_done() {
        goes_on_after(3);
    }

    #[test]
    fn an_item_put_at_the_name_since_the_answer_is_not_set_aside() {
        for disk in DISKS {
            for what in ["another inode", "another size", "another date"] {
                let ground = ground();
                dated(&ground.sandbox.path("his"), 1000);
                let (his, name) = (ground.his(NAME), ground.at(NAME));
                let act = move || match what {
                    "another inode" => his(),
                    "another size" => {
                        fs::write(&name, "longer").unwrap();
                        dated(&name, 1000);
                    }
                    _ => dated(&name, 4000),
                };

                act();
                let (answer, calls) = ground.replace(disk.1());

                assert!(matches!(answer, Err(RenameError::Exists)), "{} {what}: {answer:?}", disk.0);
                assert_eq!(calls.len(), asked(disk));
                let text = ["his", "longer", "old"]
                    [["another inode", "another size", "another date"].iter().position(|one| *one == what).unwrap()];
                assert_eq!(ground.files(), [format!("docs/name={text}"), "new=new".to_owned()]);
            }
        }
    }

    #[test]
    fn a_replace_without_its_new_item_sets_nothing_aside() {
        for disk in DISKS {
            let ground = ground();
            let (new, away) = (ground.at(NEW), ground.at("away"));

            let (from, old) = (ground.admitted(NEW, Role::Existing), ground.admitted(NAME, Role::Existing));
            mv(&new, &away);
            let plain = Arc::new(disk.1());
            let aside = || Some(ground.admitted(ASIDE, Role::New));
            let sidecars = has_sidecars(&plain);
            let answer = swap(
                &Renames::Plain(Arc::clone(&plain)),
                &RunTrace::off(),
                &from,
                &old,
                &ground.answered,
                sidecars,
                aside,
            );

            assert!(is_io(&answer, Errno::NOENT), "{}: {answer:?}", disk.0);
            assert_eq!(plain.calls().len(), asked(disk));
            assert_eq!(ground.files(), ["away=new", "docs/name=old"]);
        }
    }

    #[test]
    fn an_item_that_went_aside_and_is_not_the_one_answered_about_gets_its_name_back() {
        for disk in DISKS {
            // The answer of its rename proves nothing either way.
            for is_denied in [false, true] {
                let ground = ground();
                let plain = disk.1().before(first(disk, 1), ground.his(NAME));
                let plain = if is_denied { plain.failing_once_done(1, Errno::IO) } else { plain };

                let (answer, calls) = ground.replace(plain);

                assert!(matches!(answer, Err(RenameError::Exists)), "{} {is_denied}: {answer:?}", disk.0);
                assert_eq!(calls.len(), last(disk, 2));
                assert_eq!(ground.files(), ["docs/name=his", "new=new"]);
            }
        }
    }

    #[test]
    fn an_item_that_went_aside_and_cannot_go_back_is_told() {
        for disk in DISKS {
            let ground = ground();

            let (answer, calls) =
                ground.replace(disk.1().before(first(disk, 1), ground.his(NAME)).failing(2, Errno::IO));

            ground.assert_aside(&answer, false, None, Errno::EXIST);
            assert_eq!(calls.len(), last(disk, 2));
            assert_eq!(ground.files(), ["docs/.name.ccold-1-1=his", "new=new"]);
        }
    }

    #[test]
    fn an_item_that_goes_while_it_is_aside_is_asked_about_again() {
        for disk in DISKS {
            let ground = ground();
            let (aside, away) = (ground.at(ASIDE), ground.at("away"));

            let (answer, calls) = ground.replace(disk.1().after(last(disk, 1), move || mv(&aside, &away)));

            assert!(matches!(answer, Err(RenameError::Exists)), "{}: {answer:?}", disk.0);
            assert_eq!(calls.len(), last(disk, 1));
            assert_eq!(ground.files(), ["away=old", "new=new"]);
        }
    }

    #[test]
    fn the_second_rename_fails_and_the_old_one_gets_its_name_back() {
        for disk in DISKS {
            let failed = ground();

            let (answer, calls) = failed.replace(disk.1().failing(2, Errno::IO));

            assert!(is_io(&answer, Errno::IO), "{}: {answer:?}", disk.0);
            assert_eq!(calls.len(), last(disk, 3));
            assert_eq!(failed.files(), BEFORE);
            assert_eq!(Itself::at(&failed.at(NAME)).unwrap(), failed.answered);

            // Taken, and free again by the time the old one goes back.
            let ground = ground();
            let (name, away) = (ground.at(NAME), ground.at("away"));
            let plain = disk.1().before(first(disk, 2), ground.his(NAME));

            let (answer, _) = ground.replace(plain.after(first(disk, 2), move || mv(&name, &away)));

            assert!(matches!(answer, Err(RenameError::Exists)), "{}: {answer:?}", disk.0);
            assert_eq!(ground.files(), ["away=his", "docs/name=old", "new=new"]);
        }
    }

    #[test]
    fn a_name_taken_before_the_second_rename_is_never_replaced() {
        for disk in DISKS {
            let ground = ground();

            let (answer, _) = ground.replace(disk.1().before(first(disk, 2), ground.his(NAME)));

            ground.assert_aside(&answer, false, None, Errno::EXIST);
            assert_eq!(ground.files(), ["docs/.name.ccold-1-1=old", "docs/name=his", "new=new"], "{}", disk.0);
        }
    }

    #[test]
    fn the_second_rename_fails_and_the_old_one_stays_aside() {
        for disk in DISKS {
            let ground = ground();

            let (answer, calls) = ground.replace(disk.1().failing(2, Errno::IO).failing(3, Errno::PERM));

            ground.assert_aside(&answer, false, None, Errno::IO);
            assert_eq!(calls.len(), last(disk, 3));
            assert_eq!(ground.files(), ["docs/.name.ccold-1-1=old", "new=new"], "{}", disk.0);
        }
        // An empty file of ours has the name: the old one cannot go back.
        let ground = ground();

        let (answer, _) = ground.replace(Plain::fat().failing(2, Errno::IO).no_removal());

        ground.assert_aside(&answer, false, Some(NAME), Errno::IO);
        assert_eq!(ground.files(), ["docs/.name.ccold-1-1=old", "docs/name=", "new=new"]);
    }

    /// The name was taken and is free again, then the way back leaves an empty file of ours under it.
    #[test]
    fn an_empty_file_left_by_the_way_back_is_told() {
        let ground = ground();
        let (name, away) = (ground.at(NAME), ground.at("away"));
        let plain = Plain::fat().before(first(FAT, 2), ground.his(NAME)).after(first(FAT, 2), move || mv(&name, &away));

        let (answer, _) = ground.replace(plain.failing(2, Errno::IO).no_removal());

        ground.assert_aside(&answer, false, Some(NAME), Errno::EXIST);
        assert_eq!(ground.files(), ["away=his", "docs/.name.ccold-1-1=old", "docs/name=", "new=new"]);
    }

    #[test]
    fn the_third_rename_fails_and_the_old_one_stays_aside_with_the_new_one_placed() {
        for disk in DISKS {
            let ground = ground();

            let (answer, calls) = ground.replace(disk.1().failing(3, Errno::IO));

            ground.assert_aside(&answer, true, None, Errno::IO);
            assert_eq!(calls.len(), last(disk, 3));
            assert_eq!(ground.files(), ["docs/.name.ccold-1-1=old", "docs/name=new"], "{}", disk.0);
        }
        let ground = ground();

        let (answer, _) = ground.replace(Plain::fat().failing(3, Errno::IO).no_removal());

        ground.assert_aside(&answer, true, Some(NEW), Errno::IO);
        assert_eq!(ground.files(), ["docs/.name.ccold-1-1=old", "docs/name=new", "new="]);
    }

    #[test]
    fn a_path_taken_before_the_third_rename_is_never_replaced() {
        for disk in DISKS {
            let ground = ground();

            let (answer, _) = ground.replace(disk.1().before(first(disk, 3), ground.his(NEW)));

            ground.assert_aside(&answer, true, None, Errno::EXIST);
            assert_eq!(ground.files(), ["docs/.name.ccold-1-1=old", "docs/name=new", "new=his"], "{}", disk.0);
        }
    }

    #[test]
    fn a_disk_that_goes_after_the_first_rename_gets_no_more_acts() {
        for disk in DISKS {
            // With its answer, or before the next act.
            for (plain, asked) in [
                (disk.1().gone_once_done(last(disk, 1)), last(disk, 1)),
                (disk.1().gone_from(first(disk, 2)), first(disk, 2)),
            ] {
                let ground = ground();

                let (answer, calls) = ground.replace(plain);

                ground.assert_aside(&answer, false, None, Errno::NXIO);
                assert_eq!(calls.len(), asked, "{}", disk.0);
                assert_eq!(ground.files(), ["docs/.name.ccold-1-1=old", "new=new"]);
                // The first rename may not have been done, as nobody could look: the old one may be at its name.
                let at_its_name = (asked == last(disk, 1)).then(|| ground.at(NAME));
                assert_eq!(or_at(&answer), at_its_name, "{}", disk.0);
            }
        }
    }

    #[test]
    fn a_disk_that_goes_after_the_second_rename_gets_no_more_acts() {
        for disk in DISKS {
            for (plain, is_placed, asked) in [
                (disk.1().gone_once_done(last(disk, 2)), false, last(disk, 2)),
                (disk.1().gone_from(first(disk, 3)), true, first(disk, 3)),
            ] {
                let ground = ground();

                let (answer, calls) = ground.replace(plain);

                ground.assert_aside(&answer, is_placed, None, Errno::NXIO);
                assert_eq!(calls.len(), asked, "{}", disk.0);
                assert_eq!(ground.files(), ["docs/.name.ccold-1-1=old", "docs/name=new"]);
                // The old one was seen aside after its rename; the third one, which nobody could look after, may have
                // moved it.
                assert_eq!(or_at(&answer), is_placed.then(|| ground.at(NEW)), "{}", disk.0);
            }
        }
    }

    #[test]
    fn a_disk_that_goes_with_the_first_rename_is_told_as_one_that_may_have_done_it() {
        for disk in DISKS {
            let ground = ground();

            let (answer, calls) = ground.replace(disk.1().gone_from(first(disk, 1)));

            ground.assert_aside(&answer, false, None, Errno::NXIO);
            assert_eq!(or_at(&answer), Some(ground.at(NAME)), "{}", disk.0);
            assert_eq!(calls.len(), first(disk, 1), "{}", disk.0);
            assert_eq!(ground.files(), BEFORE);
        }
    }

    #[test]
    fn a_disk_that_goes_with_the_third_rename_names_both_places_of_the_old_one() {
        for disk in DISKS {
            let ground = ground();

            let (answer, calls) = ground.replace(disk.1().gone_once_done(last(disk, 3)));

            ground.assert_aside(&answer, true, None, Errno::NXIO);
            assert_eq!(or_at(&answer), Some(ground.at(NEW)), "{}", disk.0);
            assert_eq!(calls.len(), last(disk, 3), "{}", disk.0);
            assert_eq!(ground.files(), DONE);
        }
    }

    /// The only test of the app's or the Mac's end: whatever the last call was, both files are whole.
    #[test]
    fn between_any_two_calls_both_files_are_whole() {
        for disk in DISKS {
            let ground = ground();
            let seen = Arc::new(Mutex::new(Vec::new()));
            let mut plain = disk.1();
            for nth in 1..=last(disk, 3) {
                let look = || {
                    let (home, seen) = (ground.sandbox.path("home"), Arc::clone(&seen));
                    move || seen.lock().unwrap().push(files(&home))
                };
                plain = plain.before(nth, look()).after(nth, look());
            }

            let (answer, calls) = ground.replace(plain);

            assert!(matches!(answer, Ok(Swapped::ByRenames)), "{answer:?}");
            let seen = seen.lock().unwrap();
            assert_eq!((calls.len(), seen.len()), (last(disk, 3), 2 * last(disk, 3)));
            for files in seen.iter() {
                let holding = |text: &str| files.iter().filter(|file| file.ends_with(text)).count();
                assert_eq!((holding("=old"), holding("=new")), (1, 1), "{}: {files:?}", disk.0);
                // What else is there is an empty file of ours.
                assert_eq!(files.len() - 2, holding("="));
            }
        }
    }

    #[test]
    fn an_aside_name_that_is_taken_is_never_replaced() {
        for disk in DISKS {
            let ground = ground();

            let (answer, _) = ground.replace(disk.1().before(first(disk, 1), ground.his(ASIDE)));

            assert!(is_io(&answer, Errno::EXIST), "{}: {answer:?}", disk.0);
            assert_eq!(ground.files(), ["docs/.name.ccold-1-1=his", "docs/name=old", "new=new"]);
        }
    }

    #[test]
    fn without_a_free_aside_nothing_is_renamed() {
        for disk in DISKS {
            let ground = ground();

            let (answer, calls) = ground.replace_beside(disk.1(), || None);

            assert!(is_io(&answer, Errno::EXIST), "{}: {answer:?}", disk.0);
            assert_eq!(calls.len(), asked(disk));
            assert_eq!(ground.files(), BEFORE);
        }
    }

    /// On FAT a refused swap makes the next one of the same name hang in the kernel for good.
    #[test]
    fn a_disk_without_a_swap_is_never_asked_for_one() {
        for disk in NEVER_ASKED {
            let mut ground = ground();
            let plain = Arc::new(disk.1());
            let renames = Renames::Plain(Arc::clone(&plain));
            for _ in 0..2 {
                let (new, old) = (ground.admitted(NEW, Role::Existing), ground.admitted(NAME, Role::Existing));
                let aside = || Some(ground.admitted(ASIDE, Role::New));

                let answer =
                    swap(&renames, &RunTrace::off(), &new, &old, &ground.answered, has_sidecars(&plain), aside);

                assert!(matches!(answer, Ok(Swapped::ByRenames)), "{}: {answer:?}", disk.0);
                ground.answered = Itself::at(&ground.at(NAME)).unwrap();
            }
            assert_eq!(plain.calls().len(), 2 * last(disk, 3), "{}", disk.0);
            assert!(!plain.calls().contains(&Swap), "{}: {:?}", disk.0, plain.calls());
            assert_eq!(ground.files(), BEFORE);
        }
    }

    #[test]
    fn a_file_system_that_cannot_be_told_gets_no_act() {
        for plain in [Plain::as_the_mac, Plain::fat, Plain::hfs] {
            let ground = ground();

            let (answer, calls) =
                ground.replace_beside(plain().untold(Errno::NXIO), || unreachable!("no name is asked for"));

            assert!(is_io(&answer, Errno::NXIO), "{answer:?}");
            assert_eq!(calls, []);
            assert_eq!(ground.files(), BEFORE);
        }
    }

    #[test]
    fn a_folder_that_cannot_be_opened_and_cannot_be_told_keeps_the_access_error() {
        for plain in [Plain::as_the_mac, Plain::fat, Plain::hfs] {
            let ground = ground();
            let (new, old) = (ground.admitted(NEW, Role::Existing), ground.admitted(NAME, Role::Existing));
            let folder = ground.at("docs");
            fs::set_permissions(&folder, fs::Permissions::from_mode(0o300)).unwrap();
            let plain = plain().untold(Errno::NXIO);
            let sidecars = has_sidecars(&plain);
            let renames = Renames::Plain(Arc::new(plain));

            let answer = swap(&renames, &RunTrace::off(), &new, &old, &ground.answered, sidecars, || {
                unreachable!("no name is asked for")
            });

            fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
            assert!(is_io(&answer, Errno::ACCESS), "{answer:?}");
            assert_eq!(ground.files(), BEFORE);
        }
    }

    #[test]
    fn an_error_of_the_swap_that_is_not_enotsup_goes_no_way_round() {
        for errno in [Errno::IO, Errno::XDEV, Errno::OPNOTSUPP, Errno::PERM] {
            let ground = ground();

            let (answer, calls) =
                ground.replace_beside(Plain::ntfs().refusing(errno), || unreachable!("no name is asked for"));

            assert!(is_io(&answer, errno), "{errno:?}: {answer:?}");
            assert_eq!(calls, [Swap]);
            assert_eq!(ground.files(), BEFORE);
        }
    }

    /// The three renames need the folder open: one that can be written but not read keeps the swap's refusal.
    #[test]
    fn a_folder_that_cannot_be_opened_keeps_the_refusal_of_the_swap() {
        let ground = ground();
        let folder = ground.at("docs");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o300)).unwrap();

        let (answer, calls) = ground.replace_beside(Plain::ntfs(), || unreachable!("no name is asked for"));

        fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(is_io(&answer, Errno::NOTSUP), "{answer:?}");
        assert_eq!(calls, [Swap]);
        assert_eq!(ground.files(), BEFORE);
    }

    /// No disk is remembered as one without a swap: each Replace asks it again, and goes the long way on its refusal.
    #[test]
    fn a_refused_swap_is_asked_again_for_every_item() {
        let mut ground = ground();
        let plain = Arc::new(Plain::ntfs());
        let renames = Renames::Plain(Arc::clone(&plain));
        for _ in 0..2 {
            let (new, old) = (ground.admitted(NEW, Role::Existing), ground.admitted(NAME, Role::Existing));
            let aside = || Some(ground.admitted(ASIDE, Role::New));

            let answer = swap(&renames, &RunTrace::off(), &new, &old, &ground.answered, false, aside);

            assert!(matches!(answer, Ok(Swapped::ByRenames)), "{answer:?}");
            ground.answered = Itself::at(&ground.at(NAME)).unwrap();
        }
        let swaps = plain.calls().iter().filter(|call| **call == Swap).count();
        assert_eq!((swaps, plain.calls().len()), (2, 2 * last(NTFS, 3)));
        assert_eq!(ground.files(), BEFORE);
    }

    #[test]
    fn a_swap_on_the_macs_own_disk_makes_one_call() {
        let ground = ground();

        let (answer, calls) = ground.replace_beside(Plain::as_the_mac(), || unreachable!("no name is asked for"));

        assert!(matches!(answer, Ok(Swapped::AtOnce)), "{answer:?}");
        assert_eq!(calls, [Swap]);
        assert_eq!(ground.files(), DONE);
    }
}

mod positive {
    use super::*;

    #[test]
    fn three_renames_leave_what_a_swap_leaves() {
        for disk in DISKS {
            for (old, new) in [("old", "new"), ("", "new"), ("old", ""), ("", "")] {
                let ground = ground_of(old, new);
                let facts = |at: &str| {
                    let now = fs::metadata(ground.at(at)).unwrap();
                    (now.modified().unwrap(), now.mode(), (now.len() > 0).then(|| now.ino()))
                };
                let (was_old, was_new) = (facts(NAME), facts(NEW));

                let (answer, calls) = ground.replace(disk.1());

                assert!(matches!(answer, Ok(Swapped::ByRenames)), "{} {old:?} {new:?}: {answer:?}", disk.0);
                assert_eq!(calls.len(), last(disk, 3));
                assert_eq!(ground.files(), [format!("docs/name={new}"), format!("new={old}")]);
                assert_eq!((facts(NEW), facts(NAME)), (was_old, was_new));
            }
            // A link is replaced as itself.
            let mut ground = ground();
            let (old, new) = (ground.at(NAME), ground.at(NEW));
            mv(&old, &ground.sandbox.path("aside"));
            symlink("nowhere", &old).unwrap();
            ground.answered = Itself::at(&old).unwrap();

            let (answer, _) = ground.replace(disk.1());

            assert!(matches!(answer, Ok(Swapped::ByRenames)), "{}: {answer:?}", disk.0);
            assert_eq!(fs::read_link(new).unwrap(), Path::new("nowhere"));
            assert_eq!(fs::read_to_string(old).unwrap(), "new");
        }
    }

    /// A `._x` that lies alone is in the way of no rename, the old item's way back too: macOS removes it, or takes it
    /// for the marks of `x`, as in Finder (the user's decision). A temporary folder keeps it.
    #[test]
    fn a_lone_file_of_marks_stops_neither_the_replace_nor_the_way_back() {
        for disk in [FAT, EXFAT] {
            let done = ground();
            fs::write(done.at("docs/._name"), "alone").unwrap();

            let (answer, _) = done.replace(disk.1());

            assert!(matches!(answer, Ok(Swapped::ByRenames)), "{}: {answer:?}", disk.0);
            assert_eq!(done.files(), ["docs/._name=alone", "docs/name=new", "new=old"], "{}", disk.0);

            // The second rename fails, and the old one gets its name back.
            let failed = ground();
            fs::write(failed.at("docs/._name"), "alone").unwrap();

            let (answer, _) = failed.replace(disk.1().failing(2, Errno::IO));

            assert!(is_io(&answer, Errno::IO), "{}: {answer:?}", disk.0);
            assert_eq!(failed.files(), ["docs/._name=alone", "docs/name=old", "new=new"], "{}", disk.0);
        }
    }

    /// The way round is chosen by the disk's answer, whatever its file system is called.
    #[test]
    fn any_disk_that_refuses_the_swap_replaces_by_three_renames() {
        for file_system in ["ntfs", "smbfs", "apfs", "", "hfsplus"] {
            let ground = ground();

            let (answer, calls) = ground.replace(Plain::named(file_system));

            assert!(matches!(answer, Ok(Swapped::ByRenames)), "{file_system}: {answer:?}");
            assert_eq!((calls[0], calls.len()), (Swap, last(NTFS, 3)), "{file_system}");
            assert_eq!(ground.files(), DONE, "{file_system}");
        }
        // A disk without a swap that has the exclusive rename.
        let ground = ground();

        let (answer, calls) = ground.replace(Plain::as_the_mac().refusing_swap(Errno::NOTSUP));

        assert!(matches!(answer, Ok(Swapped::ByRenames)), "{answer:?}");
        assert_eq!(calls, [Swap, Exclusive, Exclusive, Exclusive]);
        assert_eq!(ground.files(), DONE);
    }

    #[test]
    fn hfs_makes_no_empty_file() {
        let (answer, calls) = ground().replace(Plain::hfs());

        assert!(matches!(answer, Ok(Swapped::ByRenames)), "{answer:?}");
        assert_eq!(calls, [Exclusive, Exclusive, Exclusive]);
    }
}
