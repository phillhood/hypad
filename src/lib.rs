//! shypad — lightweight, glassy Wayland-native markdown sticky notes.
//!
//! The crate is a pure, toolkit-agnostic core (note model, storage, config,
//! markdown parsing) with an Iced + layer-shell UI layer on top. Keeping the
//! core UI-free keeps it fast to unit-test.

pub mod config;
pub mod geometry;
pub mod ipc;
pub mod markdown;
pub mod note;
pub mod store;
