use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;

use commander_core::{ByteSize, EntryKind, ItemId, ZoneKind};
use commander_testing::MemoryZoneFiles;

use super::*;
use crate::DryRun;
use crate::test_sandbox::{TestSandbox, test_sandbox};

fn side(key: &str, kind: ZoneKind) -> ZoneSide {
    let place = ZonePlace { key: ZoneKey::new(key), kind, name: format!("the {key}") };
    ZoneSide { place, files: Arc::new(MemoryZoneFiles::new(&[])) }
}

fn phone() -> ZoneSide {
    side("phone", ZoneKind::Phone)
}

fn mac() -> ZoneSide {
    side("/", ZoneKind::StartupDisk)
}

fn item(path: &Path) -> ZoneItem {
    ZoneItem {
        path: path.to_path_buf(),
        kind: EntryKind::File,
        size: ByteSize::new(1),
        modified: None,
        id: ItemId::new("0:1"),
        protected: None,
        one_file_with: Vec::new(),
        twins: Vec::new(),
        own_name: true,
    }
}

fn every_zone() -> ZoneRule {
    ZoneRule::Only(Arc::new(|_| true))
}

fn reach(sandbox: &TestSandbox, zones: ZoneRule) -> ZoneReach {
    ZoneReach::new(Reach::Sandbox(sandbox.root.clone()), zones)
}

/// What `path` is refused with on `side`, as an item and as a new path.
fn refusals(reach: &ZoneReach, side: &ZoneSide, path: &Path) -> [Option<ZoneReachError>; 2] {
    [reach.admit_item(side, &item(path)).err(), reach.admit_new(side, path).err()]
}

fn both(error: ZoneReachError) -> [Option<ZoneReachError>; 2] {
    [Some(error.clone()), Some(error)]
}

fn development(zone: &str) -> ZoneReachError {
    ZoneReachError::Development { zone: zone.to_owned() }
}

mod negative {
    use super::*;

    #[test]
    fn a_read_only_rule_refuses_every_act_off_the_disk() {
        let sandbox = test_sandbox();
        let reach = reach(&sandbox, ZoneRule::ReadOnly);

        for side in [phone(), side("server", ZoneKind::Remote)] {
            let refused = development(&side.place.name);
            assert_eq!(reach.may_change(&side), Err(refused.clone()));
            // The rule is asked before the path, also of a path that is there in the sandbox.
            for path in [Path::new("/DCIM/a.jpg"), Path::new("a.jpg"), &sandbox.path("home/a.txt")] {
                assert_eq!(refusals(&reach, &side, path), both(refused.clone()), "{path:?}");
            }
        }
    }

    #[test]
    fn only_refuses_a_zone_it_does_not_name() {
        let sandbox = test_sandbox();
        let reach = reach(&sandbox, ZoneRule::Only(Arc::new(|key| key.as_str() == "phone")));
        let other = side("phone 2", ZoneKind::Phone);

        assert_eq!(reach.may_change(&other), Err(development("the phone 2")));
        assert_eq!(refusals(&reach, &other, Path::new("/DCIM/a.jpg")), both(development("the phone 2")));
    }

    #[test]
    fn the_root_of_a_zone_is_never_admitted() {
        let sandbox = test_sandbox();
        let root = Path::new("/");

        let refused = refusals(&reach(&sandbox, every_zone()), &phone(), root);

        assert_eq!(refused, both(ZoneReachError::NotPlain { path: root.into() }));
    }

    #[test]
    fn a_path_that_is_not_plain_is_refused_off_the_disk() {
        let sandbox = test_sandbox();
        let reach = reach(&sandbox, every_zone());

        for spelling in [
            "",
            "DCIM/a.jpg",
            "/DCIM/../a.jpg",
            "/..",
            "/DCIM/..",
            "/DCIM/./a.jpg",
            "/DCIM/.",
            "/DCIM//a.jpg",
            "//DCIM",
            "/DCIM/",
            "/DCIM/a\0.jpg",
            "/DC\0IM/a.jpg",
            "/\0",
        ] {
            let path = Path::new(OsStr::from_bytes(spelling.as_bytes()));
            let refused = both(ZoneReachError::NotPlain { path: path.into() });
            assert_eq!(refusals(&reach, &phone(), path), refused, "{spelling:?}");
        }
    }

    #[test]
    fn no_rule_of_the_zones_opens_a_path_of_the_mac() {
        let sandbox = test_sandbox();
        let outside = sandbox.tree.root().join("outside.txt");
        std::fs::write(&outside, "a").unwrap();
        let outside = outside.canonicalize().unwrap();
        let reach = reach(&sandbox, every_zone());

        for kind in [ZoneKind::StartupDisk, ZoneKind::Volume] {
            let refused = ZoneReachError::Disk(ReachError::OutsideSandbox { path: outside.clone() });
            assert_eq!(refusals(&reach, &side("/", kind), &outside), both(refused));
        }
    }

