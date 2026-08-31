//! `aimasteryd` — the local daemon.
//!
//! Serves the dashboard UI and the JSON API on a loopback-only port resolved
//! by the port broker. The Tauri desktop shell points its webview here; the
//! CLI and a browser are equal citizens.

use axum::extract::{Path as AxPath, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use studio_core::curriculum::Manifest;
use studio_core::state::{ProgressState, StateStore};
use tower_http::services::ServeDir;

mod ask;
mod labs_api;
mod models_api;
mod services_api;
mod terminal;
mod tools_api;

pub struct App {
    pub store: StateStore,
    pub manifest: Manifest,
    pub labs: labs_api::LabState,
    pub jupyter: tools_api::JupyterState,
    pub started_at: chrono::DateTime<chrono::Utc>,
}

pub type Shared = Arc<App>;

pub(crate) fn repo_relative(rel: &str) -> PathBuf {
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    if dev.exists() {
        dev
    } else {
        PathBuf::from(rel)
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();

    let adapter = studio_platform::current_adapter();
    let data_dir = adapter.paths().data_dir();
    let store = StateStore::open(&data_dir.join("studio.db"))?;
    let manifest = Manifest::load(&repo_relative(
        "curriculum/manifests/curriculum.manifest.json",
    ))?;

    // Loopback only (ADR 0009). The port broker resolves conflicts.
    let policy = studio_core::ports::default_policies()
        .into_iter()
        .find(|p| p.service_id == "studio-daemon")
        .unwrap();
    let mut resolved = studio_core::ports::resolve(&store, &policy)?;
    if !studio_core::ports::port_is_free(resolved.port) {
        // The leased port is held by something else (another daemon instance
        // or a foreign process): scan fresh instead of failing to bind.
        resolved = studio_core::ports::resolve_fresh(&store, &policy)?;
    }
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], resolved.port));

    let app = Arc::new(App {
        store,
        manifest,
        labs: labs_api::LabState::new(),
        jupyter: tools_api::JupyterState::new(),
        started_at: chrono::Utc::now(),
    });

    let ui_dir = repo_relative("packages/web-ui/dist");
    let router = Router::new()
        .route("/api/health", get(health))
        .route("/api/inventory", get(inventory))
        .route("/api/doctor", get(doctor_all))
        .route("/api/doctor/:component", get(doctor_one))
        .route("/api/doctor/:component/verify", post(verify_one))
        .route("/api/curriculum/summary", get(curriculum_summary))
        .route("/api/curriculum/tracks", get(tracks))
        .route("/api/curriculum/tracks/:track_id", get(track_detail))
        .route("/api/curriculum/days/:track_id/:dnum", get(day_detail))
        .route("/api/progress", get(progress_all).put(progress_set))
        .route("/api/progress/steps", put(step_set))
        .route("/api/notes/:track_id/:dnum", get(note_get).put(note_put))
        .route(
            "/api/evidence/:track_id/:dnum",
            get(evidence_get).post(evidence_add),
        )
        .route("/api/export", get(export_state))
        .route("/api/import", post(import_state))
        .route("/api/import/browser", post(import_browser))
        .route("/api/ports", get(ports))
        .route("/api/models/fit", post(model_fit))
        .route("/api/models/ollama", get(ollama_models))
        .route("/api/health-history/:component", get(health_history))
        .route("/api/ask", post(ask::ask))
        .route("/api/labs", get(labs_api::list_labs))
        .route("/api/labs/:track_id/:dnum", get(labs_api::get_lab))
        .route(
            "/api/labs/:track_id/:dnum/workspace",
            get(labs_api::workspace_status).post(labs_api::prepare_workspace),
        )
        .route(
            "/api/labs/:track_id/:dnum/files",
            get(labs_api::read_file).put(labs_api::write_file),
        )
        .route(
            "/api/labs/:track_id/:dnum/runs",
            get(labs_api::list_runs_for_lab).post(labs_api::create_run),
        )
        .route("/api/runs/:run_id", get(labs_api::get_run))
        .route("/api/runs/:run_id/advance", post(labs_api::advance_run))
        .route(
            "/api/runs/:run_id/actions/:action_id/execute",
            post(labs_api::execute_action),
        )
        .route(
            "/api/runs/:run_id/build-artifact",
            post(labs_api::submit_build),
        )
        .route("/api/stacks", get(services_api::list_stacks))
        .route("/api/stacks/:stack_id/up", post(services_api::stack_up))
        .route("/api/stacks/:stack_id/down", post(services_api::stack_down))
        .route("/api/stacks/:stack_id/logs", get(services_api::stack_logs))
        .route("/api/models/catalog", get(models_api::list_catalog))
        .route("/api/models/pull", post(models_api::pull_model))
        .route(
            "/api/models/ollama/:model",
            axum::routing::delete(models_api::delete_model),
        )
        .route(
            "/api/labs/:track_id/:dnum/terminal",
            get(terminal::terminal_ws),
        )
        .route(
            "/api/labs/:track_id/:dnum/jupyter/start",
            post(tools_api::jupyter_start),
        )
        .route(
            "/api/labs/:track_id/:dnum/jupyter/stop",
            post(tools_api::jupyter_stop),
        )
        .route("/api/jupyter", get(tools_api::jupyter_status))
        .route("/api/audit", get(tools_api::audit_log))
        .route("/api/evidence", get(tools_api::all_evidence))
        .route("/api/security/posture", get(tools_api::security_posture))
        .fallback_service(ServeDir::new(ui_dir).append_index_html_on_directories(true))
        .with_state(app);

    // When supervised by the desktop shell, exit if the parent dies for any
    // reason (crash, SIGKILL) — the window-destroy handler cannot cover those.
    #[cfg(unix)]
    if std::env::var("STUDIO_SUPERVISED").as_deref() == Ok("1") {
        let parent = std::os::unix::process::parent_id();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                if std::os::unix::process::parent_id() != parent {
                    tracing::info!("supervising shell exited; shutting down");
                    std::process::exit(0);
                }
            }
        });
    }

    tracing::info!("aimasteryd listening on http://{addr} (loopback only)");
    println!("aimasteryd ready: http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router).await?;
    Ok(())
}

