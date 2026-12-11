//! Test helpers of Childhood Commander (dev only): fixture trees built in temporary folders, never in the real home
//! folder, a report of a tree to compare with a golden file, and fakes of the core's ports that need no disk and no
//! wall clock: `FakeClock`, `FakeContent`, `FakeCopier` (wrapping a real copier), `FakeFolderSource`, `FakePrograms`,
//! `FakeTrash`, `FakeVolumes`, `FakeZones`, `FixedKeyboard`, `MemorySelectionList`, `MemorySettingsStore`,
//! `RecordingOperations` and `ScriptedQuestions`, with the `Gate` that holds a slow one. `ModuleHarness` runs a
//! module's action on a fake folder and `check_module` asserts the contract every module keeps.

#![forbid(unsafe_code)]

mod fake_clock;
mod fake_content;
mod fake_copier;
mod fake_keyboard;
mod fake_programs;
mod fake_source;
mod fake_trash;
mod fake_volumes;
mod fake_zones;
mod fixture_tree;
mod gate;
mod harness;
mod lock;
mod memory_recent;
mod memory_selection_list;
mod memory_settings;
mod recording_operations;
mod scripted_questions;
mod tree_report;
mod tree_snapshot;

pub use fake_clock::FakeClock;
pub use fake_content::FakeContent;
pub use fake_copier::{CopierCall, FakeCopier};
pub use fake_keyboard::FixedKeyboard;
pub use fake_programs::FakePrograms;
pub use fake_source::FakeFolderSource;
pub use fake_trash::FakeTrash;
pub use fake_volumes::{FakeVolumes, apfs_volume};
pub use fake_zones::{FakeZones, startup_disk};
pub use fixture_tree::{FixtureError, FixtureTree, Node};
pub use gate::Gate;
pub use harness::{ContractProblem, HarnessError, HarnessRun, ModuleHarness, check_module, check_outcome_texts};
pub use memory_recent::MemoryRecent;
pub use memory_selection_list::{MEMORY_SELECTION_LIST, MemorySelectionList};
pub use memory_settings::MemorySettingsStore;
pub use recording_operations::RecordingOperations;
pub use scripted_questions::{ScriptedQuestions, ScriptedReply};
pub use tree_report::{ReportError, tree_report};
pub use tree_snapshot::TreeSnapshot;
