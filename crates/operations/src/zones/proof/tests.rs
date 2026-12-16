use std::path::Path;
use std::sync::Arc;

use commander_core::{FIRST_BYTES, ItemId, ZoneKey, ZoneKind, ZonePlace};
use commander_testing::{
    LeftoverActs, MemoryNode, MemoryZoneFiles, ZoneCall, ZoneCallKind, move_item, remove_item, rename_item,
};

use super::*;

const FIRST: usize = 64 * 1024;

/// A side on these files, and the files.
fn side(files: MemoryZoneFiles) -> (Side, Arc<MemoryZoneFiles>) {
    let place = ZonePlace { key: ZoneKey::new("zone"), kind: ZoneKind::Remote, name: "zone".to_owned() };
    let files = Arc::new(files);
    (Side::off_disk(place, Arc::<MemoryZoneFiles>::clone(&files)), files)
}

fn item(side: &Side, path: &str) -> ZoneItem {
    side.files().look(Path::new(path), &CancelToken::new()).unwrap().unwrap()
}

fn proof(side: &Side, path: &str) -> Result<Proof, ZoneError> {
    proof_of(side, &item(side, path), &CancelToken::new())
}

fn file(bytes: &[u8]) -> MemoryNode {
    MemoryNode::File { bytes: bytes.to_vec(), modified: None, protected: None }
}

fn no_file() -> ZoneError {
    ZoneError::Failed { kind: "no-file".to_owned() }
}

mod negative {
    use super::*;

    #[test]
    fn an_entry_without_its_file_gives_no_proof() {
        let rows = [
            (&b"abc"[..], LeftoverActs::Refused, no_file()),
            (b"abc", LeftoverActs::Done, ZoneError::Changed),
            (b"", LeftoverActs::Refused, no_file()),
        ];
        for (bytes, acts, error) in rows {
            let (side, files) =
                side(MemoryZoneFiles::new(&[]).with_leftover("/a", file(bytes)).with_leftover_acts(acts));

            assert_eq!(proof(&side, "/a"), Err(error), "{acts:?}");
            // It may say what it likes of itself: nothing stands there.
            let there = item(&side, "/a");
            assert_eq!(
                stands(&RunTrace::off(), &side, &there, &Proof::File(blake3::hash(bytes))),
                Err(ZoneError::Changed)
            );
            files.assert_kept();
        }
    }

    #[test]
    fn a_folder_of_which_no_file_can_be_read_gives_no_proof() {
        let (side, files) = side(
            MemoryZoneFiles::new(&[])
                .with_leftover("/d/a", file(b"abc"))
                .with_leftover("/d/e/b", file(b"abc"))
                .failing_at(ZoneCallKind::Open, 2, ZoneError::PermissionDenied),
        );

        // The last one's error, not `None`: that would say that there was nothing to read.
        assert_eq!(proof(&side, "/d"), Err(ZoneError::PermissionDenied));
        assert_eq!(files.reads(), ["/d/a", "/d/e/b"].map(PathBuf::from));
        files.assert_kept();
    }

    #[test]
    fn an_empty_file_beside_one_without_its_bytes_proves_no_folder() {
        for (acts, error) in [(LeftoverActs::Refused, no_file()), (LeftoverActs::Done, ZoneError::Changed)] {
            let (side, files) = side(
                MemoryZoneFiles::new(&[("/d/.nomedia", b"")])
                    .with_leftover("/d/a", file(b"abc"))
                    .with_leftover_acts(acts),
            );

            assert_eq!(proof(&side, "/d"), Err(error), "{acts:?}");
            files.assert_kept();
        }
    }

    #[test]
    fn a_folder_that_cannot_be_listed_gives_no_proof() {
        let (side, files) = side(
            MemoryZoneFiles::new(&[]).with_node("/d", MemoryNode::Folder).failing(ZoneCallKind::Children, no_file()),
        );

        assert_eq!(proof(&side, "/d"), Err(no_file()));
        files.assert_kept();
    }

    #[test]
    fn a_zone_lost_in_a_folder_is_asked_for_no_other_file() {
        for error in [ZoneError::Gone, ZoneError::Silent, ZoneError::Cancelled] {
            let files = MemoryZoneFiles::new(&[("/d/a", b"1"), ("/d/b", b"2")]);
            let (side, files) = side(files.failing(ZoneCallKind::Open, error.clone()));

            assert_eq!(proof(&side, "/d"), Err(error));
            assert_eq!(files.reads(), [PathBuf::from("/d/a")]);
            files.assert_kept();
        }
    }

