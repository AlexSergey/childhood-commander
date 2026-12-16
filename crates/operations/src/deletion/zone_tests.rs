use std::path::Path;
use std::sync::Arc;

use commander_core::{CancelToken, Placing, RunTrace, ZoneError, ZoneFiles, ZoneItem, ZoneKey, ZoneKind, ZonePlace};
use commander_testing::{MemoryNode, MemoryZoneFiles, ZoneCall};

use super::{move_in_zone, remove_in_zone, rename_in_zone, swap_in_zone};
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::zone_reach::{ZoneAdmitted, ZoneSide};
use crate::{Reach, ZoneReach, ZoneRule};

/// A phone of the tests and the reach that lets it be changed.
struct Phone {
    files: Arc<MemoryZoneFiles>,
    side: ZoneSide,
    reach: ZoneReach,
    _sandbox: TestSandbox,
}

/// `/DCIM/a.jpg`, `/DCIM/b.jpg`, `/DCIM/empty` and `/Pictures`, on a zone that does every act.
fn phone(key: &str) -> Phone {
    let files = MemoryZoneFiles::new(&[("/DCIM/a.jpg", b"a"), ("/DCIM/b.jpg", b"bb")])
        .with_node("/DCIM/empty", MemoryNode::Folder)
        .with_node("/Pictures", MemoryNode::Folder)
        .with_facts(|facts| {
            facts.moves = true;
            facts.placing = Placing::Swap;
        });
    let files = Arc::new(files);
    let place = ZonePlace { key: ZoneKey::new(key), kind: ZoneKind::Phone, name: key.to_owned() };
    let sandbox = test_sandbox();
    let reach = ZoneReach::new(Reach::Sandbox(sandbox.root.clone()), ZoneRule::Only(Arc::new(|_| true)));
    let side = ZoneSide { place, files: Arc::<MemoryZoneFiles>::clone(&files) };
    Phone { files, side, reach, _sandbox: sandbox }
}

impl Phone {
    fn look(&self, path: &str) -> ZoneItem {
        self.files.look(Path::new(path), &CancelToken::new()).unwrap().unwrap()
    }

    fn item(&self, path: &str) -> ZoneAdmitted {
        self.reach.admit_item(&self.side, &self.look(path)).ok().unwrap()
    }

    fn new_path(&self, path: &str) -> ZoneAdmitted {
        self.reach.admit_new(&self.side, Path::new(path)).ok().unwrap()
    }

    /// The paths of what lies on it.
    fn paths(&self) -> Vec<String> {
        self.files.files().keys().map(|path| path.display().to_string()).collect()
    }

    fn bytes(&self, path: &str) -> Vec<u8> {
        match self.files.files().remove(Path::new(path)) {
            Some(MemoryNode::File { bytes, .. }) => bytes,
            _ => unreachable!("no file at {path}"),
        }
    }
}

fn wrong_token<T>() -> Result<T, ZoneError> {
    Err(ZoneError::Failed { kind: "wrong-token".to_owned() })
}

mod negative {
    use super::*;

    #[test]
    fn two_tokens_of_two_zones_do_nothing() {
        // Both hold the same items, so nothing but the tokens' zones tells them apart.
        let (one, two) = (phone("one"), phone("two"));
        let a = one.item("/DCIM/a.jpg");

        assert_eq!(rename_in_zone(&RunTrace::off(), &a, &two.new_path("/DCIM/c.jpg")), wrong_token());
        assert_eq!(
            move_in_zone(&RunTrace::off(), &a, &one.look("/Pictures"), &two.new_path("/Pictures/a.jpg")),
            wrong_token()
        );
        assert_eq!(swap_in_zone(&RunTrace::off(), &a, &two.item("/DCIM/b.jpg")), wrong_token());
        assert_eq!((one.files.acts(), two.files.acts()), (vec![], vec![]));
    }

    #[test]
    fn a_rename_into_another_folder_does_nothing() {
        let phone = phone("phone");

        for to in ["/Pictures/a.jpg", "/a.jpg", "/DCIM", "/DCIM/empty/a.jpg"] {
            assert_eq!(
                rename_in_zone(&RunTrace::off(), &phone.item("/DCIM/a.jpg"), &phone.new_path(to)),
                wrong_token(),
                "{to}"
            );
        }
        assert_eq!(phone.files.acts(), []);
    }

    #[test]
    fn a_move_to_another_name_does_nothing() {
        let phone = phone("phone");
        let pictures = phone.look("/Pictures");

        for to in ["/Pictures/c.jpg", "/Pictures/A.JPG", "/DCIM/a.jpg", "/Pictures", "/Pictures/x/a.jpg"] {
            let moved = move_in_zone(&RunTrace::off(), &phone.item("/DCIM/a.jpg"), &pictures, &phone.new_path(to));
            assert_eq!(moved, wrong_token(), "{to}");
        }
        assert_eq!(phone.files.acts(), []);
    }

    #[test]
    fn a_new_path_is_never_removed() {
        let phone = phone("phone");

        assert_eq!(remove_in_zone(&RunTrace::off(), &phone.new_path("/DCIM/a.jpg")), wrong_token());
        assert_eq!(phone.files.acts(), []);
    }

