//! How long a folder takes by each way of listing it.

use std::time::Duration;

use super::reading::{Desk, Reading, unless_refused};
use super::report::Value;
use crate::codec::Decoder;
use crate::codes::{FORMAT_FOLDER, FORMAT_UNDEFINED, MORE, Op};
use crate::datasets::{DeviceInfo, Handle, ObjectInfo, object_handles};
use crate::error::MtpError;
use crate::properties::Property;
use crate::session::questions::{DATASET, LIST, ROOT};

/// The most entries asked one by one.
const ASKED: usize = 1000;
/// How long the search for the fullest folder may take.
const SEARCH: Duration = Duration::from_secs(60);
const LISTED: [Property; 4] = [Property::Name, Property::Size, Property::Format, Property::Modified];

/// A file of the folder that was listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct File {
    pub(crate) handle: Handle,
    pub(crate) size: u64,
}

pub(super) struct Entry {
    handle: Handle,
    info: ObjectInfo,
}

impl Entry {
    fn is_folder(&self) -> bool {
        self.info.format == FORMAT_FOLDER
    }
}

/// The files of the folder that was listed, the smallest first; `None` when there is no folder to list.
pub(crate) fn listing(
    reading: &mut Reading<'_>,
    storage: u32,
    folder: Option<&str>,
    device: &DeviceInfo,
    desk: &mut Desk<'_>,
) -> Result<Option<Vec<File>>, MtpError> {
    let named = match folder {
        None => None,
        Some(path) => {
            let found = named_folder(reading, storage, path)?;
            desk.report.say("the folder asked for was found", &[Value::Yes(found.is_some())]);
            found
        }
    };
    let chosen = match named {
        Some(folder) => Some(folder),
        None => fullest_folder(reading, storage, desk)?,
    };
    let Some(folder) = chosen else {
        desk.report.say("no folder to list", &[]);
        return Ok(None);
    };
    let label = "the folder's entries, by its handles";
    let (listed, took) = desk.timed(|| asked_handles(reading, storage, folder.get()));
    let Some(listed) = unless_refused(listed, label, desk.report)? else { return Ok(None) };
    desk.report.say(label, &[Value::count(listed.len()), Value::time(took)]);

    // In the order A B B A, as the phone warms up.
    let entries = by_infos(reading, &listed, desk)?;
    if device.operations.contains(&Op::GetObjectPropList.code()) {
        by_property_lists(reading, folder, listed.len(), desk)?;
        by_property_lists(reading, folder, listed.len(), desk)?;
    } else {
        desk.report.say("property lists not offered", &[]);
    }
    by_infos(reading, &listed, desk)?;
    properties_offered(reading, desk)?;
    files(reading, &entries).map(Some)
}

fn asked_handles(reading: &mut Reading<'_>, storage: u32, parent: u32) -> Result<Vec<Handle>, MtpError> {
    let bytes = reading.read_all(Op::GetObjectHandles, &[storage, 0, parent], LIST)?;
    Ok(object_handles(&bytes)?.into_iter().filter_map(Handle::new).collect())
}

/// What `parent` holds; for a search, a folder the phone refuses to list is an empty one.
fn handles(reading: &mut Reading<'_>, storage: u32, parent: u32) -> Result<Vec<Handle>, MtpError> {
    match asked_handles(reading, storage, parent) {
        Err(MtpError::Refused { .. }) => Ok(Vec::new()),
        listed => listed,
    }
}