async fn health(State(app): State<Shared>) -> Json<serde_json::Value> {
    Json(json!({
        "ok": true,
        "product": "Local AI Mastery Studio",
        "startedAt": app.started_at,
        "manifestHash": app.manifest.manifest_hash,
    }))
}

async fn inventory() -> impl IntoResponse {
    let adapter = studio_platform::current_adapter();
    match adapter.inventory().snapshot() {
        Ok(s) => Json(serde_json::to_value(s).unwrap()).into_response(),
        Err(e) => err500(e.to_string()),
    }
}

fn err500(msg: String) -> axum::response::Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"error": msg})),
    )
        .into_response()
}

async fn doctor_all(State(app): State<Shared>) -> impl IntoResponse {
    // Detection can block on process probes; run it off the async threads.
    let reports = tokio::task::spawn_blocking(|| {
        studio_providers::registry::all_providers()
            .iter()
            .map(|p| p.detect())
            .collect::<Vec<_>>()
    })
    .await
    .unwrap();
    for r in &reports {
        let _ = app.store.record_health(
            &r.component_id,
            r.status.as_str(),
            &json!({"version": r.version}),
        );
    }
    Json(serde_json::to_value(reports).unwrap())
}

async fn doctor_one(
    AxPath(component): AxPath<String>,
    State(app): State<Shared>,
) -> impl IntoResponse {
    run_component(component, app, false).await
}

async fn verify_one(
    AxPath(component): AxPath<String>,
    State(app): State<Shared>,
) -> impl IntoResponse {
    run_component(component, app, true).await
}

async fn run_component(component: String, app: Shared, verify: bool) -> axum::response::Response {
    let Some(_) = studio_providers::registry::provider(&component) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({"error": format!("unknown component {component}")})),
        )
            .into_response();
    };
    let comp = component.clone();
    let report = tokio::task::spawn_blocking(move || {
        let p = studio_providers::registry::provider(&comp).unwrap();
        if verify {
            p.verify()
        } else {
            p.detect()
        }
    })
    .await
    .unwrap();
    let _ = app.store.record_health(
        &report.component_id,
        report.status.as_str(),
        &json!({"version": report.version, "verify": verify}),
    );
    Json(serde_json::to_value(report).unwrap()).into_response()
}

async fn curriculum_summary(State(app): State<Shared>) -> Json<serde_json::Value> {
    let m = &app.manifest;
    Json(json!({
        "product": m.product,
        "manifestHash": m.manifest_hash,
        "totals": m.totals,
        "tracks": m.tracks.iter().map(|t| json!({
            "trackId": t.track_id,
            "tech": t.tech,
            "title": t.title,
            "accent": t.accent,
            "days": t.days.len(),
            "capstones": t.days.iter().filter(|d| d.is_capstone).count(),
            "phases": t.phases,
        })).collect::<Vec<_>>(),
    }))
}

