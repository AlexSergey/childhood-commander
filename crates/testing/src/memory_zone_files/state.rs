//! The zone behind its one lock, and what every call on it goes through.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::Path;
use std::sync::MutexGuard;
use std::sync::atomic::{AtomicU64, Ordering};

use commander_core::{
    ByteSize, CaseRule, CharacterRule, DestinationLimits, NameUnits, Placing, Timestamp, ZoneError, ZoneFacts, ZoneItem,
};

use super::cues::{Before, Cues, Fault, Goes};
use super::tree::{Chain, Number, Tree};
use super::{MemoryZoneFiles, ZoneCall, ZoneCallKind};
use crate::LeftoverActs;
use crate::lock::locked;

/// The date of what the zone dates itself: 2026-06-01 00:00:00 UTC.
pub(super) fn own_date() -> Timestamp {
    Timestamp::from_secs(1_780_272_000)
}

/// How many zones were made in this process.
static ZONES: AtomicU64 = AtomicU64::new(0);

pub(super) struct State {
    /// Its own number: an item of another zone is none of this one's, whatever else they share.
    zone: u64,
    pub(super) tree: Tree,
    pub(super) cues: Cues,
    pub(super) calls: Vec<ZoneCall>,
    pub(super) facts: ZoneFacts,
    /// The cable is out.
    pub(super) gone: bool,
    /// The connection; an id of another one is of nothing.
    pub(super) epoch: u64,
    pub(super) acts: LeftoverActs,
    pub(super) drops_dates: bool,
    /// What the zone's own writes made.
    pub(super) made: BTreeSet<Number>,
}

pub(super) fn failed(kind: &str) -> ZoneError {
    ZoneError::Failed { kind: kind.to_owned() }
}

/// What an entry without its file is answered.
pub(super) fn no_file() -> ZoneError {
    failed("no-file")
}

impl State {
    pub(super) fn new() -> Self {
        Self {
            zone: ZONES.fetch_add(1, Ordering::Relaxed),
            tree: Tree::new(),
            cues: Cues::default(),
            calls: Vec::new(),
            facts: ZoneFacts {
                device: None,
                read_only: false,
                free: None,
                limits: DestinationLimits {
                    name_max: 255,
                    name_units: NameUnits::Utf16Units,
                    max_file_size: None,
                    case: CaseRule::Sensitive,
                    characters: CharacterRule::Unix,
                },
                placing: Placing::Rename,
                moves: false,
                copies_within: false,
                keeps_dates: None,
            },
            gone: false,
            epoch: 0,
            acts: LeftoverActs::Refused,
            drops_dates: false,
            made: BTreeSet::new(),
        }
    }

    /// The test's mistake in the middle of a run: told at its end.
    pub(super) fn mistaken(&mut self, done: Result<(), String>) {
        if let Err(words) = done {
            self.cues.unkept(words);
        }
    }

    /// The item is still itself: where it is now.
    pub(super) fn itself(&self, item: &ZoneItem) -> Result<Chain, ZoneError> {
        let id = item.id.as_str().strip_prefix(&self.connection()).and_then(|id| id.strip_prefix(':'));
        let id = id.ok_or(ZoneError::Changed)?;
        let Some(chain) = self.tree.exact(&item.path) else {
            let number = id.split('@').next().and_then(|number| number.parse().ok());
            let elsewhere = number.is_some_and(|number| self.tree.knows(number));
            return Err(if elsewhere { ZoneError::Changed } else { ZoneError::NotFound });
        };
        let now = self.item(&chain)?;
        let facts = |item: &ZoneItem| (item.id.clone(), item.kind, item.size, item.modified, item.protected);
        if facts(&now) == facts(item) { Ok(chain) } else { Err(ZoneError::Changed) }
    }

    /// What every id of now begins with.
    fn connection(&self) -> String {
        format!("{}.{}", self.zone, self.epoch)
    }

    pub(super) fn item(&self, chain: &[Number]) -> Result<ZoneItem, ZoneError> {
        self.tree.item(&self.connection(), chain).ok_or(ZoneError::NotFound)
    }

    /// An entry without its file refuses the acts on it, unless the zone calls them done.
    pub(super) fn acts_on(&self, chain: &[Number]) -> Result<(), ZoneError> {
        if self.tree.is_lost(chain) && self.acts == LeftoverActs::Refused { Err(no_file()) } else { Ok(()) }
    }

    pub(super) fn writable(&self) -> Result<(), ZoneError> {
        if self.facts.read_only { Err(ZoneError::PermissionDenied) } else { Ok(()) }
    }

    /// `name` is one the zone takes and free in `folder`, but for `own`, the item that is to have it.
    pub(super) fn free_name(&self, folder: &[Number], name: &OsStr, own: Option<Number>) -> Result<(), ZoneError> {
        let plain = name.to_str().filter(|name| !matches!(*name, "" | "." | ".."));
        if plain.is_none_or(|name| self.facts.limits.check_name(name).is_err()) {
            return Err(failed("name"));
        }
        if self.tree.is_taken(folder, name, own) { Err(ZoneError::Exists) } else { Ok(()) }
    }

