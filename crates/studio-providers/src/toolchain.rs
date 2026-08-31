//! Developer toolchain detection: git, Homebrew, Xcode CLT, Node, Rust,
//! system Python presence (informational only — Studio never uses or touches
//! system Python; managed environments come from uv).

use crate::ComponentProvider;
use studio_core::commands::binary_allowlist;
use studio_core::component::*;
use studio_platform::process::{run, CommandSpec};

pub struct SimpleTool {
    pub id: &'static str,
    pub name: &'static str,
    pub binary: &'static str,
    pub version_args: &'static [&'static str],
    pub official_url: &'static str,
    pub install_steps: &'static [&'static str],
    pub package_command_preview: Option<&'static str>,
}

pub const TOOLS: &[SimpleTool] = &[
    SimpleTool {
        id: "git", name: "Git", binary: "git", version_args: &["--version"],
        official_url: "https://git-scm.com/download/mac",
        install_steps: &[
            "Git ships with the Xcode Command Line Tools.",
            "Run the Xcode CLT installer, or install via Homebrew.",
        ],
        package_command_preview: Some("brew install git"),
    },
    SimpleTool {
        id: "homebrew", name: "Homebrew", binary: "brew", version_args: &["--version"],
        official_url: "https://brew.sh",
        install_steps: &[
            "Open brew.sh and copy the official install command from the page.",
            "Run it in Terminal; it will ask for your administrator password through the normal macOS prompt.",
            "Studio never runs this for you: piping a remote script to a shell is exactly what Studio refuses to automate.",
        ],
        package_command_preview: None,
    },
    SimpleTool {
        id: "node", name: "Node.js", binary: "node", version_args: &["--version"],
        official_url: "https://nodejs.org/en/download",
        install_steps: &["Install the LTS release from the official download page, or via Homebrew."],
        package_command_preview: Some("brew install node"),
    },
    SimpleTool {
        id: "rust", name: "Rust toolchain", binary: "cargo", version_args: &["--version"],
        official_url: "https://www.rust-lang.org/tools/install",
        install_steps: &["Install via rustup from the official page."],
        package_command_preview: Some("brew install rustup"),
    },
    SimpleTool {
        id: "python-system", name: "Python (system, informational)", binary: "python3", version_args: &["--version"],
        official_url: "https://www.python.org/downloads/",
        install_steps: &[
            "Studio does not use or modify system Python.",
            "Lab environments are created per-workspace with uv; install uv instead.",
        ],
        package_command_preview: None,
    },
];

pub struct ToolProvider(pub &'static SimpleTool);

impl ComponentProvider for ToolProvider {
    fn component_id(&self) -> &'static str {
        self.0.id
    }
    fn display_name(&self) -> &'static str {
        self.0.name
    }
    fn detect(&self) -> ComponentReport {
        let t = self.0;
        let mut checks = Vec::new();
        let mut version = None;

        let status = match binary_allowlist(t.binary) {
            None => ComponentStatus::NotDetected,
            Some(bin) => {
                let spec = CommandSpec::new(&bin, t.version_args);
                let preview = spec.preview();
                match run(&spec) {
                    Ok(tr) if tr.success() => {
                        let v = tr.stdout.trim().to_string();
                        checks.push(CheckResult {
                            check_id: format!("{}.version", t.id),
                            title: "Version probe".into(),
                            command_preview: preview,
                            passed: true,
                            detail: v.clone(),
                            duration_ms: tr.duration_ms,
                        });
                        version = Some(v);
                        ComponentStatus::Healthy
                    }
                    Ok(tr) => {
                        checks.push(CheckResult {
                            check_id: format!("{}.version", t.id),
                            title: "Version probe".into(),
                            command_preview: preview,
                            passed: false,
                            detail: tr.stderr.trim().to_string(),
                            duration_ms: tr.duration_ms,
                        });
                        ComponentStatus::InstalledButUnhealthy
                    }
                    Err(e) => {
                        checks.push(CheckResult {
                            check_id: format!("{}.version", t.id),
                            title: "Version probe".into(),
                            command_preview: preview,
                            passed: false,
                            detail: e.to_string(),
                            duration_ms: 0,
                        });
                        ComponentStatus::InstalledButUnhealthy
                    }
                }
            }
        };

        ComponentReport {
            component_id: t.id.to_string(),
            display_name: t.name.to_string(),
            status,
            version,
            checks,
            available_actions: actions_for(status),
            install_guidance: Some(InstallGuidance {
                steps: t.install_steps.iter().map(|s| s.to_string()).collect(),
                official_url: t.official_url.to_string(),
                package_command_preview: t.package_command_preview.map(String::from),
            }),
            checked_at: chrono::Utc::now(),
        }
    }
}

/// Xcode Command Line Tools: presence is `xcode-select -p` printing a path.
pub struct XcodeCltProvider;

impl ComponentProvider for XcodeCltProvider {
    fn component_id(&self) -> &'static str {
        "xcode-clt"
    }
    fn display_name(&self) -> &'static str {
        "Xcode Command Line Tools"
    }
    fn detect(&self) -> ComponentReport {
        let spec = CommandSpec::new("/usr/bin/xcode-select", &["-p"]);
        let preview = spec.preview();
        let (status, checks) = match run(&spec) {
            Ok(tr) if tr.success() => (
                ComponentStatus::Healthy,
                vec![CheckResult {
                    check_id: "xcode-clt.path".into(),
                    title: "Developer directory".into(),
                    command_preview: preview,
                    passed: true,
                    detail: tr.stdout.trim().to_string(),
                    duration_ms: tr.duration_ms,
                }],
            ),
            Ok(tr) => (
                ComponentStatus::NotDetected,
                vec![CheckResult {
                    check_id: "xcode-clt.path".into(),
                    title: "Developer directory".into(),
                    command_preview: preview,
                    passed: false,
                    detail: tr.stderr.trim().to_string(),
                    duration_ms: tr.duration_ms,
                }],
            ),
            Err(e) => (
                ComponentStatus::NotDetected,
                vec![CheckResult {
                    check_id: "xcode-clt.path".into(),
                    title: "Developer directory".into(),
                    command_preview: preview,
                    passed: false,
                    detail: e.to_string(),
                    duration_ms: 0,
                }],
            ),
        };
        ComponentReport {
            component_id: "xcode-clt".into(),
            display_name: "Xcode Command Line Tools".into(),
            status,
            version: None,
            checks,
            available_actions: actions_for(status),
            install_guidance: Some(InstallGuidance {
                steps: vec![
                    "Run the official Apple installer: it opens a macOS dialog.".into(),
                    "Command preview: xcode-select --install".into(),
                ],
                official_url: "https://developer.apple.com/xcode/resources/".into(),
                package_command_preview: Some("xcode-select --install".into()),
            }),
            checked_at: chrono::Utc::now(),
        }
    }
}
