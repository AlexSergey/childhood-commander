//! The calls that unmount, eject and mount a volume: the only ones the app makes, never by force.

mod wait;

use std::cell::RefCell;
use std::ffi::{CString, c_void};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::ptr::{self, NonNull};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::autoreleasepool;
use objc2_core_foundation::{CFRetained, CFRunLoop, CFRunLoopRunResult, CFString};
use objc2_disk_arbitration::{DADisk, DADissenter, DASession, kDADiskMountOptionDefault};
use objc2_foundation::{
    NSError, NSFileManager, NSFileManagerUnmountDissentingProcessIdentifierErrorKey, NSFileManagerUnmountOptions,
    NSNumber,
};

use super::disks::default_mode;
use super::file_url;

/// The room given to `proc_name`, which writes at most 32 bytes.
const NAME_ROOM: usize = 64;

/// What macOS said when it did not unmount.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UnmountFailure {
    pub(crate) domain: String,
    pub(crate) code: isize,
    /// The process that refused, when macOS names it.
    pub(crate) process: Option<i32>,
    /// The system's own words.
    pub(crate) detail: String,
}

/// What `DiskArbitration` said when it did not mount.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MountFailure {
    pub(crate) status: i32,
    pub(crate) detail: Option<String>,
}

/// What the mount's callback writes, read on the thread that asked.
type MountAnswer = RefCell<Option<Result<(), MountFailure>>>;

/// Asks macOS to unmount the volume at `root`, with `whole_disk` every volume of its disk and then the disk's eject;
/// never with macOS's own window. Returns at once; the answer comes once through `answer`, from a thread of the
/// system's. An error: the path has a NUL byte.
pub(crate) fn unmount(root: &Path, whole_disk: bool, answer: Sender<Result<(), UnmountFailure>>) -> io::Result<()> {
    let url = file_url(root).ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let options = if whole_disk {
        NSFileManagerUnmountOptions::AllPartitionsAndEjectDisk | NSFileManagerUnmountOptions::WithoutUI
    } else {
        NSFileManagerUnmountOptions::WithoutUI
    };
    let block: RcBlock<dyn Fn(*mut NSError)> = RcBlock::new(move |error: *mut NSError| {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: the system hands an error alive for the call, or null for a success.
            let error = unsafe { error.as_ref() };
            let said = error.map_or(Ok(()), |error| Err(autoreleasepool(|_| unmount_failure(error))));
            // Nobody waiting any more is no failure.
            let _ = answer.send(said);
        }));
    });
    autoreleasepool(|_| {
        let manager = NSFileManager::defaultManager();
        // SAFETY: the block holds a `Sender` alone, which may be used and dropped on any thread, so it is sendable; the
        // URL lives through the call, and the system keeps its own copies.
        #[expect(clippy::disallowed_methods, reason = "the one unmount: never forced, never with a window")]
        let () = unsafe { manager.unmountVolumeAtURL_options_completionHandler(&url, options, &block) };
    });
    Ok(())
}

/// The error's domain, code, words and the process that refused, copied out of the system's objects.
fn unmount_failure(error: &NSError) -> UnmountFailure {
    // SAFETY: a constant string of the framework, set when it is loaded and never changed.
    let key = unsafe { NSFileManagerUnmountDissentingProcessIdentifierErrorKey };
    let process = error.userInfo().objectForKey(key).and_then(|value| value.downcast::<NSNumber>().ok());
    UnmountFailure {
        domain: error.domain().to_string(),
        code: error.code(),
        process: process.map(|number| number.intValue()),
        detail: error.localizedDescription().to_string(),
    }
}