    /// The folder of the new `path`, on the disk, and the free name in it.
    pub(super) fn new_place<'a>(&self, path: &'a Path) -> Result<(Chain, &'a OsStr), ZoneError> {
        self.writable()?;
        let (above, name) = path.parent().zip(path.file_name()).ok_or_else(|| failed("not-plain"))?;
        let folder = self.tree.find(above).ok_or(ZoneError::NotFound)?;
        if !self.tree.is_folder_at(&folder) {
            return Err(ZoneError::Changed);
        }
        if self.tree.is_lost(&folder) {
            return Err(no_file());
        }
        self.free_name(&folder, name, None)?;
        Ok((folder, name))
    }

    /// What is free on the zone, when it says so, after `taken` bytes more and `given` bytes less.
    pub(super) fn use_space(&mut self, taken: u64, given: u64) {
        if let Some(free) = &mut self.facts.free {
            *free = ByteSize::new(free.get().saturating_sub(taken).saturating_add(given));
        }
    }

    /// What the call answers: what it did, unless the answer is lost. A fault that had nothing to happen to is told at
    /// the end.
    pub(super) fn answered<T>(
        &mut self,
        kind: ZoneCallKind,
        fault: Option<&Fault>,
        done: Result<T, ZoneError>,
    ) -> Result<T, ZoneError> {
        if let Err(error) = &done {
            self.missed(kind, fault, error);
            return done;
        }
        if !matches!(fault, Some(Fault::LosesTheAnswer)) {
            return done;
        }
        self.gone = true;
        Err(if kind.changes() { ZoneError::Unconfirmed } else { ZoneError::Silent })
    }

    /// The fault had nothing to happen to: the call ended with `error`.
    pub(super) fn missed(&mut self, kind: ZoneCallKind, fault: Option<&Fault>, error: &ZoneError) {
        if let Some(fault) = fault {
            self.cues.unkept(format!("{fault:?} at {kind:?}, which was {error:?}"));
        }
    }
}

/// A call that came and may be answered: the zone, locked, and what is to become of the call.
pub(super) type Begun<'a> = (MutexGuard<'a, State>, Option<Fault>);

impl MemoryZoneFiles {
    /// A call of `kind` came. What the test asked for right before it happens with no lock held; then it is recorded.
    pub(super) fn begin(&self, kind: ZoneCallKind, call: Option<ZoneCall>) -> Result<Begun<'_>, ZoneError> {
        let (nth, before) = locked(&self.state).cues.arrive(kind);
        for what in before {
            match what {
                Before::Runs(act) => act(),
                Before::Adds(path, node) => {
                    let mut state = locked(&self.state);
                    let before = state.tree.on_disk();
                    let put = state.tree.put(&path, node).and_then(|()| {
                        let added = state.tree.on_disk() != before;
                        if added { Ok(()) } else { Err(format!("{} was there already", path.display())) }
                    });
                    state.mistaken(put);
                }
            }
        }
        let mut state = locked(&self.state);
        state.calls.extend(call);
        if state.gone {
            return Err(ZoneError::Gone);
        }
        match state.cues.due(kind, nth) {
            Some(Fault::Unplugs) => {
                state.gone = true;
                Err(ZoneError::Gone)
            }
            Some(Fault::Refuses(error)) => {
                state.gone = error == ZoneError::Gone;
                Err(error)
            }
            Some(fault) => Ok((state, Some(fault))),
            None => match state.cues.refusal(kind) {
                Some(error) => {
                    state.gone = error == ZoneError::Gone;
                    Err(error)
                }
                None => Ok((state, None)),
            },
        }
    }

    /// A call that is done at once, under the lock.
    pub(super) fn call<T>(
        &self,
        call: ZoneCall,
        work: impl FnOnce(&mut State, Goes) -> Result<T, ZoneError>,
    ) -> Result<T, ZoneError> {
        let kind = call.kind();
        let (mut state, fault) = self.begin(kind, Some(call))?;
        let goes = match &fault {
            Some(Fault::ChangesTheListAlone) => Goes::InTheListAlone,
            Some(Fault::ChangesTheListAloneAndEmptiesIt) => Goes::InTheListAloneEmptied,
            Some(Fault::ChangesTheDiskAlone) => Goes::OnTheDiskAlone,
            Some(Fault::IsWrittenOver(node)) => Goes::ThenWrittenOver(node.clone()),
            _ => Goes::Whole,
        };
        let is_meant = matches!(goes, Goes::OnTheDiskAlone);
        let done = work(&mut state, goes);
        if is_meant && matches!(done, Err(ZoneError::OnlySaid)) {
            return done;
        }
        state.answered(kind, fault.as_ref(), done)
    }
}
