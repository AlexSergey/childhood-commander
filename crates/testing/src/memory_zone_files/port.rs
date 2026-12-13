//! The zone as the operations call it.

use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::Path;

use commander_core::{
    CancelToken, EntryKind, Leftover, NewFile, Placing, WriteFailure, ZoneError, ZoneFacts, ZoneFiles, ZoneItem,
};

use super::cues::Goes;
use super::state::{State, failed};
use super::tree::Number;
use super::{MemoryZoneFiles, ZoneCall, ZoneCallKind};
use crate::lock::locked;

/// The bytes of an item, which is looked at anew before each read, after its token.
pub(super) struct MemoryReader<'a> {
    pub(super) zone: &'a MemoryZoneFiles,
    pub(super) item: ZoneItem,
    pub(super) at: usize,
    pub(super) cancel: &'a CancelToken,
}

impl Read for MemoryReader<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        not_cancelled(self.cancel).map_err(ZoneError::into_io)?;
        let state = locked(&self.zone.state);
        if state.gone {
            return Err(ZoneError::Gone.into_io());
        }
        let chain = state.readable(&self.item).map_err(ZoneError::into_io)?;
        // An entry without its file whose read is called done gives no byte.
        let Some(bytes) = chain.last().and_then(|number| state.tree.bytes(*number)) else { return Ok(0) };
        let read = bytes.get(self.at..).unwrap_or_default().read(into)?;
        self.at += read;
        Ok(read)
    }
}

pub(super) fn not_cancelled(cancel: &CancelToken) -> Result<(), ZoneError> {
    if cancel.is_cancelled() { Err(ZoneError::Cancelled) } else { Ok(()) }
}

impl State {
    /// The item is itself, a file, and gives its bytes or is said to.
    pub(super) fn readable(&self, item: &ZoneItem) -> Result<Vec<Number>, ZoneError> {
        let chain = self.itself(item)?;
        if item.kind != EntryKind::File {
            return Err(ZoneError::Changed);
        }
        self.acts_on(&chain)?;
        Ok(chain)
    }

    /// The item is itself and no root, and may be changed: where it is and its number.
    fn changeable(&self, item: &ZoneItem) -> Result<(Vec<Number>, Number), ZoneError> {
        self.writable()?;
        let chain = self.itself(item)?;
        let number = *chain.last().ok_or_else(|| failed("root"))?;
        Ok((chain, number))
    }

    /// `number` goes to `name` in `folder`, as `goes` says.
    fn relocated(
        &mut self,
        number: Number,
        folder: &[Number],
        name: &OsStr,
        goes: Goes,
    ) -> Result<ZoneItem, ZoneError> {
        let was = self.tree.name_and_folder(number);
        let list_alone = matches!(goes, Goes::InTheListAlone | Goes::InTheListAloneEmptied);
        let had_none = self.tree.is_lost(&[number]);
        self.tree.relocate(number, folder, name, list_alone);
        let chain = [folder, &[number]].concat();
        if list_alone && had_none {
            self.cues.unkept(format!("the list changed alone, and {} had no file before", name.display()));
        } else if list_alone && !self.tree.is_lost(&chain) {
            self.cues.unkept(format!("the list changed alone, and {} has its file all the same", name.display()));
        }
        if matches!(goes, Goes::InTheListAloneEmptied) {
            self.tree.empty_the_list(number);
        }
        match (goes, was) {
            // Moved, then listed where it was: the file stays at its new place, listed nowhere.
            (Goes::OnTheDiskAlone, Some((above, name))) => {
                if had_none {
                    self.cues.unkept(format!("the disk changed alone, and {} had no file", name.display()));
                }
                self.tree.relocate(number, &above, &name, true);
                Err(ZoneError::OnlySaid)
            }
            (Goes::ThenWrittenOver(node), _) => {
                let path = self.item(&chain)?.path;
                let done = self.tree.put(&path, node);
                self.mistaken(done);
                self.item(&chain)
            }
            _ => self.item(&chain),
        }
    }
}

impl ZoneFiles for MemoryZoneFiles {
    fn facts(&self) -> Result<ZoneFacts, ZoneError> {
        self.call(ZoneCall::Facts, |state, _| Ok(state.facts.clone()))
    }

    fn look(&self, path: &Path, cancel: &CancelToken) -> Result<Option<ZoneItem>, ZoneError> {
        self.call(ZoneCall::Look(path.to_path_buf()), |state, _| {
            not_cancelled(cancel)?;
            state.tree.find(path).map(|chain| state.item(&chain)).transpose()
        })
    }

    fn children(&self, folder: &ZoneItem, cancel: &CancelToken) -> Result<Vec<ZoneItem>, ZoneError> {
        self.call(ZoneCall::Children(folder.path.clone()), |state, _| {
            not_cancelled(cancel)?;
            let chain = state.itself(folder)?;
            if folder.kind != EntryKind::Folder {
                return Err(ZoneError::Changed);
            }
            state.tree.children(&chain).iter().map(|child| state.item(child)).collect()
        })
    }

    fn open<'a>(&'a self, item: &ZoneItem, cancel: &'a CancelToken) -> Result<Box<dyn Read + Send + 'a>, ZoneError> {
        let (state, fault) = self.begin(ZoneCallKind::Open, Some(ZoneCall::Open(item.path.clone())))?;
        drop(state);
        let waited = self.gate.as_ref().is_none_or(|gate| gate.wait_or_cancel(cancel));
        let mut state = locked(&self.state);
        let opened = if !waited || cancel.is_cancelled() {
            Err(ZoneError::Cancelled)
        } else if state.gone {
            Err(ZoneError::Gone)
        } else {
            state.readable(item)
        };
        state.answered(ZoneCallKind::Open, fault.as_ref(), opened)?;
        Ok(Box::new(MemoryReader { zone: self, item: item.clone(), at: 0, cancel }))
    }