    #[test]
    fn a_side_on_the_disk_outside_the_sandbox_is_refused() {
        let sandbox = test_sandbox();
        let reach = reach(&sandbox, ZoneRule::ReadOnly);
        let own = sandbox.path("EXPECTED.md");

        let refused = ZoneReachError::Disk(ReachError::OutsideSandbox { path: "/DCIM/a.jpg".into() });
        assert_eq!(refusals(&reach, &mac(), Path::new("/DCIM/a.jpg")), both(refused));
        let refused = ZoneReachError::Disk(ReachError::SandboxOwn { path: own.clone() });
        assert_eq!(refusals(&reach, &mac(), &own), both(refused));
    }

    #[test]
    fn a_link_on_the_way_is_refused_on_the_disk() {
        let sandbox = test_sandbox();
        let link = sandbox.path("home/link");
        symlink(sandbox.path("home/docs"), &link).unwrap();
        let path = link.join("b.txt");

        let refused = refusals(&reach(&sandbox, every_zone()), &mac(), &path);

        assert_eq!(refused, both(ZoneReachError::Disk(ReachError::ThroughLink { path, link })));
    }

    #[test]
    fn a_dry_run_admits_nothing() {
        let sandbox = test_sandbox();
        let refused = ZoneReachError::Disk(ReachError::DryRun);

        for rule in [ZoneRule::ReadOnly, every_zone()] {
            let reach = ZoneReach::new(Reach::DryRun(DryRun::new(None, |_| {})), rule);
            for (side, path) in [(phone(), PathBuf::from("/DCIM/a.jpg")), (mac(), sandbox.path("home/a.txt"))] {
                assert_eq!(reach.may_change(&side), Err(refused.clone()));
                assert_eq!(refusals(&reach, &side, &path), both(refused.clone()));
            }
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn only_admits_the_zone_it_names() {
        let sandbox = test_sandbox();
        let reach = reach(&sandbox, ZoneRule::Only(Arc::new(|key| key.as_str() == "phone")));
        let path = Path::new("/DCIM/a.jpg");

        assert_eq!(reach.may_change(&phone()), Ok(()));
        let there = reach.admit_item(&phone(), &item(path)).ok().unwrap();
        assert_eq!((there.path(), there.item(), there.new_path()), (path, Some(&item(path)), None));
        let new = reach.admit_new(&phone(), path).ok().unwrap();
        assert_eq!((new.path(), new.item(), new.new_path()), (path, None, Some(path)));
    }

    #[test]
    fn a_side_on_the_disk_is_admitted_by_the_disks_reach() {
        let sandbox = test_sandbox();
        let reach = reach(&sandbox, ZoneRule::ReadOnly);
        let (there, new) = (sandbox.path("home/a.txt"), sandbox.path("home/new.txt"));

        assert!(matches!(reach.disk(), Reach::Sandbox(_)));
        assert_eq!(reach.may_change(&mac()), Ok(()));
        assert_eq!(reach.admit_item(&mac(), &item(&there)).ok().unwrap().path(), there);
        assert_eq!(reach.admit_new(&mac(), &new).ok().unwrap().path(), new);
        // An item must be there; a new path need not.
        let missing = ZoneReachError::Disk(ReachError::Missing { path: new.clone() });
        assert_eq!(reach.admit_item(&mac(), &item(&new)).err(), Some(missing));
    }

    #[test]
    fn the_refusal_names_the_zone() {
        let refused = development("My phone");
        assert_eq!(refused.code(), "development");
        let words = core_text(OPERATION_REFUSED_DEVELOPMENT).with("zone", TextArg::Text("My phone".to_owned()));
        assert_eq!(refused.text(), words);
        assert_eq!(refused.text().key().as_str(), "core.operation.refused.development");

        let disk = ReachError::NotPlain { path: "/a//b".into() };
        let refused = ZoneReachError::NotPlain { path: "/a//b".into() };
        assert_eq!((refused.code(), refused.text()), (disk.code(), disk.text()));
        let refused = ZoneReachError::from(ReachError::Marker);
        assert_eq!((refused.code(), refused.text()), (ReachError::Marker.code(), ReachError::Marker.text()));
    }

    #[test]
    fn a_rule_shows_its_name_alone() {
        assert_eq!(format!("{:?} {:?}", ZoneRule::ReadOnly, every_zone()), "ReadOnly Only");
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn a_release_build_admits_every_zone_and_no_more_of_the_disk() {
        let sandbox = test_sandbox();
        let reach = reach(&sandbox, ZoneRule::All);

        assert_eq!(refusals(&reach, &phone(), Path::new("/DCIM/a.jpg")), [None, None]);
        let path = PathBuf::from("/DCIM/a.jpg");
        let refused = ZoneReachError::Disk(ReachError::OutsideSandbox { path: path.clone() });
        assert_eq!(refusals(&reach, &mac(), &path), both(refused));
    }
}
