//! The system's C functions, each wrapped in a safe function: one `unsafe` operation per block, each with the invariant
//! that makes it sound.

pub(crate) mod acts;
pub(crate) mod desktop;
pub(crate) mod disks;
pub(crate) mod owners;
pub(crate) mod previews;
pub(crate) mod quick_look;

use std::ffi::{CStr, CString, OsStr, c_char, c_int, c_void};
use std::io;
use std::os::fd::{AsRawFd, BorrowedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{self, NonNull};

use commander_core::LocalTime;
use objc2::rc::{Retained, autoreleasepool};
use objc2_foundation::{
    NSNumber, NSString, NSURL, NSURLVolumeAvailableCapacityKey, NSURLVolumeNameKey, NSUserDefaults,
};

/// `acl_type_t`'s `ACL_TYPE_EXTENDED` (`<sys/acl.h>`): the only ACL type macOS has.
const ACL_TYPE_EXTENDED: c_int = 0x0000_0100;

/// What a `tm` counts its years from.
const TM_FIRST_YEAR: c_int = 1900;
/// A `tm` nothing is said in yet.
const NO_TIME: libc::tm = libc::tm {
    tm_sec: 0,
    tm_min: 0,
    tm_hour: 0,
    tm_mday: 0,
    tm_mon: 0,
    tm_year: 0,
    tm_wday: 0,
    tm_yday: 0,
    tm_isdst: 0,
    tm_gmtoff: 0,
    tm_zone: ptr::null_mut(),
};

// `<sys/acl.h>`; `libc` does not declare them.
unsafe extern "C" {
    fn acl_get_fd_np(fd: c_int, kind: c_int) -> *mut c_void;
    fn acl_to_text(acl: *mut c_void, len: *mut isize) -> *mut c_char;
    fn acl_free(object: *mut c_void) -> c_int;
}

/// A value `fpathconf` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PathConf {
    /// `_PC_NAME_MAX`: the longest name, in bytes.
    NameMax,
    /// `_PC_CASE_SENSITIVE`: nonzero when names differing in case are different names.
    CaseSensitive,
    /// `_PC_FILESIZEBITS`: the bits a file's size may take.
    FileSizeBits,
}

impl PathConf {
    fn name(self) -> c_int {
        match self {
            Self::NameMax => libc::_PC_NAME_MAX,
            Self::CaseSensitive => libc::_PC_CASE_SENSITIVE,
            Self::FileSizeBits => libc::_PC_FILESIZEBITS,
        }
    }
}

/// The value of `name` for the file system of `fd`; `None` when it has no limit or does not support the question.
pub(crate) fn fpathconf(fd: BorrowedFd<'_>, name: PathConf) -> io::Result<Option<i64>> {
    // SAFETY: `__error` takes no argument and returns the calling thread's `errno` location, valid for the thread.
    let errno = unsafe { libc::__error() };
    // SAFETY: `errno` points to this thread's `errno`, a valid, aligned `c_int` for the thread's life.
    unsafe { *errno = 0 };
    // SAFETY: the descriptor is borrowed for the call and stays open through it; `fpathconf` reads no memory of ours.
    let value = unsafe { libc::fpathconf(fd.as_raw_fd(), name.name()) };
    if value != -1 {
        return Ok(Some(value));
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        Some(0 | libc::EINVAL) => Ok(None),
        _ => Err(error),
    }
}

/// What a volume says of two of its capabilities; `None`: it does not say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct VolumeCapabilities {
    /// `VOL_CAP_FMT_NO_PERMISSIONS`: it keeps no permissions.
    pub(crate) no_permissions: Option<bool>,
    /// `VOL_CAP_INT_EXTENDED_ATTR`: it keeps extended attributes itself.
    pub(crate) extended_attributes: Option<bool>,
}

/// The buffer `fgetattrlist` fills for `ATTR_VOL_CAPABILITIES` alone: its length, then the attribute.
#[repr(C)]
struct CapabilitiesBuffer {
    length: u32,
    capabilities: libc::vol_capabilities_attr_t,
}

