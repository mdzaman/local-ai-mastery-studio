//! uv-managed Python. Studio never touches system Python (release-gate rule);
//! every lab workspace gets its own uv-created environment.

use crate::ComponentProvider;
use studio_core::commands::binary_allowlist;
use studio_core::component::*;
use studio_platform::process::{run, CommandSpec};

pub struct UvProvider;

impl ComponentProvider for UvProvider {
    fn component_id(&self) -> &'static str {
        "uv"
    }
    fn display_name(&self) -> &'static str {
        "uv (managed Python)"
    }

    fn detect(&self) -> ComponentReport {
        let mut checks = Vec::new();
        let status = match binary_allowlist("uv") {
            Some(bin) => {
                let spec = CommandSpec::new(&bin, &["--version"]);
                match run(&spec) {
                    Ok(tr) if tr.success() => {
                        checks.push(CheckResult {
                            check_id: "uv.version".into(),
                            title: "uv version".into(),
                            command_preview: spec.preview(),
                            passed: true,
                            detail: tr.stdout.trim().into(),
                            duration_ms: tr.duration_ms,
                        });
                        ComponentStatus::Healthy
                    }
                    _ => ComponentStatus::InstalledButUnhealthy,
                }
            }
            None => ComponentStatus::NotDetected,
        };
        ComponentReport {
            component_id: "uv".into(),
            display_name: "uv (managed Python)".into(),
            status,
            version: checks.first().map(|c| c.detail.clone()),
            checks,
            available_actions: actions_for(status),
            install_guidance: Some(InstallGuidance {
                steps: vec![
                    "Install uv via Homebrew (preferred) or the official installer page.".into(),
                    "uv creates isolated per-lab Python environments; your system Python is never modified.".into(),
                ],
                official_url: "https://docs.astral.sh/uv/getting-started/installation/".into(),
                package_command_preview: Some("brew install uv".into()),
            }),
            checked_at: chrono::Utc::now(),
        }
    }

    /// Full battery: create a scratch env, run a print from it, remove it.
    fn verify(&self) -> ComponentReport {
        let mut base = self.detect();
        if base.status != ComponentStatus::Healthy {
            return base;
        }
        let bin = binary_allowlist("uv").expect("healthy implies binary");
        let scratch = std::env::temp_dir().join("studio-uv-verify");
        let _ = std::fs::remove_dir_all(&scratch);
        let _ = std::fs::create_dir_all(&scratch);

        let mut venv = CommandSpec::new(&bin, &["venv", "--python", "3.12"]);
        venv.cwd = Some(scratch.to_string_lossy().into_owned());
        venv.timeout_secs = 300;
        let venv_result = run(&venv);
        let venv_ok = venv_result.as_ref().map(|t| t.success()).unwrap_or(false);
        base.checks.push(CheckResult {
            check_id: "uv.venv".into(),
            title: "Create isolated environment (Python 3.12)".into(),
            command_preview: venv.preview(),
            passed: venv_ok,
            detail: match &venv_result {
                Ok(t) if t.success() => "environment created; system Python untouched".into(),
                Ok(t) => t.stderr.trim().into(),
                Err(e) => e.to_string(),
            },
            duration_ms: venv_result.map(|t| t.duration_ms).unwrap_or(0),
        });

        if venv_ok {
            let py = scratch.join(".venv/bin/python");
            let spec = CommandSpec::new(
                py.to_string_lossy().as_ref(),
                &["-c", "import sys; print(sys.version.split()[0])"],
            );
            let r = run(&spec);
            let ok = r.as_ref().map(|t| t.success()).unwrap_or(false);
            base.checks.push(CheckResult {
                check_id: "uv.exec".into(),
                title: "Execute inside the managed environment".into(),
                command_preview: spec.preview(),
                passed: ok,
                detail: r.map(|t| t.stdout.trim().to_string()).unwrap_or_default(),
                duration_ms: 0,
            });
        }
        let _ = std::fs::remove_dir_all(&scratch);

        let all = base.checks.iter().all(|c| c.passed);
        base.status = if all {
            ComponentStatus::Healthy
        } else {
            ComponentStatus::InstalledButUnhealthy
        };
        base.available_actions = actions_for(base.status);
        base
    }
}
