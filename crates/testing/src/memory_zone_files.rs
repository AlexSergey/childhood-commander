//! The files of a zone in memory, a `ZoneFiles` that is read and written, and that fails and forgets on cue.
//!
//! It stands in for a phone: what its list says and what lies on its disk are two things, and where nobody measured
//! what a phone does it is the harder one. A double kinder than a phone would hide the loss of a file.

mod cues;
mod port;
mod state;
#[cfg(test)]
mod tests;
mod tree;
mod writing;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use commander_core::{CaseRule, Timestamp, Why, ZoneError, ZoneFacts};

use crate::LeftoverActs;
use crate::gate::Gate;
use crate::lock::locked;

use cues::{Before, Fault, Stop};
use state::State;

/// What lies at a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemoryNode {
    File { bytes: Vec<u8>, modified: Option<Timestamp>, protected: Option<Why> },
    Folder,
}

/// What is asked of the zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZoneCallKind {
    Facts,
    Look,
    Children,
    Open,
    WriteNew,
    MakeFolder,
    Rename,
    MoveTo,
    Remove,
    Swap,
    CopyWithin,
}

impl ZoneCallKind {
    /// Whether it is an act, not a question.
    fn changes(self) -> bool {
        !matches!(self, Self::Facts | Self::Look | Self::Children | Self::Open)
    }
}

/// One call, with the paths it was given. `WriteNew` is recorded when it ends, with the bytes it took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZoneCall {
    Facts,
    Look(PathBuf),
    Children(PathBuf),
    Open(PathBuf),
    WriteNew { path: PathBuf, bytes: u64 },
    MakeFolder(PathBuf),
    Rename { from: PathBuf, to: PathBuf },
    MoveTo { from: PathBuf, to: PathBuf },
    Remove(PathBuf),
    Swap { new: PathBuf, old: PathBuf },
    CopyWithin { from: PathBuf, to: PathBuf },
}

impl ZoneCall {
    fn kind(&self) -> ZoneCallKind {
        match self {
            Self::Facts => ZoneCallKind::Facts,
            Self::Look(_) => ZoneCallKind::Look,
            Self::Children(_) => ZoneCallKind::Children,
            Self::Open(_) => ZoneCallKind::Open,
            Self::WriteNew { .. } => ZoneCallKind::WriteNew,
            Self::MakeFolder(_) => ZoneCallKind::MakeFolder,
            Self::Rename { .. } => ZoneCallKind::Rename,
            Self::MoveTo { .. } => ZoneCallKind::MoveTo,
            Self::Remove(_) => ZoneCallKind::Remove,
            Self::Swap { .. } => ZoneCallKind::Swap,
            Self::CopyWithin { .. } => ZoneCallKind::CopyWithin,
        }
    }
}

/// What a write that was stopped leaves, and says it left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftBehind {
    /// Nothing, and says so.
    Nothing,
    /// The entry with the bytes that came, handed back; without its file when none came.
    TheItem,
    /// The same entry, and nobody is told.
    Unknown,
}

/// Files of a zone in memory.
pub struct MemoryZoneFiles {
    state: Mutex<State>,
    gate: Option<Arc<Gate>>,
}

impl fmt::Debug for MemoryZoneFiles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryZoneFiles").finish_non_exhaustive()
    }
}

/// A cue that never happened is a test that proved nothing, so it fails here: a net for a test that forgot
/// `assert_kept`.
impl Drop for MemoryZoneFiles {
    fn drop(&mut self) {
        let unused = self.state.get_mut().unwrap_or_else(PoisonError::into_inner).cues.unused();
        // A second panic would hide the first.
        assert!(
            unused.is_empty() || std::thread::panicking(),
            "the test asked the zone for what never happened (`forget_cues` when it is meant): {unused:#?}"
        );
    }
}

/// How a test builds a zone.
impl MemoryZoneFiles {
    /// These files, by their absolute paths in the zone; their parents are folders.
    #[track_caller]
    pub fn new(files: &[(&str, &[u8])]) -> Self {
        files.iter().fold(Self { state: Mutex::new(State::new()), gate: None }, |zone, (path, bytes)| {
            zone.with_node(path, MemoryNode::File { bytes: bytes.to_vec(), modified: None, protected: None })
        })
    }

