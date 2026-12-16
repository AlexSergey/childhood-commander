//! What proves that an item has its file: the first bytes of it, read. An entry can be listed when its file is gone,
//! and a phone may call a rename done that changed its list and not its disk, so no info and no answer proves anything.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use commander_core::{
    CancelToken, EntryKind, FIRST_BYTES, RunTrace, TraceAct, TraceResult, TraceStep, ZoneError, ZoneItem,
};

use super::check::{hashed, same_item};
use super::run::ItemEnd;
use super::side::Side;

/// What an item gave when it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Proof {
    /// The BLAKE3 of its first `FIRST_BYTES`, of all when it has fewer.
    File(blake3::Hash),
    /// The first file in it that gives a byte, by its path inside, an empty one only when it has no other.
    Folder(PathBuf, blake3::Hash),
    /// A folder that holds no file at all, and whether it listed anything.
    NoFile { is_empty: bool },
}

/// A reader that hashes the first `FIRST_BYTES` as they pass: a copy has the proof of its source without another read.
pub(crate) struct Proving<R> {
    pub(crate) reader: R,
    first: blake3::Hasher,
    /// How many of the first bytes passed.
    passed: u64,
    /// What was read before it was asked for, and is still to be given.
    ahead: io::Cursor<Vec<u8>>,
}

impl<R> Proving<R> {
    pub(crate) fn new(reader: R) -> Proving<R> {
        Proving { reader, first: blake3::Hasher::new(), passed: 0, ahead: io::Cursor::default() }
    }

    /// Reads the first bytes of the file `item`, whose reader this is, and gives them first to who reads it next: an
    /// error when they are not as many as it says it has, as `first_bytes` judges it.
    pub(crate) fn read_ahead(&mut self, item: &ZoneItem) -> Result<(), ZoneError>
    where
        R: Read,
    {
        let mut first = Vec::new();
        (&mut self.reader).take(FIRST_BYTES).read_to_end(&mut first).map_err(|error| ZoneError::of(&error))?;
        let is_whole = gives_all(item, u64::try_from(first.len()).unwrap_or(u64::MAX));
        self.ahead = io::Cursor::new(first);
        if is_whole { Ok(()) } else { Err(ZoneError::Changed) }
    }

    /// The proof of the file whose bytes passed, once they all did.
    pub(crate) fn proof(&self) -> Proof {
        Proof::File(self.first.finalize())
    }
}

impl<R: Read> Read for Proving<R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let read = match self.ahead.read(into)? {
            0 => self.reader.read(into)?,
            read => read,
        };
        let wanted = usize::try_from(FIRST_BYTES - self.passed).unwrap_or(usize::MAX);
        let first = &into[..read.min(wanted)];
        self.first.update(first);
        self.passed += u64::try_from(first.len()).unwrap_or(u64::MAX);
        Ok(read)
    }
}

/// Opens `item` and reads its first bytes. A folder that holds files and gives the bytes of none is the last one's
/// error: nothing would be proved. An entry without its file gives no proof, also when its read is called done.
pub(crate) fn proof_of(side: &Side, item: &ZoneItem, cancel: &CancelToken) -> Result<Proof, ZoneError> {
    match item.kind {
        EntryKind::File => first_bytes(side, item, cancel).map(Proof::File),
        EntryKind::Folder => first_file(side, item, cancel),
        // Nothing off the disk has one, and what is on the disk is told by the disk itself.
        EntryKind::Link | EntryKind::Parent => Err(ZoneError::Unsupported),
    }
}

/// The hash of the first bytes of the file `item`. The reader is gone when it returns: on some phones it holds the turn
/// that the next act needs.
fn first_bytes(side: &Side, item: &ZoneItem, cancel: &CancelToken) -> Result<blake3::Hash, ZoneError> {
    let mut first = Proving::new(side.files().open(item, cancel)?.take(FIRST_BYTES));
    let hash = hashed(Box::new(&mut first), cancel)?;
    if gives_all(item, first.passed) { Ok(hash) } else { Err(ZoneError::Changed) }
}

/// Whether `first` bytes are as many as a read of the first ones of `item` gives. Fewer come of a read that is called
/// done and gives nothing.
fn gives_all(item: &ZoneItem, first: u64) -> bool {
    first == item.size.get().min(FIRST_BYTES)
}

