//! Test helpers of Childhood Commander (dev only): fixture trees built in temporary folders, never in the real home
//! folder, a report of a tree to compare with a golden file, and fakes of the core's ports that need no disk and no
//! wall clock: `FakeClock`, `FakeContent`, `FakeCopier` (wrapping a real copier), `FakeDesktop`, `FakeDisks`,
//! `FakeFolderSource`, `FakePreviews`, `FakePrograms`, `FakeSpace`, `FakeTrash`, `FakeVolumes`, `FakeZones`,
//! `FixedKeyboard`, `MemoryNavigation`, `MemorySelectionList`, `MemorySettingsStore`, `MemoryZoneFiles`,
//! `RecordingOperations`, `RecordingTrace` and `ScriptedQuestions`, with the `Gate` that holds a slow one.
//! `remove_item`, `rename_item`, `move_item` and `swap_items` are the tests' way to what only the deletion point calls.
//! `ModuleHarness` runs a module's action on a fake folder and `check_module` asserts the contract every module keeps.
//! `hex_fixture` reads the bytes of the phones' protocol from `fixtures/mtp/`, and `FakeUsbBus` with its `FakePhone`s
//! answers them on the wire.

#![forbid(unsafe_code)]

mod fake_clock;
mod fake_content;
mod fake_copier;
mod fake_desktop;
mod fake_disks;
mod fake_keyboard;
mod fake_phone;
mod fake_previews;
mod fake_programs;
mod fake_source;
mod fake_space;
mod fake_trash;
mod fake_usb_bus;
mod fake_volumes;
mod fake_zones;
mod fixture_tree;
mod gate;
mod harness;
mod hex_fixture;
mod lock;
mod memory_navigation;
mod memory_recent;
mod memory_selection_list;
mod memory_settings;
mod memory_zone_files;
mod recording_operations;
mod recording_trace;
mod scripted_questions;
mod tree_report;
mod tree_snapshot;
mod zone_acts;

pub use fake_clock::FakeClock;
pub use fake_content::{ContentRead, FakeContent};
pub use fake_copier::{CopierCall, FakeCopier};
pub use fake_desktop::FakeDesktop;
pub use fake_disks::{FakeDisks, disk, startup_volume};
pub use fake_keyboard::FixedKeyboard;
pub use fake_phone::{
    Ability, FakePhone, Fault, Leftover, LeftoverActs, PhoneCall, PhoneObject, PhoneOperation, phone_byte,
};
pub use fake_previews::FakePreviews;
pub use fake_programs::FakePrograms;
pub use fake_source::FakeFolderSource;
pub use fake_space::FakeSpace;
pub use fake_trash::FakeTrash;
pub use fake_usb_bus::FakeUsbBus;
pub use fake_volumes::{FakeVolumes, apfs_volume, exfat_volume, fat_volume};
pub use fake_zones::{FakeZones, not_mounted, startup_disk};
pub use fixture_tree::{FixtureError, FixtureTree, Node};
pub use gate::Gate;
pub use harness::{ContractProblem, HarnessError, HarnessRun, ModuleHarness, check_module, check_outcome_texts};
pub use hex_fixture::{hex_fixture, parse_hex};
pub use memory_navigation::MemoryNavigation;
pub use memory_recent::MemoryRecent;
pub use memory_selection_list::{MEMORY_SELECTION_LIST, MemorySelectionList};
pub use memory_settings::MemorySettingsStore;
pub use memory_zone_files::{LeftBehind, MemoryNode, MemoryZoneFiles, ZoneCall, ZoneCallKind};
pub use recording_operations::RecordingOperations;
pub use recording_trace::RecordingTrace;
pub use scripted_questions::{ScriptedQuestions, ScriptedReply};
pub use tree_report::{ReportError, tree_report};
pub use tree_snapshot::TreeSnapshot;
pub use zone_acts::{move_item, remove_item, rename_item, swap_items};