    /// Every `open` waits until the gate opens, or until its token is cancelled (`Cancelled`).
    #[must_use]
    pub fn held(mut self) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.gate = Some(Arc::clone(&gate));
        (self, gate)
    }

    fn built(mut self, change: impl FnOnce(&mut State)) -> Self {
        change(self.state.get_mut().unwrap_or_else(PoisonError::into_inner));
        self
    }

    /// As `built`; a change that can not be is the test's mistake.
    #[track_caller]
    fn made(self, change: impl FnOnce(&mut State) -> Result<(), String>) -> Self {
        let mut done = Ok(());
        let zone = self.built(|state| done = change(state));
        assert!(done.is_ok(), "{done:?}");
        zone
    }

    /// Other facts. At first it places by `Rename`, is of no device, neither moves nor copies within, and tells names
    /// apart by case; `limits.case` is the rule of its names. A `free` space shrinks with each write.
    #[must_use]
    #[track_caller]
    pub fn with_facts(self, change: impl FnOnce(&mut ZoneFacts)) -> Self {
        self.made(|state| {
            change(&mut state.facts);
            state.tree.ignores_case = state.facts.limits.case == CaseRule::Insensitive;
            state.tree.clash().map_or(Ok(()), Err)
        })
    }

    /// `node` at `path`, the missing folders above it too; a file that is there has these bytes now.
    #[must_use]
    #[track_caller]
    pub fn with_node(self, path: &str, node: MemoryNode) -> Self {
        self.made(|state| state.tree.put(Path::new(path), node))
    }

    /// Two names that differ in case, or in their Unicode form, are one: a taken name is taken in every case and form.
    /// A test that puts a second case there but by `with_second_entry` fails, as a phone would lose the file that was
    /// there.
    #[must_use]
    #[track_caller]
    pub fn ignoring_case(self) -> Self {
        self.with_facts(|facts| facts.limits.case = CaseRule::Insensitive)
    }

    /// `other`, another case of the name of `path`, is a second entry of that file, each in the other's
    /// `one_file_with`. A `remove`, a rename or a move of one takes the bytes; the other stays listed as it was, an
    /// entry without its file. Of a folder: both list the same files, each entry with ids of its own, and what goes
    /// through one is gone from both. The only way to have both with `ignoring_case`.
    #[must_use]
    #[track_caller]
    pub fn with_second_entry(self, path: &str, other: &str) -> Self {
        self.made(|state| state.tree.put_second_entry(Path::new(path), other))
    }

    /// An entry at `path` without its file, of the size and date of `node`: `look` and `children` give it as a file.
    /// With a node of 0 bytes it is the fake phone's `Leftover::Refused`: `open` asks it all the same.
    #[must_use]
    #[track_caller]
    pub fn with_leftover(self, path: &str, node: MemoryNode) -> Self {
        self.made(|state| state.tree.put_lost(Path::new(path), node))
    }

    /// What every entry without its file answers; `Refused` at first. `Refused`: `open`, `copy_within`, a rename and a
    /// move are `Failed`, nothing changes. `Done`: a read gives no byte, a rename and a move list it under its new
    /// path, still without a file, unless its file is what lies there (`changing_the_list_alone`). Either way its
    /// `remove` is `Ok` and it stays listed, as the fake phone's `StillListed`.
    #[must_use]
    pub fn with_leftover_acts(self, acts: LeftoverActs) -> Self {
        self.built(|state| state.acts = acts)
    }

    /// Another item of exactly the name of `path` on the zone, listed as `listed`, with `own_name: false`.
    #[must_use]
    #[track_caller]
    pub fn with_twin(self, path: &str, listed: &str, node: MemoryNode) -> Self {
        self.made(|state| state.tree.put_twin(Path::new(path), listed, node))
    }

    /// A sent date is dropped: a new file's is the zone's own, 2026-06-01 00:00:00 UTC, as it is for one sent without.
    #[must_use]
    pub fn dropping_dates(self) -> Self {
        self.built(|state| state.drops_dates = true)
    }
}

/// What a test makes go wrong. The calls are counted by their kind, from 1, refused ones too. Of two faults of one call
/// the second never happens, and `assert_kept` tells it.
impl MemoryZoneFiles {
    #[track_caller]
    fn fault(self, kind: ZoneCallKind, nth: usize, fault: Fault) -> Self {
        assert!(nth > 0, "the calls are counted from 1");
        self.built(|state| state.cues.fault(kind, nth, fault))
    }

