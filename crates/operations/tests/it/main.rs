//! The integration tests of this crate: one binary, so a rebuild links once.

#![cfg(test)]

mod conflict;
mod copy;
mod copy_plan;
mod copying;
mod delete;
mod make;
mod measure;
mod move_to_new_folder;
mod rename;
mod support;
mod transfer;
mod write_text;
mod zones;
