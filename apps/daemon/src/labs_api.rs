//! Lab engine HTTP surface: recipes, workspaces, runs, action execution.
//!
//! Handlers are the five typed operations named by generated recipes. Every
//! execution captures evidence into the state store; the lifecycle enforces
//! the completion contract from studio-core (ADR 0006).

use axum::extract::{Path as AxPath, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use studio_core::commands::{CommandContext, StudioCommand};
use studio_core::labs::{Fidelity, LabPhase, LabRecipe, LabRun};

pub struct LabState {
    pub runs: Mutex<HashMap<String, LabRun>>,
}

impl LabState {
    pub fn new() -> Self {
        Self {
            runs: Mutex::new(HashMap::new()),
        }
    }
}

use crate::repo_relative;

fn recipes_dir() -> PathBuf {
    repo_relative("labs/recipes")
}

fn load_recipe(track: &str, day: u8) -> Result<LabRecipe, (StatusCode, String)> {
    let p = recipes_dir().join(track).join(format!("d{day:03}.json"));
    LabRecipe::load(&p).map_err(|e| (StatusCode::NOT_FOUND, format!("recipe unavailable: {e}")))
}

fn workspaces_root() -> PathBuf {
    let adapter = studio_platform::current_adapter();
    adapter.paths().workspaces_dir()
}

fn workspace_dir(track: &str, day: u8) -> PathBuf {
    workspaces_root().join(track).join(format!("d{day:03}"))
}

/// Reject any relative path that could escape the workspace.
fn safe_rel(rel: &str) -> Result<&str, (StatusCode, String)> {
    if rel.starts_with('/') || rel.split('/').any(|c| c == "..") || rel.contains('\0') {
        return Err((
            StatusCode::BAD_REQUEST,
            format!("path {rel:?} escapes the workspace"),
        ));
    }
    Ok(rel)
}

fn err(e: (StatusCode, String)) -> axum::response::Response {
    (e.0, Json(json!({"error": e.1}))).into_response()
}

// ---- recipes ----

pub async fn list_labs() -> impl IntoResponse {
    match std::fs::read_to_string(recipes_dir().join("index.json")) {
        Ok(s) => ([(axum::http::header::CONTENT_TYPE, "application/json")], s).into_response(),
        Err(_) => err((
            StatusCode::SERVICE_UNAVAILABLE,
            "lab recipes not generated yet".into(),
        )),
    }
}

pub async fn get_lab(AxPath((track, day)): AxPath<(String, u8)>) -> impl IntoResponse {
    match load_recipe(&track, day) {
        Ok(r) => Json(serde_json::to_value(r).unwrap()).into_response(),
        Err(e) => err(e),
    }
}

// ---- workspace ----

/// A generic step-script template: honest by default — it fails until the
/// learner implements the step, so "the command ran" can never silently mean
/// "the work happened".
fn step_template(step_id: &str, instruction: &str) -> String {
    format!(
        "\"\"\"Step {step_id}\n\n{instruction}\n\nImplement this step below, then run it from the Lab Workspace.\nDelete the NotImplementedError once your implementation is real.\n\"\"\"\n\nraise NotImplementedError(\"implement this step, then re-run\")\n"
    )
}

pub async fn workspace_status(AxPath((track, day)): AxPath<(String, u8)>) -> impl IntoResponse {
    let ws = workspace_dir(&track, day);
    let exists = ws.exists();
    let venv = ws.join(".venv").exists();
    let mut files = Vec::new();
    if exists {
        fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut Vec<String>) {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        walk(root, &p, out);
                    } else if let Ok(rel) = p.strip_prefix(root) {
                        out.push(rel.to_string_lossy().into_owned());
                    }
                }
            }
        }
        for sub in ["steps", "artifacts", "corpus"] {
            walk(&ws, &ws.join(sub), &mut files);
        }
    }
    files.sort();
    Json(json!({"exists": exists, "venv": venv, "path": ws, "files": files}))
}

