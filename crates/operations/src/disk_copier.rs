//! The copier on the real disk: the core's `Copier` through `rustix` and `commander-macos`, never following a link
//! and never opening a FIFO for data.

use std::collections::BTreeMap;
use std::ffi::{CStr, CString};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;

use commander_core::{Acl, CancelToken, Copier, CopyError, DataTarget, Metadata, MetadataFacts, Timestamp};
use rustix::fs::{
    AtFlags, CWD, CloneFlags, FileType, Gid, Mode, OFlags, Stat, Timestamps, Uid, XattrFlags, fchmod, fchown,
    fclonefileat, fcntl_nocache, fgetxattr, fgetxattr_query, flistxattr, flistxattr_query, fsetxattr, fstat, fsync,
    futimens, lgetxattr, lgetxattr_query, llistxattr, llistxattr_query, open, statat,
};
use rustix::io::Errno;

use crate::executor::walk::device_of;
use crate::io_kind::io_kind;

/// The size of one block of `copy_data`: `cancel` is checked and `written` told once per block.
const BLOCK: usize = 1024 * 1024;

/// How many times an extended attribute (or their list) is read again when it grew between its size and its read.
const ATTEMPTS: usize = 4;

/// The core's `Copier` on the real disk.
#[derive(Clone, Copy, Debug, Default)]
pub struct DiskCopier;

impl Copier for DiskCopier {
    fn clone_file(&self, from: &Path, to: &Path) -> Result<(), CopyError> {
        let source =
            open(from, OFlags::RDONLY | OFlags::SYMLINK | OFlags::NONBLOCK, Mode::empty()).map_err(errno_error)?;
        // Only a file or a link: a folder's clone would take its whole content in one act, past the per-item walk.
        let kind = FileType::from_raw_mode(fstat(&source).map_err(errno_error)?.st_mode);
        if !matches!(kind, FileType::RegularFile | FileType::Symlink) {
            return Err(failed("special"));
        }
        fclonefileat(&source, CWD, to, CloneFlags::NOFOLLOW).map_err(|errno| match errno {
            Errno::NOTSUP | Errno::XDEV => CopyError::CloneUnsupported,
            errno => errno_error(errno),
        })
    }