    #[test]
    fn a_new_path_never_stands_for_an_item_nor_an_item_for_a_new_path() {
        let phone = phone("phone");
        let (a, b) = (phone.item("/DCIM/a.jpg"), phone.item("/DCIM/b.jpg"));
        let (new_a, new_b) = (phone.new_path("/DCIM/a.jpg"), phone.new_path("/DCIM/b.jpg"));
        let dcim = phone.look("/DCIM");

        assert_eq!(rename_in_zone(&RunTrace::off(), &new_a, &phone.new_path("/DCIM/c.jpg")), wrong_token());
        assert_eq!(rename_in_zone(&RunTrace::off(), &a, &b), wrong_token());
        assert_eq!(
            move_in_zone(&RunTrace::off(), &new_a, &phone.look("/Pictures"), &phone.new_path("/Pictures/a.jpg")),
            wrong_token()
        );
        assert_eq!(move_in_zone(&RunTrace::off(), &a, &dcim, &phone.item("/DCIM/a.jpg")), wrong_token());
        assert_eq!(swap_in_zone(&RunTrace::off(), &new_a, &b), wrong_token());
        assert_eq!(swap_in_zone(&RunTrace::off(), &a, &new_b), wrong_token());
        assert_eq!(phone.files.acts(), []);
    }

    #[test]
    fn a_folder_with_something_in_it_stays() {
        let phone = phone("phone");
        let before = phone.files.files();

        assert_eq!(remove_in_zone(&RunTrace::off(), &phone.item("/DCIM")), Err(ZoneError::NotEmpty));

        // The zone itself finds it full, so it was asked: that one refused act and no other.
        assert_eq!(phone.files.acts(), [ZoneCall::Remove("/DCIM".into())]);
        assert_eq!(phone.files.files(), before);
    }

    #[test]
    fn a_token_used_again_changes_nothing_more() {
        let phone = phone("phone");
        let (a, c) = (phone.item("/DCIM/a.jpg"), phone.new_path("/DCIM/c.jpg"));
        rename_in_zone(&RunTrace::off(), &a, &c).unwrap();
        let after = phone.files.files();

        assert_eq!(rename_in_zone(&RunTrace::off(), &a, &c), Err(ZoneError::Changed));
        assert_eq!(remove_in_zone(&RunTrace::off(), &a), Err(ZoneError::Changed));
        assert_eq!(phone.files.files(), after);
    }

    #[test]
    fn a_taken_name_is_never_replaced() {
        let phone = phone("phone");
        let before = phone.files.files();

        let renamed = rename_in_zone(&RunTrace::off(), &phone.item("/DCIM/a.jpg"), &phone.new_path("/DCIM/b.jpg"));

        assert_eq!(renamed, Err(ZoneError::Exists));
        assert_eq!(phone.files.files(), before);
    }
}

mod positive {
    use super::*;

    #[test]
    fn removes_the_item_admitted() {
        let phone = phone("phone");

        assert_eq!(remove_in_zone(&RunTrace::off(), &phone.item("/DCIM/a.jpg")), Ok(()));
        assert_eq!(remove_in_zone(&RunTrace::off(), &phone.item("/DCIM/empty")), Ok(()));

        let removed = ["/DCIM/a.jpg", "/DCIM/empty"].map(|path| ZoneCall::Remove(path.into()));
        assert_eq!(phone.files.acts(), removed);
        assert_eq!(phone.paths(), ["/DCIM", "/DCIM/b.jpg", "/Pictures"]);
    }

    #[test]
    fn renames_in_the_items_own_folder() {
        let phone = phone("phone");

        let renamed = rename_in_zone(&RunTrace::off(), &phone.item("/DCIM/a.jpg"), &phone.new_path("/DCIM/c.jpg"));

        assert_eq!(renamed, Ok(phone.look("/DCIM/c.jpg")));
        assert_eq!(phone.files.acts(), [ZoneCall::Rename { from: "/DCIM/a.jpg".into(), to: "/DCIM/c.jpg".into() }]);
        assert_eq!(phone.paths(), ["/DCIM", "/DCIM/b.jpg", "/DCIM/c.jpg", "/DCIM/empty", "/Pictures"]);
        assert_eq!(phone.bytes("/DCIM/c.jpg"), b"a");
    }

    #[test]
    fn moves_into_the_folder() {
        let phone = phone("phone");

        let to = phone.new_path("/Pictures/a.jpg");
        let moved = move_in_zone(&RunTrace::off(), &phone.item("/DCIM/a.jpg"), &phone.look("/Pictures"), &to);

        assert_eq!(moved, Ok(phone.look("/Pictures/a.jpg")));
        assert_eq!(phone.files.acts(), [ZoneCall::MoveTo { from: "/DCIM/a.jpg".into(), to: "/Pictures/a.jpg".into() }]);
        assert_eq!(phone.paths(), ["/DCIM", "/DCIM/b.jpg", "/DCIM/empty", "/Pictures", "/Pictures/a.jpg"]);
    }

    #[test]
    fn swaps_two_items() {
        let phone = phone("phone");

        assert_eq!(swap_in_zone(&RunTrace::off(), &phone.item("/DCIM/a.jpg"), &phone.item("/DCIM/b.jpg")), Ok(()));

        assert_eq!(phone.files.acts(), [ZoneCall::Swap { new: "/DCIM/a.jpg".into(), old: "/DCIM/b.jpg".into() }]);
        assert_eq!((phone.bytes("/DCIM/a.jpg"), phone.bytes("/DCIM/b.jpg")), (b"bb".to_vec(), b"a".to_vec()));
    }
}
