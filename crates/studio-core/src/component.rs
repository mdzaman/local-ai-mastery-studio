//! The component model shared by the first-run wizard, Setup & Doctor, and
//! the providers crate: the nine lifecycle states and the standard actions.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentStatus {
    NotDetected,
    DetectedButUnsupported,
    InstalledButStopped,
    InstalledButUnhealthy,
    Healthy,
    UpdateAvailable,
    RepairRequired,
    BlockedByPermissions,
    IncompatibleWithHardware,
}

impl ComponentStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NotDetected => "not_detected",
            Self::DetectedButUnsupported => "detected_but_unsupported",
            Self::InstalledButStopped => "installed_but_stopped",
            Self::InstalledButUnhealthy => "installed_but_unhealthy",
            Self::Healthy => "healthy",
            Self::UpdateAvailable => "update_available",
            Self::RepairRequired => "repair_required",
            Self::BlockedByPermissions => "blocked_by_permissions",
            Self::IncompatibleWithHardware => "incompatible_with_hardware",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentAction {
    Learn,
    Install,
    OpenOfficialInstaller,
    Verify,
    Start,
    Stop,
    Restart,
    Repair,
    Upgrade,
    ViewLogs,
    ExplainFailure,
    RemoveManagedData,
}

/// One check inside a component verification, with its command preview so the
/// UI can show exactly what ran (or would run).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResult {
    pub check_id: String,
    pub title: String,
    /// Human-readable command preview; empty for pure API probes.
    pub command_preview: String,
    pub passed: bool,
    pub detail: String,
    pub duration_ms: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentReport {
    pub component_id: String,
    pub display_name: String,
    pub status: ComponentStatus,
    pub version: Option<String>,
    pub checks: Vec<CheckResult>,
    /// Which standard actions currently make sense for this status.
    pub available_actions: Vec<ComponentAction>,
    /// Official installation guidance; never a bypass of OS security.
    pub install_guidance: Option<InstallGuidance>,
    pub checked_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallGuidance {
    /// Ordered, human-readable steps.
    pub steps: Vec<String>,
    /// Official download / docs URL opened in the user's browser.
    pub official_url: String,
    /// Optional package-manager command preview (never auto-executed).
    pub package_command_preview: Option<String>,
}

pub fn actions_for(status: ComponentStatus) -> Vec<ComponentAction> {
    use ComponentAction::*;
    match status {
        ComponentStatus::NotDetected => vec![Learn, Install, OpenOfficialInstaller, Verify],
        ComponentStatus::DetectedButUnsupported => {
            vec![Learn, ExplainFailure, Upgrade, OpenOfficialInstaller]
        }
        ComponentStatus::InstalledButStopped => vec![Learn, Start, Verify, ViewLogs],
        ComponentStatus::InstalledButUnhealthy => {
            vec![Learn, Restart, Repair, Verify, ViewLogs, ExplainFailure]
        }
        ComponentStatus::Healthy => vec![
            Learn,
            Verify,
            Stop,
            Restart,
            ViewLogs,
            Upgrade,
            RemoveManagedData,
        ],
        ComponentStatus::UpdateAvailable => vec![Learn, Upgrade, Verify, ViewLogs],
        ComponentStatus::RepairRequired => {
            vec![Learn, Repair, ExplainFailure, ViewLogs, RemoveManagedData]
        }
        ComponentStatus::BlockedByPermissions => vec![Learn, ExplainFailure, OpenOfficialInstaller],
        ComponentStatus::IncompatibleWithHardware => vec![Learn, ExplainFailure],
    }
}
