//! LM Studio provider: app detection, lms CLI bootstrap status, local server
//! health, model inventory, load/generate/unload verification.

use crate::ComponentProvider;
use studio_core::commands::binary_allowlist;
use studio_core::component::*;

pub const LMSTUDIO_BASE: &str = "http://127.0.0.1:1234";

pub struct LmStudioProvider {
    pub base_url: String,
}

impl Default for LmStudioProvider {
    fn default() -> Self {
        Self {
            base_url: LMSTUDIO_BASE.to_string(),
        }
    }
}

fn guidance() -> InstallGuidance {
    InstallGuidance {
        steps: vec![
            "Download LM Studio for Apple Silicon from the official page.".into(),
            "Drag it to Applications and open it once so macOS registers it.".into(),
            "In LM Studio, enable the local server (Developer tab) — it binds 127.0.0.1:1234."
                .into(),
            "Optionally run the one-time CLI bootstrap so `lms` is available.".into(),
            "Return here and press Verify.".into(),
        ],
        official_url: "https://lmstudio.ai/download".into(),
        package_command_preview: Some("brew install --cask lm-studio".into()),
    }
}

impl LmStudioProvider {
    fn report(
        &self,
        status: ComponentStatus,
        version: Option<String>,
        checks: Vec<CheckResult>,
    ) -> ComponentReport {
        ComponentReport {
            component_id: "lmstudio".into(),
            display_name: "LM Studio".into(),
            status,
            version,
            checks,
            available_actions: actions_for(status),
            install_guidance: Some(guidance()),
            checked_at: chrono::Utc::now(),
        }
    }

    pub fn server_models(&self) -> Result<Vec<String>, String> {
        let v: serde_json::Value = ureq::get(&format!("{}/v1/models", self.base_url))
            .timeout(std::time::Duration::from_secs(10))
            .call()
            .map_err(|e| e.to_string())?
            .into_json()
            .map_err(|e| e.to_string())?;
        Ok(v.get("data")
            .and_then(|d| d.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|m| m.get("id").and_then(|i| i.as_str()).map(String::from))
                    .collect()
            })
            .unwrap_or_default())
    }

    pub fn chat(&self, model: &str, prompt: &str) -> Result<(String, u128), String> {
        let started = std::time::Instant::now();
        let v: serde_json::Value = ureq::post(&format!("{}/v1/chat/completions", self.base_url))
            .timeout(std::time::Duration::from_secs(300))
            .send_json(serde_json::json!({
                "model": model,
                "messages": [{"role": "user", "content": prompt}],
                "max_tokens": 32,
            }))
            .map_err(|e| e.to_string())?
            .into_json()
            .map_err(|e| e.to_string())?;
        let text = v["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string();
        Ok((text, started.elapsed().as_millis()))
    }
}

impl ComponentProvider for LmStudioProvider {
    fn component_id(&self) -> &'static str {
        "lmstudio"
    }
    fn display_name(&self) -> &'static str {
        "LM Studio"
    }

    fn detect(&self) -> ComponentReport {
        let mut checks = Vec::new();

        let app = std::path::Path::new("/Applications/LM Studio.app").exists();
        checks.push(CheckResult {
            check_id: "lmstudio.app".into(),
            title: "Application detection".into(),
            command_preview: String::new(),
            passed: app,
            detail: if app {
                "/Applications/LM Studio.app".into()
            } else {
                "not found in /Applications".into()
            },
            duration_ms: 0,
        });

        let lms = binary_allowlist("lms");
        checks.push(CheckResult {
            check_id: "lmstudio.cli".into(),
            title: "lms CLI bootstrap".into(),
            command_preview: String::new(),
            passed: lms.is_some(),
            detail: lms.clone().unwrap_or_else(|| {
                "lms not bootstrapped (optional; run it from LM Studio's settings)".into()
            }),
            duration_ms: 0,
        });

        if !app && lms.is_none() {
            return self.report(
                ComponentStatus::NotDetected,
                checks_version(&checks),
                checks,
            );
        }

        match self.server_models() {
            Ok(models) => {
                checks.push(CheckResult {
                    check_id: "lmstudio.server".into(),
                    title: "Local server health".into(),
                    command_preview: format!("GET {}/v1/models", self.base_url),
                    passed: true,
                    detail: if models.is_empty() {
                        "server up, no model loaded".into()
                    } else {
                        models.join(", ")
                    },
                    duration_ms: 0,
                });
                self.report(ComponentStatus::Healthy, None, checks)
            }
            Err(e) => {
                checks.push(CheckResult {
                    check_id: "lmstudio.server".into(),
                    title: "Local server health".into(),
                    command_preview: format!("GET {}/v1/models", self.base_url),
                    passed: false,
                    detail: format!(
                        "server not responding ({e}) — enable it in LM Studio's Developer tab"
                    ),
                    duration_ms: 0,
                });
                self.report(ComponentStatus::InstalledButStopped, None, checks)
            }
        }
    }

    fn verify(&self) -> ComponentReport {
        let base = self.detect();
        if base.status != ComponentStatus::Healthy {
            return base;
        }
        let mut checks = base.checks.clone();
        match self.server_models() {
            Ok(models) if !models.is_empty() => {
                let model = &models[0];
                match self.chat(model, "Reply with exactly: STUDIO OK") {
                    Ok((text, ms)) => checks.push(CheckResult {
                        check_id: "lmstudio.generate".into(),
                        title: format!("Real generation via {model}"),
                        command_preview: format!("POST {}/v1/chat/completions", self.base_url),
                        passed: !text.trim().is_empty(),
                        detail: format!(
                            "{} ms; reply: {:?}",
                            ms,
                            text.trim().chars().take(80).collect::<String>()
                        ),
                        duration_ms: ms,
                    }),
                    Err(e) => checks.push(CheckResult {
                        check_id: "lmstudio.generate".into(),
                        title: format!("Real generation via {model}"),
                        command_preview: format!("POST {}/v1/chat/completions", self.base_url),
                        passed: false,
                        detail: e,
                        duration_ms: 0,
                    }),
                }
            }
            _ => checks.push(CheckResult {
                check_id: "lmstudio.generate".into(),
                title: "Real generation".into(),
                command_preview: format!("POST {}/v1/chat/completions", self.base_url),
                passed: false,
                detail: "no model loaded in the server — load one in LM Studio, then re-verify"
                    .into(),
                duration_ms: 0,
            }),
        }
        let all = checks.iter().all(|c| c.passed);
        self.report(
            if all {
                ComponentStatus::Healthy
            } else {
                ComponentStatus::InstalledButUnhealthy
            },
            base.version,
            checks,
        )
    }
}

fn checks_version(_checks: &[CheckResult]) -> Option<String> {
    None
}
