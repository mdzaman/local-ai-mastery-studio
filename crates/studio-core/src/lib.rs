//! Shared core of Local AI Mastery Studio.
//!
//! Owns application state (SQLite), the port broker, the typed command
//! registry, the component model, the curriculum model and the lab engine.
//! The GUI, CLI and daemon are all thin fronts over this crate.

pub mod commands;
pub mod component;
pub mod curriculum;
pub mod labs;
pub mod ports;
pub mod state;

pub use studio_platform as platform;
