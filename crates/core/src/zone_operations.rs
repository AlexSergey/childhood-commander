//! The port of the operations that touch a zone that is not on the disk, and the zones an operation names.

use std::collections::BTreeMap;

use crate::cancel::CancelToken;
use crate::ids::ZoneId;
use crate::operation::{Operation, OperationError, OperationReport, ProgressSink};
use crate::questions::Questions;
use crate::zone::{ZoneKey, ZoneKind};

/// A zone an operation names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZonePlace {
    /// The port's stable name of the zone.
    pub key: ZoneKey,
    /// What the zone is.
    pub kind: ZoneKind,
    /// The zone's name, for the questions and the report.
    pub name: String,
}

/// The zones an operation names, resolved by the engine under its lock when the operation is accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZonePlaces(BTreeMap<ZoneId, ZonePlace>);

impl ZonePlaces {
    /// These zones.
    pub fn new(places: BTreeMap<ZoneId, ZonePlace>) -> Self {
        Self(places)
    }

    /// Whether every zone is on the disk; `false` when there is none: nothing known is never taken for the Mac.
    pub fn all_on_disk(&self) -> bool {
        !self.0.is_empty() && self.0.values().all(|place| place.kind.is_on_disk())
    }

    /// The zone with this id.
    pub fn get(&self, zone: ZoneId) -> Option<&ZonePlace> {
        self.0.get(&zone)
    }

    /// Every zone, by its id.
    pub fn values(&self) -> impl Iterator<Item = &ZonePlace> {
        self.0.values()
    }
}

/// Runs the operations that touch a zone that is not on the disk.
pub trait ZoneOperations: Send + Sync {
    /// Runs `operation`, whose zones are `places`, as `Operations::run` does.
    fn run(
        &self,
        operation: &Operation,
        places: &ZonePlaces,
        cancel: &CancelToken,
        progress: &mut dyn ProgressSink,
        questions: &dyn Questions,
    ) -> Result<OperationReport, OperationError>;
}

/// Refuses every run as `Unavailable`: the app's port until the phones' executor exists, and the tests'.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoZoneOperations;

impl ZoneOperations for NoZoneOperations {
    fn run(
        &self,
        _: &Operation,
        _: &ZonePlaces,
        _: &CancelToken,
        _: &mut dyn ProgressSink,
        _: &dyn Questions,
    ) -> Result<OperationReport, OperationError> {
        Err(OperationError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::location::Location;
    use crate::operation::DeleteMode;
    use crate::{Question, Reply, Unanswered};

    fn places(kinds: &[ZoneKind]) -> ZonePlaces {
        let numbered = (1..).zip(kinds).map(|(id, kind)| {
            let name = format!("zone {id}");
            (ZoneId::new(id), ZonePlace { key: ZoneKey::new(name.clone()), kind: *kind, name })
        });
        ZonePlaces::new(numbered.collect())
    }

    struct NoQuestions;

    impl Questions for NoQuestions {
        fn ask(&self, _: Question) -> Result<Reply, Unanswered> {
            unreachable!("a refused run asks nothing")
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn no_place_at_all_is_not_on_disk() {
            assert!(!places(&[]).all_on_disk());
        }

        #[test]
        fn one_phone_among_disks_is_not_on_disk() {
            assert!(!places(&[ZoneKind::StartupDisk, ZoneKind::Phone, ZoneKind::Volume]).all_on_disk());
            assert!(!places(&[ZoneKind::Phone]).all_on_disk());
            assert!(!places(&[ZoneKind::Volume, ZoneKind::Remote]).all_on_disk());
        }

        #[test]
        fn no_zone_operations_refuses_every_run() {
            let item = Location { zone: ZoneId::new(1), path: "/DCIM/a.jpg".into() };
            let delete = Operation::Delete { items: vec![item], mode: DeleteMode::Permanent };
            for kinds in [[ZoneKind::Phone], [ZoneKind::StartupDisk]] {
                let ran =
                    NoZoneOperations.run(&delete, &places(&kinds), &CancelToken::new(), &mut Vec::new(), &NoQuestions);
                assert_eq!(ran, Err(OperationError::Unavailable));
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn two_volumes_are_on_disk() {
            let both = places(&[ZoneKind::Volume, ZoneKind::Volume]);
            assert!(both.all_on_disk());
            assert_eq!(both.get(ZoneId::new(2)).map(|place| place.name.as_str()), Some("zone 2"));
            assert_eq!(both.get(ZoneId::new(3)), None);
        }
    }
}
