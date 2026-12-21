//! The mount table and the notices of `DiskArbitration`.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, OsStr, c_char, c_int, c_void};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::ptr::{self, NonNull};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use block2::RcBlock;
use commander_core::DiskDescription;
use objc2::rc::autoreleasepool;
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFRetained, CFRunLoop, CFRunLoopRunResult, CFString, CFType, CFURL, CFUUID,
    kCFRunLoopDefaultMode,
};
use objc2_disk_arbitration::{
    DADisk, DADiskDescriptionChangedCallback, DARegisterDiskAppearedCallback, DARegisterDiskDescriptionChangedCallback,
    DARegisterDiskDisappearedCallback, DASession, DAUnregisterCallback,
};

/// A key of a disk's description.
macro_rules! said {
    ($key:ident) => {{
        // SAFETY: a constant string of the framework, set when it is loaded and never changed.
        unsafe { objc2_disk_arbitration::$key }
    }};
}

/// The lines asked for beyond those the table had a moment ago.
const MORE_MOUNTS: usize = 8;

/// A run of the loop with no limit: what the system's own endless run waits, in seconds.
const NO_LIMIT: f64 = 1.0e10;

/// What `hear_disks` tells: a notice, or `None` once the wait asked for passed with nothing heard. It answers how long
/// the loop may wait before it tells again; `None` for no limit.
pub(crate) type Hear<'a> = dyn FnMut(Option<Notice>) -> Option<Duration> + 'a;

/// One line of the mount table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mount {
    /// Where it is mounted.
    pub(crate) root: PathBuf,
    /// The short name, of a source `/dev/<name>` alone; `None` for any other source, which may name a user.
    pub(crate) disk: Option<String>,
    /// The file system's name.
    pub(crate) file_system: String,
    /// The first number of the file system's id: its device.
    pub(crate) device: i32,
    /// The `MNT_*` flags.
    pub(crate) flags: u32,
}

/// A disk as `DiskArbitration` describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Described {
    /// The short name, or the mount point of a volume without one.
    pub(crate) id: String,
    /// The short name of its whole disk.
    pub(crate) whole: Option<String>,
    /// What its kind is told by, and its name.
    pub(crate) description: DiskDescription,
    /// Where it is mounted.
    pub(crate) path: Option<PathBuf>,
    /// Whether the system can mount it.
    pub(crate) mountable: bool,
    /// The partition's type, as the system writes it.
    pub(crate) content: Option<String>,
    /// The file system's name.
    pub(crate) file_system: Option<String>,
    /// The device it is on, a number of the system's path of it: the same for the whole disk, its partitions and the
    /// APFS containers the system makes of them. The path itself, which may name the device's maker, is not kept.
    pub(crate) on_device: Option<u64>,
    /// The volume's UUID, upper-case with dashes; `None` when the description has none.
    pub(crate) uuid: Option<String>,
}

/// What `DiskArbitration` tells.
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(clippy::large_enum_variant, reason = "a notice is rare and moved once into the table, which keeps it whole")]
pub(crate) enum Notice {
    /// It came, or its name or its path changed.
    There(Described),
    /// It left; the id is empty for one that has neither a short name nor a path any more.
    Left {
        /// The id it had.
        id: String,
    },
}

