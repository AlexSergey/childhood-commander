//! The bytes of a phone's files, never a part of one for the whole.

use std::io::Read;

use commander_core::{CancelToken, ZoneError, ZoneFiles, ZoneItem};
use commander_testing::{Ability, FakePhone, Fault, Leftover, Node, PhoneOperation as Op, phone_byte};

use super::{children, failed, file_calls, info, look, part, phone};
use crate::support::{ONE, Watched, plugged};

const FIRST: u32 = 64 * 1024;
const BLOCK: u32 = 4 * 1024 * 1024;

/// The bytes of the file that got `handle` first.
fn bytes_of(handle: u32, length: u32) -> Vec<u8> {
    (0..length.into()).map(|offset| phone_byte("One", handle, offset)).collect()
}

/// A phone with the abilities `partly`, or that gives a file only whole.
fn reading(phone: FakePhone, partly: bool) -> FakePhone {
    if partly { phone } else { phone.without(Ability::PartialReads) }
}

fn read_operation(partly: bool) -> Op {
    if partly { Op::GetPartialObject64 } else { Op::GetObject }
}

/// All the bytes of `item`.
fn read(files: &dyn ZoneFiles, item: &ZoneItem) -> Result<Vec<u8>, ZoneError> {
    let token = CancelToken::new();
    let mut bytes = Vec::new();
    let read = files.open(item, &token)?.read_to_end(&mut bytes);
    read.map(|_| bytes).map_err(|error| ZoneError::of(&error))
}

/// The answer to the next reads, over and over.
#[track_caller]
fn assert_fails_for_good(reader: &mut dyn Read, expected: &ZoneError) {
    for _ in 0..2 {
        let error = reader.read_to_end(&mut Vec::new()).unwrap_err();
        assert_eq!(ZoneError::of(&error), *expected);
    }
}

/// A run on the zone `ONE` of `phone`, and the item at `path`, nothing asked since.
fn run(phone: &FakePhone, path: &str) -> (Watched, std::sync::Arc<dyn ZoneFiles>, ZoneItem) {
    let watched = plugged(phone);
    let files = watched.files(ONE);
    let item = look(&*files, path);
    phone.forget_calls();
    (watched, files, item)
}

mod negative {
    use commander_core::{ZoneKey, Zones};
    use commander_testing::FakeUsbBus;

    use super::*;

