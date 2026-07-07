//! shypad — lightweight, glassy Wayland-native markdown sticky notes.
//!
//! This crate is split into a pure, GTK-free core (note model, storage, config,
//! theme CSS generation, markdown parsing) and a GTK/layer-shell UI layer added
//! on top. Keeping the core GTK-free keeps it fast to unit-test.

pub mod config;
pub mod markdown;
pub mod note;
pub mod store;
pub mod theme;