/// `getfsstat` with `MNT_NOWAIT`: what the kernel keeps, so no volume is waited for. Asked again with more room when
/// the table filled the buffer.
pub(crate) fn mounts() -> io::Result<Vec<Mount>> {
    // SAFETY: a null buffer is allowed: the call then only counts the mounts.
    let counted = unsafe { libc::getfsstat(ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    let mut room = usize::try_from(counted).map_err(|_| io::Error::last_os_error())? + MORE_MOUNTS;
    loop {
        let mut table: Vec<libc::statfs> = Vec::with_capacity(room);
        let bytes = c_int::try_from(room * size_of::<libc::statfs>()).map_err(io::Error::other)?;
        // SAFETY: the buffer has room for `bytes` bytes of `statfs`, and the call writes no more than that.
        let read = unsafe { libc::getfsstat(table.as_mut_ptr(), bytes, libc::MNT_NOWAIT) };
        let read = usize::try_from(read).map_err(|_| io::Error::last_os_error())?;
        if read >= room {
            room *= 2;
            continue;
        }
        // SAFETY: the call wrote `read` whole lines from the start of the buffer, fewer than its room.
        unsafe { table.set_len(read) };
        return Ok(table.iter().map(mount_of).collect());
    }
}

fn mount_of(line: &libc::statfs) -> Mount {
    let id: *const libc::fsid_t = &raw const line.f_fsid;
    // SAFETY: an `fsid_t` is two `i32`s in C and in `libc`, which keeps them private; `line` is borrowed, so the first
    // is there to read.
    let device = unsafe { id.cast::<i32>().read() };
    Mount {
        root: PathBuf::from(OsStr::from_bytes(&text(&line.f_mntonname))),
        disk: short_name(&text(&line.f_mntfromname)),
        file_system: String::from_utf8_lossy(&text(&line.f_fstypename)).into_owned(),
        device,
        flags: line.f_flags,
    }
}

/// The bytes of a C array up to its NUL.
fn text(characters: &[c_char]) -> Vec<u8> {
    characters.iter().take_while(|character| **character != 0).map(|character| character.cast_unsigned()).collect()
}

/// `disk4s1` of the source `/dev/disk4s1`; `None` for any other source: a share's names the user and the server, and
/// nothing of it is kept.
fn short_name(source: &[u8]) -> Option<String> {
    let name = source.strip_prefix(b"/dev/")?;
    let plain = !name.is_empty() && name.iter().all(u8::is_ascii_alphanumeric);
    plain.then(|| String::from_utf8_lossy(name).into_owned())
}

/// Ends the loop of `hear_disks` from another thread, also when it has not begun: the stop is queued on the loop, never
/// lost as a bare `CFRunLoopStop` before the start would be.
pub(crate) struct LoopStop {
    run_loop: CFRetained<CFRunLoop>,
    asked: Arc<AtomicBool>,
}

// SAFETY: `CFRunLoopPerformBlock`, `CFRunLoopWakeUp` and the release of a run loop may be called from any thread, and
// nothing else is done with it here; the block it queues holds nothing and runs on the loop's own thread.
unsafe impl Send for LoopStop {}

impl LoopStop {
    /// The stop of the calling thread's loop.
    fn of_this_thread() -> io::Result<Self> {
        let run_loop = CFRunLoop::current().ok_or_else(|| io::Error::other("the thread has no run loop"))?;
        Ok(Self { run_loop, asked: Arc::default() })
    }

    pub(crate) fn stop(&self) {
        self.asked.store(true, Ordering::Release);
        let block = RcBlock::new(|| {
            if let Some(own) = CFRunLoop::current() {
                own.stop();
            }
        });
        let mode = default_mode().map(AsRef::<CFType>::as_ref);
        // SAFETY: the mode is a string, as the call wants; it copies the block, which holds nothing, so the block may
        // run and be freed on the loop's thread.
        unsafe { self.run_loop.perform_block(mode, Some(&block)) };
        self.run_loop.wake_up();
    }
}

pub(super) fn default_mode() -> Option<&'static CFString> {
    // SAFETY: a constant of the framework, set when it is loaded and never changed.
    unsafe { kCFRunLoopDefaultMode }
}

/// Opens a session on the calling thread's run loop, hands its `LoopStop` to `started`, and calls `hear` on this thread
/// for every disk there is and every later notice, and when the wait it asked for passed, until it is stopped; an error
/// too when the loop ends unasked.
///
/// The callbacks are unregistered and the session unscheduled before it returns, so `hear` is never called after that.
/// A notice that panics ends alone: nothing unwinds into the system's own frames.
pub(crate) fn hear_disks(started: impl FnOnce(LoopStop), hear: &mut Hear<'_>) -> io::Result<()> {
    let stop = LoopStop::of_this_thread()?;
    let asked = Arc::clone(&stop.asked);
    // SAFETY: the default allocator is allowed; the session returned is ours and released when dropped.
    let session = unsafe { DASession::new(None) }.ok_or_else(|| io::Error::other("no session could be opened"))?;
    let ear = Ear::new(hear);
    let hearing = Hearing::begin(&session, stop.run_loop.clone(), &ear)?;
    started(stop);
    run(&ear, hearing.mode);
    drop(hearing);
    if asked.load(Ordering::Acquire) { Ok(()) } else { Err(io::Error::other("the session ended by itself")) }
}

/// Runs the calling thread's loop until it is stopped or has nothing to run. Each run ends after what it handled, and
/// waits no longer than the ear asked: once that passed with nothing heard, the ear is told so.
fn run(ear: &Ear<'_>, mode: &CFString) {
    loop {
        let limit = ear.wait.get().map_or(NO_LIMIT, |wait| wait.as_secs_f64());
        match CFRunLoop::run_in_mode(Some(mode), limit, true) {
            CFRunLoopRunResult::TimedOut => ear.tell(None),
            CFRunLoopRunResult::HandledSource => {}
            _ => return,
        }
    }
}

/// What the callbacks get as their context, and how long the loop may wait. A cell, so that a callback inside a
/// callback could not make a second exclusive borrow.
struct Ear<'a> {
    hear: RefCell<&'a mut Hear<'a>>,
    wait: Cell<Option<Duration>>,
}

