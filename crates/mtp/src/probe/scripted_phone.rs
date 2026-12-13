//! An invented phone for the probes' tests: every text it says holds `CANARY`.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use commander_core::{UsbError, UsbEvents};

use crate::codec::Encoder;
use crate::codes::{FORMAT_FOLDER, FORMAT_UNDEFINED, OK, Op};
use crate::container::ContainerKind;
use crate::session::scripted_link::{ScriptedLink, Transfer, answered, container};

pub(crate) const STORAGE: u32 = 0x0001_0001;
/// The size of its largest file, in the folder with the most entries.
pub(crate) const LARGEST: u32 = 3 * 1024 * 1024;

struct Object {
    handle: u32,
    /// `u32::MAX` for the root, as a question names it.
    parent: u32,
    name: &'static str,
    /// `None` is a folder.
    size: Option<u32>,
}

const OBJECTS: [Object; 7] = [
    Object { handle: 1, parent: u32::MAX, name: "CANARY-photos", size: None },
    Object { handle: 2, parent: u32::MAX, name: "CANARY-root.txt", size: Some(5) },
    Object { handle: 3, parent: 1, name: "CANARY-camera", size: None },
    Object { handle: 4, parent: 3, name: "CANARY-film.mp4", size: Some(LARGEST) },
    Object { handle: 5, parent: 3, name: "CANARY-a.jpg", size: Some(100) },
    Object { handle: 6, parent: 3, name: "CANARY-b.jpg", size: Some(0) },
    Object { handle: 7, parent: 3, name: "CANARY-c.jpg", size: Some(300) },
];

fn object(handle: u32) -> Option<&'static Object> {
    OBJECTS.iter().find(|object| object.handle == handle)
}

fn text(encoder: &mut Encoder, text: &str) {
    encoder.string(text).unwrap();
}

fn list(values: &[u32]) -> Vec<u8> {
    let mut encoder = Encoder::new();
    encoder.u32(u32::try_from(values.len()).unwrap());
    for value in values {
        encoder.u32(*value);
    }
    encoder.finish()
}

fn codes(encoder: &mut Encoder, values: &[u16]) {
    encoder.u32(u32::try_from(values.len()).unwrap());
    for value in values {
        encoder.u16(*value);
    }
}

/// Every operation of the client's, and one it does not know.
pub(crate) fn device_info() -> Vec<u8> {
    let mut encoder = Encoder::new();
    encoder.u16(100);
    encoder.u32(6);
    encoder.u16(100);
    text(&mut encoder, "CANARY.com: 1.0;");
    encoder.u16(0);
    let mut operations = Op::ALL.map(Op::code).to_vec();
    operations.push(0x1014);
    codes(&mut encoder, &operations);
    for _ in 0..4 {
        codes(&mut encoder, &[FORMAT_UNDEFINED]);
    }
    for said in ["maker CANARY", "model CANARY", "version CANARY", "serial CANARY"] {
        text(&mut encoder, said);
    }
    encoder.finish()
}

/// A storage filled to 75 %.
pub(crate) fn storage_info() -> Vec<u8> {
    let mut encoder = Encoder::new();
    for value in [4, 2, 0] {
        encoder.u16(value);
    }
    encoder.u64(1000);
    encoder.u64(250);
    encoder.u32(u32::MAX);
    text(&mut encoder, "storage CANARY");
    text(&mut encoder, "volume CANARY");
    encoder.finish()
}

fn object_info(object: &Object) -> Vec<u8> {
    let mut encoder = Encoder::new();
    encoder.u32(STORAGE);
    encoder.u16(if object.size.is_some() { FORMAT_UNDEFINED } else { FORMAT_FOLDER });
    encoder.u16(0);
    encoder.u32(object.size.unwrap_or(0));
    encoder.u16(0);
    for _ in 0..6 {
        encoder.u32(0);
    }
    encoder.u32(if object.parent == u32::MAX { 0 } else { object.parent });
    encoder.u16(0);
    encoder.u32(0);
    encoder.u32(0);
    text(&mut encoder, object.name);
    text(&mut encoder, "");
    text(&mut encoder, "20260102T030405 CANARY");
    text(&mut encoder, "CANARY");
    encoder.finish()
}