/// The capabilities of the volume of `fd` (`fgetattrlist`, `ATTR_VOL_CAPABILITIES`), each with whether it is said.
pub(crate) fn volume_capabilities(fd: BorrowedFd<'_>) -> io::Result<VolumeCapabilities> {
    let (mut list, mut buffer) = capabilities_question();
    // SAFETY: the descriptor is borrowed for the call; `list` and `buffer` are locals that outlive the call, and the
    // size given is `buffer`'s, which holds the length and the one attribute the list names.
    let result = unsafe {
        libc::fgetattrlist(
            fd.as_raw_fd(),
            ptr::from_mut(&mut list).cast(),
            ptr::from_mut(&mut buffer).cast(),
            size_of::<CapabilitiesBuffer>(),
            0,
        )
    };
    capabilities_answer(result, &buffer)
}

/// As `volume_capabilities`, of the volume of the item at `path` (`getattrlist`), whose last link is not followed: for
/// a folder that can be entered but not opened for reading.
pub(crate) fn volume_capabilities_at(path: &Path) -> io::Result<VolumeCapabilities> {
    let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::from_raw_os_error(libc::EINVAL))?;
    let (mut list, mut buffer) = capabilities_question();
    // SAFETY: `path` is a NUL-terminated string that outlives the call; `list` and `buffer` are locals that outlive it
    // too, and the size given is `buffer`'s, which holds the length and the one attribute the list names.
    let result = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            ptr::from_mut(&mut list).cast(),
            ptr::from_mut(&mut buffer).cast(),
            size_of::<CapabilitiesBuffer>(),
            libc::FSOPT_NOFOLLOW,
        )
    };
    capabilities_answer(result, &buffer)
}

/// The list that names `ATTR_VOL_CAPABILITIES` alone, and the buffer for its answer.
fn capabilities_question() -> (libc::attrlist, CapabilitiesBuffer) {
    let list = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: 0,
        volattr: libc::ATTR_VOL_INFO | libc::ATTR_VOL_CAPABILITIES,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let buffer = CapabilitiesBuffer {
        length: 0,
        capabilities: libc::vol_capabilities_attr_t { capabilities: [0; 4], valid: [0; 4] },
    };
    (list, buffer)
}

/// The capabilities in `buffer`, filled by a call that answered `result`.
fn capabilities_answer(result: c_int, buffer: &CapabilitiesBuffer) -> io::Result<VolumeCapabilities> {
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    let said = |set: usize, bit: u32| {
        let capabilities = &buffer.capabilities;
        (capabilities.valid[set] & bit != 0).then_some(capabilities.capabilities[set] & bit != 0)
    };
    Ok(VolumeCapabilities {
        no_permissions: said(libc::VOL_CAPABILITIES_FORMAT, libc::VOL_CAP_FMT_NO_PERMISSIONS),
        extended_attributes: said(libc::VOL_CAPABILITIES_INTERFACES, libc::VOL_CAP_INT_EXTENDED_ATTR),
    })
}