/// The first file in `folder` that gives a byte, depth first, names in byte order. An empty one proves little, as its
/// read gives nothing either way: it is taken only when there is no other.
fn first_file(side: &Side, folder: &ZoneItem, cancel: &CancelToken) -> Result<Proof, ZoneError> {
    let (mut unread, mut empty, mut is_empty) = (None, None, true);
    // The folders from `folder` down to the entry at hand.
    let mut way: Vec<ZoneItem> = Vec::new();
    let mut stack = vec![(0, folder.clone())];
    while let Some((depth, item)) = stack.pop() {
        way.truncate(depth);
        let has_no_bytes = item.size.get() == 0;
        let error = match item.kind {
            EntryKind::File if has_no_bytes && empty.is_some() => continue,
            EntryKind::File => match first_bytes(side, &item, cancel) {
                Ok(hash) => {
                    let inside = item.path.strip_prefix(&folder.path).map_err(|_| malformed())?;
                    let found = Proof::Folder(inside.to_path_buf(), hash);
                    if has_no_bytes {
                        empty = Some(found);
                        continue;
                    }
                    return Ok(found);
                }
                Err(error) => error,
            },
            EntryKind::Folder => match inside(side, &item, &way, cancel) {
                Ok(found) => {
                    is_empty &= found.is_empty();
                    stack.extend(found.into_iter().map(|child| (depth + 1, child)));
                    way.push(item);
                    continue;
                }
                Err(error) => error,
            },
            EntryKind::Link | EntryKind::Parent => continue,
        };
        if ItemEnd::of_run(&error).is_some() {
            return Err(error);
        }
        unread = Some(error);
    }
    unread.map_or(Ok(empty.unwrap_or(Proof::NoFile { is_empty })), Err)
}

/// What is in `folder`, the last name first. A folder met again below itself, or an entry that does not lie in it, is
/// no content: a zone that says so would never end.
pub(super) fn inside(
    side: &Side,
    folder: &ZoneItem,
    way: &[ZoneItem],
    cancel: &CancelToken,
) -> Result<Vec<ZoneItem>, ZoneError> {
    if way.iter().any(|above| side.files().same_place(above, folder)) {
        return Err(malformed());
    }
    let mut found = side.files().children(folder, cancel)?;
    if found.iter().any(|child| child.path.parent() != Some(&folder.path)) {
        return Err(malformed());
    }
    found.sort_by(|one, other| other.path.file_name().cmp(&one.path.file_name()));
    Ok(found)
}

fn malformed() -> ZoneError {
    ZoneError::Failed { kind: "malformed".to_owned() }
}

/// `placed` is at its path now, as `look` says it, and gives what `proof` holds. Every refusal, every other block and
/// every entry without its file is `Changed`; only a zone that is lost is said as itself. The bytes read are written to
/// the journal as a look that is the same or not, never as what they are.
pub(crate) fn stands(trace: &RunTrace, side: &Side, placed: &ZoneItem, proof: &Proof) -> Result<(), ZoneError> {
    // Where this is asked no cancel is looked at.
    let go_on = CancelToken::new();
    let gives = |item: &ZoneItem, hash| {
        first_bytes(side, item, &go_on).and_then(|now| {
            let same = now == hash;
            trace.step(|| TraceStep::new(TraceAct::Look("proof"), vec![item.path.clone()], TraceResult::Same { same }));
            if same { Ok(()) } else { Err(ZoneError::Changed) }
        })
    };
    let stands =
        listed(side, placed, &go_on).and_then(|now| match (now.kind, proof) {
            (EntryKind::File, Proof::File(hash)) => gives(&now, *hash),
            (EntryKind::Folder, Proof::NoFile { is_empty: true }) => Ok(()),
            // No byte tells where it is; one that lists nothing any more came without what was in it.
            (EntryKind::Folder, Proof::NoFile { is_empty: false }) => {
                if side.files().children(&now, &go_on)?.is_empty() { Err(ZoneError::Changed) } else { Ok(()) }
            }
            (EntryKind::Folder, Proof::Folder(inside, hash)) => {
                let file = side.files().look(&now.path.join(inside), &go_on)?;
                gives(&file.ok_or(ZoneError::NotFound)?, *hash)
            }
            _ => Err(ZoneError::Changed),
        });
    stands.map_err(lost_or_changed)
}

/// `placed` as the zone lists it now, under that very name: it finds a name in any case.
fn listed(side: &Side, placed: &ZoneItem, cancel: &CancelToken) -> Result<ZoneItem, ZoneError> {
    let now = side.files().look(&placed.path, cancel)?.ok_or(ZoneError::NotFound)?;
    // A folder's date changes with its content.
    let itself = match placed.kind {
        EntryKind::Folder => now.kind == EntryKind::Folder && side.files().same_place(placed, &now),
        _ => same_item(side, placed, &now),
    };
    if itself && is_named(&now, &placed.path) { Ok(now) } else { Err(ZoneError::Changed) }
}

fn is_named(item: &ZoneItem, path: &Path) -> bool {
    item.path.as_path() == path
}

fn lost_or_changed(error: ZoneError) -> ZoneError {
    match error {
        ZoneError::Silent | ZoneError::Gone | ZoneError::Busy | ZoneError::Locked => error,
        _ => ZoneError::Changed,
    }
}

#[cfg(test)]
mod tests;