impl<'a> Ear<'a> {
    fn new(hear: &'a mut Hear<'a>) -> Self {
        Self { hear: RefCell::new(hear), wait: Cell::new(None) }
    }

    /// Hands `notice` to the hearer and keeps the wait it answers. Never borrowed already: `hear` does not run the loop.
    fn tell(&self, notice: Option<Notice>) {
        if let Ok(mut hear) = self.hear.try_borrow_mut() {
            self.wait.set(hear(notice));
        }
    }
}

/// The callbacks registered and the session scheduled, both undone when dropped. It borrows the ear and the session, so
/// neither can go before.
struct Hearing<'a, 'b> {
    session: &'a DASession,
    run_loop: CFRetained<CFRunLoop>,
    mode: &'static CFString,
    ear: &'a Ear<'b>,
}

impl<'a, 'b> Hearing<'a, 'b> {
    fn begin(session: &'a DASession, run_loop: CFRetained<CFRunLoop>, ear: &'a Ear<'b>) -> io::Result<Self> {
        let mode = default_mode().ok_or_else(|| io::Error::other("the run loop has no mode"))?;
        let hearing = Self { session, run_loop, mode, ear };
        let context = hearing.context();
        let watched =
            CFArray::from_objects(&[said!(kDADiskDescriptionVolumeNameKey), said!(kDADiskDescriptionVolumePathKey)]);
        // SAFETY: no match means every disk; the callback has the type asked for, and `context` is the ear, which
        // `hearing` borrows until its drop unregisters the callback.
        unsafe { DARegisterDiskAppearedCallback(session, None, Some(appeared), context) };
        // SAFETY: as above.
        unsafe { DARegisterDiskDisappearedCallback(session, None, Some(disappeared), context) };
        let watched = watched.as_opaque();
        let changed: DADiskDescriptionChangedCallback = Some(changed);
        // SAFETY: as above; the array holds keys of a description, as the call wants, and the session retains it.
        unsafe { DARegisterDiskDescriptionChangedCallback(session, None, Some(watched), changed, context) };
        // SAFETY: the loop is the calling thread's own, so every callback runs on this thread.
        unsafe { session.schedule_with_run_loop(&hearing.run_loop, mode) };
        Ok(hearing)
    }

    fn context(&self) -> *mut c_void {
        ptr::from_ref(self.ear).cast_mut().cast()
    }
}

impl Drop for Hearing<'_, '_> {
    fn drop(&mut self) {
        let callbacks = [appeared as *mut c_void, disappeared as *mut c_void, changed as *mut c_void];
        for callback in callbacks.into_iter().filter_map(NonNull::new) {
            // SAFETY: the callback was registered on this session with this context; it is only compared.
            unsafe { DAUnregisterCallback(self.session, callback, self.context()) };
        }
        // SAFETY: the session was scheduled on this loop, the dropping thread's own, in this mode.
        unsafe { self.session.unschedule_from_run_loop(&self.run_loop, self.mode) };
    }
}

unsafe extern "C-unwind" fn appeared(disk: NonNull<DADisk>, context: *mut c_void) {
    // SAFETY: the system calls this with a disk alive for the call and the context registered with it, the ear.
    unsafe { tell(disk, context, there) };
}

unsafe extern "C-unwind" fn changed(disk: NonNull<DADisk>, _keys: NonNull<CFArray>, context: *mut c_void) {
    // SAFETY: as in `appeared`.
    unsafe { tell(disk, context, there) };
}

unsafe extern "C-unwind" fn disappeared(disk: NonNull<DADisk>, context: *mut c_void) {
    // SAFETY: as in `appeared`.
    unsafe { tell(disk, context, left) };
}

/// Hands what `read` says of the disk to the ear. A panic of either ends here, above the system's frames.
///
/// # Safety
///
/// `disk` is alive for the call, and `context` points to the `Ear` of a `Hearing` not dropped yet.
unsafe fn tell(disk: NonNull<DADisk>, context: *mut c_void, read: fn(&DADisk) -> Notice) {
    // SAFETY: the caller's word: the disk is alive for the call.
    let disk = unsafe { disk.as_ref() };
    // SAFETY: the caller's word: the context is the ear, shared and alive until the callbacks are unregistered.
    let Some(ear) = (unsafe { context.cast::<Ear<'_>>().as_ref() }) else { return };
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let notice = autoreleasepool(|_| read(disk));
        ear.tell(Some(notice));
    }));
}

