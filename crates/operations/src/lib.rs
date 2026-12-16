//! The file operations of Childhood Commander, and how far they may reach: a sandbox's folder opened once
//! (`SandboxRoot`) and the `Reach` that admits a path for an act only strictly inside the sandbox's `home`, never
//! through a link and only while the sandbox's marker is still valid. The only way to a path for a change is the
//! `Admitted` token it hands out. A dry run (`DryRun`) checks every act the same way, admits nothing and logs each
//! operation's would-be acts as a line of a JSON-lines file. `GuardedOperations` puts every path of an operation
//! through the reach before the executor sees it; `GuardedPrograms` puts a user command's program, its folder and its
//! path arguments through the reach before the program runs (a dry run logs it and starts nothing). `GuardedDisks` puts
//! the eject, the unmount and the mount of a disk behind the build's `DiskRule`: a dry run none, a sandbox disk images
//! alone. The real disk's reach, and the rule of every disk, exist only in a release build. `DiskCopier` is the core's
//! `Copier` on the real disk. The single deletion point (`deletion.rs`) is the only code that removes, replaces or
//! renames onto a name, on `Admitted` paths; the sandbox's Trash renames through it. `ZoneReach` joins the disk's reach
//! with a rule for the zones off the disk; the deletion point acts on such a zone only on the tokens it hands out;
//! `DiskFiles` is the disk behind the same port as such a zone, for a run between the two. The `ZoneExecutor` runs
//! every operation that touches such a zone, each side through its files; the `Executor` runs every operation of the
//! disk alone on its ports (`DiskPorts`: the Trash, the copier, the volumes). Both admit each act's paths right before
//! it.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod deletion;
mod disk_copier;
mod dry_run;
mod executor;
mod guarded;
mod guarded_disks;
mod guarded_programs;
mod io_kind;
mod prefix;
mod reach;
mod room;
mod run_log;
mod same_disk;
mod sandbox_root;
mod sidecar;
mod steps;
mod system;
#[cfg(test)]
mod test_sandbox;
mod trash;
#[cfg(test)]
mod volume_probe;
mod zone_reach;
mod zones;

pub use disk_copier::DiskCopier;
pub use dry_run::{ActRecord, Check, DryRun, DryRunRecord, ProgramRecord, WouldBe, would_be_acts};
pub use executor::{DiskPorts, Executor};
pub use guarded::GuardedOperations;
pub use guarded_disks::{DiskRule, GuardedDisks};
pub use guarded_programs::GuardedPrograms;
pub use prefix::{PrefixError, is_prefix_of};
pub use reach::{Admitted, Reach, ReachError, Role};
pub use run_log::{JsonlRunLog, RunId, RunLogError};
pub use sandbox_root::{SandboxError, SandboxRoot};
pub use trash::{RefusingTrash, SandboxTrash};
pub use zone_reach::{ZoneReach, ZoneRule};
pub use zones::ZoneExecutor;
