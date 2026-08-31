//! Model manager: catalog with per-machine fit verdicts, gated downloads
//! (license shown, incompatible blocked by default), deletion, and smoke tests.

use axum::extract::{Path as AxPath, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde_json::json;
use studio_providers::modelfit::{fit, FitVerdict, ModelSpec};
use studio_providers::ollama::OllamaProvider;

fn catalog() -> serde_json::Value {
    std::fs::read_to_string(crate::repo_relative("catalog/models.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({"families": []}))
}

fn spec_from_catalog(entry: &serde_json::Value) -> Option<ModelSpec> {
    serde_json::from_value(entry.clone()).ok()
}

/// The catalog annotated with this machine's fit verdict per model.
pub async fn list_catalog() -> impl IntoResponse {
    let cat = catalog();
    let snap = match studio_platform::current_adapter().inventory().snapshot() {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": e.to_string()})),
            )
                .into_response()
        }
    };
    let installed: Vec<String> =
        tokio::task::spawn_blocking(|| OllamaProvider::default().list_models().unwrap_or_default())
            .await
            .unwrap()
            .into_iter()
            .map(|(n, _)| n)
            .collect();

    let mut families = Vec::new();
    for fam in cat["families"].as_array().cloned().unwrap_or_default() {
        let mut models = Vec::new();
        for m in fam["models"].as_array().cloned().unwrap_or_default() {
            let fit_report = spec_from_catalog(&m).map(|spec| {
                fit(
                    &spec,
                    snap.hardware.total_memory_bytes,
                    snap.hardware.available_disk_bytes,
                )
            });
            let name = m["model"].as_str().unwrap_or_default().to_string();
            models.push(json!({
                "entry": m,
                "fit": fit_report,
                "installed": installed.iter().any(|i| i == &name),
            }));
        }
        families.push(json!({
            "family": fam["family"],
            "vendor": fam["vendor"],
            "note": fam.get("note"),
            "models": models,
        }));
    }
    Json(json!({"families": families, "machine": {"chip": snap.hardware.chip, "totalMemoryBytes": snap.hardware.total_memory_bytes, "availableDiskBytes": snap.hardware.available_disk_bytes}})).into_response()
}

#[derive(serde::Deserialize)]
pub struct PullBody {
    /// Catalog model name (must exist in the catalog: downloads are curated).
    model: String,
    /// User saw the license text/URL and accepted it.
    license_accepted: bool,
    /// Explicit override for a `tight` verdict. `does_not_fit` cannot be
    /// overridden — the gate exists to prevent false-compatibility claims.
    #[serde(default)]
    accept_tight_fit: bool,
}

pub async fn pull_model(
    State(app): State<super::Shared>,
    Json(body): Json<PullBody>,
) -> impl IntoResponse {
    let cat = catalog();
    let entry = cat["families"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|f| f["models"].as_array().cloned().unwrap_or_default())
        .find(|m| m["model"] == body.model.as_str());
    let Some(entry) = entry else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"error": format!("{} is not in the curated catalog", body.model)})),
        )
            .into_response();
    };
    if !body.license_accepted {
        return (
            StatusCode::PRECONDITION_REQUIRED,
            Json(json!({
                "error": "license must be reviewed and accepted before download",
                "license": entry["license"],
                "source": entry["source"],
            })),
        )
            .into_response();
    }
    if !entry["compatibleRuntimes"]
        .as_array()
        .map(|a| {
            a.iter()
                .any(|r| r.as_str().map(|s| s.contains("ollama")).unwrap_or(false))
        })
        .unwrap_or(false)
    {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"error": format!("{} is not served via Ollama; use its listed runtime ({})", body.model, entry["compatibleRuntimes"])})),
        )
            .into_response();
    }

    // Hardware-fit gate before any bytes move.
    let snap = match studio_platform::current_adapter().inventory().snapshot() {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error": e.to_string()})),
            )
                .into_response()
        }
    };
    let Some(spec) = spec_from_catalog(&entry) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"error": "catalog entry is malformed"})),
        )
            .into_response();
    };
    let report = fit(
        &spec,
        snap.hardware.total_memory_bytes,
        snap.hardware.available_disk_bytes,
    );
    match report.verdict {
        FitVerdict::DoesNotFit | FitVerdict::InsufficientDisk => {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({"error": "blocked: this model cannot realistically run on this machine", "fit": report})),
            )
                .into_response();
        }
        FitVerdict::Tight if !body.accept_tight_fit => {
            return (
                StatusCode::CONFLICT,
                Json(json!({"error": "tight fit: expect memory pressure — resend with accept_tight_fit=true to proceed", "fit": report})),
            )
                .into_response();
        }
        _ => {}
    }

    let model = body.model.clone();
    let started = std::time::Instant::now();
    let pull = tokio::task::spawn_blocking(move || OllamaProvider::default().pull_model(&model))
        .await
        .unwrap();
    let _ = app.store.audit(
        "user",
        "model_pull",
        &json!({"model": body.model, "ok": pull.is_ok()}),
    );
    match pull {
        Ok(()) => {
            // A model is "installed" only after a real smoke-test generation.
            let model = body.model.clone();
            let smoke = tokio::task::spawn_blocking(move || {
                OllamaProvider::default().generate(&model, "Reply with exactly: STUDIO OK")
            })
            .await
            .unwrap();
            match smoke {
                Ok((reply, ms)) => Json(json!({
                    "ok": true,
                    "model": body.model,
                    "downloadMs": started.elapsed().as_millis() as u64,
                    "smokeTest": {"reply": reply.trim(), "latencyMs": ms},
                    "fit": report,
                }))
                .into_response(),
                Err(e) => (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(json!({"error": format!("downloaded but smoke test failed: {e} — not marked installed")})),
                )
                    .into_response(),
            }
        }
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({"error": e}))).into_response(),
    }
}

pub async fn delete_model(
    AxPath(model): AxPath<String>,
    State(app): State<super::Shared>,
) -> impl IntoResponse {
    let m = model.clone();
    let r = tokio::task::spawn_blocking(move || OllamaProvider::default().delete_model(&m))
        .await
        .unwrap();
    let _ = app.store.audit(
        "user",
        "model_delete",
        &json!({"model": model, "ok": r.is_ok()}),
    );
    match r {
        Ok(()) => Json(json!({"ok": true})).into_response(),
        Err(e) => (StatusCode::BAD_GATEWAY, Json(json!({"error": e}))).into_response(),
    }
}