    #[track_caller]
    fn before(self, kind: ZoneCallKind, nth: usize, what: Before) -> Self {
        assert!(nth > 0, "the calls are counted from 1");
        self.built(|state| state.cues.before(kind, nth, what))
    }

    /// The next call of `kind` answers `error` and does nothing; a second one waits for the call after it. After `Gone`
    /// every call is `Gone`.
    #[must_use]
    pub fn failing(self, kind: ZoneCallKind, error: ZoneError) -> Self {
        self.built(|state| state.cues.refuse(kind, error))
    }

    /// As `failing`, for call number `nth` of `kind`.
    #[must_use]
    #[track_caller]
    pub fn failing_at(self, kind: ZoneCallKind, nth: usize, error: ZoneError) -> Self {
        self.fault(kind, nth, Fault::Refuses(error))
    }

    /// Call number `nth` of `kind` is done, its answer is lost (an act: `Unconfirmed`, a question: `Silent`); every
    /// later call is `Gone`. A call that is refused was not done: it says so, and the cue never happened.
    #[must_use]
    #[track_caller]
    pub fn losing_the_answer(self, kind: ZoneCallKind, nth: usize) -> Self {
        self.fault(kind, nth, Fault::LosesTheAnswer)
    }

    /// Call number `nth` of `kind`, and every later call of any kind, is `Gone`: the cable is out. A file that is open
    /// gives no byte more.
    #[must_use]
    #[track_caller]
    pub fn unplugged_at(self, kind: ZoneCallKind, nth: usize) -> Self {
        self.fault(kind, nth, Fault::Unplugs)
    }

    /// Call number `nth` of `kind` (`Rename`, `MoveTo`) is answered as done and changes the list alone: the item is
    /// listed at its new path, an entry without its file; the file, of a folder all in it, lies at the old path, listed
    /// nowhere. A write, a rename or a move that lands on that path replaces it in silence, and the `remove` of a
    /// folder above it takes it: what a real phone's disk would do.
    #[must_use]
    #[track_caller]
    pub fn changing_the_list_alone(self, kind: ZoneCallKind, nth: usize) -> Self {
        assert!(matches!(kind, ZoneCallKind::Rename | ZoneCallKind::MoveTo), "{kind:?} neither renames nor moves");
        self.fault(kind, nth, Fault::ChangesTheListAlone)
    }

    /// As `changing_the_list_alone`, and a folder lists nothing at its new path: the phone reads one from its disk when
    /// it is asked, where it is not. A guess, the harder one: nobody measured it.
    #[must_use]
    #[track_caller]
    pub fn changing_the_list_alone_and_emptying_it(self, kind: ZoneCallKind, nth: usize) -> Self {
        assert!(matches!(kind, ZoneCallKind::Rename | ZoneCallKind::MoveTo), "{kind:?} neither renames nor moves");
        self.fault(kind, nth, Fault::ChangesTheListAloneAndEmptiesIt)
    }

    /// Call number `nth` of `kind` (`Rename`, `MoveTo`) changes the disk alone and answers `OnlySaid`: the item is
    /// listed where it was, an entry without its file; the file lies at its new path, listed nowhere, and whatever
    /// lands there replaces it in silence.
    #[must_use]
    #[track_caller]
    pub fn changing_the_disk_alone(self, kind: ZoneCallKind, nth: usize) -> Self {
        assert!(matches!(kind, ZoneCallKind::Rename | ZoneCallKind::MoveTo), "{kind:?} neither renames nor moves");
        self.fault(kind, nth, Fault::ChangesTheDiskAlone)
    }

    /// Call number `nth` of `kind` (`Rename`, `MoveTo`) is done, and an app writes `node` over the file before the
    /// answer, which tells its size and date.
    #[must_use]
    #[track_caller]
    pub fn written_over_as(self, kind: ZoneCallKind, nth: usize, node: MemoryNode) -> Self {
        assert!(matches!(kind, ZoneCallKind::Rename | ZoneCallKind::MoveTo), "{kind:?} neither renames nor moves");
        self.fault(kind, nth, Fault::IsWrittenOver(node))
    }

    /// The next `write_new` or `copy_within` that is not refused stops after `bytes` with `error` and leaves `left`;
    /// `TheItem` after 0 bytes is an entry without its file, as an announcement whose send never came leaves; where an
    /// unlisted file lies, the entry stands for that one, and its `remove` takes it. After `Gone` every call is `Gone`.
    #[must_use]
    #[track_caller]
    pub fn stopping_after(self, bytes: u64, error: ZoneError, left: LeftBehind) -> Self {
        self.stopping_at(1, bytes, error, left)
    }