    #[test]
    fn other_first_bytes_do_not_stand() {
        let (side, files) = side(MemoryZoneFiles::new(&[("/a", b"abc"), ("/d/a", b"abc")]));
        let (of_file, of_folder) = (proof(&side, "/a").unwrap(), proof(&side, "/d").unwrap());
        files.write_over("/a", file(b"abX"));
        files.write_over("/d/a", file(b"abX"));

        assert_eq!(stands(&RunTrace::off(), &side, &item(&side, "/a"), &of_file), Err(ZoneError::Changed));
        assert_eq!(stands(&RunTrace::off(), &side, &item(&side, "/d"), &of_folder), Err(ZoneError::Changed));
        // A proof of the other kind proves nothing either.
        assert_eq!(stands(&RunTrace::off(), &side, &item(&side, "/d"), &of_file), Err(ZoneError::Changed));
        assert_eq!(
            stands(&RunTrace::off(), &side, &item(&side, "/a"), &Proof::NoFile { is_empty: true }),
            Err(ZoneError::Changed)
        );
        files.assert_kept();
    }

    #[test]
    fn a_file_that_went_does_not_stand() {
        let (side, files) = side(MemoryZoneFiles::new(&[("/a", b"abc")]).with_leftover_acts(LeftoverActs::Done));
        let (there, proof) = (item(&side, "/a"), proof(&side, "/a").unwrap());
        files.lose_file("/a");

        assert_eq!(stands(&RunTrace::off(), &side, &there, &proof), Err(ZoneError::Changed));
        files.assert_kept();
    }

    #[test]
    fn an_item_listed_elsewhere_does_not_stand() {
        // By another name, by another case of it, as another item, and nowhere.
        let (side, files) = side(MemoryZoneFiles::new(&[("/a", b"abc"), ("/b", b"abc")]).ignoring_case());
        let (a, proof) = (item(&side, "/a"), proof(&side, "/a").unwrap());
        let b = item(&side, "/b");

        for placed in [
            ZoneItem { path: "/A".into(), ..a.clone() },
            ZoneItem { path: "/b".into(), id: ItemId::new("other"), size: commander_core::ByteSize::new(4), ..b },
            ZoneItem { path: "/c".into(), ..a },
        ] {
            assert_eq!(stands(&RunTrace::off(), &side, &placed, &proof), Err(ZoneError::Changed), "{placed:?}");
        }
        files.assert_kept();
    }

    #[test]
    fn a_folder_that_moved_in_the_list_alone_does_not_stand() {
        for acts in [LeftoverActs::Refused, LeftoverActs::Done] {
            let (side, files) = side(
                MemoryZoneFiles::new(&[("/d/a", b"abc")])
                    .with_node("/to", MemoryNode::Folder)
                    .with_facts(|facts| facts.moves = true)
                    .with_leftover_acts(acts)
                    .changing_the_list_alone(ZoneCallKind::MoveTo, 1),
            );
            let proof = proof(&side, "/d").unwrap();

            let moved = move_item(&*files, &item(&side, "/d"), &item(&side, "/to")).unwrap();

            assert_eq!(stands(&RunTrace::off(), &side, &moved, &proof), Err(ZoneError::Changed), "{acts:?}");
            files.assert_kept();
        }
    }

    #[test]
    fn a_folder_that_lists_nothing_any_more_does_not_stand() {
        // It held no file, so only its list tells that what was in it is elsewhere.
        let (side, files) = side(MemoryZoneFiles::new(&[]).with_node("/d/e", MemoryNode::Folder));
        let proof = proof(&side, "/d").unwrap();
        remove_item(&*files, &item(&side, "/d/e")).unwrap();

        assert_eq!(stands(&RunTrace::off(), &side, &item(&side, "/d"), &proof), Err(ZoneError::Changed));
    }

    /// What `stands` says of an error of the zone. A `match` without a wildcard: a new error does not compile
    /// until it has its word here.
    fn said(error: &ZoneError) -> ZoneError {
        match error {
            ZoneError::Gone | ZoneError::Silent | ZoneError::Busy | ZoneError::Locked => error.clone(),
            ZoneError::Cancelled
            | ZoneError::Unconfirmed
            | ZoneError::NotFound
            | ZoneError::Changed
            | ZoneError::Exists
            | ZoneError::NotEmpty
            | ZoneError::NoSpace
            | ZoneError::TooLarge
            | ZoneError::PermissionDenied
            | ZoneError::Unsupported
            | ZoneError::OnlySaid
            | ZoneError::LeftEmpty { .. }
            | ZoneError::LeftAside { .. }
            | ZoneError::SidecarOf { .. }
            | ZoneError::BesideSidecar { .. }
            | ZoneError::Failed { .. } => ZoneError::Changed,
        }
    }