fn there(disk: &DADisk) -> Notice {
    described(disk).map_or_else(|| Notice::Left { id: String::new() }, Notice::There)
}

fn left(disk: &DADisk) -> Notice {
    let id = bsd_name(disk).or_else(|| described(disk).map(|described| described.id));
    Notice::Left { id: id.unwrap_or_default() }
}

/// What the system says of `disk`, from its own memory: no volume is asked. `None` for one with neither a short name
/// nor a path.
fn described(disk: &DADisk) -> Option<Described> {
    // SAFETY: the disk is alive; the dictionary returned is ours and released when dropped.
    let said = unsafe { disk.description() }?;
    // SAFETY: a description's keys are strings and its values objects of the framework; none is taken for another type
    // unasked below.
    let said: CFRetained<CFDictionary<CFString, CFType>> = unsafe { CFRetained::cast_unchecked(said) };
    let words = |key: &CFString| said.get(key)?.downcast_ref::<CFString>().map(ToString::to_string);
    let yes = |key: &CFString| said.get(key)?.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool);
    let path =
        said.get(said!(kDADiskDescriptionVolumePathKey)).and_then(|url| url.downcast_ref::<CFURL>()?.to_file_path());
    // SAFETY: the disk is alive; the whole disk returned is ours and released when dropped.
    let whole = unsafe { disk.whole_disk() };
    Some(Described {
        id: bsd_name(disk).or_else(|| path.as_ref().map(|path| path.to_string_lossy().into_owned()))?,
        whole: whole.and_then(|whole| bsd_name(&whole)),
        description: DiskDescription {
            label: words(said!(kDADiskDescriptionVolumeNameKey)),
            network: yes(said!(kDADiskDescriptionVolumeNetworkKey)).unwrap_or(false),
            removable: yes(said!(kDADiskDescriptionMediaRemovableKey)),
            ejectable: yes(said!(kDADiskDescriptionMediaEjectableKey)),
            internal: yes(said!(kDADiskDescriptionDeviceInternalKey)),
            protocol: words(said!(kDADiskDescriptionDeviceProtocolKey)),
            model: words(said!(kDADiskDescriptionDeviceModelKey)),
        },
        path,
        mountable: yes(said!(kDADiskDescriptionVolumeMountableKey)).unwrap_or(false),
        content: words(said!(kDADiskDescriptionMediaContentKey)),
        file_system: words(said!(kDADiskDescriptionVolumeKindKey)),
        on_device: words(said!(kDADiskDescriptionDevicePathKey)).map(|path| number_of(&path)),
        uuid: uuid_of(said.get(said!(kDADiskDescriptionVolumeUUIDKey)).as_deref()),
    })
}

/// The UUID of a description's value: `None` for no value and for one that is not a `CFUUID`.
fn uuid_of(value: Option<&CFType>) -> Option<String> {
    let uuid = value?.downcast_ref::<CFUUID>()?;
    CFUUID::new_string(None, Some(uuid)).map(|text| text.to_string())
}

