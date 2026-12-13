//! Where the writing probe may work: everything is checked before the first byte is written.

use commander_core::UsbEvents;

use super::AskedToWrite;
use super::fence::{own_number, user_folder_is_fit};
use super::reading::{Desk, Reading, storages, wait_for_a_storage};
use super::report::Value;
use crate::codes::{FORMAT_FOLDER, Op};
use crate::datasets::{Access, Handle, ObjectInfo, StorageInfo, object_handles};
use crate::error::MtpError;
use crate::session::questions::{DATASET, LIST, ROOT};

const MB: u64 = 1_000_000;

/// The folder the user made, found and fit.
pub(super) struct Ground {
    pub(super) storage: u32,
    pub(super) folder: Handle,
    /// Its name; never printed.
    pub(super) name: String,
    /// The probe's own folders of earlier runs.
    pub(super) earlier: Vec<(Handle, String)>,
}

/// The ground for a part that writes `writes` bytes; `None` when something does not fit, which is said.
pub(super) fn ground(
    reading: &mut Reading<'_>,
    events: &mut dyn UsbEvents,
    asked: &AskedToWrite,
    writes: u64,
    desk: &mut Desk<'_>,
) -> Result<Option<Ground>, MtpError> {
    let mut shown = storages(reading, "storages", desk)?;
    if shown.is_empty() {
        wait_for_a_storage(events, desk)?;
        shown = storages(reading, "storages after the wait", desk)?;
    }
    let Some(&storage) = shown.first() else { return Ok(None) };
    if !has_room(reading, storage, writes, desk)? {
        return Ok(None);
    }
    let Some(folder) = users_folder(reading, storage, &asked.folder, desk)? else { return Ok(None) };
    let earlier = earlier(reading, storage, folder, desk)?;
    Ok(earlier.map(|earlier| Ground { storage, folder, name: asked.folder.clone(), earlier }))
}

/// Twice what the part writes must be free, and the storage must let itself be written to.
fn has_room(reading: &mut Reading<'_>, storage: u32, writes: u64, desk: &mut Desk<'_>) -> Result<bool, MtpError> {
    let info = StorageInfo::read(&reading.read_all(Op::GetStorageInfo, &[storage], DATASET)?)?;
    if info.access != Access::ReadWrite {
        desk.report.say("the first storage cannot be written to", &[]);
        return Ok(false);
    }
    if info.free > info.total {
        desk.report.say("the first storage says that more is free than it has", &[]);
        return Ok(false);
    }
    let needed = writes.saturating_mul(2);
    let in_mb = [info.free / MB, needed.div_ceil(MB)].map(Value::Count);
    desk.report.say("free space, and what the part needs (twice what it writes), in MB", &in_mb);
    let missing = needed.saturating_sub(info.free);
    if missing > 0 {
        desk.report.say("TOO LITTLE FREE SPACE for this part; missing, in MB", &[Value::Count(missing.div_ceil(MB))]);
    }
    Ok(missing == 0)
}

/// What the phone lists in `parent`, every number of it.
fn listed(reading: &mut Reading<'_>, storage: u32, parent: u32) -> Result<Vec<u32>, MtpError> {
    object_handles(&reading.read_all(Op::GetObjectHandles, &[storage, 0, parent], LIST)?)
}

fn info(reading: &mut Reading<'_>, handle: u32) -> Result<ObjectInfo, MtpError> {
    ObjectInfo::read(&reading.read_all(Op::GetObjectInfo, &[handle], DATASET)?)
}

/// The one folder called `name` at the storage's root.
fn users_folder(
    reading: &mut Reading<'_>,
    storage: u32,
    name: &str,
    desk: &mut Desk<'_>,
) -> Result<Option<Handle>, MtpError> {
    let mut found = Vec::new();
    for handle in listed(reading, storage, ROOT)? {
        match info(reading, handle) {
            Ok(info) if info.name == name && info.storage == storage && info.parent == 0 => {
                found.push(Handle::new(handle).filter(|_| info.format == FORMAT_FOLDER));
            }
            // An entry the phone says nothing about is not taken for the user's.
            Ok(_) | Err(MtpError::Refused { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    desk.report
        .say("entries with the name of the folder asked for, at the storage's root", &[Value::count(found.len())]);
    if let [Some(folder)] = found[..] {
        return Ok(Some(folder));
    }
    desk.report.say("the folder asked for must be there, once, and be a folder", &[]);
    Ok(None)
}

/// The probe's own earlier folders in the user's; `None` when it holds anything else, or anything unknown.
fn earlier(
    reading: &mut Reading<'_>,
    storage: u32,
    folder: Handle,
    desk: &mut Desk<'_>,
) -> Result<Option<Vec<(Handle, String)>>, MtpError> {
    let mut earlier = Vec::new();
    for handle in listed(reading, storage, folder.get())? {
        let info = match info(reading, handle) {
            Ok(info) => Some(info),
            Err(MtpError::Refused { .. }) => None,
            Err(error) => return Err(error),
        };
        let own = info.filter(|info| info.format == FORMAT_FOLDER && own_number(&info.name).is_some());
        earlier.push(Handle::new(handle).zip(own.map(|info| info.name)));
    }
    let earlier: Option<Vec<(Handle, String)>> = earlier.into_iter().collect();
    let fit = earlier.filter(|all| user_folder_is_fit(&all.iter().map(|(_, name)| name.clone()).collect::<Vec<_>>()));
    match &fit {
        Some(own) => desk.report.say("the probe's folders of earlier runs in it", &[Value::count(own.len())]),
        None => desk.report.say("the folder asked for holds something that is not the probe's: it must be empty", &[]),
    }
    Ok(fit)
}
