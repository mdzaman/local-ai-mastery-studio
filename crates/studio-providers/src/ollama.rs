//! Ollama provider: app/binary detection, API health, model listing, and the
//! full smoke-test verification — pull a tiny model, run a real generation,
//! measure latency, offer removal.

use crate::ComponentProvider;
use serde::Deserialize;
use studio_core::commands::binary_allowlist;
use studio_core::component::*;

pub const OLLAMA_BASE: &str = "http://127.0.0.1:11434";
/// Smallest useful smoke-test model (~397 MB). Chosen for download size, not
/// quality; it exists to prove the serve→generate path, nothing else.
pub const SMOKE_MODEL: &str = "qwen2.5:0.5b";

pub struct OllamaProvider {
    pub base_url: String,
}

impl Default for OllamaProvider {
    fn default() -> Self {
        Self {
            base_url: OLLAMA_BASE.to_string(),
        }
    }
}

#[derive(Deserialize)]
struct VersionResp {
    version: String,
}

#[derive(Deserialize)]
struct TagsResp {
    models: Vec<TagModel>,
}

#[derive(Deserialize)]
struct TagModel {
    name: String,
    size: u64,
}

fn guidance() -> InstallGuidance {
    InstallGuidance {
        steps: vec![
            "Download Ollama for macOS from the official page.".into(),
            "Open the downloaded app; it installs the menu-bar service and CLI.".into(),
            "Ollama serves on 127.0.0.1:11434 by default — loopback only, which is what Studio expects.".into(),
            "Return here and press Verify: Studio will run a real generation against a tiny model.".into(),
        ],
        official_url: "https://ollama.com/download".into(),
        package_command_preview: Some("brew install --cask ollama".into()),
    }
}

fn api_check<T: serde::de::DeserializeOwned>(base: &str, path: &str) -> Result<T, String> {
    ureq::get(&format!("{base}{path}"))
        .timeout(std::time::Duration::from_secs(10))
        .call()
        .map_err(|e| e.to_string())?
        .into_json::<T>()
        .map_err(|e| e.to_string())
}

impl OllamaProvider {
    fn report(
        &self,
        status: ComponentStatus,
        version: Option<String>,
        checks: Vec<CheckResult>,
    ) -> ComponentReport {
        ComponentReport {
            component_id: "ollama".into(),
            display_name: "Ollama".into(),
            status,
            version,
            checks,
            available_actions: actions_for(status),
            install_guidance: Some(guidance()),
            checked_at: chrono::Utc::now(),
        }
    }

    pub fn list_models(&self) -> Result<Vec<(String, u64)>, String> {
        let tags: TagsResp = api_check(&self.base_url, "/api/tags")?;
        Ok(tags.models.into_iter().map(|m| (m.name, m.size)).collect())
    }

    /// Real generation request; returns (response_text, total_ms).
    pub fn generate(&self, model: &str, prompt: &str) -> Result<(String, u128), String> {
        let started = std::time::Instant::now();
        #[derive(Deserialize)]
        struct GenResp {
            response: String,
            done: bool,
        }
        let resp: GenResp = ureq::post(&format!("{}/api/generate", self.base_url))
            .timeout(std::time::Duration::from_secs(300))
            .send_json(serde_json::json!({
                "model": model,
                "prompt": prompt,
                "stream": false,
                "options": {"num_predict": 32}
            }))
            .map_err(|e| e.to_string())?
            .into_json()
            .map_err(|e| e.to_string())?;
        if !resp.done {
            return Err("generation did not complete".into());
        }
        Ok((resp.response, started.elapsed().as_millis()))
    }