pub async fn prepare_workspace(
    AxPath((track, day)): AxPath<(String, u8)>,
    State(app): State<super::Shared>,
) -> impl IntoResponse {
    let recipe = match load_recipe(&track, day) {
        Ok(r) => r,
        Err(e) => return err(e),
    };
    // Broker-resolved service ports, written into the workspace so lab scripts
    // never hard-code a port the broker may have moved (ADR 0009). Readers use
    // the recorded LEASE — the port the service was actually configured with —
    // because re-resolving would misread a port occupied by the running
    // service itself as a conflict and hand back a different number.
    let mut ports = serde_json::Map::new();
    for policy in studio_core::ports::default_policies() {
        let port = match app.store.leased_port(&policy.service_id) {
            Ok(Some(p)) => Some(p),
            _ => studio_core::ports::resolve(&app.store, &policy)
                .ok()
                .map(|r| r.port),
        };
        if let Some(p) = port {
            ports.insert(policy.service_id.clone(), serde_json::json!(p));
        }
    }
    let env_doc = serde_json::json!({"ports": ports});
    let result = tokio::task::spawn_blocking(move || -> Result<serde_json::Value, String> {
        let ws = workspace_dir(&recipe.track_id, recipe.day);
        std::fs::create_dir_all(ws.join("steps")).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(ws.join("artifacts")).map_err(|e| e.to_string())?;
        std::fs::write(
            ws.join("studio.env.json"),
            serde_json::to_string_pretty(&env_doc).unwrap(),
        )
        .map_err(|e| e.to_string())?;

        // Scaffold step scripts for automated steps (only if absent — never
        // clobber learner work). Curated full-fidelity templates shipped in
        // labs/templates/<track>/<day>/ take precedence over the generic
        // honest-failing stub.
        let curated_root = repo_relative(&format!(
            "labs/templates/{}/d{:03}",
            recipe.track_id, recipe.day
        ));
        for (step, action) in recipe.source_steps.iter().zip(recipe.actions.iter()) {
            if step.action_type == "automated" {
                if let Some(script) = action.args.get("scriptPath").and_then(|v| v.as_str()) {
                    let p = ws.join(script);
                    if !p.exists() {
                        let curated = curated_root.join(script);
                        if curated.exists() {
                            std::fs::copy(&curated, &p).map_err(|e| e.to_string())?;
                        } else {
                            std::fs::write(&p, step_template(&step.step_id, &step.text))
                                .map_err(|e| e.to_string())?;
                        }
                    }
                }
            }
        }

        // uv-managed environment (never system Python).
        let mut venv_preview = String::new();
        if !ws.join(".venv").exists() {
            let rel = format!("{}/d{:03}", recipe.track_id, recipe.day);
            let cmd = StudioCommand::UvCreateEnv {
                workspace_rel: rel,
                python: "3.12".into(),
            };
            let ctx = CommandContext {
                workspaces_root: workspaces_root(),
                resources_root: repo_relative(""),
                dry_run: false,
            };
            let out = cmd.execute(&ctx).map_err(|e| e.to_string())?;
            venv_preview = out.preview.clone();
            let t = out.transcript.as_ref().unwrap();
            if !t.success() {
                return Err(format!("uv venv failed: {}", t.stderr.trim()));
            }
        }
        Ok(json!({"ok": true, "path": ws, "venvCommand": venv_preview}))
    })
    .await
    .unwrap();
    match result {
        Ok(v) => Json(v).into_response(),
        Err(e) => err((StatusCode::INTERNAL_SERVER_ERROR, e)),
    }
}

#[derive(serde::Deserialize)]
pub struct FileQuery {
    path: String,
}

pub async fn read_file(
    AxPath((track, day)): AxPath<(String, u8)>,
    Query(q): Query<FileQuery>,
) -> impl IntoResponse {
    let rel = match safe_rel(&q.path) {
        Ok(r) => r,
        Err(e) => return err(e),
    };
    let p = workspace_dir(&track, day).join(rel);
    match std::fs::read_to_string(&p) {
        Ok(content) => Json(json!({"path": q.path, "content": content})).into_response(),
        Err(e) => err((StatusCode::NOT_FOUND, e.to_string())),
    }
}

#[derive(serde::Deserialize)]
pub struct WriteFile {
    path: String,
    content: String,
}

