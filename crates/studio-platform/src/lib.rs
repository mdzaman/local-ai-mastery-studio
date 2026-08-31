//! Platform adapter seam for Local AI Mastery Studio.
//!
//! Everything the product knows about the host OS crosses these traits
//! (ADR 0010). The core never calls `sysctl`, `security` or a package manager
//! directly; it asks the active [`PlatformAdapter`]. Linux and Windows ship
//! compile-level adapters from V1 so a macOS assumption cannot leak into core
//! logic — their methods return [`PlatformError::Unsupported`] until their
//! release milestones.

pub mod inventory;
pub mod process;
pub mod secrets;

pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod windows;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Macos,
    Linux,
    Windows,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Platform::Macos
        } else if cfg!(target_os = "windows") {
            Platform::Windows
        } else {
            Platform::Linux
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("operation not yet supported on {platform:?}: {operation} (ships in the {milestone} release)")]
    Unsupported {
        platform: Platform,
        operation: &'static str,
        milestone: &'static str,
    },
    #[error("probe failed: {0}")]
    Probe(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub type Result<T> = std::result::Result<T, PlatformError>;

/// The full adapter a platform must provide.
pub trait PlatformAdapter: Send + Sync {
    fn platform(&self) -> Platform;
    fn inventory(&self) -> &dyn inventory::SystemInventory;
    fn secrets(&self) -> &dyn secrets::SecretStore;
    fn paths(&self) -> &dyn PathLayout;
}

/// Where Studio keeps its state, workspaces, caches and logs.
pub trait PathLayout: Send + Sync {
    /// Application state root (SQLite database, resolved ports, evidence).
    fn data_dir(&self) -> std::path::PathBuf;
    /// Per-lab working directories.
    fn workspaces_dir(&self) -> std::path::PathBuf;
    /// Downloaded caches (models are NOT stored here; runtimes own model storage).
    fn cache_dir(&self) -> std::path::PathBuf;
    fn logs_dir(&self) -> std::path::PathBuf;
}

/// Construct the adapter for the running platform.
pub fn current_adapter() -> Box<dyn PlatformAdapter> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacAdapter::new())
    }
    #[cfg(all(target_os = "linux", not(target_os = "macos")))]
    {
        Box::new(linux::LinuxAdapter::new())
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsAdapter::new())
    }
}
