//! Hardware and OS inventory. The first-run wizard, the doctor and the
//! model-fit calculator all read from this single source of truth.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpuArchitecture {
    AppleSilicon,
    IntelX86_64,
    Arm64,
    X86_64,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareInventory {
    pub architecture: CpuArchitecture,
    /// Exact chip name, e.g. "Apple M4 Pro".
    pub chip: String,
    pub logical_cpus: u32,
    /// Total unified/system memory in bytes.
    pub total_memory_bytes: u64,
    /// Memory not currently claimed, best-effort.
    pub available_memory_bytes: u64,
    pub total_disk_bytes: u64,
    pub available_disk_bytes: u64,
    /// Whether the process is running under Rosetta translation (Mac only).
    pub rosetta_translated: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsInventory {
    pub name: String,
    pub version: String,
    pub build: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemSnapshot {
    pub hardware: HardwareInventory,
    pub os: OsInventory,
    pub captured_at: chrono::DateTime<chrono::Utc>,
}

pub trait SystemInventory: Send + Sync {
    fn snapshot(&self) -> crate::Result<SystemSnapshot>;
}
