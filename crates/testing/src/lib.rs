//! Test helpers of Childhood Commander (dev only): fixture trees built in temporary folders, never in the real home
//! folder, and a report of a tree to compare with a golden file.

#![forbid(unsafe_code)]

mod fixture_tree;
mod tree_report;

pub use fixture_tree::{FixtureError, FixtureTree, Node};
pub use tree_report::{ReportError, tree_report};