/// Asks for the mount of the volume `disk` (`disk4s1`) at the place macOS chooses, in a session of its own on this
/// thread's run loop, run in slices of `slice` (`wait::waited`): `goes_on(true)` is asked after each slice without an
/// answer, `goes_on(false)` on every other return of the loop; `None` once it says no. Never on the main thread, whose
/// run loop is the window's: `MacDisks::act` refuses there. The session is unscheduled before this returns, also after
/// a panic, so a late answer reaches nobody.
pub(crate) fn mount(
    disk: &str,
    slice: Duration,
    goes_on: &mut dyn FnMut(bool) -> bool,
) -> io::Result<Option<Result<(), MountFailure>>> {
    let name = CString::new(disk).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let run_loop = CFRunLoop::current().ok_or_else(|| io::Error::other("the thread has no run loop"))?;
    let mode = default_mode().ok_or_else(|| io::Error::other("the run loop has no mode"))?;
    // SAFETY: the default allocator is allowed; the session returned is ours and released when dropped.
    let session = unsafe { DASession::new(None) }.ok_or_else(|| io::Error::other("no session could be opened"))?;
    let short_name = NonNull::from(name.as_c_str()).cast();
    // SAFETY: the session is alive; the name is a NUL-terminated string that outlives the call, which copies it.
    let disk = unsafe { DADisk::from_bsd_name(None, &session, short_name) }
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    // Made before the guard, so it outlives it.
    let answer: MountAnswer = RefCell::new(None);
    let scheduled = Scheduled::on(&session, run_loop, mode);
    let context = ptr::from_ref(&answer).cast_mut().cast::<c_void>();
    // SAFETY: the callback has the type asked for; `context` is `answer`, which outlives `scheduled`, whose drop
    // unschedules the session: the callback runs only on this thread, inside the runs below.
    #[expect(clippy::disallowed_methods, reason = "the one mount: at the place macOS chooses, with its own options")]
    let () = unsafe { disk.mount(None, kDADiskMountOptionDefault, Some(mounted), context) };
    let began = Instant::now();
    let said = wait::waited(
        slice,
        &mut || began.elapsed(),
        &mut |most| match CFRunLoop::run_in_mode(Some(mode), most.as_secs_f64(), true) {
            CFRunLoopRunResult::Finished => Err(io::Error::other("the run loop has no session")),
            _ => Ok(()),
        },
        &mut || answer.borrow_mut().take(),
        goes_on,
    );
    drop(scheduled);
    said
}

/// Whether this is the main thread, whose run loop is the window's.
pub(crate) fn on_main_thread() -> bool {
    MainThreadMarker::new().is_some()
}

/// A session scheduled on this thread's run loop; unscheduled when dropped.
struct Scheduled<'a> {
    session: &'a DASession,
    run_loop: CFRetained<CFRunLoop>,
    mode: &'static CFString,
}

impl<'a> Scheduled<'a> {
    fn on(session: &'a DASession, run_loop: CFRetained<CFRunLoop>, mode: &'static CFString) -> Self {
        // SAFETY: the loop is the calling thread's own, so every callback runs on this thread.
        unsafe { session.schedule_with_run_loop(&run_loop, mode) };
        Self { session, run_loop, mode }
    }
}

impl Drop for Scheduled<'_> {
    fn drop(&mut self) {
        // SAFETY: the session was scheduled on this loop, the dropping thread's own, in this mode.
        unsafe { self.session.unschedule_from_run_loop(&self.run_loop, self.mode) };
    }
}

/// The mount's answer, written into the cell of `mount`. A panic ends here, above the system's frames.
unsafe extern "C-unwind" fn mounted(_disk: NonNull<DADisk>, dissenter: *const DADissenter, context: *mut c_void) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the context given with the mount: the cell of `mount`, alive while its session is scheduled.
        let Some(answer) = (unsafe { context.cast::<MountAnswer>().as_ref() }) else { return };
        // SAFETY: the system hands a dissenter alive for the call, or null for a success.
        let said = unsafe { dissenter.as_ref() }.map_or(Ok(()), |dissenter| Err(mount_failure(dissenter)));
        if let Ok(mut cell) = answer.try_borrow_mut() {
            *cell = Some(said);
        }
    }));
}

fn mount_failure(dissenter: &DADissenter) -> MountFailure {
    // SAFETY: the dissenter is alive for the call; the status is a number.
    let status = unsafe { dissenter.status() };
    // SAFETY: as above; the string returned is retained, and released when dropped after it was copied.
    let detail = unsafe { dissenter.status_string() }.map(|words| words.to_string());
    MountFailure { status, detail }
}

/// The name of the program of `process`; `None` when the system does not say.
pub(crate) fn program_name(process: i32) -> Option<String> {
    let mut buffer = [0_u8; NAME_ROOM];
    let room = u32::try_from(buffer.len()).ok()?;
    // SAFETY: the buffer is a local that outlives the call, and the size given is its own.
    let written = unsafe { libc::proc_name(process, buffer.as_mut_ptr().cast(), room) };
    let written = usize::try_from(written).ok().filter(|written| *written > 0)?;
    Some(String::from_utf8_lossy(buffer.get(..written)?).into_owned())
}

#[cfg(test)]
mod tests {
    use super::program_name;

    mod negative {
        use super::*;

        #[test]
        fn a_process_that_is_not_there_has_no_name() {
            assert_eq!(program_name(i32::MAX), None);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_program_of_this_test_has_a_name() {
            let this = i32::try_from(std::process::id()).unwrap();

            let name = program_name(this).unwrap();

            assert!(!name.is_empty() && name.len() <= 32, "{name:?}");
        }
    }
}
