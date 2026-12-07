//! The file operations of Childhood Commander. For now, how far they may reach: a sandbox's folder opened once
//! (`SandboxRoot`) and the `Reach` that admits a path for an act only strictly inside the sandbox's `home`, never
//! through a link and only while the sandbox's marker is still valid. The only way to a path for a change is the
//! `Admitted` token it hands out. A dry run (`DryRun`) checks every act the same way, admits nothing and logs each
//! operation's would-be acts as a line of a JSON-lines file. `GuardedOperations` puts every path of an operation
//! through the reach before the executor sees it. The real disk's reach exists only in a release build.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod dry_run;
mod guarded;
mod prefix;
mod reach;
mod run_log;
mod sandbox_root;
#[cfg(test)]
mod test_sandbox;
mod trash;

pub use dry_run::{ActRecord, Check, DryRun, DryRunRecord, OperationKind, WouldBe, would_be_acts};
pub use guarded::GuardedOperations;
pub use prefix::{PrefixError, is_prefix_of};
pub use reach::{Admitted, Reach, ReachError, Role};
pub use run_log::{JsonlRunLog, RunId, RunLogError};
pub use sandbox_root::{SandboxError, SandboxRoot};
pub use trash::{RefusingTrash, SandboxTrash, Trash, TrashError};