/// The first entries of `handles`; one the phone refuses is left out.
fn infos(reading: &mut Reading<'_>, handles: &[Handle]) -> Result<Vec<Entry>, MtpError> {
    let mut entries = Vec::new();
    for handle in handles.iter().take(ASKED) {
        match reading.read_all(Op::GetObjectInfo, &[handle.get()], DATASET) {
            Ok(bytes) => entries.push(Entry { handle: *handle, info: ObjectInfo::read(&bytes)? }),
            Err(MtpError::Refused { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(entries)
}

fn folders(reading: &mut Reading<'_>, storage: u32, parent: u32) -> Result<Vec<Entry>, MtpError> {
    let listed = handles(reading, storage, parent)?;
    let mut entries = infos(reading, &listed)?;
    entries.retain(Entry::is_folder);
    Ok(entries)
}

/// The folder at `path` from the storage's root.
fn named_folder(reading: &mut Reading<'_>, storage: u32, path: &str) -> Result<Option<Handle>, MtpError> {
    let mut found = None;
    for name in path.split('/').filter(|name| !name.is_empty()) {
        let inside = folders(reading, storage, found.map_or(ROOT, Handle::get))?;
        found = inside.iter().find(|entry| entry.info.name == name).map(|entry| entry.handle);
        if found.is_none() {
            break;
        }
    }
    Ok(found)
}

/// Of the root's folders and theirs, the one with the most entries, as far as the search came in its time.
fn fullest_folder(reading: &mut Reading<'_>, storage: u32, desk: &mut Desk<'_>) -> Result<Option<Handle>, MtpError> {
    let mut most = None;
    if reading.within(SEARCH, |reading| search(reading, storage, &mut most))?.is_none() {
        desk.report.say("the search's minute is over: the fullest folder so far is taken", &[]);
    }
    Ok(most.map(|(_, folder)| folder))
}

fn search(reading: &mut Reading<'_>, storage: u32, most: &mut Option<(usize, Handle)>) -> Result<(), MtpError> {
    let mut look = |reading: &mut Reading<'_>, folder: Handle| {
        let count = handles(reading, storage, folder.get())?.len();
        if most.is_none_or(|(entries, _)| count > entries) {
            *most = Some((count, folder));
        }
        Ok::<(), MtpError>(())
    };
    for outer in folders(reading, storage, ROOT)? {
        look(reading, outer.handle)?;
        for inner in folders(reading, storage, outer.handle.get())? {
            look(reading, inner.handle)?;
        }
    }
    Ok(())
}

pub(super) fn by_infos(
    reading: &mut Reading<'_>,
    listed: &[Handle],
    desk: &mut Desk<'_>,
) -> Result<Vec<Entry>, MtpError> {
    let (entries, took) = desk.timed(|| infos(reading, listed));
    let entries = entries?;
    desk.report.say(
        "one info per entry: asked, answered, time",
        &[Value::count(listed.len().min(ASKED)), Value::count(entries.len()), Value::time(took)],
    );
    Ok(entries)
}

/// The property lists of name, size, format and date, one request each.
pub(super) fn by_property_lists(
    reading: &mut Reading<'_>,
    folder: Handle,
    entries: usize,
    desk: &mut Desk<'_>,
) -> Result<(), MtpError> {
    let label = "four property lists: their elements, as many as the handles, time";
    let (lists, took) = desk.timed(|| {
        let mut counts = Vec::new();
        for property in LISTED {
            // The folder, any format, the property, no group, one level down.
            let params = [folder.get(), 0, u32::from(property.code()), 0, 1];
            let bytes = reading.read_all(Op::GetObjectPropList, &params, LIST)?;
            counts.push(u64::from(Decoder::new(&bytes).u32()?));
        }
        Ok(counts)
    });
    let Some(counts) = unless_refused(lists, label, desk.report)? else { return Ok(()) };
    let same = counts.iter().all(|count| usize::try_from(*count) == Ok(entries));
    let mut values: Vec<Value> = counts.into_iter().map(Value::Count).collect();
    values.extend([Value::Yes(same), Value::time(took)]);
    desk.report.say(label, &values);
    Ok(())
}

fn properties_offered(reading: &mut Reading<'_>, desk: &mut Desk<'_>) -> Result<(), MtpError> {
    let label = "an ordinary file has the property";
    let answer = reading.read_all(Op::GetObjectPropsSupported, &[u32::from(FORMAT_UNDEFINED)], DATASET);
    let Some(bytes) = unless_refused(answer, label, desk.report)? else { return Ok(()) };
    let offered = Decoder::new(&bytes).u16s()?;
    for (name, property) in [("name", Property::Name), ("size", Property::Size), ("date", Property::Modified)] {
        desk.report.say(label, &[Value::Word(name), Value::Yes(offered.contains(&property.code()))]);
    }
    Ok(())
}

/// The files with their sizes, the smallest first; one whose size the phone does not say is left out.
fn files(reading: &mut Reading<'_>, entries: &[Entry]) -> Result<Vec<File>, MtpError> {
    let mut files = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_folder()) {
        let handle = entry.handle;
        let size = if entry.info.size == MORE {
            let params = [handle.get(), u32::from(Property::Size.code())];
            match reading.read_all(Op::GetObjectPropValue, &params, DATASET) {
                Ok(bytes) => Decoder::new(&bytes).u64()?,
                Err(MtpError::Refused { .. }) => continue,
                Err(error) => return Err(error),
            }
        } else {
            u64::from(entry.info.size)
        };
        files.push(File { handle, size });
    }
    files.sort_by_key(|file| file.size);
    Ok(files)
}