async fn tracks(State(app): State<Shared>) -> Json<serde_json::Value> {
    // Track listing with per-day summaries (no heavy HTML bodies).
    Json(json!(app
        .manifest
        .tracks
        .iter()
        .map(|t| json!({
            "trackId": t.track_id,
            "tech": t.tech,
            "accent": t.accent,
            "phases": t.phases,
            "days": t.days.iter().map(|d| json!({
                "dayId": d.day_id,
                "day": d.day,
                "phase": d.phase,
                "title": d.title,
                "subtitle": d.subtitle,
                "estimatedTime": d.estimated_time,
                "isCapstone": d.is_capstone,
                "steps": d.steps.len(),
                "hasConceptMap": d.concept_map.present,
            })).collect::<Vec<_>>(),
        }))
        .collect::<Vec<_>>()))
}

async fn track_detail(
    AxPath(track_id): AxPath<String>,
    State(app): State<Shared>,
) -> impl IntoResponse {
    match app.manifest.track(&track_id) {
        Some(t) => Json(serde_json::to_value(t).unwrap()).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({"error": "unknown track"})),
        )
            .into_response(),
    }
}

async fn day_detail(
    AxPath((track_id, dnum)): AxPath<(String, u8)>,
    State(app): State<Shared>,
) -> impl IntoResponse {
    let day_id = format!("{}/d{:03}", track_id, dnum);
    match app.manifest.day(&day_id) {
        Some(d) => {
            let progress = app.store.get_progress(&day_id).ok().flatten();
            let steps_done = app.store.steps_done(&day_id).unwrap_or_default();
            let note = app.store.get_note(&day_id).ok().flatten();
            Json(json!({
                "day": d,
                "progress": progress,
                "stepsDone": steps_done.iter().map(|(s, done, ev)| json!({"stepId": s, "done": done, "evidenceId": ev})).collect::<Vec<_>>(),
                "note": note,
            }))
            .into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({"error": format!("unknown day {day_id}")})),
        )
            .into_response(),
    }
}

async fn progress_all(State(app): State<Shared>) -> impl IntoResponse {
    match app.store.all_progress() {
        Ok(p) => Json(serde_json::to_value(p).unwrap()).into_response(),
        Err(e) => err500(e.to_string()),
    }
}

#[derive(serde::Deserialize)]
struct SetProgress {
    day_id: String,
    state: String,
    fidelity: Option<String>,
}

async fn progress_set(
    State(app): State<Shared>,
    Json(body): Json<SetProgress>,
) -> impl IntoResponse {
    if app.manifest.day(&body.day_id).is_none() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": format!("unknown day {}", body.day_id)})),
        )
            .into_response();
    }
    let Some(state) = ProgressState::parse(&body.state) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": format!("invalid state {}", body.state)})),
        )
            .into_response();
    };
    match app
        .store
        .set_progress(&body.day_id, &state, body.fidelity.as_deref())
    {
        Ok(()) => Json(json!({"ok": true})).into_response(),
        Err(e) => err500(e.to_string()),
    }
}

#[derive(serde::Deserialize)]
struct SetStep {
    day_id: String,
    step_id: String,
    done: bool,
}

async fn step_set(State(app): State<Shared>, Json(body): Json<SetStep>) -> impl IntoResponse {
    match app
        .store
        .set_step_done(&body.day_id, &body.step_id, body.done, None)
    {
        Ok(()) => Json(json!({"ok": true})).into_response(),
        Err(e) => err500(e.to_string()),
    }
}

async fn note_get(
    AxPath((track_id, dnum)): AxPath<(String, u8)>,
    State(app): State<Shared>,
) -> impl IntoResponse {
    let day_id = format!("{}/d{:03}", track_id, dnum);
    match app.store.get_note(&day_id) {
        Ok(n) => Json(json!({"dayId": day_id, "body": n})).into_response(),
        Err(e) => err500(e.to_string()),
    }
}

#[derive(serde::Deserialize)]
struct NoteBody {
    body: String,
}

async fn note_put(
    AxPath((track_id, dnum)): AxPath<(String, u8)>,
    State(app): State<Shared>,
    Json(body): Json<NoteBody>,
) -> impl IntoResponse {
    let day_id = format!("{}/d{:03}", track_id, dnum);
    match app.store.set_note(&day_id, &body.body) {
        Ok(()) => Json(json!({"ok": true})).into_response(),
        Err(e) => err500(e.to_string()),
    }
}

