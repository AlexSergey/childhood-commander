use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::Arc;

use commander_core::{CancelToken, ZoneKey, ZoneKind, ZonePlace};
use commander_testing::{LeftoverActs, MemoryNode, MemoryZoneFiles, ZoneCall, ZoneCallKind};

use super::*;
use crate::ZoneRule;
use crate::zones::proof::proof_of;
use crate::zones::run::tests::{every_error, with_run_over};

fn zone() -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[("/a", b"abc")])
}

fn changed_in_the_list_alone() -> MemoryZoneFiles {
    zone().changing_the_list_alone(ZoneCallKind::Rename, 1)
}

fn rename(from: &str, to: &str) -> ZoneCall {
    ZoneCall::Rename { from: from.into(), to: to.into() }
}

/// What becomes of `/a` renamed to `/b`, compared with what it gave before when `compared`.
fn renamed(files: &Arc<MemoryZoneFiles>, compared: bool) -> Renamed {
    over(files, ZoneRule::Only(Arc::new(|_| true)), compared).unwrap()
}

fn over(files: &Arc<MemoryZoneFiles>, rule: ZoneRule, compared: bool) -> Result<Renamed, ItemEnd> {
    from(files, "/a", rule, compared)
}

fn from(files: &Arc<MemoryZoneFiles>, path: &str, rule: ZoneRule, compared: bool) -> Result<Renamed, ItemEnd> {
    let place = ZonePlace { key: ZoneKey::new("zone"), kind: ZoneKind::Remote, name: "zone".to_owned() };
    let side = Side::off_disk(place, Arc::<MemoryZoneFiles>::clone(files));
    let item = side.files().look(Path::new(path), &CancelToken::new()).unwrap().unwrap();
    let proof = compared.then(|| proof_of(&side, &item, &CancelToken::new()).unwrap());
    with_run_over(rule, false, |run| {
        // Whatever is pressed: an item is never left between its two names.
        run.cancel.cancel();
        rename_proved(run, &side, &item, Path::new("/b"), proof.as_ref())
    })
}

fn listed(files: &MemoryZoneFiles) -> Vec<PathBuf> {
    let token = CancelToken::new();
    let root = commander_core::ZoneFiles::look(files, Path::new("/"), &token).unwrap().unwrap();
    let children = commander_core::ZoneFiles::children(files, &root, &token).unwrap();
    children.into_iter().map(|item| item.path).collect()
}

fn bytes_at(files: &MemoryZoneFiles, path: &str) -> Option<Vec<u8>> {
    match files.files().remove(Path::new(path))? {
        MemoryNode::File { bytes, .. } => Some(bytes),
        MemoryNode::Folder => None,
    }
}

mod negative {
    use super::*;

    /// What an act that was answered with `error` is. A `match` without a wildcard: a new error does not compile until
    /// it has its meaning here.
    fn meaning(error: ZoneError) -> Acted<()> {
        match error {
            ZoneError::Unconfirmed
            | ZoneError::Silent
            | ZoneError::Gone
            // Told by a question that may have been the one after the act.
            | ZoneError::Busy
            | ZoneError::Locked => Acted::Unknown(error),
            ZoneError::OnlySaid => Acted::OnlySaid,
            ZoneError::Cancelled
            | ZoneError::NotFound
            | ZoneError::Changed
            | ZoneError::Exists
            | ZoneError::NotEmpty
            | ZoneError::NoSpace
            | ZoneError::TooLarge
            | ZoneError::PermissionDenied
            | ZoneError::Unsupported
            | ZoneError::LeftEmpty { .. }
            | ZoneError::LeftAside { .. }
            | ZoneError::SidecarOf { .. }
            | ZoneError::BesideSidecar { .. }
            | ZoneError::Failed { .. } => Acted::Refused(error),
        }
    }

    #[test]
    fn what_an_answer_means() {
        for error in every_error() {
            assert_eq!(acted::<()>(Err(error.clone())), meaning(error));
        }
        assert_eq!(acted(Ok(1)), Acted::Done(1));
    }

    #[test]
    fn a_rename_not_proved_is_given_its_name_back_once() {
        for compared in [false, true] {
            let files = Arc::new(changed_in_the_list_alone().with_leftover_acts(LeftoverActs::Done));

            assert_eq!(renamed(&files, compared), Renamed::GivenBack);

            assert_eq!(files.acts(), [rename("/a", "/b"), rename("/b", "/a")]);
            assert_eq!(listed(&files), [PathBuf::from("/a")]);
            assert_eq!(bytes_at(&files, "/a").as_deref(), Some(&b"abc"[..]));
            files.assert_kept();
        }
    }

