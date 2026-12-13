//! The names nothing may take any more in this run. A phone may call a rename done, or not done, and its disk have it
//! otherwise: a file may lie where the list shows nothing, and what lands there replaces it in silence. So every name
//! given, or only tried, in an act that was not proved is shut to the end of the run.

use std::collections::BTreeSet;
use std::path::Path;

use commander_core::ZoneKey;

use super::run::ZoneRun;
use super::side::Side;

/// The keys of the paths (`ZoneFiles::path_key`), each with its zone.
#[derive(Debug, Default)]
pub(crate) struct Shut(BTreeSet<(ZoneKey, String)>);

impl ZoneRun<'_> {
    /// A file may lie at `path`, whatever the list says: nothing takes that name, nor one below it, in this run.
    pub(crate) fn shut(&mut self, side: &Side, path: &Path) {
        self.shut.0.insert((side.zone.place.key.clone(), side.files().path_key(path)));
    }

    /// Whether nobody knows of some name what lies there.
    pub(crate) fn has_shut(&self) -> bool {
        !self.shut.0.is_empty()
    }

    /// Whether `path`, or a folder above it, is shut, by the zone's own rule of names. Every way to a name asks this
    /// before its first act.
    pub(crate) fn is_shut(&self, side: &Side, path: &Path) -> bool {
        !self.shut.0.is_empty()
            && path.ancestors().any(|at| {
                let key = (side.zone.place.key.clone(), side.files().path_key(at));
                self.shut.0.contains(&key)
            })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use commander_core::{ZoneKind, ZonePlace};
    use commander_testing::MemoryZoneFiles;

    use super::*;
    use crate::ZoneRule;
    use crate::zones::run::tests::with_run_over;

    fn side(key: &str, files: MemoryZoneFiles) -> Side {
        let place = ZonePlace { key: ZoneKey::new(key), kind: ZoneKind::Remote, name: key.to_owned() };
        Side::off_disk(place, Arc::new(files))
    }

    /// Whether `path` of `side` is shut once `shut` is.
    fn is_shut(side: &Side, shut: &str, path: &str) -> bool {
        with_run_over(ZoneRule::ReadOnly, false, |run| {
            run.shut(side, Path::new(shut));
            run.is_shut(side, Path::new(path))
        })
    }

    mod negative {
        use super::*;

        #[test]
        fn a_shut_name_is_shut_in_each_case_and_form_the_zone_takes_for_it_and_below() {
            let zone = side("zone", MemoryZoneFiles::new(&[]).ignoring_case());
            for (shut, path) in [
                ("/d/a", "/d/a"),
                ("/d/a", "/D/A"),
                ("/d/r\u{e9}", "/d/re\u{301}"),
                ("/d/a", "/d/a/b/c"),
                ("/d/a", "/D/A/b"),
            ] {
                assert!(is_shut(&zone, shut, path), "{shut} {path}");
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn another_name_and_another_zone_are_open() {
            let zone = side("zone", MemoryZoneFiles::new(&[]));
            for path in ["/d/A", "/d/ab", "/d", "/a", "/e/a"] {
                assert!(!is_shut(&zone, "/d/a", path), "{path}");
            }
            let other = side("other", MemoryZoneFiles::new(&[]));
            with_run_over(ZoneRule::ReadOnly, false, |run| {
                run.shut(&zone, Path::new("/d/a"));
                assert!(!run.is_shut(&other, Path::new("/d/a")));
            });
        }
    }
}