    fn write_new(
        &self,
        path: &Path,
        new: &NewFile,
        bytes: &mut dyn Read,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        let mut taken = 0;
        let done = self
            .begin(ZoneCallKind::WriteNew, None)
            .map_err(|error| WriteFailure { error, left: Leftover::Nothing })
            .and_then(|begun| {
                self.send(ZoneCallKind::WriteNew, begun, path, new, bytes, cancel, &mut |block| {
                    taken += block;
                    written(block);
                })
            });
        locked(&self.state).calls.push(ZoneCall::WriteNew { path: path.to_path_buf(), bytes: taken });
        done
    }

    fn make_folder(&self, path: &Path) -> Result<ZoneItem, ZoneError> {
        self.call(ZoneCall::MakeFolder(path.to_path_buf()), |state, _| {
            let (folder, name) = state.new_place(path)?;
            let number = state.tree.make_folder(&folder, name)?;
            state.made.insert(number);
            state.item(&[folder.as_slice(), &[number]].concat())
        })
    }

    fn rename(&self, item: &ZoneItem, name: &OsStr) -> Result<ZoneItem, ZoneError> {
        let call = ZoneCall::Rename { from: item.path.clone(), to: item.path.with_file_name(name) };
        self.call(call, |state, goes| {
            if state.facts.placing == Placing::Direct {
                return Err(ZoneError::Unsupported);
            }
            let (chain, number) = state.changeable(item)?;
            let folder = &chain[..chain.len() - 1];
            state.free_name(folder, name, Some(number))?;
            state.acts_on(&chain)?;
            state.relocated(number, folder, name, goes)
        })
    }

    fn move_to(&self, item: &ZoneItem, folder: &ZoneItem) -> Result<ZoneItem, ZoneError> {
        let name = item.path.file_name().unwrap_or_default();
        let call = ZoneCall::MoveTo { from: item.path.clone(), to: folder.path.join(name) };
        self.call(call, |state, goes| {
            if !state.facts.moves || !item.own_name {
                return Err(ZoneError::Unsupported);
            }
            let (chain, number) = state.changeable(item)?;
            let to = state.itself(folder)?;
            if folder.kind != EntryKind::Folder {
                return Err(ZoneError::Changed);
            }
            if state.tree.is_inside(&to, number) {
                return Err(failed("into-itself"));
            }
            state.free_name(&to, name, None)?;
            state.acts_on(&chain)?;
            if state.tree.is_lost(&to) {
                return Err(super::state::no_file());
            }
            state.relocated(number, &to, name, goes)
        })
    }

    fn remove(&self, item: &ZoneItem) -> Result<(), ZoneError> {
        self.call(ZoneCall::Remove(item.path.clone()), |state, _| {
            let (chain, number) = state.changeable(item)?;
            if !state.tree.children(&chain).is_empty() {
                return Err(ZoneError::NotEmpty);
            }
            if state.made.contains(&number) && state.tree.has_company(number) {
                return Err(failed("not-ours-alone"));
            }
            // An entry without its file: called done, and listed on.
            if !state.tree.is_lost(&chain) {
                state.tree.forget(number);
                state.use_space(0, item.size.get());
            }
            Ok(())
        })
    }

    /// As `same_place` compares two paths. It is no call.
    fn path_key(&self, path: &Path) -> String {
        locked(&self.state).tree.path_key(path)
    }

    /// The phone's rule: one id, or paths whose names differ in case at most. It is no call.
    fn same_place(&self, a: &ZoneItem, b: &ZoneItem) -> bool {
        let state = locked(&self.state);
        a.id == b.id || state.tree.folded(&a.path) == state.tree.folded(&b.path)
    }

    fn swap(&self, new: &ZoneItem, old: &ZoneItem) -> Result<(), ZoneError> {
        self.call(ZoneCall::Swap { new: new.path.clone(), old: old.path.clone() }, |state, _| {
            if state.facts.placing != Placing::Swap {
                return Err(ZoneError::Unsupported);
            }
            let (first, one) = state.changeable(new)?;
            let (second, other) = state.changeable(old)?;
            if new.kind != EntryKind::File || old.kind != EntryKind::File {
                return Err(ZoneError::Changed);
            }
            state.acts_on(&first)?;
            state.acts_on(&second)?;
            state.tree.swap(one, other);
            Ok(())
        })
    }

    fn copy_within(
        &self,
        item: &ZoneItem,
        path: &Path,
        cancel: &CancelToken,
        written: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        let kind = ZoneCallKind::CopyWithin;
        let nothing = |error| WriteFailure { error, left: Leftover::Nothing };
        let call = ZoneCall::CopyWithin { from: item.path.clone(), to: path.to_path_buf() };
        let (mut state, fault) = self.begin(kind, Some(call)).map_err(nothing)?;
        let source = if state.facts.copies_within { state.readable(item) } else { Err(ZoneError::Unsupported) };
        if let Err(error) = source {
            return state.answered(kind, fault.as_ref(), Err(error)).map_err(nothing);
        }
        // The date is lost.
        let new = NewFile { size: item.size, modified: None };
        let mut reader = MemoryReader { zone: self, item: item.clone(), at: 0, cancel };
        let copy = self.send(kind, (state, fault), path, &new, &mut reader, cancel, written)?;
        match locked(&self.state).itself(item) {
            Ok(_) => Ok(copy),
            Err(error) => Err(WriteFailure { error, left: Leftover::Item(Box::new(copy)) }),
        }
    }
}
