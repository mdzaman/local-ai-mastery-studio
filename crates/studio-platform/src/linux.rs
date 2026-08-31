//! Linux adapter. Compile-level in V1 (ADR 0010): the types exist, build and
//! unit-test on Linux, and every probe returns `Unsupported` naming the V2
//! milestone. Real implementations land in the Linux release.

use crate::inventory::{SystemInventory, SystemSnapshot};
use crate::secrets::{Redacted, SecretStore};
use crate::{PathLayout, Platform, PlatformAdapter, PlatformError};
use std::path::PathBuf;

pub struct LinuxAdapter {
    inventory: LinuxInventory,
    secrets: LinuxSecrets,
    paths: LinuxPaths,
}

impl LinuxAdapter {
    pub fn new() -> Self {
        Self {
            inventory: LinuxInventory,
            secrets: LinuxSecrets,
            paths: LinuxPaths,
        }
    }
}
impl Default for LinuxAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformAdapter for LinuxAdapter {
    fn platform(&self) -> Platform {
        Platform::Linux
    }
    fn inventory(&self) -> &dyn SystemInventory {
        &self.inventory
    }
    fn secrets(&self) -> &dyn SecretStore {
        &self.secrets
    }
    fn paths(&self) -> &dyn PathLayout {
        &self.paths
    }
}

pub struct LinuxInventory;
impl SystemInventory for LinuxInventory {
    fn snapshot(&self) -> crate::Result<SystemSnapshot> {
        Err(PlatformError::Unsupported {
            platform: Platform::Linux,
            operation: "system inventory",
            milestone: "V2 (Linux)",
        })
    }
}

pub struct LinuxSecrets;
impl SecretStore for LinuxSecrets {
    fn set(&self, _: &str, _: &str, _: &Redacted) -> crate::Result<()> {
        Err(PlatformError::Unsupported {
            platform: Platform::Linux,
            operation: "secret storage",
            milestone: "V2 (Linux)",
        })
    }
    fn get(&self, _: &str, _: &str) -> crate::Result<Option<Redacted>> {
        Err(PlatformError::Unsupported {
            platform: Platform::Linux,
            operation: "secret storage",
            milestone: "V2 (Linux)",
        })
    }
    fn delete(&self, _: &str, _: &str) -> crate::Result<()> {
        Err(PlatformError::Unsupported {
            platform: Platform::Linux,
            operation: "secret storage",
            milestone: "V2 (Linux)",
        })
    }
}

pub struct LinuxPaths;
impl PathLayout for LinuxPaths {
    fn data_dir(&self) -> PathBuf {
        std::env::var("STUDIO_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                PathBuf::from(std::env::var("XDG_DATA_HOME").unwrap_or_else(|_| {
                    format!(
                        "{}/.local/share",
                        std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())
                    )
                }))
                .join("local-ai-mastery-studio")
            })
    }
    fn workspaces_dir(&self) -> PathBuf {
        self.data_dir().join("workspaces")
    }
    fn cache_dir(&self) -> PathBuf {
        self.data_dir().join("cache")
    }
    fn logs_dir(&self) -> PathBuf {
        self.data_dir().join("logs")
    }
}