    fn copy_data(
        &self,
        from: &Path,
        to: &Path,
        into: DataTarget,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<(), CopyError> {
        let mut source = File::from(regular_file(from)?);
        let mut target = match into {
            DataTarget::New => {
                let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW;
                let created = File::from(open(to, flags, Mode::from_raw_mode(0o600)).map_err(errno_error)?);
                written(0);
                created
            }
            DataTarget::Append { offset, device } => {
                // NONBLOCK: a FIFO put at `to` meanwhile fails at once instead of waiting for a reader.
                let flags = OFlags::WRONLY | OFlags::APPEND | OFlags::NOFOLLOW | OFlags::NONBLOCK;
                let target = open(to, flags, Mode::empty()).map_err(errno_error)?;
                let stat = fstat(&target).map_err(errno_error)?;
                if device_of(&stat) != device {
                    return Err(CopyError::Gone);
                }
                if !is_regular(&stat) || u64::try_from(stat.st_size).ok() != Some(offset) {
                    return Err(failed("changed"));
                }
                source.seek(SeekFrom::Start(offset)).map_err(|error| io_error(&error))?;
                File::from(target)
            }
        };
        let mut block = vec![0_u8; BLOCK];
        loop {
            if cancel.is_cancelled() {
                return Err(CopyError::Cancelled);
            }
            let filled = fill(&mut source, &mut block).map_err(|error| io_error(&error))?;
            if filled == 0 {
                return Ok(());
            }
            target.write_all(&block[..filled]).map_err(|error| io_error(&error))?;
            written(u64::try_from(filled).unwrap_or(u64::MAX));
        }
    }

    /// Each kind is set on its own and a failure to set one is left to the read-back (`Kept::of` reports it, the copy
    /// is kept); only opening the two items or reading the source fails the call.
    fn copy_metadata(&self, from: &Path, to: &Path, keep: &[Metadata]) -> Result<(), CopyError> {
        let flags = OFlags::RDONLY | OFlags::SYMLINK | OFlags::NONBLOCK;
        let source = open(from, flags, Mode::empty()).map_err(errno_error)?;
        let target = open(to, flags, Mode::empty()).map_err(errno_error)?;
        let stat = fstat(&source).map_err(errno_error)?;
        for name in attribute_names(sized(|| flistxattr_query(&source), |buffer| flistxattr(&source, buffer)))? {
            let name = name.as_c_str();
            if Metadata::of_attribute(&name.to_string_lossy()).is_some_and(|kind| keep.contains(&kind)) {
                let value = sized(|| fgetxattr_query(&source, name), |buffer| fgetxattr(&source, name, buffer))
                    .map_err(errno_error)?;
                let _ = fsetxattr(&target, name, &value, XattrFlags::empty());
            }
        }
        if keep.contains(&Metadata::Acl) {
            let _ = commander_macos::copy_acl(source.as_fd(), target.as_fd());
        }
        if keep.contains(&Metadata::Owner) {
            // EPERM for another user's owner: the app never elevates, and `Kept::of` says it.
            let _ = fchown(&target, Some(Uid::from_raw(stat.st_uid)), Some(Gid::from_raw(stat.st_gid)));
        }
        if keep.contains(&Metadata::Permissions) {
            let _ = fchmod(&target, Mode::from_raw_mode(permissions(stat.st_mode)));
        }
        if keep.contains(&Metadata::Modified) {
            let times = Timestamps {
                last_access: rustix::fs::Timespec { tv_sec: 0, tv_nsec: rustix::fs::UTIME_OMIT },
                last_modification: rustix::fs::Timespec { tv_sec: stat.st_mtime, tv_nsec: stat.st_mtime_nsec },
            };
            let _ = futimens(&target, &times);
        }
        // After the modification date: setting one earlier than the creation date moves the creation date too.
        if keep.contains(&Metadata::Created)
            && let Some(created) = timestamp(stat.st_birthtime)
        {
            let _ = commander_macos::set_created(target.as_fd(), created);
        }
        Ok(())
    }

    fn copy_flags(&self, from: &Path, to: &Path) -> Result<(), CopyError> {
        let stat = statat(CWD, from, AtFlags::SYMLINK_NOFOLLOW).map_err(errno_error)?;
        let target =
            open(to, OFlags::RDONLY | OFlags::SYMLINK | OFlags::NONBLOCK, Mode::empty()).map_err(errno_error)?;
        commander_macos::set_flags(target.as_fd(), stat.st_flags & MetadataFacts::USER_FLAGS)
            .map_err(|error| io_error(&error))
    }

    fn read_metadata(&self, path: &Path) -> Result<MetadataFacts, CopyError> {
        let stat = statat(CWD, path, AtFlags::SYMLINK_NOFOLLOW).map_err(errno_error)?;
        let list = sized(|| llistxattr_query(path), |buffer| llistxattr(path, buffer));
        let mut xattrs = BTreeMap::new();
        for name in attribute_names(list)? {
            let name = name.as_c_str();
            let value =
                sized(|| lgetxattr_query(path, name), |buffer| lgetxattr(path, name, buffer)).map_err(errno_error)?;
            xattrs.insert(name.to_string_lossy().into_owned(), value);
        }
        Ok(MetadataFacts {
            modified: timestamp(stat.st_mtime),
            created: timestamp(stat.st_birthtime),
            mode: u32::from(stat.st_mode),
            owner: (stat.st_uid, stat.st_gid),
            acl: acl_of(path, &stat),
            xattrs,
            flags: stat.st_flags,
        })
    }

    fn open_uncached(&self, path: &Path) -> Result<Box<dyn Read + Send>, CopyError> {
        let file = regular_file(path)?;
        fsync(&file).map_err(errno_error)?;
        fcntl_nocache(&file, true).map_err(errno_error)?;
        Ok(Box::new(File::from(file)))
    }
}

/// `path` opened for reading without following a link and without waiting on a FIFO; refused unless a regular file.
pub(crate) fn regular_file(path: &Path) -> Result<OwnedFd, CopyError> {
    let file = open(path, OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK, Mode::empty()).map_err(errno_error)?;
    if is_regular(&fstat(&file).map_err(errno_error)?) { Ok(file) } else { Err(failed("special")) }
}

/// The permission bits of `mode` (`MetadataFacts::PERMISSION_BITS`, which fit in a `mode_t`).
fn permissions(mode: u16) -> u16 {
    u16::try_from(u32::from(mode) & MetadataFacts::PERMISSION_BITS).unwrap_or_default()
}

fn is_regular(stat: &Stat) -> bool {
    FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile
}

/// The ACL's text, read only from a file, a folder or a link (reading it opens the item: never a FIFO, a socket or a
/// device); one that cannot be read is `Acl::Unreadable`, reported lost rather than failing the item.
fn acl_of(path: &Path, stat: &Stat) -> Option<Acl> {
    match FileType::from_raw_mode(stat.st_mode) {
        FileType::RegularFile | FileType::Directory | FileType::Symlink => match commander_macos::acl_text_of(path) {
            Ok(text) => text.map(Acl::Text),
            Err(_) => Some(Acl::Unreadable),
        },
        _ => None,
    }
}

/// Reads into `block` until it is full or the file ends.
fn fill(source: &mut File, block: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < block.len() {
        match source.read(&mut block[filled..]) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(filled)
}

/// A value read after asking its size, read again when it grew in between (`ERANGE`).
fn sized(
    mut size: impl FnMut() -> rustix::io::Result<usize>,
    mut read: impl FnMut(&mut [u8]) -> rustix::io::Result<usize>,
) -> rustix::io::Result<Vec<u8>> {
    for _ in 0..ATTEMPTS {
        let mut buffer = vec![0_u8; size()?];
        match read(&mut buffer) {
            Ok(length) => {
                buffer.truncate(length);
                return Ok(buffer);
            }
            Err(Errno::RANGE) => {}
            Err(errno) => return Err(errno),
        }
    }
    Err(Errno::RANGE)
}

/// The names of a list of extended attributes, each ended by NUL.
fn attribute_names(list: rustix::io::Result<Vec<u8>>) -> Result<Vec<CString>, CopyError> {
    let list = list.map_err(errno_error)?;
    let names = list.split_inclusive(|byte| *byte == 0).filter_map(|name| CStr::from_bytes_with_nul(name).ok());
    Ok(names.filter(|name| !name.is_empty()).map(CStr::to_owned).collect())
}

fn timestamp(secs: i64) -> Option<Timestamp> {
    u64::try_from(secs).ok().map(Timestamp::from_secs)
}

fn failed(kind: &str) -> CopyError {
    CopyError::Failed { kind: kind.to_owned() }
}

pub(crate) fn errno_error(errno: Errno) -> CopyError {
    match errno {
        Errno::NOSPC | Errno::DQUOT => CopyError::NoSpace,
        Errno::ACCESS | Errno::PERM => CopyError::PermissionDenied,
        Errno::EXIST => CopyError::Exists,
        errno => failed(&io_kind(&io::Error::from(errno))),
    }
}

pub(crate) fn io_error(error: &io::Error) -> CopyError {
    match Errno::from_io_error(error) {
        Some(errno) => errno_error(errno),
        None => failed(&io_kind(error)),
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File, FileTimes};
    use std::io::Read;
    use std::os::fd::AsFd;
    use std::os::macos::fs::FileTimesExt;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::time::{Duration, SystemTime};

    use std::os::unix::fs::MetadataExt;

    use commander_core::{CancelToken, Copier, CopyError, DataTarget, Kept, Metadata, Timestamp, VolumeKeeps};
    use commander_testing::FixtureTree;

    use crate::DiskCopier;

    const MIB: usize = 1024 * 1024;

    /// A tree with `from` holding `size` bytes that are not all alike, so a misplaced block shows.
    fn tree_with(size: usize) -> (FixtureTree, PathBuf, PathBuf) {
        let tree = FixtureTree::build(&[]).unwrap();
        let from = tree.root().join("from.bin");
        fs::write(&from, content(size)).unwrap();
        let to = tree.root().join("to.bin");
        (tree, from, to)
    }

    fn content(size: usize) -> Vec<u8> {
        (0..size).map(|index| u8::try_from(index % 251).unwrap()).collect()
    }

    /// Into a new file for an `offset` of 0, else appended to `to` on the device of its folder.
    fn copy_data(from: &Path, to: &Path, offset: u64) -> (Result<(), CopyError>, Vec<u64>) {
        let into = if offset == 0 { DataTarget::New } else { DataTarget::Append { offset, device: device_of(to) } };
        copy_into(from, to, into)
    }

    fn copy_into(from: &Path, to: &Path, into: DataTarget) -> (Result<(), CopyError>, Vec<u64>) {
        let mut blocks = Vec::new();
        let result = DiskCopier.copy_data(from, to, into, &CancelToken::new(), &mut |n| blocks.push(n));
        (result, blocks)
    }

    /// The device of the folder of `path`.
    fn device_of(path: &Path) -> u64 {
        fs::metadata(path.parent().unwrap()).unwrap().dev()
    }

    fn xattr_write(name: &str, value: &str, path: &Path) {
        let status = Command::new("/usr/bin/xattr").args(["-w", name, value]).arg(path).status().unwrap();
        assert!(status.success());
    }

    fn failed(kind: &str) -> CopyError {
        CopyError::Failed { kind: kind.to_owned() }
    }

    /// Clears the flags of its files when dropped, so a locked file never outlives the test's tree.
    struct Unlock(Vec<PathBuf>);

    impl Drop for Unlock {
        fn drop(&mut self) {
            for path in &self.0 {
                if let Ok(file) = File::open(path) {
                    let _ = commander_macos::set_flags(file.as_fd(), 0);
                }
            }
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn copy_data_never_replaces() {
            let (_tree, from, to) = tree_with(10);
            fs::write(&to, "older").unwrap();

            let (result, blocks) = copy_data(&from, &to, 0);

            assert_eq!(result, Err(CopyError::Exists));
            assert_eq!(blocks, Vec::<u64>::new());
            assert_eq!(fs::read(&to).unwrap(), b"older");
        }

        #[test]
        fn a_cancelled_copy_stops_between_blocks() {
            let (_tree, from, to) = tree_with(3 * MIB);
            let cancel = CancelToken::new();
            let mut blocks = Vec::new();

            let result = DiskCopier.copy_data(&from, &to, DataTarget::New, &cancel, &mut |n| {
                blocks.push(n);
                if n > 0 {
                    cancel.cancel();
                }
            });

            assert_eq!(result, Err(CopyError::Cancelled));
            assert_eq!(blocks, vec![0, MIB as u64]);
            assert_eq!(fs::read(&to).unwrap(), content(MIB));
        }

        #[test]
        fn copy_data_refuses_a_fifo() {
            let tree = FixtureTree::build(&[]).unwrap();
            let fifo = tree.fifo("pipe").unwrap();
            let to = tree.root().join("copy");

            let (result, blocks) = copy_data(&fifo, &to, 0);

            assert_eq!(result, Err(failed("special")));
            assert_eq!(blocks, Vec::<u64>::new());
            assert!(!to.exists());
        }

        #[test]
        fn copy_data_never_follows_a_link() {
            let (_tree, from, to) = tree_with(10);
            let link = from.with_file_name("link");
            std::os::unix::fs::symlink(&from, &link).unwrap();

            let (result, _) = copy_data(&link, &to, 0);

            assert_eq!(result, Err(failed("filesystem-loop")));
            assert!(!to.exists());
        }

        #[test]
        fn resume_never_appends_to_a_file_on_another_device() {
            let (_tree, from, to) = tree_with(3000);
            fs::write(&to, &content(3000)[..1000]).unwrap();
            let device = device_of(&to) + 1;

            let (result, blocks) = copy_into(&from, &to, DataTarget::Append { offset: 1000, device });

            assert_eq!(result, Err(CopyError::Gone));
            assert_eq!(blocks, Vec::<u64>::new());
            assert_eq!(fs::read(&to).unwrap(), &content(3000)[..1000]);
        }

        #[test]
        fn resume_refuses_a_changed_length() {
            let (_tree, from, to) = tree_with(3000);
            fs::write(&to, &content(3000)[..999]).unwrap();

            let (result, blocks) = copy_data(&from, &to, 1000);

            assert_eq!(result, Err(failed("changed")));
            assert_eq!(blocks, Vec::<u64>::new());
            assert_eq!(fs::read(&to).unwrap(), &content(3000)[..999]);
        }

        #[test]
        fn clone_refuses_an_existing_target() {
            let (_tree, from, to) = tree_with(10);
            fs::write(&to, "older").unwrap();

            assert_eq!(DiskCopier.clone_file(&from, &to), Err(CopyError::Exists));
            assert_eq!(fs::read(&to).unwrap(), b"older");
        }

        #[test]
        fn clone_refuses_a_folder() {
            let (tree, _, to) = tree_with(10);
            fs::create_dir(tree.root().join("docs")).unwrap();

            assert_eq!(DiskCopier.clone_file(&tree.root().join("docs"), &to), Err(failed("special")));
            assert!(!to.exists());
        }

        #[test]
        fn a_creation_date_after_the_modification_date_is_not_lost() {
            let (_tree, from, to) = tree_with(10);
            let times = FileTimes::new()
                .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000))
                .set_created(SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000));
            File::options().write(true).open(&from).unwrap().set_times(times).unwrap();
            copy_data(&from, &to, 0).0.unwrap();

            DiskCopier.copy_metadata(&from, &to, &[Metadata::Modified, Metadata::Created]).unwrap();

            let copy = DiskCopier.read_metadata(&to).unwrap();
            assert_eq!(copy.modified.map(Timestamp::secs), Some(1_000_000));
            assert_eq!(copy.created.map(Timestamp::secs), Some(2_000_000));
        }

        #[test]
        fn read_metadata_never_follows_a_link() {
            let (_tree, from, _) = tree_with(10);
            fs::set_permissions(&from, fs::Permissions::from_mode(0o600)).unwrap();
            let link = from.with_file_name("link");
            std::os::unix::fs::symlink(&from, &link).unwrap();

            let facts = DiskCopier.read_metadata(&link).unwrap();

            assert_eq!(facts.mode & 0o170_000, 0o120_000);
            assert_ne!(facts.mode & 0o7777, 0o600);
        }
    }

