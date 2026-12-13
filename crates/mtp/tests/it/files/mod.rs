//! The files of a phone as the operations use them, through `Zones::files`.

mod acts;
mod names;
mod reading;
mod within;
mod writing;

use commander_core::{CancelToken, ZoneError, ZoneFiles, ZoneItem};
use commander_testing::{FakePhone, Node, PhoneOperation as Op};

/// The phone `One` with one storage that holds `nodes`.
fn phone(nodes: &[Node<'_>]) -> FakePhone {
    FakePhone::new("One").with_storage("Internal", 1 << 33, 1 << 34, nodes)
}

/// Every question about the files since the calls were forgotten, with its parameters. Those about the storages are
/// left out: `commander-phones` asks them whenever it gets its turn.
fn file_calls(phone: &FakePhone) -> Vec<(Op, Vec<u32>)> {
    let calls = phone.calls().into_iter().map(|call| (call.operation, call.parameters));
    calls.filter(|(operation, _)| ![Op::GetStorageIds, Op::GetStorageInfo].contains(operation)).collect()
}

/// The storage `Internal`.
const INTERNAL: u32 = 0x0001_0001;
/// The storage's root, as a question for its handles names it.
const ROOT: u32 = u32::MAX;

fn info(handle: u32) -> (Op, Vec<u32>) {
    (Op::GetObjectInfo, vec![handle])
}

fn handles(folder: u32) -> (Op, Vec<u32>) {
    (Op::GetObjectHandles, vec![INTERNAL, 0, folder])
}

/// The one list of the names in `folder`.
fn names(folder: u32) -> (Op, Vec<u32>) {
    (Op::GetPropertyList, vec![folder, 0, 0xDC07, 0, 1])
}

/// `most` bytes of a file below 4 GiB from `offset` on.
fn part(handle: u32, offset: u32, most: u32) -> (Op, Vec<u32>) {
    (Op::GetPartialObject64, vec![handle, offset, 0, most])
}

/// The item at `path`, which is there.
#[track_caller]
fn look(files: &dyn ZoneFiles, path: &str) -> ZoneItem {
    files.look(path.as_ref(), &CancelToken::new()).unwrap().unwrap()
}

fn children(files: &dyn ZoneFiles, folder: &ZoneItem) -> Result<Vec<ZoneItem>, ZoneError> {
    files.children(folder, &CancelToken::new())
}

fn failed(kind: &str) -> ZoneError {
    ZoneError::Failed { kind: kind.to_owned() }
}
