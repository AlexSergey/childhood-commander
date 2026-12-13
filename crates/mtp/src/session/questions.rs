//! The questions the app asks, each answer read by its type. An answer that cannot be understood ends the session.

use super::Flow;
use super::limits::Limits;
use super::turn::Turn;
use crate::codec::Decoder;
use crate::codes::{MORE, Op, SESSION_NOT_OPEN};
use crate::datasets::{Handle, ObjectInfo, StorageInfo, object_handles};
use crate::error::MtpError;
use crate::properties::{Property, Value, decode_property};

/// A read's block, 4 MiB: on the first phone 33 MB/s against 26 by 1 MiB and 40 for a whole file, over USB 2.0; a
/// cancel and the other panel wait for one block, about an eighth of a second.
pub(crate) const READ_BLOCK: u32 = 4 * 1024 * 1024;
/// The most bytes of one dataset that is no list of a folder.
pub(crate) const DATASET: usize = 1024 * 1024;
/// The most bytes of a folder's handles or property list.
pub(crate) const LIST: usize = 64 * 1024 * 1024;
/// The root, as `GetObjectHandles` names it.
pub(crate) const ROOT: u32 = u32::MAX;

/// The most storages that are asked about; a phone has one, and one for each card. Whoever lists more is not believed.
const STORAGES: usize = 8;
/// The most bytes of the storages' list and of one storage's info, which has two texts of 254 characters at most.
const STORAGE: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ObjectSize {
    Known(u64),
    /// 4 GiB − 1 or more, and the phone's property does not say how many.
    TooLargeToSay,
}

impl Turn<'_> {
    /// `read_all`, its bytes read by `read`; `Malformed` from that ends the session too.
    pub(crate) fn read_as<T>(
        &mut self,
        op: Op,
        params: &[u32],
        most: usize,
        read: impl FnOnce(&[u8]) -> Result<T, MtpError>,
    ) -> Result<T, MtpError> {
        let bytes = self.read_all(op, params, most)?;
        self.understood(read(&bytes))
    }

    /// The storages that are there: an id whose low 16 bits are 0 is a slot without a card and left out. `None` for
    /// one whose info the phone refuses: it is there all the same. The first 8 alone.
    ///
    /// One question to wait for, however many there are: 10 s of waits in all, each send counted as the second it may take.
    /// Transfers that come within a slice are not counted: a phone that uses that up too ends within 30 s,
    /// and the time the Mac takes to clear the halts of one that halts.
    pub(crate) fn storages(&mut self) -> Result<Vec<(u32, Option<StorageInfo>)>, MtpError> {
        self.wire.count_together(Limits::of(Op::GetStorageInfo).start());
        let storages = self.all_storages();
        self.wire.count_apart();
        storages
    }

    fn all_storages(&mut self) -> Result<Vec<(u32, Option<StorageInfo>)>, MtpError> {
        let ids = self.read_as(Op::GetStorageIds, &[], STORAGE, |bytes| Decoder::new(bytes).u32s())?;
        let mut storages = Vec::new();
        for id in ids.into_iter().filter(|id| id & 0xFFFF != 0).take(STORAGES) {
            match self.storage(id) {
                Ok(info) => storages.push((id, Some(info))),
                Err(error) if is_an_answer(error) => storages.push((id, None)),
                Err(error) => return Err(error),
            }
        }
        Ok(storages)
    }

    pub(crate) fn storage(&mut self, id: u32) -> Result<StorageInfo, MtpError> {
        self.read_as(Op::GetStorageInfo, &[id], STORAGE, StorageInfo::read)
    }

    /// The children of `parent`, of the root for `None`: every number the phone lists, also one that can be no handle,
    /// as a folder is empty only when there is none. A count the bytes do not match is `Malformed`, never an empty
    /// folder.
    pub(crate) fn handles(&mut self, storage: u32, parent: Option<Handle>) -> Result<Vec<u32>, MtpError> {
        // A parent of 0 would ask for every object of the storage.
        let parent = parent.map_or(ROOT, Handle::get);
        self.read_as(Op::GetObjectHandles, &[storage, 0, parent], LIST, object_handles)
    }

    pub(crate) fn object(&mut self, handle: Handle) -> Result<(ObjectInfo, ObjectSize), MtpError> {
        let info = self.read_as(Op::GetObjectInfo, &[handle.get()], DATASET, ObjectInfo::read)?;
        if info.size != MORE {
            let size = ObjectSize::Known(info.size.into());
            return Ok((info, size));
        }
        let params = [handle.get(), Property::Size.code().into()];
        let size = match self
            .read_as(Op::GetObjectPropValue, &params, DATASET, |bytes| decode_property(Property::Size, bytes))
        {
            // A smaller one contradicts the info: a copy of so many bytes might be a part.
            Ok(Value::Number(size)) if size >= MORE.into() => ObjectSize::Known(size),
            Ok(_) => ObjectSize::TooLargeToSay,
            Err(error) if is_an_answer(error) => ObjectSize::TooLargeToSay,
            Err(error) => return Err(error),
        };
        Ok((info, size))
    }

    /// At most `most` bytes (up to `READ_BLOCK`) of `handle` from `offset`; how many came, 0 at the end. Never asked
    /// from past the end: there a phone may give zeros and call it done.
    pub(crate) fn block(
        &mut self,
        handle: Handle,
        offset: u64,
        most: u32,
        data: &mut dyn FnMut(&[u8]) -> Flow,
    ) -> Result<u64, MtpError> {
        let most = most.min(READ_BLOCK);
        let [low, high] = halves(offset);
        let (op, params) = (Op::GetPartialObject64, [handle.get(), low, high, most]);
        let mut came = 0;
        let count = &mut |block: &[u8]| {
            came += block.len() as u64;
            data(block)
        };
        let [said, ..] = self.read_at_most(op, &params, Some(most.into()), count, Limits::of(op).cut)?;
        // The phone says how many it gave. 0 beside bytes is a phone that does not say.
        let same = u64::from(said) == came || (said == 0 && came > 0);
        self.understood(if same { Ok(came) } else { Err(MtpError::Malformed) })
    }

    /// As `block`, asked again for what is left, as a phone may give a block in smaller parts. Fewer than `most` came
    /// only when a part had no byte: the file ends there.
    pub(crate) fn whole_block(
        &mut self,
        handle: Handle,
        offset: u64,
        most: u32,
        data: &mut dyn FnMut(&[u8]) -> Flow,
    ) -> Result<u64, MtpError> {
        let most = most.min(READ_BLOCK);
        let mut all = 0;
        loop {
            // Never more than was asked for, so it always fits.
            let left = most - u32::try_from(all).unwrap_or(most);
            if left == 0 {
                return Ok(all);
            }
            let came = self.block(handle, offset + all, left, data)?;
            if came == 0 {
                return Ok(all);
            }
            all += came;
        }
    }
}

/// A refusal the session goes on after.
fn is_an_answer(error: MtpError) -> bool {
    matches!(error, MtpError::Refused { code } if code != SESSION_NOT_OPEN)
}

/// The low and the high half of an offset, as the parameters hold it.
pub(crate) fn halves(offset: u64) -> [u32; 2] {
    let bytes = offset.to_le_bytes();
    [[bytes[0], bytes[1], bytes[2], bytes[3]], [bytes[4], bytes[5], bytes[6], bytes[7]]].map(u32::from_le_bytes)
}

#[cfg(test)]
mod tests;
