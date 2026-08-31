//! Windows adapter. Compile-level in V1 (ADR 0010); real implementation lands
//! in the V3 (Windows) release.

use crate::inventory::{SystemInventory, SystemSnapshot};
use crate::secrets::{Redacted, SecretStore};
use crate::{PathLayout, Platform, PlatformAdapter, PlatformError};
use std::path::PathBuf;

pub struct WindowsAdapter {
    inventory: WindowsInventory,
    secrets: WindowsSecrets,
    paths: WindowsPaths,
}

impl WindowsAdapter {
    pub fn new() -> Self {
        Self {
            inventory: WindowsInventory,
            secrets: WindowsSecrets,
            paths: WindowsPaths,
        }
    }
}
impl Default for WindowsAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformAdapter for WindowsAdapter {
    fn platform(&self) -> Platform {
        Platform::Windows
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

pub struct WindowsInventory;
impl SystemInventory for WindowsInventory {
    fn snapshot(&self) -> crate::Result<SystemSnapshot> {
        Err(PlatformError::Unsupported {
            platform: Platform::Windows,
            operation: "system inventory",
            milestone: "V3 (Windows)",
        })
    }
}

pub struct WindowsSecrets;
impl SecretStore for WindowsSecrets {
    fn set(&self, _: &str, _: &str, _: &Redacted) -> crate::Result<()> {
        Err(PlatformError::Unsupported {
            platform: Platform::Windows,
            operation: "secret storage",
            milestone: "V3 (Windows)",
        })
    }
    fn get(&self, _: &str, _: &str) -> crate::Result<Option<Redacted>> {
        Err(PlatformError::Unsupported {
            platform: Platform::Windows,
            operation: "secret storage",
            milestone: "V3 (Windows)",
        })
    }
    fn delete(&self, _: &str, _: &str) -> crate::Result<()> {
        Err(PlatformError::Unsupported {
            platform: Platform::Windows,
            operation: "secret storage",
            milestone: "V3 (Windows)",
        })
    }
}

pub struct WindowsPaths;
impl PathLayout for WindowsPaths {
    fn data_dir(&self) -> PathBuf {
        std::env::var("STUDIO_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| "C:/ProgramData".into()))
                    .join("LocalAIMasteryStudio")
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
