use std::io::Read;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use commander_core::{CancelToken, ZoneFiles, Zones};
use commander_testing::{FakePhone, FakeUsbBus, Node, PhoneOperation as Op, phone_byte};

use super::{Partial, READ_BLOCK, Reader};
use crate::host::testing::rules;
use crate::zones::PhoneZones;

/// A guard against a hang, never a timing assumption.
const GUARD: Duration = Duration::from_secs(10);
const PAST: u64 = 1 << 32;

mod positive {
    use super::*;

    /// The last blocks alone: the whole file would take a minute.
    #[test]
    fn reads_past_4_gib_by_the_property() {
        let size = PAST + 5;
        let phone = FakePhone::new("One").with_storage("Internal", 1 << 33, 1 << 34, &[Node::File("film.mp4", size)]);
        let zones = PhoneZones::new(Arc::new(FakeUsbBus::new().with(&phone)), rules());
        let (call, calls) = mpsc::channel();
        zones.watch(Box::new(move || call.send(()).unwrap()));
        if zones.list().is_empty() {
            calls.recv_timeout(GUARD).unwrap();
        }
        let files = zones.phone_files(&zones.list()[0].key).unwrap();
        let token = CancelToken::new();
        let item = files.look("/film.mp4".as_ref(), &token).unwrap().unwrap();
        assert_eq!(item.size.get(), size);
        drop(files.open(&item, &token).unwrap());
        let held = files.held(&token).unwrap();
        let (epoch, handle) = (held.session().epoch(), held.handle_of(&item).unwrap().unwrap());
        phone.forget_calls();

        let at = PAST - 10 - u64::from(READ_BLOCK);
        let bytes = Box::new(Partial { files: &files, epoch, handle, size, at, cancel: &token });
        let mut read = Vec::new();
        Reader { bytes, block: Vec::new(), place: 0, failed: None }.read_to_end(&mut read).unwrap();

        let expected: Vec<u8> = (at..size).map(|offset| phone_byte("One", 1, offset)).collect();
        assert_eq!((read.len(), read == expected), (expected.len(), true));
        let asked: Vec<_> = phone.calls().into_iter().map(|call| (call.operation, call.parameters)).collect();
        let part = |low, most| (Op::GetPartialObject64, vec![1, low, 0, most]);
        assert_eq!(asked, [part(0xFFFF_FFF6 - READ_BLOCK, READ_BLOCK), part(0xFFFF_FFF6, 15)]);
        drop((held, files, zones));
        phone.assert_kept();
    }
}