pub async fn write_file(
    AxPath((track, day)): AxPath<(String, u8)>,
    Json(body): Json<WriteFile>,
) -> impl IntoResponse {
    let rel = match safe_rel(&body.path) {
        Ok(r) => r,
        Err(e) => return err(e),
    };
    if body.content.len() > 1_000_000 {
        return err((StatusCode::PAYLOAD_TOO_LARGE, "file too large".into()));
    }
    let p = workspace_dir(&track, day).join(rel);
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match std::fs::write(&p, &body.content) {
        Ok(()) => Json(json!({"ok": true})).into_response(),
        Err(e) => err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string())),
    }
}

// ---- runs ----

#[derive(serde::Deserialize)]
pub struct NewRun {
    fidelity: String,
}

pub async fn create_run(
    AxPath((track, day)): AxPath<(String, u8)>,
    State(app): State<super::Shared>,
    Json(body): Json<NewRun>,
) -> impl IntoResponse {
    let recipe = match load_recipe(&track, day) {
        Ok(r) => r,
        Err(e) => return err(e),
    };
    let fidelity = match body.fidelity.as_str() {
        "full" => Fidelity::Full,
        "scaled" => Fidelity::Scaled,
        "simulation" => Fidelity::Simulation,
        other => {
            return err((
                StatusCode::BAD_REQUEST,
                format!("invalid fidelity {other:?}"),
            ))
        }
    };
    if !recipe.fidelity_modes.contains(&fidelity) {
        return err((
            StatusCode::BAD_REQUEST,
            format!(
                "{} does not support {:?}; supported: {:?}",
                recipe.lab_id, fidelity, recipe.fidelity_modes
            ),
        ));
    }
    let run = LabRun::new(&recipe.lab_id, fidelity);
    app.labs
        .runs
        .lock()
        .unwrap()
        .insert(run.run_id.clone(), run.clone());
    let _ = app.store.audit(
        "user",
        "lab_run_created",
        &json!({"labId": recipe.lab_id, "runId": run.run_id, "fidelity": body.fidelity}),
    );
    Json(serde_json::to_value(run).unwrap()).into_response()
}

/// Active runs for one lab, newest first — lets a reloaded UI resume.
pub async fn list_runs_for_lab(
    AxPath((track, day)): AxPath<(String, u8)>,
    State(app): State<super::Shared>,
) -> impl IntoResponse {
    let lab_id = format!("{}/d{:03}", track, day);
    let runs = app.labs.runs.lock().unwrap();
    let mut v: Vec<_> = runs
        .values()
        .filter(|r| r.lab_id == lab_id)
        .cloned()
        .collect();
    v.reverse();
    Json(serde_json::to_value(v).unwrap()).into_response()
}

pub async fn get_run(
    AxPath(run_id): AxPath<String>,
    State(app): State<super::Shared>,
) -> impl IntoResponse {
    match app.labs.runs.lock().unwrap().get(&run_id) {
        Some(r) => Json(serde_json::to_value(r).unwrap()).into_response(),
        None => err((StatusCode::NOT_FOUND, "unknown run".into())),
    }
}

#[derive(serde::Deserialize)]
pub struct Advance {
    phase: LabPhase,
    #[serde(default)]
    acknowledge: bool,
}

pub async fn advance_run(
    AxPath(run_id): AxPath<String>,
    State(app): State<super::Shared>,
    Json(body): Json<Advance>,
) -> impl IntoResponse {
    let mut runs = app.labs.runs.lock().unwrap();
    let Some(run) = runs.get_mut(&run_id) else {
        return err((StatusCode::NOT_FOUND, "unknown run".into()));
    };
    let (track, daynum) = split_lab_id(&run.lab_id);
    let recipe = match load_recipe(&track, daynum) {
        Ok(r) => r,
        Err(e) => return err(e),
    };
    if body.acknowledge {
        run.user_acknowledged = true;
    }
    match run.advance(body.phase, &recipe) {
        Ok(()) => {
            if body.phase == LabPhase::Complete {
                let _ = app.store.set_progress(
                    &run.lab_id,
                    &studio_core::state::ProgressState::Complete,
                    Some(run.fidelity.as_str()),
                );
                let _ = app.store.audit("user", "lab_completed", &json!({"labId": run.lab_id, "runId": run_id, "fidelity": run.fidelity.as_str()}));
            }
            Json(serde_json::to_value(&*run).unwrap()).into_response()
        }
        Err(e) => err((StatusCode::CONFLICT, e.to_string())),
    }
}