/// A number of `text`, the same for the same text in this process.
fn number_of(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

fn bsd_name(disk: &DADisk) -> Option<String> {
    // SAFETY: the disk is alive; the name belongs to it.
    let name = unsafe { disk.bsd_name() };
    if name.is_null() {
        return None;
    }
    // SAFETY: a name that is not null is NUL-terminated and lives as long as the disk; it is copied here.
    Some(unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::ptr::{self, NonNull};
        use std::sync::mpsc;
        use std::thread;
        use std::time::Duration;

        use objc2_core_foundation::{CFIndex, CFRunLoop, CFRunLoopSource, CFRunLoopSourceContext, CFString, CFType};

        use super::super::{Ear, LoopStop, Notice, default_mode, run, short_name, tell, uuid_of};

        #[test]
        fn the_source_of_a_network_mount_is_not_kept() {
            let sources: [&[u8]; 6] = [
                b"//user@server/share",
                b"https://user@server/dav",
                b"server:/export",
                b"map auto_home",
                b"/dev/",
                b"",
            ];
            for source in sources {
                assert_eq!(short_name(source), None);
            }
            assert_eq!(short_name(b"/dev/disk4s1"), Some("disk4s1".to_owned()));
        }

        #[test]
        fn a_notice_that_panics_does_not_reach_the_systems_frames() {
            let mut heard = 0;
            let mut hear = |_| {
                heard += 1;
                assert!(heard != 1, "the first one heard panics");
                None
            };
            let ear = Ear::new(&mut hear);
            let context = ptr::from_ref(&ear).cast_mut().cast();
            // No disk is read: the readers below never look at it.
            let disk = NonNull::from(&0_u8).cast();
            // SAFETY: the disk is a type without a size, so any address is one; the ear outlives the call.
            unsafe { tell(disk, context, |_| unreachable!("a description that panics")) };
            for _ in 0..2 {
                // SAFETY: as above.
                unsafe { tell(disk, context, |_| Notice::Left { id: String::new() }) };
            }

            assert_eq!(heard, 2);
        }

        /// A source that never fires: the loop does not end for want of one.
        fn keep_the_loop() {
            let mut context = CFRunLoopSourceContext {
                version: 0,
                info: ptr::null_mut(),
                retain: None,
                release: None,
                copyDescription: None,
                equal: None,
                hash: None,
                schedule: None,
                cancel: None,
                perform: None,
            };
            let order: CFIndex = 0;
            // SAFETY: the context is a local that outlives the call, which copies it; it names no function.
            let source = unsafe { CFRunLoopSource::new(None, order, &raw mut context) };
            CFRunLoop::current().unwrap().add_source(source.as_deref(), default_mode());
        }

        #[test]
        fn a_wait_that_passed_is_told_until_none_is_asked() {
            let (ends, ended) = mpsc::channel();
            thread::spawn(move || {
                keep_the_loop();
                let stop = LoopStop::of_this_thread().unwrap();
                let mut told = Vec::new();
                let mut hear = |notice: Option<Notice>| {
                    told.push(notice.is_none());
                    if told.len() < 2 {
                        return Some(Duration::ZERO);
                    }
                    stop.stop();
                    None
                };
                let ear = Ear::new(&mut hear);
                ear.wait.set(Some(Duration::ZERO));
                run(&ear, default_mode().unwrap());
                ends.send(told).unwrap();
            });

            assert_eq!(ended.recv_timeout(Duration::from_secs(10)).unwrap(), [true, true]);
        }

        #[test]
        fn a_stop_before_the_loop_runs_is_not_lost() {
            let (ends, ended) = mpsc::channel();
            thread::spawn(move || {
                keep_the_loop();
                let stop = LoopStop::of_this_thread().unwrap();
                thread::spawn(move || stop.stop()).join().unwrap();
                CFRunLoop::run();
                ends.send(()).unwrap();
            });
            ended.recv().unwrap();
        }

        #[test]
        fn a_volume_without_a_uuid_is_none() {
            let text = CFString::from_str("6F9619FF-8B86-D011-B42D-00C04FC964FF");
            let value: &CFType = &text;

            assert_eq!(uuid_of(None), None);
            assert_eq!(uuid_of(Some(value)), None);
        }
    }

    mod positive {
        use objc2_core_foundation::{CFString, CFType, CFUUID};

        use super::super::{mount_of, text, uuid_of};

        #[test]
        fn a_volumes_uuid_is_read_upper_case_with_dashes() {
            let text = CFString::from_str("6f9619ff-8b86-d011-b42d-00c04fc964ff");
            let uuid = CFUUID::from_string(None, Some(&text)).unwrap();
            let value: &CFType = &uuid;

            assert_eq!(uuid_of(Some(value)).as_deref(), Some("6F9619FF-8B86-D011-B42D-00C04FC964FF"));
        }

        #[test]
        fn a_line_of_the_table_is_read() {
            // SAFETY: a `statfs` is numbers and arrays of numbers, for which zeros are a value.
            let mut line: libc::statfs = unsafe { std::mem::zeroed() };
            for (to, from) in line.f_mntonname.iter_mut().zip(b"/Volumes/CARD") {
                *to = from.cast_signed();
            }
            for (to, from) in line.f_mntfromname.iter_mut().zip(b"//user@server/share") {
                *to = from.cast_signed();
            }
            line.f_flags = 5;

            let mount = mount_of(&line);

            assert_eq!(mount.root, std::path::Path::new("/Volumes/CARD"));
            assert_eq!((mount.disk.as_deref(), mount.device, mount.flags), (None, 0, 5));
            assert_eq!(text(&line.f_fstypename), b"");
        }
    }
}