    /// As `stopping_after`, for write number `nth` from now on of those that are not refused.
    #[must_use]
    #[track_caller]
    pub fn stopping_at(self, nth: usize, bytes: u64, error: ZoneError, left: LeftBehind) -> Self {
        assert!(nth > 0, "the writes are counted from 1");
        self.built(|state| state.cues.stop(nth, Stop { bytes, error, left }))
    }

    /// `node` appears at `path` right before call number `nth` of `kind`: an app on the phone.
    #[must_use]
    #[track_caller]
    pub fn adding_before(self, kind: ZoneCallKind, nth: usize, path: &str, node: MemoryNode) -> Self {
        self.before(kind, nth, Before::Adds(PathBuf::from(path), node))
    }

    /// `act` runs right before call number `nth` of `kind`, with no lock held: it looks at the other side then, or
    /// changes this zone (made by `Arc::new_cyclic`, so that `act` holds it weakly).
    #[must_use]
    #[track_caller]
    pub fn watching(self, kind: ZoneCallKind, nth: usize, act: impl Fn() + Send + Sync + 'static) -> Self {
        self.before(kind, nth, Before::Runs(Box::new(act)))
    }
}

/// What a test does in the middle of a run (inside `watching`). What can not be is told by `assert_kept`.
impl MemoryZoneFiles {
    /// As `with_second_entry`.
    pub fn add_second_entry(&self, path: &str, other: &str) {
        let mut state = locked(&self.state);
        let done = state.tree.put_second_entry(Path::new(path), other);
        state.mistaken(done);
    }

    /// As `with_twin`.
    pub fn add_twin(&self, path: &str, listed: &str, node: MemoryNode) {
        let mut state = locked(&self.state);
        let done = state.tree.put_twin(Path::new(path), listed, node);
        state.mistaken(done);
    }

    /// The file of `path` goes, of a folder all in it; its entry stays, its size and date as before.
    pub fn lose_file(&self, path: &str) {
        let mut state = locked(&self.state);
        let done = state.tree.lose(Path::new(path));
        state.mistaken(done);
    }

    /// The file `path` has the bytes and the date of `node` now; its entry stays itself.
    pub fn write_over(&self, path: &str, node: MemoryNode) {
        let mut state = locked(&self.state);
        let done = state.tree.put(Path::new(path), node);
        state.mistaken(done);
    }

    /// Every id given before is of an earlier connection. A cable that was out is in again.
    pub fn replug(&self) {
        let mut state = locked(&self.state);
        state.epoch += 1;
        state.gone = false;
    }
}

/// What a test reads.
impl MemoryZoneFiles {
    /// Every path opened so far, in order.
    pub fn reads(&self) -> Vec<PathBuf> {
        let opened = |call| if let ZoneCall::Open(path) = call { Some(path) } else { None };
        self.calls().into_iter().filter_map(opened).collect()
    }

    /// Every call so far, refused ones too, in order.
    pub fn calls(&self) -> Vec<ZoneCall> {
        locked(&self.state).calls.clone()
    }

    /// Only the calls that change something, in order.
    pub fn acts(&self) -> Vec<ZoneCall> {
        self.calls().into_iter().filter(|call| call.kind().changes()).collect()
    }

    /// What lies on the disk: no entry without its file, and a file whose move the list alone has, at its old path. A
    /// file with two entries is there once, under the older one.
    pub fn files(&self) -> BTreeMap<PathBuf, MemoryNode> {
        locked(&self.state).tree.on_disk()
    }

    /// Every cue that still waits or that changed nothing, and what a test asked for that can not be.
    pub fn unused_cues(&self) -> Vec<String> {
        locked(&self.state).cues.unused()
    }

    /// What `unused_cues` says is meant so: nothing waits any more.
    pub fn forget_cues(&self) {
        locked(&self.state).cues.forget();
    }

    /// Fails the test when something it asked for never happened. Every test with a cue ends with it, in its own
    /// thread; the drop of the zone is a net alone.
    #[track_caller]
    pub fn assert_kept(&self) {
        let unused = self.unused_cues();
        assert!(unused.is_empty(), "what never happened (`forget_cues` when it is meant): {unused:#?}");
    }
}