/// What one phone does its own way: `None` leaves the question to the ordinary phone.
type Oddity = Box<dyn FnMut(u16, u32, &[u32]) -> Option<Vec<Transfer>> + Send>;

fn children(parent: u32) -> Vec<u32> {
    OBJECTS.iter().filter(|object| object.parent == parent).map(|object| object.handle).collect()
}

/// The data of an answer and its first parameter; `None` is a refusal.
fn data(op: u16, params: &[u32], storages: &[u32]) -> Option<(Vec<u8>, u32)> {
    let param = |index: usize| params.get(index).copied().unwrap_or(0);
    let is = |operation: Op| operation.code() == op;
    let bytes = if is(Op::GetDeviceInfo) {
        device_info()
    } else if is(Op::GetStorageIds) {
        list(storages)
    } else if is(Op::GetStorageInfo) {
        storage_info()
    } else if is(Op::GetObjectHandles) {
        list(&children(param(2)))
    } else if is(Op::GetObjectInfo) {
        object_info(object(param(0))?)
    } else if is(Op::GetObjectPropList) {
        u32::try_from(children(param(0)).len()).unwrap().to_le_bytes().to_vec()
    } else if is(Op::GetObjectPropsSupported) {
        let mut encoder = Encoder::new();
        codes(&mut encoder, &[0xDC02, 0xDC04, 0xDC07]);
        encoder.finish()
    } else if is(Op::GetObject) {
        vec![7; usize::try_from(object(param(0))?.size?).unwrap()]
    } else if is(Op::GetPartialObject64) {
        let length = object(param(0))?.size?.saturating_sub(param(1)).min(param(3));
        return Some((vec![7; usize::try_from(length).unwrap()], length));
    } else {
        return None;
    };
    Some((bytes, 0))
}

/// A phone that shows `storages[n]` at the `n`th question for its storages, the last ones from then on.
pub(crate) fn phone(storages: Vec<Vec<u32>>) -> ScriptedLink {
    odd_phone(storages, Box::new(|_, _, _| None))
}

/// The same phone, but for what `oddity` answers in its place.
pub(crate) fn odd_phone(storages: Vec<Vec<u32>>, mut oddity: Oddity) -> ScriptedLink {
    let mut storages = VecDeque::from(storages);
    ScriptedLink::answering(512, move |op, transaction, params| {
        if let Some(transfers) = oddity(op, transaction, params) {
            return transfers;
        }
        if op == Op::OpenSession.code() || op == Op::CloseSession.code() {
            return vec![answered(OK, transaction, &[])];
        }
        let shown = storages.front().cloned().unwrap_or_default();
        if op == Op::GetStorageIds.code() && storages.len() > 1 {
            storages.pop_front();
        }
        match data(op, params, &shown) {
            None => vec![answered(0x2005, transaction, &[])],
            Some((bytes, param)) => vec![
                Transfer::Bytes(container(ContainerKind::Data, op, transaction, &bytes)),
                answered(OK, transaction, &[param]),
            ],
        }
    })
}

/// A time that moves only when something waits or is told to take its time.
#[derive(Clone, Debug, Default)]
pub(crate) struct TestTime(Arc<AtomicU64>);

impl TestTime {
    pub(crate) fn now(&self) -> Duration {
        Duration::from_millis(self.0.load(Ordering::Relaxed))
    }

    pub(crate) fn pass(&self, time: Duration) {
        self.0.fetch_add(u64::try_from(time.as_millis()).unwrap(), Ordering::Relaxed);
    }
}

/// The phone's events; a wait without one takes its whole limit.
pub(crate) struct ScriptedEvents {
    time: TestTime,
    events: VecDeque<Result<Vec<u8>, UsbError>>,
}

impl ScriptedEvents {
    pub(crate) fn new(time: &TestTime, events: Vec<Result<Vec<u8>, UsbError>>) -> Self {
        Self { time: time.clone(), events: events.into() }
    }
}

impl UsbEvents for ScriptedEvents {
    fn next(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, UsbError> {
        let Some(event) = self.events.pop_front() else {
            self.time.pass(limit);
            return Ok(None);
        };
        event.map(Some)
    }
}