    pub fn pull_model(&self, model: &str) -> Result<(), String> {
        // Non-streaming pull; ureq blocks until the pull completes.
        let r = ureq::post(&format!("{}/api/pull", self.base_url))
            .timeout(std::time::Duration::from_secs(1800))
            .send_json(serde_json::json!({"name": model, "stream": false}));
        match r {
            Ok(resp) => {
                let v: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
                if v.get("status").and_then(|s| s.as_str()) == Some("success") {
                    Ok(())
                } else {
                    Err(format!("unexpected pull status: {v}"))
                }
            }
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn delete_model(&self, model: &str) -> Result<(), String> {
        ureq::request("DELETE", &format!("{}/api/delete", self.base_url))
            .timeout(std::time::Duration::from_secs(30))
            .send_json(serde_json::json!({"name": model}))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

impl ComponentProvider for OllamaProvider {
    fn component_id(&self) -> &'static str {
        "ollama"
    }
    fn display_name(&self) -> &'static str {
        "Ollama"
    }

    fn detect(&self) -> ComponentReport {
        let mut checks = Vec::new();

        let binary = binary_allowlist("ollama");
        let app_bundle = std::path::Path::new("/Applications/Ollama.app").exists();
        checks.push(CheckResult {
            check_id: "ollama.presence".into(),
            title: "App / binary detection".into(),
            command_preview: String::new(),
            passed: binary.is_some() || app_bundle,
            detail: match (&binary, app_bundle) {
                (Some(b), _) => format!("binary at {b}"),
                (None, true) => "/Applications/Ollama.app present, CLI not on PATH".into(),
                (None, false) => "not found".into(),
            },
            duration_ms: 0,
        });
        if binary.is_none() && !app_bundle {
            return self.report(ComponentStatus::NotDetected, None, checks);
        }

        match api_check::<VersionResp>(&self.base_url, "/api/version") {
            Ok(v) => {
                checks.push(CheckResult {
                    check_id: "ollama.api".into(),
                    title: "Local API health".into(),
                    command_preview: format!("GET {}/api/version", self.base_url),
                    passed: true,
                    detail: format!("version {}", v.version),
                    duration_ms: 0,
                });
                match self.list_models() {
                    Ok(models) => {
                        checks.push(CheckResult {
                            check_id: "ollama.models".into(),
                            title: "Model inventory".into(),
                            command_preview: format!("GET {}/api/tags", self.base_url),
                            passed: true,
                            detail: if models.is_empty() {
                                "no models installed yet".into()
                            } else {
                                models
                                    .iter()
                                    .map(|(n, s)| format!("{} ({:.1} GB)", n, *s as f64 / 1e9))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            },
                            duration_ms: 0,
                        });
                        self.report(ComponentStatus::Healthy, Some(v.version), checks)
                    }
                    Err(e) => {
                        checks.push(CheckResult {
                            check_id: "ollama.models".into(),
                            title: "Model inventory".into(),
                            command_preview: format!("GET {}/api/tags", self.base_url),
                            passed: false,
                            detail: e,
                            duration_ms: 0,
                        });
                        self.report(
                            ComponentStatus::InstalledButUnhealthy,
                            Some(v.version),
                            checks,
                        )
                    }
                }
            }
            Err(e) => {
                checks.push(CheckResult {
                    check_id: "ollama.api".into(),
                    title: "Local API health".into(),
                    command_preview: format!("GET {}/api/version", self.base_url),
                    passed: false,
                    detail: format!("API not responding ({e}) — the app may not be running"),
                    duration_ms: 0,
                });
                self.report(ComponentStatus::InstalledButStopped, None, checks)
            }
        }
    }

    /// Full battery: everything in detect, plus pulling the smoke model if
    /// needed, a real generation with latency, and a removal option note.
    fn verify(&self) -> ComponentReport {
        let base = self.detect();
        if base.status != ComponentStatus::Healthy {
            return base;
        }
        let mut checks = base.checks.clone();

        let have_smoke = self
            .list_models()
            .map(|m| m.iter().any(|(n, _)| n == SMOKE_MODEL))
            .unwrap_or(false);

        if !have_smoke {
            let started = std::time::Instant::now();
            let pulled = self.pull_model(SMOKE_MODEL);
            checks.push(CheckResult {
                check_id: "ollama.pull".into(),
                title: format!("Download smoke-test model {SMOKE_MODEL} (~0.4 GB)"),
                command_preview: format!("POST {}/api/pull {{name: {SMOKE_MODEL}}}", self.base_url),
                passed: pulled.is_ok(),
                detail: pulled
                    .clone()
                    .err()
                    .unwrap_or_else(|| "downloaded and verified by Ollama's digest check".into()),
                duration_ms: started.elapsed().as_millis(),
            });
            if pulled.is_err() {
                return self.report(ComponentStatus::InstalledButUnhealthy, base.version, checks);
            }
        }

        match self.generate(SMOKE_MODEL, "Reply with exactly: STUDIO OK") {
            Ok((text, ms)) => {
                checks.push(CheckResult {
                    check_id: "ollama.generate".into(),
                    title: "Real generation request".into(),
                    command_preview: format!(
                        "POST {}/api/generate model={SMOKE_MODEL}",
                        self.base_url
                    ),
                    passed: !text.trim().is_empty(),
                    detail: format!(
                        "{} ms end-to-end; reply: {:?}",
                        ms,
                        text.trim().chars().take(80).collect::<String>()
                    ),
                    duration_ms: ms,
                });
            }
            Err(e) => {
                checks.push(CheckResult {
                    check_id: "ollama.generate".into(),
                    title: "Real generation request".into(),
                    command_preview: format!(
                        "POST {}/api/generate model={SMOKE_MODEL}",
                        self.base_url
                    ),
                    passed: false,
                    detail: e,
                    duration_ms: 0,
                });
            }
        }

        checks.push(CheckResult {
            check_id: "ollama.removal-option".into(),
            title: "Smoke model removal".into(),
            command_preview: format!(
                "DELETE {}/api/delete {{name: {SMOKE_MODEL}}}",
                self.base_url
            ),
            passed: true,
            detail: "kept for future verifications; remove any time from the Models screen".into(),
            duration_ms: 0,
        });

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