    #[test]
    fn a_file_that_shrank_fails_and_is_never_whole() {
        for (left, nth) in [(70_000, 2), (u64::from(FIRST), 2), (5, 1)] {
            let phone = phone(&[Node::File("a.bin", 200_000)]).ignoring_case();
            let (watched, files, item) = run(&phone, "/a.bin");
            // The new one takes the old one's place on such a storage.
            phone.when(Op::GetPartialObject64, nth, move |phone| {
                phone.add_on_phone("Internal", Node::File("A.bin", left));
            });

            assert_eq!(read(&*files, &item), Err(ZoneError::Changed), "{left}");
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_file_that_shrank_fails_on_a_phone_that_gives_small_parts_too() {
        // To the end of a part, and to its middle; as the first part is asked, and a later one.
        for (left, nth) in [(50_000, 1), (50_000, 2), (60_000, 2), (0, 1), (70_000, 3)] {
            let phone = phone(&[Node::File("a.bin", 200_000)]).ignoring_case().giving_at_most(50_000);
            let (watched, files, item) = run(&phone, "/a.bin");
            phone.when(Op::GetPartialObject64, nth, move |phone| {
                phone.add_on_phone("Internal", Node::File("A.bin", left));
            });

            assert_eq!(read(&*files, &item), Err(ZoneError::Changed), "{left}, {nth}");
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_file_read_whole_that_is_shorter_or_longer_fails() {
        for now in [0, 5, 199_999, 200_001, 9_000_000] {
            let phone = reading(phone(&[Node::File("a.bin", 200_000)]).ignoring_case(), false);
            let (watched, files, item) = run(&phone, "/a.bin");
            phone.when(Op::GetObject, 1, move |phone| phone.add_on_phone("Internal", Node::File("A.bin", now)));

            assert_eq!(read(&*files, &item), Err(ZoneError::Changed), "{now}");
            look(&*files, "/a.bin");
            assert_eq!(watched.bus.opened(&phone), 1, "the session goes on");
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn data_cut_short_is_never_a_whole_file() {
        for partly in [true, false] {
            for bytes in [0, 3, 1000] {
                let phone = reading(phone(&[Node::File("a.bin", 50_000)]), partly);
                let (watched, files, item) = run(&phone, "/a.bin");
                phone.fail(Fault::Ends { operation: read_operation(partly), bytes });

                assert_eq!(read(&*files, &item), Err(ZoneError::Silent), "{bytes}, partly: {partly}");
                drop(files);
                watched.end(&[&phone]);
            }
        }
    }

    #[test]
    fn a_refused_read_says_why() {
        for partly in [true, false] {
            for (code, expected) in
                [(0x200F, ZoneError::PermissionDenied), (0x2009, ZoneError::NotFound), (0x2002, failed("mtp-2002"))]
            {
                let phone = reading(phone(&[Node::File("a.bin", 50_000)]), partly);
                let (watched, files, item) = run(&phone, "/a.bin");
                phone.fail(Fault::Refuse { operation: read_operation(partly), code });

                assert_eq!(read(&*files, &item), Err(expected), "{code:#06x}, partly: {partly}");
                assert_eq!(read(&*files, &item).map(|bytes| bytes.len()), Ok(50_000), "the session goes on");
                drop(files);
                watched.end(&[&phone]);
            }
        }
    }

    #[test]
    fn a_replug_between_two_blocks_is_changed() {
        for keeps in [false, true] {
            let phone = phone(&[Node::File("a.bin", 200_000)]);
            let (mut watched, files, item) = run(&phone, "/a.bin");
            let token = CancelToken::new();
            let mut reader = files.open(&item, &token).unwrap();
            reader.read_exact(&mut vec![0; FIRST as usize]).unwrap();
            if keeps {
                phone.keeping_handles();
            }
            watched.bus.unplug(&phone);
            watched.until_empty();
            watched.bus.plug(&phone);
            watched.until_named(&[ONE]);
            phone.forget_calls();

            assert_fails_for_good(&mut *reader, &ZoneError::Changed);

            assert_eq!(file_calls(&phone), [], "another file may have the number");
            drop(reader);
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn an_unplug_between_two_blocks_is_gone() {
        for partly in [true, false] {
            let phone = reading(phone(&[Node::File("a.bin", 20_000_000)]), partly);
            let (watched, files, item) = run(&phone, "/a.bin");
            let token = CancelToken::new();
            let mut reader = files.open(&item, &token).unwrap();
            reader.read_exact(&mut [0; 10]).unwrap();

            watched.bus.unplug(&phone);

            assert_fails_for_good(&mut *reader, &ZoneError::Gone);
            drop(reader);
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn an_unplug_within_a_block_is_gone() {
        for partly in [true, false] {
            for phone in
                [phone(&[Node::File("a.bin", 50_000)]), phone(&[Node::File("a.bin", 50_000)]).leaving_as_failed()]
            {
                let phone = reading(phone, partly);
                let (watched, files, item) = run(&phone, "/a.bin");
                phone.fail(Fault::UnplugAfter { operation: read_operation(partly), bytes: 1000 });

                assert_eq!(read(&*files, &item), Err(ZoneError::Gone), "partly: {partly}");
                drop(files);
                watched.end(&[&phone]);
            }
        }
    }

    #[test]
    fn a_cancel_stops_before_the_next_block() {
        for partly in [true, false] {
            let phone = reading(phone(&[Node::File("a.bin", 20_000_000)]), partly);
            let (watched, files, item) = run(&phone, "/a.bin");
            let token = CancelToken::new();
            let mut reader = files.open(&item, &token).unwrap();
            let read = reader.read(&mut vec![0; BLOCK as usize]).unwrap();
            assert!(read > 0);

            token.cancel();

            assert_fails_for_good(&mut *reader, &ZoneError::Cancelled);
            let asked = if partly { part(1, 0, FIRST) } else { (Op::GetObject, vec![1]) };
            assert_eq!(file_calls(&phone), [info(1), asked]);
            // The phone is free though the reader is still there.
            look(&*files, "/a.bin");
            assert_eq!(watched.bus.opened(&phone), 1);
            drop(reader);
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_reading_thread_that_ends_early_is_never_a_whole_file() {
        let phone = reading(phone(&[Node::File("a.bin", 50_000)]), false);
        let (watched, files, item) = run(&phone, "/a.bin");
        // In the thread, in the middle of its question.
        phone.when(Op::GetObject, 1, |_| std::panic::resume_unwind(Box::new("on purpose")));

        assert_eq!(read(&*files, &item), Err(failed("reading-ended-early")));
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_reader_dropped_early_leaves_the_session_usable() {
        for partly in [true, false] {
            for wanted in [0, 10, 1_000_000] {
                let phone = reading(phone(&[Node::File("a.bin", 20_000_000)]), partly);
                let (watched, files, item) = run(&phone, "/a.bin");
                let token = CancelToken::new();
                let mut reader = files.open(&item, &token).unwrap();
                reader.read_exact(&mut vec![0; wanted]).unwrap();

                drop(reader);

                assert_eq!(look(&*files, "/a.bin"), item);
                assert_eq!(watched.bus.opened(&phone), 1, "partly: {partly}, {wanted}");
                drop(files);
                watched.end(&[&phone]);
            }
        }
    }

    #[test]
    fn nothing_waits_for_a_file_of_its_own_run_that_is_read_whole() {
        let phone = reading(phone(&[Node::File("a.bin", 20_000_000)]), false);
        let (watched, files, item) = run(&phone, "/a.bin");
        let token = CancelToken::new();
        let mut reader = files.open(&item, &token).unwrap();
        reader.read_exact(&mut [0; 10]).unwrap();

        let said = files.look("/a.bin".as_ref(), &CancelToken::new());

        assert_eq!(said, Err(failed("a-file-is-being-read")), "the one who asks may be who has to read on");
        drop(reader);
        assert_eq!(look(&*files, "/a.bin"), item);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_locked_phone_has_no_files() {
        let phone = FakePhone::new("One").with_storage("Internal", 1, 2, &[]).locked();
        let mut watched = Watched::new(&FakeUsbBus::new());
        watched.bus.plug(&phone);
        let zones = watched.until_named(&["One"]);

        assert!(watched.zones().files(&zones[0].key).is_none());
        assert!(watched.zones().files(&ZoneKey::new("phone:0000000000000000")).is_none());
        watched.end(&[&phone]);
    }

    #[test]
    fn the_files_of_a_phone_that_left_are_gone() {
        let phone = phone(&[Node::File("a.bin", 3)]);
        let (mut watched, files, item) = run(&phone, "/a.bin");
        let another = watched.files(ONE);
        watched.bus.unplug(&phone);
        watched.until_empty();

        for files in [files, another] {
            assert_eq!(files.facts().err(), Some(ZoneError::Gone));
            assert_eq!(files.look("/a.bin".as_ref(), &CancelToken::new()), Err(ZoneError::Gone));
            assert_eq!(read(&*files, &item), Err(ZoneError::Gone));
        }
        watched.end(&[&phone]);
    }

    #[test]
    fn a_file_of_unknown_size_is_not_opened() {
        let phone = phone(&[Node::File("film.mp4", 5 << 30)]).without(Ability::PropertyValues);
        let (watched, files, item) = run(&phone, "/film.mp4");

        assert_eq!(read(&*files, &item), Err(ZoneError::Unsupported));

        assert_eq!(file_calls(&phone), [info(1), (Op::GetPropertyValue, vec![1, 0xDC04])], "nothing is read");
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_folder_is_not_opened() {
        let phone = phone(&[Node::Folder("x")]);
        let (watched, files, item) = run(&phone, "/x");

        assert_eq!(read(&*files, &item), Err(ZoneError::Changed));
        assert_eq!(file_calls(&phone), []);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn an_entry_of_0_bytes_without_its_file_is_not_opened() {
        for partly in [true, false] {
            let phone = phone(&[Node::File("a.jpg", 3)])
                .ignoring_case()
                .with_second_entry("Internal/a.jpg", "A.jpg")
                .with_leftover(Leftover::Refused);
            phone.remove_on_phone("Internal/a.jpg");
            let phone = reading(phone, partly);
            let (watched, files, item) = run(&phone, "/A.jpg");
            assert_eq!(item.size.get(), 0);

            assert_eq!(read(&*files, &item), Err(failed("mtp-2002")), "partly: {partly}");
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn an_empty_file_that_gives_a_byte_is_changed() {
        for partly in [true, false] {
            let phone = reading(phone(&[Node::File("a.jpg", 0)]).ignoring_case(), partly);
            let (watched, files, item) = run(&phone, "/a.jpg");
            phone.when(read_operation(partly), 1, |phone| phone.add_on_phone("Internal", Node::File("A.jpg", 3)));

            assert_eq!(read(&*files, &item), Err(ZoneError::Changed), "partly: {partly}");
            drop(files);
            watched.end(&[&phone]);
        }
    }
}

mod positive {
    use commander_core::{ByteSize, CaseRule, DestinationLimits, Placing};

    use super::*;

    #[test]
    fn a_phone_may_give_less_than_it_is_asked_for() {
        let phone = phone(&[Node::File("a.bin", 200_000)]).giving_at_most(50_000);
        let (watched, files, item) = run(&phone, "/a.bin");

        assert_eq!(read(&*files, &item), Ok(bytes_of(1, 200_000)));

        // The rest of what was asked for, again and again; nothing past the last byte.
        let asked: Vec<_> = phone.calls().into_iter().filter(|call| call.operation == Op::GetPartialObject64).collect();
        let parts: Vec<_> = asked.iter().map(|call| (call.parameters[1], call.parameters[3])).collect();
        assert_eq!(
            parts,
            [(0, FIRST), (50_000, FIRST - 50_000), (FIRST, 134_464), (115_536, 84_464), (165_536, 34_464)]
        );
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn an_empty_file_is_opened_by_one_read() {
        for partly in [true, false] {
            let phone = reading(phone(&[Node::File("a.jpg", 0)]), partly);
            let (watched, files, item) = run(&phone, "/a.jpg");

            assert_eq!(read(&*files, &item), Ok(Vec::new()));

            let asked = if partly { part(1, 0, 1) } else { (Op::GetObject, vec![1]) };
            assert_eq!(file_calls(&phone), [info(1), asked]);
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn reads_64_kibibytes_then_blocks_of_4_mebibytes() {
        for (size, blocks) in [
            (1, vec![1]),
            (FIRST, vec![FIRST]),
            (FIRST + 1, vec![FIRST, 1]),
            (FIRST + BLOCK + 5, vec![FIRST, BLOCK, 5]),
        ] {
            let phone = phone(&[Node::File("a.bin", size.into())]);
            let (watched, files, item) = run(&phone, "/a.bin");

            assert!(read(&*files, &item) == Ok(bytes_of(1, size)), "{size}");

            let mut offset = 0;
            let asked = blocks.into_iter().map(|length| {
                offset += length;
                part(1, offset - length, length)
            });
            let expected: Vec<_> = std::iter::once(info(1)).chain(asked).collect();
            assert_eq!(file_calls(&phone), expected, "{size}");
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn a_reader_dropped_after_its_first_bytes_asked_for_no_more() {
        let phone = phone(&[Node::File("a.bin", 20_000_000)]);
        let (watched, files, item) = run(&phone, "/a.bin");
        let token = CancelToken::new();
        let mut bytes = Vec::new();

        files.open(&item, &token).unwrap().take(FIRST.into()).read_to_end(&mut bytes).unwrap();

        assert_eq!((bytes.len(), bytes == bytes_of(1, FIRST)), (FIRST as usize, true));
        assert_eq!(file_calls(&phone), [info(1), part(1, 0, FIRST)]);
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn reads_whole_without_the_partial_read() {
        for size in [1, FIRST, 512 * 1024, 2_000_000] {
            let phone = reading(phone(&[Node::File("a.bin", size.into())]), false);
            let (watched, files, item) = run(&phone, "/a.bin");

            assert!(read(&*files, &item) == Ok(bytes_of(1, size)), "{size}");

            assert_eq!(file_calls(&phone), [info(1), (Op::GetObject, vec![1])]);
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn looks_up_a_path_by_the_phones_rule_of_names() {
        let phone = phone(&[Node::File("DCIM/Camera/a.jpg", 5), Node::File("DCIM/Camera/A.jpg", 7)]);
        let watched = plugged(&phone);
        let files = watched.files(ONE);
        let path = |path: &str| look(&*files, path).path;

        assert_eq!(path("/dcim/CAMERA/A.jpg").to_str(), Some("/DCIM/Camera/A.jpg"), "the exact one, as it is listed");
        assert_eq!(path("/dcim/camera/A.JPG").to_str(), Some("/DCIM/Camera/a.jpg"), "else the lowest handle");
        let root = look(&*files, "/");
        let names: Vec<_> = children(&*files, &root).unwrap().into_iter().map(|item| item.path).collect();
        assert_eq!((root.path.to_str(), names), (Some("/"), vec!["/DCIM".into()]));
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn a_phone_that_says_no_storage_in_its_infos_is_read() {
        let phone = phone(&[Node::File("x/a.jpg", 5)]).without_storages_in_infos();
        let (watched, files, item) = run(&phone, "/x/a.jpg");

        assert_eq!(read(&*files, &item), Ok(bytes_of(2, 5)));
        drop(files);
        watched.end(&[&phone]);
    }

    #[test]
    fn the_facts_follow_the_abilities() {
        type Change = fn(&mut commander_core::ZoneFacts);
        let cases: [(Option<Ability>, Change); 8] = [
            (None, |_| {}),
            (Some(Ability::Rename), |facts| facts.placing = Placing::Direct),
            (Some(Ability::Move), |facts| facts.moves = false),
            (Some(Ability::Send), |facts| facts.read_only = true),
            (Some(Ability::Delete), |facts| facts.read_only = true),
            (Some(Ability::PropertyValues), |facts| {
                facts.limits.max_file_size = Some(ByteSize::new((4 << 30) - 2));
            }),
            (Some(Ability::PartialReads), |facts| facts.copies_within = false),
            (Some(Ability::Edits), |facts| facts.copies_within = false),
        ];
        for (missing, change) in cases {
            let phone = FakePhone::new("One").with_storage("Internal", 100, 200, &[]);
            let phone = missing.into_iter().fold(phone, FakePhone::without);
            let watched = plugged(&phone);
            let key = watched.list()[0].key.as_str().to_owned();
            let files = watched.files(ONE);

            let facts = files.facts().unwrap();

            let mut expected = commander_core::ZoneFacts {
                device: key.strip_suffix(":00010001").map(str::to_owned),
                read_only: false,
                free: Some(ByteSize::new(100)),
                limits: DestinationLimits { max_file_size: None, ..facts.limits },
                placing: Placing::Rename,
                moves: true,
                copies_within: true,
                keeps_dates: None,
            };
            change(&mut expected);
            assert_eq!(facts, expected, "without {missing:?}");
            assert_eq!((facts.limits.name_max, facts.limits.case), (254, CaseRule::Insensitive));
            drop(files);
            watched.end(&[&phone]);
        }
    }

    #[test]
    fn two_storages_are_of_one_device() {
        let phone = phone(&[]).with_storage("Card", 1, 2, &[Node::File("a.jpg", 1)]);
        let watched = plugged(&phone);
        let device = |zone: &str| watched.files(zone).facts().unwrap().device;

        assert!(device(ONE).is_some() && device(ONE) == device("One — Card"));
        watched.end(&[&phone]);
    }
}