/// Copies the ACL of `from` to `to` (`fcopyfile` with `COPYFILE_ACL` only, no state). The system also carries the
/// quarantine mark of `from`, whatever the flags.
pub(crate) fn fcopyfile_acl(from: BorrowedFd<'_>, to: BorrowedFd<'_>) -> io::Result<()> {
    // SAFETY: both descriptors are borrowed for the call and stay open through it; a null state is allowed and makes
    // the call keep no state.
    #[expect(clippy::disallowed_methods, reason = "copies the ACL only (COPYFILE_ACL, never COPYFILE_UNLINK)")]
    let result = unsafe { libc::fcopyfile(from.as_raw_fd(), to.as_raw_fd(), ptr::null_mut(), libc::COPYFILE_ACL) };
    if result == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// Sets the creation date of `fd` (`fsetattrlist` with `ATTR_CMN_CRTIME`).
pub(crate) fn fsetattrlist_crtime(fd: BorrowedFd<'_>, secs: i64, nanos: i64) -> io::Result<()> {
    let mut list = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: libc::ATTR_CMN_CRTIME,
        volattr: 0,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let mut created = libc::timespec { tv_sec: secs, tv_nsec: nanos };
    // SAFETY: the descriptor is borrowed for the call; `list` and `created` are locals that outlive the call, and the
    // size given is `created`'s, the one attribute the list names.
    let result = unsafe {
        libc::fsetattrlist(
            fd.as_raw_fd(),
            ptr::from_mut(&mut list).cast(),
            ptr::from_mut(&mut created).cast(),
            size_of::<libc::timespec>(),
            0,
        )
    };
    if result == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// Sets the flags of `fd` (`fchflags`).
pub(crate) fn fchflags(fd: BorrowedFd<'_>, flags: u32) -> io::Result<()> {
    // SAFETY: the descriptor is borrowed for the call and stays open through it; `fchflags` reads no memory of ours.
    let result = unsafe { libc::fchflags(fd.as_raw_fd(), flags) };
    if result == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// The text of the extended ACL of `fd`; `None` when it has none.
pub(crate) fn acl_text(fd: BorrowedFd<'_>) -> io::Result<Option<String>> {
    // SAFETY: the descriptor is borrowed for the call; the ACL returned is ours to free, done once below.
    let acl = unsafe { acl_get_fd_np(fd.as_raw_fd(), ACL_TYPE_EXTENDED) };
    if acl.is_null() {
        let error = io::Error::last_os_error();
        return if error.raw_os_error() == Some(libc::ENOENT) { Ok(None) } else { Err(error) };
    }
    // SAFETY: `acl` comes from `acl_get_fd_np`, not freed yet; a null length pointer is allowed.
    let text = unsafe { acl_to_text(acl, ptr::null_mut()) };
    let read = if text.is_null() {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: `text` comes from `acl_to_text`, a NUL-terminated string valid until it is freed just below.
        let owned = unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned();
        // SAFETY: `text` comes from `acl_to_text` and is freed once, here; it is not read after.
        unsafe { acl_free(text.cast()) };
        Ok(Some(owned))
    };
    // SAFETY: `acl` comes from `acl_get_fd_np` and is freed once, here; it is not used after.
    unsafe { acl_free(acl) };
    read
}

/// The process's effective user id.
pub(crate) fn geteuid() -> u32 {
    // SAFETY: `geteuid` takes no argument, reads no memory of ours and cannot fail.
    unsafe { libc::geteuid() }
}

/// A file URL of the exact bytes of `path` (`fileURLWithFileSystemRepresentation:isDirectory:relativeToURL:`), never
/// through a lossy string; `None` when the path holds a NUL byte, which no file's path does.
pub(crate) fn file_url(path: &Path) -> Option<Retained<NSURL>> {
    let bytes = CString::new(path.as_os_str().as_bytes()).ok()?;
    let representation = NonNull::from(bytes.as_c_str()).cast::<c_char>();
    // SAFETY: `representation` points to `bytes`, a NUL-terminated string that outlives the call; the URL copies it.
    Some(unsafe { NSURL::fileURLWithFileSystemRepresentation_isDirectory_relativeToURL(representation, false, None) })
}

/// The path of a file URL, its bytes copied from `fileSystemRepresentation`; `None` for a URL that is not a file's.
pub(crate) fn url_path(url: &NSURL) -> Option<PathBuf> {
    if !url.isFileURL() {
        return None;
    }
    autoreleasepool(|_| {
        let representation = url.fileSystemRepresentation();
        // SAFETY: `representation` is a NUL-terminated string owned by the autorelease pool, alive until the pool
        // ends after this closure; its bytes are copied before that.
        let bytes = unsafe { CStr::from_ptr(representation.as_ptr()) }.to_bytes();
        Some(PathBuf::from(OsStr::from_bytes(bytes)))
    })
}

/// The name of the volume at `root`, from its URL. Asked of the startup disk alone: another disk could make it wait.
pub(crate) fn volume_name(root: &Path) -> Option<String> {
    let url = file_url(root)?;
    // SAFETY: a constant string of the framework, set when it is loaded and never changed.
    let key = unsafe { NSURLVolumeNameKey };
    autoreleasepool(|_| {
        let mut name = None;
        // SAFETY: `name` is a local that outlives the call, of the type the call fills: any object.
        unsafe { url.getResourceValue_forKey_error(&mut name, key) }.ok()?;
        name?.downcast::<NSString>().ok().map(|name| name.to_string())
    })
}

/// The key `available_capacity` asks for: the plain available capacity, without the space macOS could purge.
fn available_key() -> &'static NSString {
    // SAFETY: a constant string of the framework, set when it is loaded and never changed.
    unsafe { NSURLVolumeAvailableCapacityKey }
}

/// What the system calls available on the volume at `root` (`volumeAvailableCapacity`, what Finder and `df` show), in
/// bytes; purgeable space is not counted.
/// The URL is made anew for each call and dropped inside the pool: a URL keeps the values it read until its thread's
/// run loop turns, and ours have none. `None` when the call fails or answers a negative number.
pub(crate) fn available_capacity(root: &Path) -> Option<u64> {
    autoreleasepool(|_| {
        let url = file_url(root)?;
        let mut value = None;
        // SAFETY: `value` is a local that outlives the call, of the type the call fills: any object.
        unsafe { url.getResourceValue_forKey_error(&mut value, available_key()) }.ok()?;
        let bytes = value?.downcast::<NSNumber>().ok()?.longLongValue();
        u64::try_from(bytes).ok()
    })
}

/// The boolean of the user's defaults at `key` (the app's domain, then the global one); false when absent.
pub(crate) fn global_bool(key: &str) -> bool {
    autoreleasepool(|_| NSUserDefaults::standardUserDefaults().boolForKey(&NSString::from_str(key)))
}

/// `local` in this Mac's time zone as seconds since 1970, summer time found by the system (`mktime`); `-1` when it
/// cannot say. A time the clocks skip gives another one's seconds.
pub(crate) fn mktime(local: LocalTime) -> i64 {
    let mut time = libc::tm {
        tm_sec: c_int::from(local.second()),
        tm_min: c_int::from(local.minute()),
        tm_hour: c_int::from(local.hour()),
        tm_mday: c_int::from(local.day()),
        tm_mon: c_int::from(local.month()) - 1,
        tm_year: c_int::from(local.year()) - TM_FIRST_YEAR,
        tm_isdst: -1,
        ..NO_TIME
    };
    // SAFETY: `time` is a valid `tm` of ours, borrowed for the call alone; its zone, null here, is only written.
    unsafe { libc::mktime(&raw mut time) }
}

/// The date and time of this Mac's time zone at `secs` (`localtime_r`); `None` when the system cannot say.
pub(crate) fn localtime_r(secs: i64) -> Option<LocalTime> {
    let mut time = NO_TIME;
    // SAFETY: both pointers are to locals that outlive the call; the zone written into `time` is never read.
    let read = unsafe { libc::localtime_r(&raw const secs, &raw mut time) };
    if read.is_null() {
        return None;
    }
    let small = |value: c_int| u8::try_from(value).ok();
    LocalTime::new(
        u16::try_from(time.tm_year.checked_add(TM_FIRST_YEAR)?).ok()?,
        small(time.tm_mon + 1)?,
        small(time.tm_mday)?,
        small(time.tm_hour)?,
        small(time.tm_min)?,
        small(time.tm_sec)?,
    )
}

/// `name` in its canonical composed form (`precomposedStringWithCanonicalMapping`).
pub(crate) fn composed(name: &str) -> String {
    autoreleasepool(|_| NSString::from_str(name).precomposedStringWithCanonicalMapping().to_string())
}

#[cfg(test)]
mod tests {
    mod positive {
        #[test]
        fn the_free_space_is_asked_by_the_plain_key_finder_shows() {
            assert_eq!(super::super::available_key().to_string(), "NSURLVolumeAvailableCapacityKey");
        }
    }
}