    mod positive {
        use super::*;

        const TAGS: &str = "com.apple.metadata:_kMDItemUserTags";

        /// `from` with an attribute, tags, mode 0o640 and old dates.
        fn dressed(from: &Path) {
            xattr_write("user.note", "hello", from);
            xattr_write(TAGS, "red", from);
            fs::set_permissions(from, fs::Permissions::from_mode(0o640)).unwrap();
            let times = FileTimes::new()
                .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000))
                .set_created(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000));
            File::options().write(true).open(from).unwrap().set_times(times).unwrap();
        }

        fn all_but_flags() -> Vec<Metadata> {
            Metadata::ALL.into_iter().filter(|metadata| *metadata != Metadata::Flags).collect()
        }

        #[test]
        fn clones_a_file_on_apfs() {
            let (_tree, from, to) = tree_with(5000);

            DiskCopier.clone_file(&from, &to).unwrap();

            assert_eq!(fs::read(&to).unwrap(), content(5000));
        }

        #[test]
        fn copies_data_in_blocks() {
            let (_tree, from, to) = tree_with(2 * MIB + MIB / 2);

            let (result, blocks) = copy_data(&from, &to, 0);

            result.unwrap();
            assert_eq!(blocks, vec![0, MIB as u64, MIB as u64, (MIB / 2) as u64]);
            assert_eq!(fs::read(&to).unwrap(), content(2 * MIB + MIB / 2));
            assert_eq!(fs::metadata(&to).unwrap().permissions().mode() & 0o7777, 0o600);
        }

        #[test]
        fn resumes_from_an_offset() {
            let (_tree, from, to) = tree_with(3000);
            fs::write(&to, &content(3000)[..1000]).unwrap();

            let (result, blocks) = copy_data(&from, &to, 1000);

            result.unwrap();
            assert_eq!(blocks, vec![2000]);
            assert_eq!(fs::read(&to).unwrap(), content(3000));
        }

        #[test]
        fn copy_metadata_keeps_dates_permissions_and_attributes() {
            let (_tree, from, to) = tree_with(10);
            dressed(&from);
            copy_data(&from, &to, 0).0.unwrap();

            DiskCopier.copy_metadata(&from, &to, &all_but_flags()).unwrap();

            let (source, copy) = (DiskCopier.read_metadata(&from).unwrap(), DiskCopier.read_metadata(&to).unwrap());
            assert_eq!(Kept::of(&source, &copy, true, &VolumeKeeps::ALL), Kept::All);
            assert_eq!(copy.mode & 0o7777, 0o640);
            assert_eq!(copy.xattrs.get("user.note").map(Vec::as_slice), Some(b"hello".as_slice()));
            assert!(copy.xattrs.contains_key(TAGS));
            assert_eq!(copy.modified.map(Timestamp::secs), Some(2_000_000));
            assert_eq!(copy.created.map(Timestamp::secs), Some(1_000_000));
        }

        #[test]
        fn copy_metadata_without_tags_keeps_the_other_attributes() {
            let (_tree, from, to) = tree_with(10);
            dressed(&from);
            copy_data(&from, &to, 0).0.unwrap();
            let keep: Vec<Metadata> = all_but_flags().into_iter().filter(|kind| *kind != Metadata::Tags).collect();

            DiskCopier.copy_metadata(&from, &to, &keep).unwrap();

            let (source, copy) = (DiskCopier.read_metadata(&from).unwrap(), DiskCopier.read_metadata(&to).unwrap());
            assert_eq!(Kept::of(&source, &copy, true, &VolumeKeeps::ALL), Kept::lost(vec![Metadata::Tags]));
            assert!(copy.xattrs.contains_key("user.note"));
            assert!(!copy.xattrs.contains_key(TAGS));
        }

        #[test]
        fn copy_flags_locks_the_copy() {
            let (tree, from, to) = tree_with(10);
            copy_data(&from, &to, 0).0.unwrap();
            let _unlock = Unlock(vec![from.clone(), to.clone()]);
            commander_macos::set_flags(File::open(&from).unwrap().as_fd(), commander_macos::UF_IMMUTABLE).unwrap();

            DiskCopier.copy_flags(&from, &to).unwrap();

            let flags = DiskCopier.read_metadata(&to).unwrap().flags;
            assert_eq!(flags & commander_macos::UF_IMMUTABLE, commander_macos::UF_IMMUTABLE);
            assert!(commander_macos::is_locked(flags));
            assert!(tree.root().exists());
        }

        #[test]
        fn the_access_date_is_never_compared() {
            let (_tree, from, _) = tree_with(10);
            let before = DiskCopier.read_metadata(&from).unwrap();

            let mut read = Vec::new();
            File::open(&from).unwrap().read_to_end(&mut read).unwrap();
            let after = DiskCopier.read_metadata(&from).unwrap();

            assert_eq!(Kept::of(&before, &after, true, &VolumeKeeps::ALL), Kept::All);
        }

        #[test]
        fn open_uncached_reads_the_whole_file() {
            let (_tree, from, _) = tree_with(MIB + 7);

            let mut read = Vec::new();
            DiskCopier.open_uncached(&from).unwrap().read_to_end(&mut read).unwrap();

            assert_eq!(read, content(MIB + 7));
        }
    }
}
