//! macOS adapter: sysctl-backed inventory, Keychain-backed secrets,
//! `~/Library/Application Support` path layout.

use crate::inventory::*;
use crate::process::{run, CommandSpec};
use crate::secrets::{Redacted, SecretStore};
use crate::{PathLayout, Platform, PlatformAdapter, PlatformError};
use std::path::PathBuf;

pub struct MacAdapter {
    inventory: MacInventory,
    secrets: MacKeychain,
    paths: MacPaths,
}

impl MacAdapter {
    pub fn new() -> Self {
        Self {
            inventory: MacInventory,
            secrets: MacKeychain,
            paths: MacPaths::new(),
        }
    }
}

impl Default for MacAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformAdapter for MacAdapter {
    fn platform(&self) -> Platform {
        Platform::Macos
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

pub struct MacInventory;

fn sysctl(name: &str) -> crate::Result<String> {
    let t = run(&CommandSpec::new("/usr/sbin/sysctl", &["-n", name]))?;
    if !t.success() {
        return Err(PlatformError::Probe(format!(
            "sysctl -n {name} failed: {}",
            t.stderr.trim()
        )));
    }
    Ok(t.stdout.trim().to_string())
}

impl SystemInventory for MacInventory {
    fn snapshot(&self) -> crate::Result<SystemSnapshot> {
        let chip = sysctl("machdep.cpu.brand_string")?;
        let logical_cpus: u32 = sysctl("hw.ncpu")?
            .parse()
            .map_err(|e| PlatformError::Probe(format!("hw.ncpu: {e}")))?;
        let total_memory_bytes: u64 = sysctl("hw.memsize")?
            .parse()
            .map_err(|e| PlatformError::Probe(format!("hw.memsize: {e}")))?;

        let architecture = if chip.starts_with("Apple") {
            CpuArchitecture::AppleSilicon
        } else if chip.to_lowercase().contains("intel") {
            CpuArchitecture::IntelX86_64
        } else {
            CpuArchitecture::Unknown
        };

        // proc_translated: 1 when this process runs under Rosetta 2. On Apple
        // Silicon macOS the key exists; on Intel it is absent, which is fine.
        let rosetta_translated = sysctl("sysctl.proc_translated").ok().map(|v| v == "1");

        // Available memory: free + inactive pages from vm_stat.
        let available_memory_bytes = {
            let t = run(&CommandSpec::new("/usr/bin/vm_stat", &[]))?;
            let mut page_size: u64 = 16384;
            if let Some(l) = t.stdout.lines().next() {
                if let Some(ps) = l.split("page size of").nth(1) {
                    page_size = ps
                        .trim()
                        .trim_end_matches(" bytes)")
                        .trim()
                        .parse()
                        .unwrap_or(16384);
                }
            }
            let mut pages: u64 = 0;
            for line in t.stdout.lines() {
                for key in ["Pages free:", "Pages inactive:", "Pages speculative:"] {
                    if let Some(rest) = line.strip_prefix(key) {
                        pages += rest
                            .trim()
                            .trim_end_matches('.')
                            .parse::<u64>()
                            .unwrap_or(0);
                    }
                }
            }
            pages * page_size
        };

        // Disk: statfs on the data volume via df.
        let (total_disk_bytes, available_disk_bytes) = {
            let t = run(&CommandSpec::new(
                "/bin/df",
                &["-k", "/System/Volumes/Data"],
            ))?;
            let mut total = 0u64;
            let mut avail = 0u64;
            if let Some(line) = t.stdout.lines().nth(1) {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() >= 4 {
                    total = cols[1].parse::<u64>().unwrap_or(0) * 1024;
                    avail = cols[3].parse::<u64>().unwrap_or(0) * 1024;
                }
            }
            (total, avail)
        };

        let os = {
            let name = run(&CommandSpec::new("/usr/bin/sw_vers", &["-productName"]))?
                .stdout
                .trim()
                .to_string();
            let version = run(&CommandSpec::new("/usr/bin/sw_vers", &["-productVersion"]))?
                .stdout
                .trim()
                .to_string();
            let build = run(&CommandSpec::new("/usr/bin/sw_vers", &["-buildVersion"]))?
                .stdout
                .trim()
                .to_string();
            OsInventory {
                name,
                version,
                build: Some(build),
            }
        };

        Ok(SystemSnapshot {
            hardware: HardwareInventory {
                architecture,
                chip,
                logical_cpus,
                total_memory_bytes,
                available_memory_bytes,
                total_disk_bytes,
                available_disk_bytes,
                rosetta_translated,
            },
            os,
            captured_at: chrono::Utc::now(),
        })
    }
}

/// Login-Keychain secret store. Uses the `security` CLI so no extra framework
/// bindings are needed; the secret travels via argv to Apple's signed binary
/// and is never written to disk by Studio.
pub struct MacKeychain;

const SECURITY: &str = "/usr/bin/security";

impl SecretStore for MacKeychain {
    fn set(&self, service: &str, account: &str, value: &Redacted) -> crate::Result<()> {
        let t = run(&CommandSpec::new(
            SECURITY,
            &[
                "add-generic-password",
                "-U",
                "-s",
                service,
                "-a",
                account,
                "-w",
                &value.0,
            ],
        ))?;
        if !t.success() {
            return Err(PlatformError::Probe(format!(
                "keychain write failed: {}",
                t.stderr.trim()
            )));
        }
        Ok(())
    }

    fn get(&self, service: &str, account: &str) -> crate::Result<Option<Redacted>> {
        let t = run(&CommandSpec::new(
            SECURITY,
            &["find-generic-password", "-s", service, "-a", account, "-w"],
        ))?;
        if t.exit_code == Some(44) || t.stderr.contains("could not be found") {
            return Ok(None);
        }
        if !t.success() {
            return Err(PlatformError::Probe(format!(
                "keychain read failed: {}",
                t.stderr.trim()
            )));
        }
        Ok(Some(Redacted(t.stdout.trim_end_matches('\n').to_string())))
    }

    fn delete(&self, service: &str, account: &str) -> crate::Result<()> {
        let t = run(&CommandSpec::new(
            SECURITY,
            &["delete-generic-password", "-s", service, "-a", account],
        ))?;
        if !t.success() && !t.stderr.contains("could not be found") {
            return Err(PlatformError::Probe(format!(
                "keychain delete failed: {}",
                t.stderr.trim()
            )));
        }
        Ok(())
    }
}

pub struct MacPaths {
    root: PathBuf,
}

impl MacPaths {
    pub fn new() -> Self {
        // STUDIO_DATA_DIR is an escape hatch for tests and CI sandboxes.
        let root = std::env::var("STUDIO_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                dirs_home().join("Library/Application Support/LocalAIMasteryStudio")
            });
        Self { root }
    }
}

impl Default for MacPaths {
    fn default() -> Self {
        Self::new()
    }
}

fn dirs_home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into()))
}

impl PathLayout for MacPaths {
    fn data_dir(&self) -> PathBuf {
        self.root.clone()
    }
    fn workspaces_dir(&self) -> PathBuf {
        self.root.join("workspaces")
    }
    fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }
    fn logs_dir(&self) -> PathBuf {
        self.root.join("logs")
    }
}