    #[test]
    fn a_rename_not_proved_that_cannot_be_taken_back_is_unproved() {
        let refused = Arc::new(changed_in_the_list_alone());
        let only_said = changed_in_the_list_alone().with_leftover_acts(LeftoverActs::Done).failing_at(
            ZoneCallKind::Rename,
            2,
            ZoneError::OnlySaid,
        );

        for files in [refused, Arc::new(only_said)] {
            assert_eq!(renamed(&files, true), Renamed::Unproved);

            assert_eq!(files.acts(), [rename("/a", "/b"), rename("/b", "/a")]);
            assert_eq!(listed(&files), [PathBuf::from("/b")]);
            // Where the disk has it, nothing may go.
            assert_eq!(bytes_at(&files, "/a").as_deref(), Some(&b"abc"[..]));
            files.assert_kept();
        }
    }

    #[test]
    fn a_zone_lost_while_the_name_is_given_back_is_unknown() {
        for files in [
            changed_in_the_list_alone().unplugged_at(ZoneCallKind::Rename, 2),
            changed_in_the_list_alone()
                .with_leftover_acts(LeftoverActs::Done)
                .losing_the_answer(ZoneCallKind::Rename, 2),
            // The look of the caller, the one before the rename, the proof's, the one before the way back.
            changed_in_the_list_alone().unplugged_at(ZoneCallKind::Look, 4),
        ] {
            let files = Arc::new(files);

            assert!(matches!(renamed(&files, true), Renamed::Unknown(ZoneError::Gone | ZoneError::Unconfirmed)));

            files.assert_kept();
        }
    }

    #[test]
    fn other_bytes_under_the_new_name_are_no_proof() {
        // Of the same size, and the list says the same of both: only who compares sees it.
        let files = Arc::new_cyclic(|files: &std::sync::Weak<MemoryZoneFiles>| {
            let files = std::sync::Weak::clone(files);
            let other = MemoryNode::File { bytes: b"abX".to_vec(), modified: None, protected: None };
            zone().watching(ZoneCallKind::Open, 2, move || files.upgrade().unwrap().write_over("/b", other.clone()))
        });

        // Nor are they under the old one, where it is listed again.
        assert_eq!(renamed(&files, true), Renamed::Unproved);

        assert_eq!(files.acts(), [rename("/a", "/b"), rename("/b", "/a")]);
        files.assert_kept();
    }

    #[test]
    fn a_way_back_is_read_before_it_is_believed() {
        let odd = || ZoneError::Failed { kind: "odd".to_owned() };
        // Renamed for real, its read refused once; then the way back changes the list alone.
        let refused = || zone().failing_at(ZoneCallKind::Open, 2, odd());

        let files = Arc::new(refused().changing_the_list_alone(ZoneCallKind::Rename, 2));
        assert_eq!(renamed(&files, true), Renamed::Unproved);
        assert_eq!(bytes_at(&files, "/b").as_deref(), Some(&b"abc"[..]));
        files.assert_kept();

        let files = Arc::new(refused().unplugged_at(ZoneCallKind::Open, 3));
        assert_eq!(renamed(&files, true), Renamed::Unknown(ZoneError::Gone));
        files.assert_kept();

        let files = Arc::new(refused());
        assert_eq!(renamed(&files, true), Renamed::GivenBack);
        assert_eq!(files.reads(), ["/a", "/b", "/a"].map(PathBuf::from));
        files.assert_kept();
    }

    #[test]
    fn a_file_moved_by_the_disk_alone_is_unproved() {
        let files = Arc::new(zone().changing_the_disk_alone(ZoneCallKind::Rename, 1));

        assert_eq!(renamed(&files, true), Renamed::Unproved);

        assert_eq!(files.acts(), [rename("/a", "/b")]);
        files.assert_kept();
    }

    #[test]
    fn a_zone_lost_before_the_rename_renamed_nothing() {
        for error in [ZoneError::Gone, ZoneError::Silent, ZoneError::Busy, ZoneError::Locked] {
            let files = Arc::new(zone().failing_at(ZoneCallKind::Look, 2, error.clone()));

            assert_eq!(renamed(&files, false), Renamed::NotDone(error));

            assert_eq!(files.acts(), []);
            files.assert_kept();
        }
    }

