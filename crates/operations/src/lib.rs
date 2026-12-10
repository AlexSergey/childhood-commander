//! The file operations of Childhood Commander. For now, how far they may reach: a sandbox's folder opened once
//! (`SandboxRoot`) and the `Reach` that admits a path for an act only strictly inside the sandbox's `home`, never
//! through a link and only while the sandbox's marker is still valid. The only way to a path for a change is the
//! `Admitted` token it hands out. A dry run (`DryRun`) checks every act the same way, admits nothing and logs each
//! operation's would-be acts as a line of a JSON-lines file. `GuardedOperations` puts every path of an operation
//! through the reach before the executor sees it; `GuardedPrograms` puts a user command's program, its folder and its
//! path arguments through the reach before the program runs (a dry run logs it and starts nothing). The real disk's
//! reach exists only in a release build. `DiskCopier` is the core's `Copier` on the real disk. The single deletion
//! point (`deletion.rs`) is the only code that removes, replaces or renames onto a name, on `Admitted` paths; the
//! sandbox's Trash renames through it. The `Executor` runs an operation on its ports (`DiskPorts`: the Trash, the
//! copier, the volumes), admitting each act's paths right before it; for now a new folder, a new file, the delete, the
//! copy into a folder, and the plan and question of a move.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod deletion;
mod disk_copier;
mod dry_run;
mod executor;
mod guarded;
mod guarded_programs;
mod io_kind;
mod prefix;
mod reach;
mod run_log;
mod sandbox_root;
#[cfg(test)]
mod test_sandbox;
mod trash;

pub use disk_copier::DiskCopier;
pub use dry_run::{ActRecord, Check, DryRun, DryRunRecord, ProgramRecord, WouldBe, would_be_acts};
pub use executor::{DiskPorts, Executor};
pub use guarded::GuardedOperations;
pub use guarded_programs::GuardedPrograms;
pub use prefix::{PrefixError, is_prefix_of};
pub use reach::{Admitted, Reach, ReachError, Role};
pub use run_log::{JsonlRunLog, RunId, RunLogError};
pub use sandbox_root::{SandboxError, SandboxRoot};
pub use trash::{RefusingTrash, SandboxTrash};
