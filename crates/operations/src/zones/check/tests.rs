use std::path::Path;
use std::sync::Arc;

use commander_core::{EntryKind, Timestamp, ZoneKey, ZoneKind, ZonePlace};
use commander_testing::{MemoryZoneFiles, ZoneCallKind};

use super::*;

/// A zone in memory with these files, its name `name`.
fn side(name: &str, files: MemoryZoneFiles) -> Side {
    let place = ZonePlace { key: ZoneKey::new(name), kind: ZoneKind::Remote, name: name.to_owned() };
    Side::off_disk(place, Arc::new(files))
}

fn item(side: &Side) -> ZoneItem {
    side.files().look(Path::new("/a"), &CancelToken::new()).unwrap().unwrap()
}

/// `/a` of two zones compared; an error with the name of the zone it is of.
fn compared(from: MemoryZoneFiles, to: MemoryZoneFiles, cancel: &CancelToken) -> Result<bool, (ZoneError, String)> {
    let (from, to) = (side("from", from), side("to", to));
    let (source, written) = (item(&from), item(&to));
    same_content((&from, &source), (&to, &written), cancel).map_err(|(error, side)| (error, side.name().to_owned()))
}

fn zone(bytes: &[u8]) -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[("/a", bytes)])
}

/// Fails each read with the next of these.
struct Failing(Vec<io::Error>);

impl Read for Failing {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(self.0.remove(0))
    }
}

mod negative {
    use super::*;

    #[test]
    fn an_error_in_a_verify_is_of_the_side_it_came_from() {
        let gone = |files: MemoryZoneFiles| files.unplugged_at(ZoneCallKind::Open, 1);
        let token = CancelToken::new();

        assert_eq!(compared(gone(zone(b"1")), zone(b"1"), &token), Err((ZoneError::Gone, "from".to_owned())));
        assert_eq!(compared(zone(b"1"), gone(zone(b"1")), &token), Err((ZoneError::Gone, "to".to_owned())));
    }

    #[test]
    fn a_cancelled_verify_stops() {
        let (from, to) = (side("from", zone(b"1")), side("to", zone(b"1")));
        let (source, written) = (item(&from), item(&to));
        let token = CancelToken::new();
        token.cancel();

        let same = same_content((&from, &source), (&to, &written), &token);

        assert!(matches!(same, Err((ZoneError::Cancelled, _))));
    }

    #[test]
    fn a_reader_keeps_its_error_but_not_an_interruption() {
        let errors = vec![io::Error::from(ErrorKind::Interrupted), ZoneError::Silent.into_io()];
        let mut reader = Keeping::new(Box::new(Failing(errors)));

        assert!(reader.read(&mut [0]).is_err());
        assert_eq!(reader.failed(), None);
        assert!(reader.read(&mut [0]).is_err());
        assert_eq!(reader.failed(), Some(&ZoneError::Silent));
    }

    #[test]
    fn an_item_that_is_gone_or_another_is_not_still_there() {
        let token = CancelToken::new();
        let side = side("to", zone(b"1"));
        let there = item(&side);

        let elsewhere = ZoneItem { path: "/b".into(), ..there.clone() };
        assert_eq!(still(&side, &elsewhere, &token), Err(ZoneError::NotFound));
        let longer = ZoneItem { size: commander_core::ByteSize::new(2), ..there };
        assert_eq!(still(&side, &longer, &token), Err(ZoneError::Changed));
    }

    #[test]
    fn a_lock_put_on_after_the_answer_is_another_question() {
        let there = item(&side("to", zone(b"1")));
        let locked = ZoneItem { protected: Some(commander_core::Why::Locked), ..there.clone() };

        assert!(untouched(&there, &locked));
        assert!(!answered_about(&there, &locked));
    }
}

mod positive {
    use super::*;

    /// Its date changes with its content, so it tells nothing of the folder itself.
    #[test]
    fn a_folder_with_another_date_is_the_same_folder_and_a_file_is_not() {
        let file = item(&side("to", zone(b"1")));
        let dated = |item: &ZoneItem| ZoneItem { modified: Some(Timestamp::from_secs(5)), ..item.clone() };
        let folder = ZoneItem { kind: EntryKind::Folder, ..file.clone() };

        assert!(untouched(&folder, &dated(&folder)));
        assert!(!untouched(&file, &dated(&file)));
    }

    #[test]
    fn the_same_bytes_are_the_same_and_others_are_not() {
        let token = CancelToken::new();

        assert_eq!(compared(zone(b"123"), zone(b"123"), &token), Ok(true));
        assert_eq!(compared(zone(b"123"), zone(b"124"), &token), Ok(false));
    }
}
