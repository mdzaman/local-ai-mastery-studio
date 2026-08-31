//! Jupyter and observability surface: JupyterLab per workspace (uv-managed,
//! loopback, broker port), audit log, and evidence browsing for the
//! Observability / Security / Artifacts screens.

use axum::extract::{Path as AxPath, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;

/// Running JupyterLab processes by workspace key.
pub struct JupyterState {
    pub running: Mutex<HashMap<String, JupyterProc>>,
}

pub struct JupyterProc {
    pub child: std::process::Child,
    pub port: u16,
    pub url: String,
}

impl JupyterState {
    pub fn new() -> Self {
        Self {
            running: Mutex::new(HashMap::new()),
        }
    }
}

/// Start JupyterLab in a lab workspace: `uv run --with jupyterlab jupyter-lab`
/// on a broker-resolved loopback port, token-authenticated by Jupyter itself.
pub async fn jupyter_start(
    AxPath((track, day)): AxPath<(String, u8)>,
    State(app): State<super::Shared>,
) -> impl IntoResponse {
    let key = format!("{track}/d{day:03}");
    {
        let running = app.jupyter.running.lock().unwrap();
        if let Some(p) = running.get(&key) {
            return Json(json!({"ok": true, "alreadyRunning": true, "url": p.url, "port": p.port}))
                .into_response();
        }
    }
    let ws_dir = studio_platform::current_adapter()
        .paths()
        .workspaces_dir()
        .join(&track)
        .join(format!("d{day:03}"));
    if !ws_dir.exists() {
        return (
            StatusCode::CONFLICT,
            Json(json!({"error": "workspace not prepared yet"})),
        )
            .into_response();
    }
    let Some(uv) = studio_core::commands::binary_allowlist("uv") else {
        return (
            StatusCode::CONFLICT,
            Json(json!({"error": "uv is not installed — see Setup & Doctor"})),
        )
            .into_response();
    };
    let policy = studio_core::ports::default_policies()
        .into_iter()
        .find(|p| p.service_id == "jupyter")
        .unwrap();
    // Per-workspace lease key so two workspaces can run simultaneously.
    let policy = studio_core::ports::PortPolicy {
        service_id: format!("jupyter:{key}"),
        ..policy
    };
    let resolved = match studio_core::ports::resolve(&app.store, &policy) {
        Ok(r) => r,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": e.to_string()})),
            )
                .into_response()
        }
    };
    let token = uuid::Uuid::new_v4().simple().to_string();

    // This is a supervised long-running child of the same allowlisted binary
    // family as UvRunScript; spawned directly (not via process::run) because it
    // must outlive the request. Program and args are constants + broker values.
    let mut cmd = std::process::Command::new(&uv);
    cmd.args([
        "run",
        "--with",
        "jupyterlab",
        "jupyter-lab",
        "--no-browser",
        "--ip",
        "127.0.0.1",
        "--port",
    ]);
    cmd.arg(resolved.port.to_string());
    cmd.arg(format!("--IdentityProvider.token={token}"));
    cmd.current_dir(&ws_dir);
    cmd.stdout(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());
    match cmd.spawn() {
        Ok(child) => {
            let url = format!("http://127.0.0.1:{}/lab?token={}", resolved.port, token);
            let _ = app.store.audit(
                "user",
                "jupyter_started",
                &json!({"workspace": key, "port": resolved.port}),
            );
            app.jupyter.running.lock().unwrap().insert(
                key.clone(),
                JupyterProc {
                    child,
                    port: resolved.port,
                    url: url.clone(),
                },
            );
            Json(json!({"ok": true, "url": url, "port": resolved.port, "note": "first start downloads JupyterLab into the uv cache (~1-2 min)"})).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

pub async fn jupyter_stop(
    AxPath((track, day)): AxPath<(String, u8)>,
    State(app): State<super::Shared>,
) -> impl IntoResponse {
    let key = format!("{track}/d{day:03}");
    let mut running = app.jupyter.running.lock().unwrap();
    match running.remove(&key) {
        Some(mut p) => {
            let _ = p.child.kill();
            let _ = app
                .store
                .audit("user", "jupyter_stopped", &json!({"workspace": key}));
            Json(json!({"ok": true})).into_response()
        }
        None => (StatusCode::NOT_FOUND, Json(json!({"error": "not running"}))).into_response(),
    }
}

pub async fn jupyter_status(State(app): State<super::Shared>) -> impl IntoResponse {
    let mut running = app.jupyter.running.lock().unwrap();
    // Reap exited children so status stays truthful.
    let keys: Vec<String> = running.keys().cloned().collect();
    let mut out = Vec::new();
    for k in keys {
        let alive = running
            .get_mut(&k)
            .map(|p| p.child.try_wait().map(|s| s.is_none()).unwrap_or(false))
            .unwrap_or(false);
        if alive {
            let p = &running[&k];
            out.push(json!({"workspace": k, "port": p.port, "url": p.url}));
        } else {
            running.remove(&k);
        }
    }
    Json(json!(out))
}

// ---- observability data ----

#[derive(serde::Deserialize)]
pub struct AuditQuery {
    #[serde(default = "default_limit")]
    limit: u32,
}
fn default_limit() -> u32 {
    100
}

pub async fn audit_log(
    State(app): State<super::Shared>,
    Query(q): Query<AuditQuery>,
) -> impl IntoResponse {
    match app.store.audit_recent(q.limit.min(1000)) {
        Ok(rows) => Json(serde_json::to_value(rows).unwrap()).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

/// All evidence across days — the Artifacts/Portfolio data source.
pub async fn all_evidence(State(app): State<super::Shared>) -> impl IntoResponse {
    match app.store.evidence_all(500) {
        Ok(rows) => Json(serde_json::to_value(rows).unwrap()).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

/// Security posture summary for the Security screen: live facts, not vibes.
pub async fn security_posture(State(app): State<super::Shared>) -> impl IntoResponse {
    let leases = app.store.all_leases().unwrap_or_default();
    let stacks: Vec<&str> = studio_core::commands::STACK_ALLOWLIST
        .iter()
        .map(|(id, _)| *id)
        .collect();
    Json(json!({
        "commandBoundary": {
            "typedCommands": true,
            "binaryAllowlist": ["docker", "ollama", "lms", "git", "brew", "uv", "python3", "node", "cargo", "xcode-select", "sw_vers", "open", "curl"],
            "arbitraryShellFromApi": false,
            "terminalPolicy": "user's own login shell only, keystroke relay, ADR 0011",
        },
        "network": {
            "daemonBinding": "127.0.0.1 only",
            "composeBindings": "127.0.0.1 only (lint-enforced)",
            "lanExposure": "not supported in V1 by construction",
        },
        "secrets": {
            "store": "macOS login Keychain (service LocalAIMasteryStudio)",
            "inState": false,
            "inLogs": false,
        },
        "recipes": {
            "integrity": "canonical SHA-256, verified at load",
            "sourceDrift": "refused when curriculum hash changes",
        },
        "managedStacks": stacks,
        "portLeases": leases.iter().map(|(s, p)| json!({"service": s, "port": p})).collect::<Vec<_>>(),
    }))
}