    #[test]
    fn every_refusal_is_changed_and_a_lost_zone_is_itself() {
        for error in crate::zones::run::tests::every_error() {
            for kind in [ZoneCallKind::Look, ZoneCallKind::Open] {
                // The test looks and opens once itself.
                let files = MemoryZoneFiles::new(&[("/a", b"abc")]).failing_at(kind, 2, error.clone());
                let (side, files) = side(files);
                let there = item(&side, "/a");
                let proof = proof_of(&side, &there, &CancelToken::new()).unwrap();

                assert_eq!(stands(&RunTrace::off(), &side, &there, &proof), Err(said(&error)), "{kind:?}");
                files.assert_kept();
            }
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn an_item_stands_after_its_rename() {
        let (side, files) = side(MemoryZoneFiles::new(&[("/a", b"abc"), ("/d/e/f", b"def")]).ignoring_case());
        for (path, name) in [("/a", "b"), ("/b", "B"), ("/d", "g")] {
            let proof = proof(&side, path).unwrap();

            let renamed = rename_item(&*files, &item(&side, path), name.as_ref()).unwrap();

            assert_eq!(stands(&RunTrace::off(), &side, &renamed, &proof), Ok(()), "{path}");
        }
        files.assert_kept();
    }

    #[test]
    fn a_folder_is_proved_by_its_first_readable_file() {
        let (side, files) =
            side(MemoryZoneFiles::new(&[("/d/b/c", b"abc"), ("/d/e", b"e")]).with_leftover("/d/a", file(b"lost")));

        let proof = proof(&side, "/d").unwrap();

        assert_eq!(proof, Proof::Folder("b/c".into(), blake3::hash(b"abc")));
        assert_eq!(files.reads(), ["/d/a", "/d/b/c"].map(PathBuf::from));
        // It is that file that has to be there, whatever else is.
        files.write_over("/d/e", file(b"other"));
        assert_eq!(stands(&RunTrace::off(), &side, &item(&side, "/d"), &proof), Ok(()));
        files.lose_file("/d/b/c");
        assert_eq!(stands(&RunTrace::off(), &side, &item(&side, "/d"), &proof), Err(ZoneError::Changed));
        files.assert_kept();
    }

    #[test]
    fn an_empty_file_proves_a_folder_that_has_no_other() {
        let empty = || MemoryZoneFiles::new(&[("/d/.nomedia", b""), ("/d/b", b"")]);
        let (with_a_byte, files) = side(empty().with_node("/d/e/f", file(b"f")));
        let found = proof(&with_a_byte, "/d").unwrap();
        assert_eq!(found, Proof::Folder("e/f".into(), blake3::hash(b"f")));
        files.assert_kept();

        let (side, files) = side(empty());
        let found = proof(&side, "/d").unwrap();
        assert_eq!(found, Proof::Folder(".nomedia".into(), blake3::hash(b"")));
        assert_eq!(files.reads(), [PathBuf::from("/d/.nomedia")]);
        assert_eq!(stands(&RunTrace::off(), &side, &item(&side, "/d"), &found), Ok(()));
        files.assert_kept();
    }

    #[test]
    fn a_folder_without_a_file_has_nothing_to_prove() {
        let (side, files) = side(MemoryZoneFiles::new(&[]).with_node("/d/e", MemoryNode::Folder));

        let proof = proof(&side, "/d").unwrap();

        assert_eq!(proof, Proof::NoFile { is_empty: false });
        assert_eq!(stands(&RunTrace::off(), &side, &item(&side, "/d"), &proof), Ok(()));
        let empty = self::proof(&side, "/d/e").unwrap();
        assert_eq!(empty, Proof::NoFile { is_empty: true });
        assert_eq!(stands(&RunTrace::off(), &side, &item(&side, "/d/e"), &empty), Ok(()));
        assert_eq!(files.reads(), Vec::<PathBuf>::new());
    }

    #[test]
    fn the_reader_of_a_copy_gives_the_same_proof() {
        assert_eq!(u64::try_from(FIRST), Ok(FIRST_BYTES));
        for length in [0, 1, FIRST - 1, FIRST, FIRST + 1, 3 * FIRST] {
            let bytes: Vec<u8> = (0..=250).cycle().take(length).collect();
            let expected = Proof::File(blake3::hash(&bytes[..length.min(FIRST)]));
            let (side, files) = side(MemoryZoneFiles::new(&[("/a", &bytes)]));
            let token = CancelToken::new();

            // Blocks that do not end where the first bytes do.
            let mut copied = Vec::new();
            let mut reader = Proving::new(side.files().open(&item(&side, "/a"), &token).unwrap());
            let mut block = vec![0; 1000];
            while let read @ 1.. = reader.read(&mut block).unwrap() {
                copied.extend_from_slice(&block[..read]);
            }

            assert_eq!(reader.proof(), expected, "{length}");
            assert_eq!(copied, bytes);
            assert_eq!(proof(&side, "/a"), Ok(expected), "{length}");
            assert_eq!(files.calls().iter().filter(|call| matches!(call, ZoneCall::Open(_))).count(), 2);
        }
    }
}
