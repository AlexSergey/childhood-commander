//! A change of case on a disk that answers it done and keeps the old case (`deletion/by_case.rs`), over
//! `Plain::ntfs()`: never said done for a name the folder does not list so.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;

use rustix::io::Errno;

use super::*;
use crate::deletion::plain::Call::{self, Case, Empty, Exclusive, Onto};

/// What changes case, each with its own way: a full file, an empty one, a link, a folder.
const KINDS: [&str; 4] = ["full", "empty", "link", "folder"];

/// Where an item is put aside on the way.
const HIDDEN: &str = "home/.full.ccold-1-1";

/// `home` with an item of each of `KINDS`.
fn ground() -> Arc<TestSandbox> {
    let sandbox = test_sandbox();
    fs::write(sandbox.path("home/full"), "1").unwrap();
    fs::write(sandbox.path("home/empty"), "").unwrap();
    symlink("nowhere", sandbox.path("home/link")).unwrap();
    fs::create_dir(sandbox.path("home/folder")).unwrap();
    fs::write(sandbox.path("home/folder/in"), "2").unwrap();
    Arc::new(sandbox)
}

/// `home/<name>` gets the upper case of its name, with `home/.<name>.ccold-1-1` as the hidden name, or none: the answer,
/// and what the disk was asked.
fn cased(sandbox: &TestSandbox, plain: Plain, name: &str, has_aside: bool) -> (Result<(), RenameError>, Vec<Call>) {
    let plain = Arc::new(plain);
    let renames = Renames::Plain(Arc::clone(&plain));
    let from = admitted(sandbox, &format!("home/{name}"), Role::Existing);
    let to = admitted(sandbox, &format!("home/{}", name.to_uppercase()), Role::New);
    let aside = || has_aside.then(|| admitted(sandbox, &format!("home/.{name}.ccold-1-1"), Role::New));
    let answer = rename_case(&renames, &RunTrace::off(), &from, &to, false, aside);
    (answer, plain.calls())
}

/// Every name in `home` that is one of `name`'s, as it is spelled, the hidden one too.
fn listed(sandbox: &TestSandbox, name: &str) -> Vec<String> {
    let entries = fs::read_dir(sandbox.path("home")).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<_> = names.filter(|there| there.to_lowercase().contains(name)).collect();
    names.sort();
    names
}

/// The calls of one rename onto a free name of an item of the kind `name`.
fn one_rename(name: &str) -> &'static [Call] {
    if name == "folder" { &[Exclusive, Onto] } else { &[Exclusive, Empty, Onto] }
}

/// The empty files of ours the answer names.
fn empty(answer: &Result<(), RenameError>) -> Vec<PathBuf> {
    let Err(RenameError::CaseNotTaken { empty, .. }) = answer else { unreachable!("{answer:?}") };
    empty.clone()
}

fn kept(answer: &Result<(), RenameError>) -> Option<PathBuf> {
    let Err(RenameError::CaseNotTaken { kept, .. }) = answer else { unreachable!("{answer:?}") };
    kept.clone()
}

mod negative {
    use super::*;

    #[test]
    fn a_case_the_disk_did_not_take_is_never_said_done() {
        for name in KINDS {
            let sandbox = ground();

            let (answer, calls) = cased(&sandbox, Plain::ntfs(), name, false);

            assert_eq!(kept(&answer), None, "{name}");
            assert_eq!(calls, [Case]);
            assert_eq!(listed(&sandbox, name), [name]);
        }
    }

    #[test]
    fn a_folder_that_cannot_be_read_back_never_says_done() {
        let sandbox = ground();
        let home = sandbox.path("home");
        let shut = move || fs::set_permissions(&home, fs::Permissions::from_mode(0o300)).unwrap();

        let (answer, calls) = cased(&sandbox, Plain::ntfs().after(1, shut), "full", true);

        fs::set_permissions(sandbox.path("home"), fs::Permissions::from_mode(0o755)).unwrap();
        let is_refused =
            matches!(&answer, Err(RenameError::Io(error)) if Errno::from_io_error(error) == Some(Errno::ACCESS));
        assert!(is_refused, "{answer:?}");
        assert_eq!(calls, [Case]);
        assert_eq!(listed(&sandbox, "full"), ["full"]);
    }

    #[test]
    fn a_step_of_the_hidden_way_that_fails_gives_the_item_its_name_back() {
        for name in KINDS {
            let sandbox = ground();
            let inode = fs::symlink_metadata(sandbox.path("home").join(name)).unwrap().ino();

            let (answer, _) = cased(&sandbox, Plain::ntfs().failing(2, Errno::IO), name, true);

            assert_eq!(kept(&answer), None, "{name}");
            assert_eq!(listed(&sandbox, name), [name]);
            assert_eq!(fs::symlink_metadata(sandbox.path("home").join(name)).unwrap().ino(), inode);
        }
    }

    #[test]
    fn an_item_that_cannot_get_its_name_back_is_said_where_it_is() {
        for name in KINDS {
            let sandbox = ground();
            let plain = Plain::ntfs().failing(2, Errno::IO).failing(3, Errno::IO);

            let (answer, _) = cased(&sandbox, plain, name, true);

            let hidden = format!(".{name}.ccold-1-1");
            assert_eq!(kept(&answer), Some(sandbox.path("home").join(&hidden)), "{name}");
            assert_eq!(listed(&sandbox, name), [hidden]);
        }
    }

