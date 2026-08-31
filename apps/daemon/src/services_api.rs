//! Service-stack manager: compose lifecycle through the typed command
//! boundary, with broker-resolved ports and Keychain-sourced secrets.
//!
//! Secrets are generated once per install, stored only in the login Keychain,
//! and injected into compose as environment variables at invocation time —
//! they never touch disk, SQLite, or logs.

use axum::extract::{Path as AxPath, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde_json::json;
use studio_core::commands::{CommandContext, StudioCommand, STACK_ALLOWLIST};
use studio_platform::secrets::Redacted;

const KEYCHAIN_SERVICE: &str = "LocalAIMasteryStudio";

/// Secrets each stack needs, as (env var, keychain account) pairs.
const STACK_SECRETS: &[(&str, &[(&str, &str)])] = &[
    (
        "core-services",
        &[
            ("STUDIO_PG_PASSWORD", "postgres-password"),
            ("STUDIO_MINIO_PASSWORD", "minio-password"),
        ],
    ),
    ("observability", &[]),
];

/// Port env vars each stack consumes, resolved through the broker.
const STACK_PORTS: &[(&str, &[(&str, &str)])] = &[
    (
        "core-services",
        &[
            ("STUDIO_PORT_POSTGRES", "postgres"),
            ("STUDIO_PORT_REDIS", "redis"),
            ("STUDIO_PORT_QDRANT", "qdrant"),
            ("STUDIO_PORT_QDRANT_GRPC", "qdrant-grpc"),
            ("STUDIO_PORT_MINIO", "minio"),
            ("STUDIO_PORT_MINIO_CONSOLE", "minio-console"),
        ],
    ),
    (
        "observability",
        &[
            ("STUDIO_PORT_OTEL", "otel-collector"),
            ("STUDIO_PORT_OTEL_HTTP", "otel-collector-http"),
            ("STUDIO_PORT_PHOENIX", "phoenix"),
        ],
    ),
];

fn gen_password() -> String {
    // 32 chars from the OS RNG via uuid v4 pairs; no external dep.
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
    .chars()
    .take(32)
    .collect()
}

/// Assemble the env for a stack: broker ports + Keychain secrets
/// (creating and storing secrets on first use).
fn stack_env(app: &super::App, stack_id: &str) -> Result<Vec<(String, String)>, String> {
    let mut env = Vec::new();

    if let Some((_, ports)) = STACK_PORTS.iter().find(|(id, _)| *id == stack_id) {
        let policies = studio_core::ports::default_policies();
        for (var, service) in *ports {
            let policy = policies
                .iter()
                .find(|p| p.service_id == *service)
                .ok_or_else(|| format!("no port policy for {service}"))?;
            let resolved =
                studio_core::ports::resolve(&app.store, policy).map_err(|e| e.to_string())?;
            env.push((var.to_string(), resolved.port.to_string()));
        }
    }

    if let Some((_, secrets)) = STACK_SECRETS.iter().find(|(id, _)| *id == stack_id) {
        let adapter = studio_platform::current_adapter();
        let store = adapter.secrets();
        for (var, account) in *secrets {
            let value = match store.get(KEYCHAIN_SERVICE, account) {
                Ok(Some(v)) => v,
                Ok(None) => {
                    let fresh = Redacted(gen_password());
                    store
                        .set(KEYCHAIN_SERVICE, account, &fresh)
                        .map_err(|e| format!("keychain write failed: {e}"))?;
                    fresh
                }
                Err(e) => return Err(format!("keychain read failed: {e}")),
            };
            env.push((var.to_string(), value.0));
        }
    }
    Ok(env)
}

fn ctx() -> CommandContext {
    CommandContext {
        workspaces_root: studio_platform::current_adapter().paths().workspaces_dir(),
        resources_root: crate::repo_relative(""),
        dry_run: false,
    }
}

fn redact_preview(preview: &str, env: &[(String, String)]) -> String {
    // Previews never include env values, but be defensive anyway.
    let mut p = preview.to_string();
    for (_, v) in env {
        if v.len() > 8 {
            p = p.replace(v, "********");
        }
    }
    p
}

pub async fn list_stacks(State(app): State<super::Shared>) -> impl IntoResponse {
    let catalog: serde_json::Value =
        std::fs::read_to_string(crate::repo_relative("catalog/services.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| json!({"stacks": []}));

    let mut out = Vec::new();
    for (stack_id, _) in STACK_ALLOWLIST {
        let desc = catalog["stacks"]
            .as_array()
            .and_then(|a| a.iter().find(|s| s["stackId"] == *stack_id))
            .cloned()
            .unwrap_or(json!({}));
        let status = stack_status(&app, stack_id).await;
        out.push(json!({
            "stackId": stack_id,
            "description": desc.get("description"),
            "services": desc.get("services"),
            "status": status,
        }));
    }
    Json(json!(out))
}

async fn stack_status(app: &super::App, stack_id: &str) -> serde_json::Value {
    let env = match stack_env(app, stack_id) {
        Ok(e) => e,
        Err(e) => return json!({"state": "error", "detail": e}),
    };
    let cmd = StudioCommand::ComposePs {
        stack_id: stack_id.to_string(),
        env: env.clone(),
    };
    let result = tokio::task::spawn_blocking(move || cmd.execute(&ctx()))
        .await
        .unwrap();
    match result {
        Ok(out) => {
            let t = out.transcript.unwrap();
            if !t.success() {
                return json!({"state": "docker_unavailable", "detail": t.stderr.trim()});
            }
            // `compose ps --format json` emits one JSON object per line.
            let services: Vec<serde_json::Value> = t
                .stdout
                .lines()
                .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                .map(|v| {
                    json!({
                        "service": v.get("Service"),
                        "state": v.get("State"),
                        "health": v.get("Health"),
                        "ports": v.get("Publishers"),
                    })
                })
                .collect();
            json!({
                "state": if services.is_empty() { "down" } else { "up" },
                "services": services,
            })
        }
        Err(e) => json!({"state": "error", "detail": e.to_string()}),
    }
}

#[derive(serde::Deserialize, Default)]
pub struct DownOpts {
    #[serde(default)]
    remove_volumes: bool,
}

pub async fn stack_up(
    AxPath(stack_id): AxPath<String>,
    State(app): State<super::Shared>,
) -> impl IntoResponse {
    run_stack_cmd(app, stack_id, "up", false).await
}

pub async fn stack_down(
    AxPath(stack_id): AxPath<String>,
    State(app): State<super::Shared>,
    Json(opts): Json<DownOpts>,
) -> impl IntoResponse {
    run_stack_cmd(app, stack_id, "down", opts.remove_volumes).await
}

async fn run_stack_cmd(
    app: super::Shared,
    stack_id: String,
    op: &'static str,
    remove_volumes: bool,
) -> axum::response::Response {
    let env = match stack_env(&app, &stack_id) {
        Ok(e) => e,
        Err(e) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e}))).into_response()
        }
    };
    let cmd = match op {
        "up" => StudioCommand::ComposeUp {
            stack_id: stack_id.clone(),
            env: env.clone(),
        },
        _ => StudioCommand::ComposeDown {
            stack_id: stack_id.clone(),
            env: env.clone(),
            remove_volumes,
        },
    };
    let result = tokio::task::spawn_blocking(move || cmd.execute(&ctx()))
        .await
        .unwrap();
    match result {
        Ok(out) => {
            let t = out.transcript.as_ref().unwrap();
            let _ = app.store.audit(
                "user",
                "stack_lifecycle",
                &json!({"stackId": stack_id, "op": op, "ok": t.success()}),
            );
            if t.success() {
                let status = stack_status(&app, &stack_id).await;
                Json(json!({
                    "ok": true,
                    "commandPreview": redact_preview(&out.preview, &env),
                    "status": status,
                }))
                .into_response()
            } else {
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(json!({
                        "error": t.stderr.trim(),
                        "commandPreview": redact_preview(&out.preview, &env),
                    })),
                )
                    .into_response()
            }
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}

#[derive(serde::Deserialize)]
pub struct LogsQuery {
    service: String,
    #[serde(default = "default_tail")]
    tail: u32,
}
fn default_tail() -> u32 {
    200
}

pub async fn stack_logs(
    AxPath(stack_id): AxPath<String>,
    State(app): State<super::Shared>,
    Query(q): Query<LogsQuery>,
) -> impl IntoResponse {
    let env = match stack_env(&app, &stack_id) {
        Ok(e) => e,
        Err(e) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e}))).into_response()
        }
    };
    let cmd = StudioCommand::ComposeLogs {
        stack_id,
        env,
        service: q.service,
        tail: q.tail,
    };
    let result = tokio::task::spawn_blocking(move || cmd.execute(&ctx()))
        .await
        .unwrap();
    match result {
        Ok(out) => {
            let t = out.transcript.unwrap();
            Json(json!({"ok": t.success(), "logs": t.stdout, "stderr": t.stderr})).into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": e.to_string()})),
        )
            .into_response(),
    }
}
