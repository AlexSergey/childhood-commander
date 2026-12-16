//! What the debug journal is told of a run: the answers of its calls, in the journal's words, and its items. Never a
//! message of an error: its number, or its kind in kebab case.

use std::io;
use std::path::PathBuf;

use commander_core::{CopyError, Operation, TraceAct, TraceResult, TraceStep, TrashError, WriteFailure, ZoneError};
use rustix::io::Errno;

use crate::Admitted;
use crate::deletion::RenameError;
use crate::io_kind::io_kind;

/// The answer of a call that returns an `io::Result`: `Ok`, `Errno` when it has a number, else `Failed` with its kind.
pub(crate) fn of_io<T>(answer: &io::Result<T>) -> TraceResult {
    match answer {
        Ok(_) => TraceResult::Ok,
        Err(error) => of_io_error(error),
    }
}

/// `Ok`, or `Errno` of the number.
pub(crate) fn of_errno<T>(answer: &Result<T, Errno>) -> TraceResult {
    match answer {
        Ok(_) => TraceResult::Ok,
        Err(errno) => TraceResult::Errno { errno: errno.raw_os_error() },
    }
}

/// `Exists` → `Errno { errno: 17 }`; `Io` → `of_io`; `LeftEmpty` → `Failed { error: "left-empty" }`, `Sidecar` →
/// `"sidecar"`, `LeftAside` → `"left-aside"`, `CaseNotTaken` → `"case-not-taken"`.
pub(crate) fn of_rename<T>(answer: &Result<T, RenameError>) -> TraceResult {
    let failed = |error: &str| TraceResult::Failed { error: error.to_owned() };
    match answer {
        Ok(_) => TraceResult::Ok,
        Err(RenameError::Exists) => TraceResult::Errno { errno: Errno::EXIST.raw_os_error() },
        Err(RenameError::Io(error)) => of_io_error(error),
        Err(RenameError::LeftEmpty { .. }) => failed("left-empty"),
        Err(RenameError::Sidecar(_)) => failed("sidecar"),
        Err(RenameError::LeftAside { .. }) => failed("left-aside"),
        Err(RenameError::CaseNotTaken { .. }) => failed("case-not-taken"),
    }
}

/// `Failed { error }` of a copy's error: `cancelled`, `clone-unsupported`, `exists`, `no-space`, `permission-denied`,
/// `gone`, or the kind of `CopyError::Failed`.
pub(crate) fn of_copy<T>(answer: &Result<T, CopyError>) -> TraceResult {
    let error = match answer {
        Ok(_) => return TraceResult::Ok,
        Err(CopyError::Cancelled) => "cancelled",
        Err(CopyError::CloneUnsupported) => "clone-unsupported",
        Err(CopyError::Exists) => "exists",
        Err(CopyError::NoSpace) => "no-space",
        Err(CopyError::PermissionDenied) => "permission-denied",
        Err(CopyError::Gone) => "gone",
        Err(CopyError::Failed { kind }) => kind,
    };
    TraceResult::Failed { error: error.to_owned() }
}

/// `Ok`, else `Failed { error }`: `unavailable`, `refused`, or the kind of `TrashError::Failed`. The system's words of
/// `Unavailable` are never written.
pub(crate) fn of_trash<T>(answer: &Result<T, TrashError>) -> TraceResult {
    let error = match answer {
        Ok(_) => return TraceResult::Ok,
        Err(TrashError::Unavailable { .. }) => "unavailable",
        Err(TrashError::Refused) => "refused",
        Err(TrashError::Failed { kind }) => kind,
    };
    TraceResult::Failed { error: error.to_owned() }
}

/// `Ok`, else `Failed { error }` with the zone's error in kebab case: `cancelled`, `gone`, `silent`, `unconfirmed`,
/// `busy`, `locked`, `not-found`, `changed`, `exists`, `not-empty`, `no-space`, `too-large`, `permission-denied`,
/// `unsupported`, `only-said`, `left-empty`, `left-aside`, `sidecar-of`, `beside-sidecar`, or the kind of `Failed`. The
/// names and paths an error carries are never written.
pub(crate) fn of_zone<T>(answer: &Result<T, ZoneError>) -> TraceResult {
    answer.as_ref().map_or_else(of_zone_error, |_| TraceResult::Ok)
}

/// `of_zone` of the answer of a write: its error, whatever it left.
pub(crate) fn of_write<T>(answer: &Result<T, WriteFailure>) -> TraceResult {
    answer.as_ref().map_or_else(|failure| of_zone_error(&failure.error), |_| TraceResult::Ok)
}

fn of_zone_error(error: &ZoneError) -> TraceResult {
    let error = match error {
        ZoneError::Cancelled => "cancelled",
        ZoneError::Gone => "gone",
        ZoneError::Silent => "silent",
        ZoneError::Unconfirmed => "unconfirmed",
        ZoneError::Busy => "busy",
        ZoneError::Locked => "locked",
        ZoneError::NotFound => "not-found",
        ZoneError::Changed => "changed",
        ZoneError::Exists => "exists",
        ZoneError::NotEmpty => "not-empty",
        ZoneError::NoSpace => "no-space",
        ZoneError::TooLarge => "too-large",
        ZoneError::PermissionDenied => "permission-denied",
        ZoneError::Unsupported => "unsupported",
        ZoneError::OnlySaid => "only-said",
        ZoneError::LeftEmpty { .. } => "left-empty",
        ZoneError::LeftAside { .. } => "left-aside",
        ZoneError::SidecarOf { .. } => "sidecar-of",
        ZoneError::BesideSidecar { .. } => "beside-sidecar",
        ZoneError::Failed { kind } => kind,
    };
    TraceResult::Failed { error: error.to_owned() }
}