    #[test]
    fn a_name_taken_meanwhile_is_never_replaced_on_the_way_back() {
        let sandbox = ground();
        let his = sandbox.path("home/full");
        // Right after the failed rename onto the new name.
        let take = move || fs::write(&his, "his").unwrap();
        let nth = 1 + 2 * one_rename("full").len();

        let (answer, _) = cased(&sandbox, Plain::ntfs().failing(2, Errno::IO).after(nth, take), "full", true);

        assert_eq!(kept(&answer), Some(sandbox.path(HIDDEN)));
        assert_eq!(fs::read_to_string(sandbox.path("home/full")).unwrap(), "his");
        assert_eq!(fs::read_to_string(sandbox.path(HIDDEN)).unwrap(), "1");
    }

    /// The item went aside and the rename onto the new name failed; what is at the hidden name is not the item as it
    /// was any more (a disk that gave it another inode, or another program): the answer still points there.
    #[test]
    fn an_item_that_is_not_itself_at_the_hidden_name_is_said_there() {
        let sandbox = ground();
        let there = Arc::clone(&sandbox);
        let renewed = move || {
            there.tree.rename("sandbox/home/.full.ccold-1-1", "sandbox/away").unwrap();
            fs::write(there.path(HIDDEN), "1").unwrap();
        };
        let nth = 1 + 2 * one_rename("full").len();

        let (answer, _) = cased(&sandbox, Plain::ntfs().failing(2, Errno::IO).after(nth, renewed), "full", true);

        assert_eq!(kept(&answer), Some(sandbox.path(HIDDEN)), "{answer:?}");
        assert_eq!(fs::read_to_string(sandbox.path(HIDDEN)).unwrap(), "1");
    }

    /// The rename onto the new name failed and our empty file there could not be removed: it is named, and the item,
    /// which cannot get its first name back past it, is said where it is.
    #[test]
    fn an_empty_file_of_ours_left_at_the_new_name_is_said() {
        let sandbox = ground();

        let (answer, _) = cased(&sandbox, Plain::ntfs().failing(2, Errno::IO).no_removal(), "full", true);

        assert_eq!((kept(&answer), empty(&answer)), (Some(sandbox.path(HIDDEN)), vec![sandbox.path("home/FULL")]));
        assert_eq!(fs::read_to_string(sandbox.path(HIDDEN)).unwrap(), "1");
        assert_eq!(fs::metadata(sandbox.path("home/FULL")).unwrap().len(), 0);
    }

    /// The rename to the hidden name failed and left our empty file there, dated as the empty item: it is never taken
    /// for the item, which is at its first name still.
    #[test]
    fn an_empty_file_of_ours_left_at_the_hidden_name_is_said_and_never_taken_for_the_item() {
        let sandbox = ground();
        let (item, hidden) = (sandbox.path("home/empty"), sandbox.path("home/.empty.ccold-1-1"));
        let dated = move || {
            let date = fs::metadata(&item).unwrap().modified().unwrap();
            let times = fs::FileTimes::new().set_modified(date);
            fs::File::options().write(true).open(&hidden).unwrap().set_times(times).unwrap();
        };

        let (answer, _) =
            cased(&sandbox, Plain::ntfs().failing(1, Errno::IO).no_removal().after(3, dated), "empty", true);

        let hidden = sandbox.path("home/.empty.ccold-1-1");
        assert_eq!((kept(&answer), empty(&answer)), (None, vec![hidden]));
        assert_eq!(listed(&sandbox, "empty"), [".empty.ccold-1-1", "empty"]);
    }

    /// The new name was given, and the folder lists the item under its first one again.
    #[test]
    fn a_case_still_not_listed_after_the_hidden_way_is_never_said_done() {
        for name in KINDS {
            let sandbox = ground();
            let there = Arc::clone(&sandbox);
            let (upper, lower) = (format!("sandbox/home/{}", name.to_uppercase()), format!("sandbox/home/{name}"));
            let as_it_was = move || there.tree.rename(&upper, &lower).unwrap();
            let nth = 1 + 2 * one_rename(name).len();

            let (answer, calls) = cased(&sandbox, Plain::ntfs().after(nth, as_it_was), name, true);

            assert_eq!(kept(&answer), None, "{name}");
            assert_eq!(calls.len(), nth, "{name}");
            assert_eq!(listed(&sandbox, name), [name]);
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_case_the_disk_did_not_take_at_once_is_given_by_a_hidden_name() {
        for name in KINDS {
            let sandbox = ground();
            let inode = fs::symlink_metadata(sandbox.path("home").join(name)).unwrap().ino();

            let (answer, calls) = cased(&sandbox, Plain::ntfs(), name, true);

            assert!(answer.is_ok(), "{name}: {answer:?}");
            assert_eq!(calls, [&[Case], one_rename(name), one_rename(name)].concat(), "{name}");
            assert_eq!(listed(&sandbox, name), [name.to_uppercase()]);
            let upper = sandbox.path("home").join(name.to_uppercase());
            assert_eq!(fs::symlink_metadata(upper).unwrap().ino(), inode, "{name}");
        }
    }

    /// FAT and the Mac's own disk list it so at once: one plain rename.
    #[test]
    fn a_disk_that_takes_the_case_is_asked_once() {
        for plain in [Plain::fat as fn() -> Plain, Plain::as_the_mac] {
            for name in KINDS {
                let sandbox = ground();

                let (answer, calls) = cased(&sandbox, plain(), name, false);

                assert!(answer.is_ok(), "{name}: {answer:?}");
                assert_eq!(calls, [Case]);
                assert_eq!(listed(&sandbox, name), [name.to_uppercase()]);
            }
        }
    }
}