fn split_lab_id(lab_id: &str) -> (String, u8) {
    let mut parts = lab_id.rsplitn(2, '/');
    let d = parts.next().unwrap_or("d000");
    let track = parts.next().unwrap_or("").to_string();
    (track, d.trim_start_matches('d').parse().unwrap_or(0))
}

// ---- action execution: the five typed handlers ----

#[derive(serde::Deserialize, Default)]
pub struct ExecuteBody {
    /// author_artifact: the authored content.
    #[serde(default)]
    content: Option<String>,
    /// collect_external_evidence: the URL or reference.
    #[serde(default)]
    reference: Option<String>,
    /// acknowledge_reading: which resource(s) were consulted.
    #[serde(default)]
    source_refs: Option<Vec<String>>,
}

pub async fn execute_action(
    AxPath((run_id, action_id)): AxPath<(String, String)>,
    State(app): State<super::Shared>,
    Json(body): Json<ExecuteBody>,
) -> impl IntoResponse {
    // Snapshot what we need, then run blocking work outside the lock.
    let (lab_id, _fidelity) = {
        let runs = app.labs.runs.lock().unwrap();
        let Some(run) = runs.get(&run_id) else {
            return err((StatusCode::NOT_FOUND, "unknown run".into()));
        };
        if !matches!(
            run.phase,
            LabPhase::Prepare
                | LabPhase::Run
                | LabPhase::Observe
                | LabPhase::Validate
                | LabPhase::CaptureEvidence
        ) {
            return err((
                StatusCode::CONFLICT,
                format!("actions cannot execute in phase {:?}", run.phase),
            ));
        }
        (run.lab_id.clone(), run.fidelity)
    };
    let (track, daynum) = split_lab_id(&lab_id);
    let recipe = match load_recipe(&track, daynum) {
        Ok(r) => r,
        Err(e) => return err(e),
    };
    let Some(action) = recipe
        .actions
        .iter()
        .find(|a| a.action_id == action_id)
        .cloned()
    else {
        return err((StatusCode::NOT_FOUND, format!("unknown action {action_id}")));
    };
    let step = recipe
        .source_steps
        .iter()
        .find(|s| s.implements.contains(&action_id))
        .cloned();
    let step_id = step.as_ref().map(|s| s.step_id.clone());

    let handler = action.handler.clone();
    let outcome: Result<(String, serde_json::Value), String> = match handler.as_str() {
        "acknowledge_reading" => {
            let refs = body.source_refs.unwrap_or_default();
            if refs.is_empty() {
                Err("acknowledgement requires at least one source reference (which resource did you read/watch?)".into())
            } else {
                Ok((
                    "acknowledgement_with_source_ref".into(),
                    json!({"sourceRefs": refs, "instruction": action.args.get("instruction")}),
                ))
            }
        }
        "author_artifact" => match body.content {
            Some(content) if !content.trim().is_empty() => {
                let rel = action
                    .args
                    .get("artifactPath")
                    .and_then(|v| v.as_str())
                    .unwrap_or("artifacts/artifact.md")
                    .to_string();
                if safe_rel(&rel).is_err() {
                    Err("artifact path escapes workspace".into())
                } else {
                    let p = workspace_dir(&track, daynum).join(&rel);
                    if let Some(d) = p.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    match std::fs::write(&p, &content) {
                        Ok(()) => Ok((
                            "authored_artifact".into(),
                            json!({"artifactPath": rel, "bytes": content.len(), "sha256": sha256_hex(content.as_bytes())}),
                        )),
                        Err(e) => Err(e.to_string()),
                    }
                }
            }
            _ => Err("an authored artifact needs non-empty content".into()),
        },
        "collect_external_evidence" => match body.reference {
            Some(r) if r.starts_with("http://") || r.starts_with("https://") || r.len() > 8 => {
                Ok((
                    "user_supplied_url_or_upload".into(),
                    json!({"reference": r}),
                ))
            }
            _ => Err("external evidence needs a URL or a meaningful reference".into()),
        },
        "guided_verify" => {
            // Verify the components this lab requires; the post-state probe is
            // the real component report.
            let comps = recipe.requires.components.clone();
            let reports = tokio::task::spawn_blocking(move || {
                comps
                    .iter()
                    .filter_map(|c| studio_providers::registry::provider(c))
                    .map(|p| p.detect())
                    .collect::<Vec<_>>()
            })
            .await
            .unwrap();
            let all_ok = reports.iter().all(|r| {
                matches!(
                    r.status,
                    studio_core::component::ComponentStatus::Healthy
                        | studio_core::component::ComponentStatus::InstalledButStopped
                )
            });
            if reports.is_empty() {
                Err("no verifiable components declared for this lab".into())
            } else if all_ok {
                Ok((
                    "post_state_probe".into(),
                    json!({"components": reports.iter().map(|r| json!({"id": r.component_id, "status": r.status.as_str()})).collect::<Vec<_>>()}),
                ))
            } else {
                Err(format!(
                    "component probe failed: {}",
                    reports
                        .iter()
                        .filter(|r| !matches!(
                            r.status,
                            studio_core::component::ComponentStatus::Healthy
                                | studio_core::component::ComponentStatus::InstalledButStopped
                        ))
                        .map(|r| format!("{}={}", r.component_id, r.status.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            }
        }
        "workspace_exec" => {
            let script = action
                .args
                .get("scriptPath")
                .and_then(|v| v.as_str())
                .unwrap_or("steps/main.py")
                .to_string();
            let timeout = action
                .args
                .get("timeoutSecs")
                .and_then(|v| v.as_u64())
                .unwrap_or(900);
            let track2 = track.clone();
            let result = tokio::task::spawn_blocking(move || {
                let cmd = StudioCommand::UvRunScript {
                    workspace_rel: format!("{}/d{:03}", track2, daynum),
                    script_rel: script.clone(),
                    args: vec![],
                    timeout_secs: timeout,
                };
                let ctx = CommandContext {
                    workspaces_root: workspaces_root(),
                    resources_root: repo_relative(""),
                    dry_run: false,
                };
                cmd.execute(&ctx)
            })
            .await
            .unwrap();
            match result {
                Ok(out) => {
                    let t = out.transcript.as_ref().unwrap();
                    if t.success() {
                        Ok((
                            "command_transcript_and_artifact".into(),
                            json!({
                                "preview": out.preview,
                                "exitCode": t.exit_code,
                                "stdout": truncate(&t.stdout, 20000),
                                "stderr": truncate(&t.stderr, 8000),
                                "durationMs": t.duration_ms,
                            }),
                        ))
                    } else {
                        Err(format!(
                            "script exited {:?}{}: {}",
                            t.exit_code,
                            if t.timed_out { " (timed out)" } else { "" },
                            truncate(
                                if t.stderr.is_empty() {
                                    &t.stdout
                                } else {
                                    &t.stderr
                                },
                                2000
                            )
                        ))
                    }
                }
                Err(e) => Err(e.to_string()),
            }
        }
        other => Err(format!("unknown handler {other:?}")),
    };

    match outcome {
        Ok((kind, payload)) => {
            let evidence_id = app
                .store
                .add_evidence(&lab_id, step_id.as_deref(), &kind, &payload)
                .unwrap_or_default();
            if let Some(sid) = &step_id {
                let _ = app
                    .store
                    .set_step_done(&lab_id, sid, true, Some(&evidence_id));
            }
            // Update the run: account the step, pass its validator.
            let mut runs = app.labs.runs.lock().unwrap();
            if let Some(run) = runs.get_mut(&run_id) {
                if let Some(sid) = &step_id {
                    if !run.steps_accounted.contains(sid) {
                        run.steps_accounted.push(sid.clone());
                    }
                }
                for v in &recipe.validation {
                    if v.spec.get("actionId").and_then(|a| a.as_str()) == Some(action_id.as_str())
                        && !run.validators_passed.contains(&v.validator_id)
                    {
                        run.validators_passed.push(v.validator_id.clone());
                    }
                }
                run.evidence_ids.push(evidence_id.clone());
                let _ = app.store.audit(
                    "user",
                    "lab_action_executed",
                    &json!({"runId": run_id, "actionId": action_id, "handler": handler}),
                );
                return Json(json!({"ok": true, "evidenceId": evidence_id, "run": &*run}))
                    .into_response();
            }
            Json(json!({"ok": true, "evidenceId": evidence_id})).into_response()
        }
        Err(e) => err((StatusCode::UNPROCESSABLE_ENTITY, e)),
    }
}

/// Submit the build/capstone artifact for a lab (satisfies v-build-artifact
/// and v-capstone-e2e validators).
#[derive(serde::Deserialize)]
pub struct BuildArtifact {
    /// Path inside the workspace, or an external URL for published work.
    reference: String,
    #[serde(default)]
    description: Option<String>,
}

pub async fn submit_build(
    AxPath(run_id): AxPath<String>,
    State(app): State<super::Shared>,
    Json(body): Json<BuildArtifact>,
) -> impl IntoResponse {
    let lab_id = {
        let runs = app.labs.runs.lock().unwrap();
        match runs.get(&run_id) {
            Some(r) => r.lab_id.clone(),
            None => return err((StatusCode::NOT_FOUND, "unknown run".into())),
        }
    };
    let (track, daynum) = split_lab_id(&lab_id);
    let recipe = match load_recipe(&track, daynum) {
        Ok(r) => r,
        Err(e) => return err(e),
    };
    // The reference must be a real workspace file or an external URL.
    let is_url = body.reference.starts_with("https://") || body.reference.starts_with("http://");
    if !is_url {
        if safe_rel(&body.reference).is_err() {
            return err((
                StatusCode::BAD_REQUEST,
                "artifact path escapes workspace".into(),
            ));
        }
        let p = workspace_dir(&track, daynum).join(&body.reference);
        if !p.exists() {
            return err((
                StatusCode::UNPROCESSABLE_ENTITY,
                format!(
                    "artifact {:?} does not exist in the workspace",
                    body.reference
                ),
            ));
        }
        // Presence AND shape: an empty artifact is not evidence of a build.
        if std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0) == 0 {
            return err((
                StatusCode::UNPROCESSABLE_ENTITY,
                format!(
                    "artifact {:?} is empty — a build artifact must have content",
                    body.reference
                ),
            ));
        }
    }
    let payload = json!({"reference": body.reference, "isUrl": is_url, "description": body.description, "buildId": format!("{lab_id}/build")});
    let evidence_id = app
        .store
        .add_evidence(&lab_id, None, "authored_artifact", &payload)
        .unwrap_or_default();
    let mut runs = app.labs.runs.lock().unwrap();
    if let Some(run) = runs.get_mut(&run_id) {
        for v in &recipe.validation {
            if (v.validator_id == "v-build-artifact" || v.validator_id == "v-capstone-e2e")
                && !run.validators_passed.contains(&v.validator_id)
            {
                run.validators_passed.push(v.validator_id.clone());
            }
        }
        run.evidence_ids.push(evidence_id.clone());
        return Json(json!({"ok": true, "evidenceId": evidence_id, "run": &*run})).into_response();
    }
    Json(json!({"ok": true, "evidenceId": evidence_id})).into_response()
}

fn truncate(s: &str, n: usize) -> String {
    if s.len() <= n {
        s.to_string()
    } else {
        format!("{}…[truncated]", &s[..n])
    }
}

fn sha256_hex(b: &[u8]) -> String {
    use std::fmt::Write;
    // studio-core re-exports sha2 via its own dep; simplest here is a tiny FNV?
    // No: evidence hashing should be real SHA-256. Use the one from studio-core.
    let mut out = String::new();
    for byte in studio_core::sha256(b) {
        let _ = write!(out, "{:02x}", byte);
    }
    out
}