    #[test]
    fn a_zone_lost_in_the_rename_or_after_it_is_unknown() {
        let unplugged = zone().unplugged_at(ZoneCallKind::Rename, 1);
        let lost = zone().losing_the_answer(ZoneCallKind::Rename, 1);
        let mut rows = vec![(unplugged, ZoneError::Gone), (lost, ZoneError::Unconfirmed)];
        for error in [ZoneError::Gone, ZoneError::Silent, ZoneError::Busy, ZoneError::Locked] {
            rows.push((zone().failing_at(ZoneCallKind::Rename, 1, error.clone()), error.clone()));
            rows.push((zone().failing_at(ZoneCallKind::Look, 3, error.clone()), error.clone()));
            rows.push((zone().failing_at(ZoneCallKind::Open, 2, error.clone()), error));
        }
        for (files, error) in rows {
            let files = Arc::new(files);

            assert_eq!(renamed(&files, false), Renamed::Unknown(error));

            // Never sent again, nor taken back.
            assert_eq!(files.acts(), [rename("/a", "/b")]);
            files.assert_kept();
        }
    }

    #[test]
    fn a_rename_that_is_only_said_is_told_from_one_that_was_refused() {
        let files = Arc::new(zone().failing(ZoneCallKind::Rename, ZoneError::OnlySaid));

        assert_eq!(renamed(&files, false), Renamed::GivenBack);

        assert_eq!(files.reads(), ["/a", "/a"].map(PathBuf::from));
        files.assert_kept();
    }

    #[test]
    fn an_item_that_cannot_be_read_is_not_renamed() {
        let no_file = ZoneError::Failed { kind: "no-file".to_owned() };
        let lost = |acts| {
            let node = MemoryNode::File { bytes: b"abc".to_vec(), modified: None, protected: None };
            MemoryZoneFiles::new(&[]).with_leftover("/a", node).with_leftover_acts(acts)
        };
        let mut rows = vec![(lost(LeftoverActs::Refused), no_file), (lost(LeftoverActs::Done), ZoneError::Changed)];
        for error in [ZoneError::PermissionDenied, ZoneError::Gone, ZoneError::Silent] {
            rows.push((zone().failing(ZoneCallKind::Open, error.clone()), error));
        }
        for (files, error) in rows {
            let files = Arc::new(files);

            assert_eq!(renamed(&files, false), Renamed::NotDone(error));

            assert_eq!(files.acts(), []);
            files.assert_kept();
        }
    }

    #[test]
    fn an_item_without_its_own_name_is_not_given_one_back() {
        // Listed as `a (2)`, as another has exactly its name: sent back, it would be called so on the phone.
        let twin = MemoryNode::File { bytes: b"twin".to_vec(), modified: None, protected: None };
        let files = zone().with_twin("/a", "a (2)", twin).with_leftover_acts(LeftoverActs::Done);
        let files = Arc::new(files.changing_the_list_alone(ZoneCallKind::Rename, 1));

        let ended = from(&files, "/a (2)", ZoneRule::Only(Arc::new(|_| true)), false).unwrap();

        assert_eq!(ended, Renamed::Unproved);
        assert_eq!(files.acts(), [rename("/a (2)", "/b")]);
        files.assert_kept();
    }

    #[test]
    fn a_refused_rename_is_not_done() {
        let odd = ZoneError::Failed { kind: "odd".to_owned() };
        for (files, error) in [
            (zone().failing(ZoneCallKind::Rename, odd.clone()), odd),
            (MemoryZoneFiles::new(&[("/a", b"abc"), ("/b", b"his")]), ZoneError::Exists),
        ] {
            let files = Arc::new(files);

            assert_eq!(renamed(&files, false), Renamed::NotDone(error));

            assert_eq!(files.acts(), [rename("/a", "/b")]);
            assert_eq!(bytes_at(&files, "/a").as_deref(), Some(&b"abc"[..]));
            files.assert_kept();
        }
    }

    /// `zone`, where an app takes `/b` away right before the proof looks at it, and then does `after`.
    fn taken_away(after: impl Fn(&MemoryZoneFiles) + Send + Sync + 'static) -> Arc<MemoryZoneFiles> {
        Arc::new_cyclic(|files: &std::sync::Weak<MemoryZoneFiles>| {
            let files = std::sync::Weak::clone(files);
            zone().watching(ZoneCallKind::Look, 3, move || {
                let files = files.upgrade().unwrap();
                let there = commander_core::ZoneFiles::look(&*files, Path::new("/b"), &CancelToken::new());
                commander_testing::remove_item(&*files, &there.unwrap().unwrap()).unwrap();
                after(&files);
            })
        })
    }

    #[test]
    fn an_item_that_went_under_its_new_name_is_not_called_back_at_its_old_one() {
        let files = taken_away(|_| {});

        assert_eq!(renamed(&files, false), Renamed::Elsewhere);

        assert_eq!(files.acts(), [rename("/a", "/b"), ZoneCall::Remove("/b".into())]);
        files.assert_kept();
    }