/// The items an operation names: those of a copy, a move, a delete and a move into a new folder; 1 for the others.
pub(crate) fn items_of(operation: &Operation) -> u64 {
    match operation {
        Operation::Copy { items, .. }
        | Operation::Move { items, .. }
        | Operation::Delete { items, .. }
        | Operation::MoveToNewFolder { items, .. } => u64::try_from(items.len()).unwrap_or(u64::MAX),
        Operation::MakeFolder { .. } | Operation::MakeFile { .. } | Operation::WriteText { .. } => 1,
    }
}

/// The way `way` chosen on `paths`, for `why`.
pub(crate) fn chose(way: &'static str, why: &'static str, paths: Vec<PathBuf>) -> TraceStep {
    TraceStep::new(TraceAct::Way(way), paths, TraceResult::Chose { way, why })
}

/// The admitted paths, in the order given.
pub(crate) fn paths(items: &[&Admitted]) -> Vec<PathBuf> {
    items.iter().map(|item| item.path().to_path_buf()).collect()
}

fn of_io_error(error: &io::Error) -> TraceResult {
    match error.raw_os_error() {
        Some(errno) => TraceResult::Errno { errno },
        None => TraceResult::Failed { error: io_kind(error) },
    }
}

#[cfg(test)]
mod tests {
    use std::io::ErrorKind;
    use std::path::Path;

    use commander_core::{CopyOptions, DeleteMode, Destination, Location, ZoneId};

    use super::*;

    fn at(path: &str) -> Location {
        Location { zone: ZoneId::new(1), path: Path::new(path).to_path_buf() }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_error_without_a_number_is_its_kind_never_its_message() {
            let answer: io::Result<()> = Err(io::Error::other("/Users/someone/secret.txt"));
            assert_eq!(of_io(&answer), TraceResult::Failed { error: "other".to_owned() });
            let trashed: Result<(), _> = Err(TrashError::Unavailable { detail: "/Volumes/SECRET".to_owned() });
            assert_eq!(of_trash(&trashed), TraceResult::Failed { error: "unavailable".to_owned() });
            let renamed: Result<(), _> = Err(RenameError::Io(io::Error::from(ErrorKind::InvalidInput)));
            assert_eq!(of_rename(&renamed), TraceResult::Failed { error: "invalid-input".to_owned() });
        }

        #[test]
        fn each_failure_has_its_number_or_its_kind() {
            assert_eq!(of_errno::<()>(&Err(Errno::IO)), TraceResult::Errno { errno: 5 });
            assert_eq!(of_io::<()>(&Err(Errno::NOTSUP.into())), TraceResult::Errno { errno: 45 });
            assert_eq!(of_rename::<()>(&Err(RenameError::Exists)), TraceResult::Errno { errno: 17 });
            let left = RenameError::LeftEmpty { path: PathBuf::from("/s/a"), error: Errno::IO.into() };
            assert_eq!(of_rename::<()>(&Err(left)), TraceResult::Failed { error: "left-empty".to_owned() });
            for (error, kind) in [
                (CopyError::Cancelled, "cancelled"),
                (CopyError::CloneUnsupported, "clone-unsupported"),
                (CopyError::NoSpace, "no-space"),
                (CopyError::Failed { kind: "not-found".to_owned() }, "not-found"),
            ] {
                assert_eq!(of_copy::<()>(&Err(error)), TraceResult::Failed { error: kind.to_owned() });
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_zone_error_is_its_kind_in_kebab_case_never_its_names() {
            let aside = ZoneError::LeftAside { path: PathBuf::from("/Private/old"), placed: true, empty: None };
            let sidecar = ZoneError::SidecarOf { of: "secret.txt".to_owned() };
            let kind = |error: ZoneError| of_zone::<()>(&Err(error));
            let failed = |error: &str| TraceResult::Failed { error: error.to_owned() };
            assert_eq!(kind(ZoneError::NoSpace), failed("no-space"));
            assert_eq!(kind(ZoneError::PermissionDenied), failed("permission-denied"));
            assert_eq!(kind(aside), failed("left-aside"));
            assert_eq!(kind(sidecar), failed("sidecar-of"));
            assert_eq!(kind(ZoneError::Failed { kind: "wrong-token".to_owned() }), failed("wrong-token"));
            assert_eq!(of_zone(&Ok(())), TraceResult::Ok);
        }

        #[test]
        fn a_call_that_succeeded_is_ok() {
            assert_eq!(of_io(&Ok(())), TraceResult::Ok);
            assert_eq!(of_errno::<()>(&Ok(())), TraceResult::Ok);
            assert_eq!(of_rename::<()>(&Ok(())), TraceResult::Ok);
            assert_eq!(of_copy::<()>(&Ok(())), TraceResult::Ok);
            assert_eq!(of_trash::<()>(&Ok(())), TraceResult::Ok);
        }

        #[test]
        fn the_items_are_those_the_operation_names() {
            let items = vec![at("/s/a"), at("/s/b")];
            let copy = Operation::Copy {
                items: items.clone(),
                to: Destination::Into(at("/s/d")),
                options: CopyOptions::default(),
            };
            let delete = Operation::Delete { items, mode: DeleteMode::Trash };
            let folder = Operation::MakeFolder { parent: at("/s"), name: "n".to_owned() };
            assert_eq!([items_of(&copy), items_of(&delete), items_of(&folder)], [2, 2, 1]);
        }
    }
}