async fn evidence_get(
    AxPath((track_id, dnum)): AxPath<(String, u8)>,
    State(app): State<Shared>,
) -> impl IntoResponse {
    let day_id = format!("{}/d{:03}", track_id, dnum);
    match app.store.evidence_for_day(&day_id) {
        Ok(e) => Json(serde_json::to_value(e).unwrap()).into_response(),
        Err(e) => err500(e.to_string()),
    }
}

#[derive(serde::Deserialize)]
struct EvidenceBody {
    step_id: Option<String>,
    kind: String,
    payload: serde_json::Value,
}

async fn evidence_add(
    AxPath((track_id, dnum)): AxPath<(String, u8)>,
    State(app): State<Shared>,
    Json(body): Json<EvidenceBody>,
) -> impl IntoResponse {
    let day_id = format!("{}/d{:03}", track_id, dnum);
    match app
        .store
        .add_evidence(&day_id, body.step_id.as_deref(), &body.kind, &body.payload)
    {
        Ok(id) => {
            if let Some(step) = &body.step_id {
                let _ = app.store.set_step_done(&day_id, step, true, Some(&id));
            }
            Json(json!({"evidenceId": id})).into_response()
        }
        Err(e) => err500(e.to_string()),
    }
}

async fn export_state(State(app): State<Shared>) -> impl IntoResponse {
    match app.store.export() {
        Ok(doc) => Json(doc).into_response(),
        Err(e) => err500(e.to_string()),
    }
}

async fn import_state(
    State(app): State<Shared>,
    Json(doc): Json<serde_json::Value>,
) -> impl IntoResponse {
    match app.store.import(&doc) {
        Ok(n) => Json(json!({"imported": n})).into_response(),
        Err(e) => err500(e.to_string()),
    }
}

/// Import the original browser pages' localStorage state. Body maps track
/// slugs (or the raw localStorage keys) to their parsed JSON documents.
async fn import_browser(
    State(app): State<Shared>,
    Json(doc): Json<serde_json::Value>,
) -> impl IntoResponse {
    let Some(map) = doc.as_object() else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "expected {slugOrKey: localStorageDoc}"})),
        )
            .into_response();
    };
    let mut total = 0u64;
    let mut tracks = Vec::new();
    for (key, val) in map {
        let slug = key
            .strip_prefix("mastery-")
            .and_then(|k| k.strip_suffix("-v1"))
            .unwrap_or(key);
        if app.manifest.track(slug).is_none() {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": format!("unknown track {slug:?}")})),
            )
                .into_response();
        }
        match app.store.import_browser(slug, val) {
            Ok(n) => {
                total += n;
                tracks.push(json!({"trackId": slug, "records": n}));
            }
            Err(e) => return err500(e.to_string()),
        }
    }
    Json(json!({"imported": total, "tracks": tracks})).into_response()
}

async fn ports(State(app): State<Shared>) -> impl IntoResponse {
    let mut out = Vec::new();
    for policy in studio_core::ports::default_policies() {
        match studio_core::ports::resolve(&app.store, &policy) {
            Ok(r) => out.push(serde_json::to_value(r).unwrap()),
            Err(e) => out.push(json!({"serviceId": policy.service_id, "error": e.to_string()})),
        }
    }
    Json(json!(out))
}

async fn model_fit(Json(spec): Json<studio_providers::modelfit::ModelSpec>) -> impl IntoResponse {
    let adapter = studio_platform::current_adapter();
    match adapter.inventory().snapshot() {
        Ok(snap) => {
            let report = studio_providers::modelfit::fit(
                &spec,
                snap.hardware.total_memory_bytes,
                snap.hardware.available_disk_bytes,
            );
            Json(serde_json::to_value(report).unwrap()).into_response()
        }
        Err(e) => err500(e.to_string()),
    }
}

async fn ollama_models() -> impl IntoResponse {
    let r = tokio::task::spawn_blocking(|| {
        studio_providers::ollama::OllamaProvider::default().list_models()
    })
    .await
    .unwrap();
    match r {
        Ok(models) => Json(json!(models
            .iter()
            .map(|(n, s)| json!({"name": n, "sizeBytes": s}))
            .collect::<Vec<_>>()))
        .into_response(),
        Err(e) => (StatusCode::SERVICE_UNAVAILABLE, Json(json!({"error": e}))).into_response(),
    }
}

async fn health_history(
    AxPath(component): AxPath<String>,
    State(app): State<Shared>,
) -> impl IntoResponse {
    match app.store.health_history(&component, 50) {
        Ok(h) => Json(serde_json::to_value(h).unwrap()).into_response(),
        Err(e) => err500(e.to_string()),
    }
}
