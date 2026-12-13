//! The requests that change a phone: the three that delete, rename or move an object, the two that make one, and the
//! three that write into one. `clippy.toml` bans all eight functions (`docs/restrictions/deletion-safety.md`). Only
//! `files.rs` calls the first three, each right after its checks in the same turn, and the writing probe behind its
//! fence. The phone puts a new object over another case of its name in silence, so only `files/writing.rs` calls the
//! two, the first right after its check of the name. An edit changes the object it names, whatever that is, so only
//! `files/within.rs` calls the last three, on the object it has just made. The probe sends its own of these.

use std::io::Read;

use crate::codes::Op;
use crate::datasets::Handle;
use crate::error::MtpError;
use crate::properties::{Property, encode_name};
use crate::session::questions::{ROOT, halves};
use crate::session::{ActError, Turn};

/// `DeleteObject(handle, 0)`: a folder goes with everything in it, so the caller has just found it empty.
pub(crate) fn delete_object(turn: &mut Turn<'_>, handle: Handle) -> Result<(), ActError> {
    turn.act(Op::DeleteObject, &[handle.get(), 0]).map(drop)
}

/// `SetObjectPropValue(handle, 0xDC07)` with `encode_name(name)`; a name too long to say is `NotDone`, nothing sent.
pub(crate) fn set_file_name(turn: &mut Turn<'_>, handle: Handle, name: &str) -> Result<(), ActError> {
    let name = encode_name(name).map_err(ActError::NotDone)?;
    let params = [handle.get(), Property::Name.code().into()];
    let size = name.len() as u64;
    turn.act_with(Op::SetObjectPropValue, &params, size, &mut name.as_slice(), &mut |_| {}).map(drop)
}

/// `MoveObject(handle, storage, parent)`; `None` is the root, sent as `0`.
pub(crate) fn move_object(
    turn: &mut Turn<'_>,
    handle: Handle,
    storage: u32,
    parent: Option<Handle>,
) -> Result<(), ActError> {
    turn.act(Op::MoveObject, &[handle.get(), storage, parent.map_or(0, Handle::get)]).map(drop)
}

/// `SendObjectInfo(storage, parent)` with the `dataset` of a `NewObject`; `None` is the root, sent as `0xFFFF_FFFF`. The
/// answer: the storage, the parent and the new handle. A folder is made by it alone; of a file the entry may be listed
/// from now on.
pub(crate) fn announce(
    turn: &mut Turn<'_>,
    storage: u32,
    parent: Option<Handle>,
    dataset: &[u8],
) -> Result<[u32; 5], ActError> {
    let params = [storage, parent.map_or(ROOT, Handle::get)];
    turn.act_with(Op::SendObjectInfo, &params, dataset.len() as u64, &mut &*dataset, &mut |_| {})
}

/// `SendObject`: exactly `size` bytes for what was announced right before. It names no target: they go where the answer
/// to the announcement said.
pub(crate) fn send_object(
    turn: &mut Turn<'_>,
    size: u64,
    bytes: &mut dyn Read,
    written: &mut dyn FnMut(u64),
) -> Result<(), ActError> {
    turn.act_with(Op::SendObject, &[], size, bytes, written).map(drop)
}

/// `BeginEditObject(handle)`: the phone keeps the object open until `end_edit` or the end of the session.
pub(crate) fn begin_edit(turn: &mut Turn<'_>, handle: Handle) -> Result<(), ActError> {
    turn.act(Op::BeginEditObject, &[handle.get()]).map(drop)
}

/// `SendPartialObject(handle, offset, size)`: `bytes`, at most a `u32` of them, into the object open for editing. The
/// number in the answer is not given: nobody measured what it counts.
pub(crate) fn send_part(turn: &mut Turn<'_>, handle: Handle, offset: u64, bytes: &[u8]) -> Result<(), ActError> {
    let size = u32::try_from(bytes.len()).map_err(|_| ActError::NotDone(MtpError::Malformed))?;
    let [low, high] = halves(offset);
    let params = [handle.get(), low, high, size];
    turn.act_with(Op::SendPartialObject, &params, size.into(), &mut &*bytes, &mut |_| {}).map(drop)
}

/// `EndEditObject(handle)`.
pub(crate) fn end_edit(turn: &mut Turn<'_>, handle: Handle) -> Result<(), ActError> {
    turn.act(Op::EndEditObject, &[handle.get()]).map(drop)
}
