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

/// SHA-256 convenience used by evidence capture.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut out = [0u8; 32];
    out.copy_from_slice(&Sha256::digest(bytes));
    out
}