    #[test]
    fn another_item_under_the_new_name_never_gets_the_old_one() {
        // Also one that says the same of itself: it is another entry.
        for bytes in [&b"his own"[..], b"his"] {
            let his = MemoryNode::File { bytes: bytes.to_vec(), modified: None, protected: None };
            let files = taken_away(move |files| files.write_over("/b", his.clone()));

            assert_eq!(renamed(&files, true), Renamed::Elsewhere);

            assert_eq!(files.acts(), [rename("/a", "/b"), ZoneCall::Remove("/b".into())]);
            assert_eq!(listed(&files), [PathBuf::from("/b")]);
            assert_eq!(bytes_at(&files, "/b").as_deref(), Some(bytes));
            files.assert_kept();
        }
    }

    #[test]
    fn an_item_written_to_before_its_way_back_stays_where_it_is() {
        // The look of the caller, the one before the rename, the proof's, the one before the way back.
        let files = Arc::new_cyclic(|files: &std::sync::Weak<MemoryZoneFiles>| {
            let files = std::sync::Weak::clone(files);
            let longer = MemoryNode::File { bytes: b"longer".to_vec(), modified: None, protected: None };
            changed_in_the_list_alone().watching(ZoneCallKind::Look, 4, move || {
                files.upgrade().unwrap().write_over("/b", longer.clone());
            })
        });

        assert_eq!(renamed(&files, true), Renamed::Unproved);

        assert_eq!(files.acts(), [rename("/a", "/b")]);
        files.assert_kept();
    }

    #[test]
    fn a_way_back_to_a_name_that_was_taken_meanwhile_replaces_nothing() {
        let his = MemoryNode::File { bytes: b"his".to_vec(), modified: None, protected: None };
        let files = Arc::new_cyclic(|files: &std::sync::Weak<MemoryZoneFiles>| {
            let files = std::sync::Weak::clone(files);
            zone().watching(ZoneCallKind::Open, 2, move || files.upgrade().unwrap().lose_file("/b")).adding_before(
                ZoneCallKind::Rename,
                2,
                "/a",
                his.clone(),
            )
        });

        assert_eq!(renamed(&files, true), Renamed::Unproved);

        assert_eq!(files.acts(), [rename("/a", "/b"), rename("/b", "/a")]);
        assert_eq!(bytes_at(&files, "/a").as_deref(), Some(&b"his"[..]));
        files.assert_kept();
    }

    #[test]
    fn nothing_is_renamed_onto_a_shut_name() {
        let files = Arc::new(zone());
        let place = ZonePlace { key: ZoneKey::new("zone"), kind: ZoneKind::Remote, name: "zone".to_owned() };
        let side = Side::off_disk(place, Arc::<MemoryZoneFiles>::clone(&files));
        let item = side.files().look(Path::new("/a"), &CancelToken::new()).unwrap().unwrap();

        let ended = with_run_over(ZoneRule::Only(Arc::new(|_| true)), false, |run| {
            run.shut(&side, Path::new("/b"));
            rename_proved(run, &side, &item, Path::new("/b"), None)
        });

        assert_eq!(ended, Ok(Renamed::NotDone(ZoneError::Exists)));
        assert_eq!(files.acts(), []);
    }

    #[test]
    fn a_zone_that_may_not_be_changed_is_asked_for_no_rename() {
        let files = Arc::new(zone());

        assert!(matches!(over(&files, ZoneRule::ReadOnly, false), Err(ItemEnd::Refused(_))));

        assert_eq!(files.acts(), []);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_name_of_an_old_file_is_hidden_and_fits_where_the_new_ones_does() {
        let limits = commander_core::ZoneFiles::facts(&zone()).unwrap().limits;
        let old = |name: &str| old_name(OsStr::new(name), 3, 2, &limits);

        assert_eq!(old("a.txt"), ".a.txt.ccold-3-2");
        // Its own name holds the mark of a new one.
        assert_eq!(old(".a.ccpart-1-1"), "..a.ccpart-1-1.ccold-3-2");
        assert_eq!(limits.check_name(old(&"a".repeat(255)).to_str().unwrap()), Ok(()));
    }

    #[test]
    fn a_rename_is_read_under_its_new_name() {
        for compared in [false, true] {
            let files = Arc::new(zone());

            let Renamed::Done(now) = renamed(&files, compared) else { unreachable!("it was renamed") };

            assert_eq!(now.path, Path::new("/b"));
            // Read before too, also when nobody had.
            assert_eq!(files.reads(), ["/a", "/b"].map(PathBuf::from));
            let calls = files.calls();
            let at = calls.iter().position(|call| *call == rename("/a", "/b")).unwrap();
            assert_eq!(calls[at + 1..], [ZoneCall::Look("/b".into()), ZoneCall::Open("/b".into())]);
            assert_eq!(files.acts().len(), 1);
            files.assert_kept();
        }
    }
}
