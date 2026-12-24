//! Sandboxes of Childhood Commander (development only): the case files, their checks and the generator.
//!
//! A case file describes the cases of one feature: the tree to lay out, the steps to run and the tree expected after.
//! It is read and checked before anything is written, so a misspelt key, a path that climbs out or a link that points
//! out of the sandbox is refused first. This crate is never a dependency of the app.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod careful_fs;
mod case_checks;
mod case_file;
mod case_path;
mod checklist;
mod cli;
mod disk_checks;
mod disk_spec;
mod generate;
mod phone_checks;
mod phone_spec;

pub use case_file::{
    Case, CaseFile, CaseFileError, CaseKind, CaseValue, DirSpec, Expect, Expected, FileSpec, LinkSpec, Side, Step,
    ViewerExpected, setting_words,
};
pub use checklist::checklist;
pub use cli::{Line, Run, run};
pub use disk_spec::{DiskAct, DiskKind, DiskRefusal, DiskSpec, SpaceSpec};
pub use generate::{GenerateError, Generated, generate};
pub use phone_spec::{
    PhoneAbility, PhoneAct, PhoneExpected, PhoneFail, PhoneFileSpec, PhoneSpec, PhoneState, SecondEntrySpec,
    StorageSpec,
};
