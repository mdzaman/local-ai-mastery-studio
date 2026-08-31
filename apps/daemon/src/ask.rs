//! Ask Studio — the local assistant (ADR 0002 applies in full).
//!
//! Grounded in local data only: curriculum manifest, lab recipes, machine
//! inventory, component health, evidence records. It can *propose* a typed
//! command (rendered as a preview for the user to run); it cannot execute
//! anything itself. When a local Ollama model is available it narrates the
//! grounded facts; when not, the deterministic answer stands alone — the
//! assistant never requires a model to be useful.

use axum::extract::State;
use axum::response::IntoResponse;
use axum::Json;
use serde_json::json;

#[derive(serde::Deserialize)]
pub struct AskBody {
    pub question: String,
    /// Optional focus, e.g. a component id or day id the user is looking at.
    #[serde(default)]
    pub context: Option<String>,
}

#[derive(serde::Serialize)]
pub struct AskAnswer {
    /// The deterministic, grounded answer. Always present.
    pub answer: String,
    /// Facts the answer was derived from, for the UI to render as citations.
    pub grounding: Vec<serde_json::Value>,
    /// Typed command proposals, shown as previews; the user decides.
    pub proposals: Vec<serde_json::Value>,
    /// Optional model-written narration of the same facts, clearly labelled.
    pub narration: Option<String>,
    pub narration_model: Option<String>,
}

const COMPONENT_EXPLAINERS: &[(&str, &str)] = &[
    ("docker", "Docker Desktop runs the supporting service stack (Postgres, Redis, Qdrant, MinIO, Temporal, observability). Model inference does NOT run in Docker on macOS — containers have no Metal access, so inference stays host-native (ADR 0003)."),
    ("ollama", "Ollama serves open-weight models on 127.0.0.1:11434 with Metal acceleration. Studio uses it as the default local model runtime for labs and for Ask Studio narration."),
    ("lmstudio", "LM Studio is a GUI model runtime with an OpenAI-compatible server on 127.0.0.1:1234. Interchangeable with Ollama for most labs; some days compare the two."),
    ("uv", "uv creates the isolated per-lab Python environments. Studio never installs into or modifies your system Python."),
    ("xcode-clt", "Xcode Command Line Tools provide git, clang and headers that Homebrew and some Python packages need at build time."),
    ("git", "Git versions your lab workspaces and publishes capstones. Studio only clones over https into managed workspaces."),
    ("homebrew", "Homebrew installs developer tooling (uv, git). Studio shows you the command but never pipes remote scripts to a shell on your behalf."),
];

pub async fn ask(State(app): State<super::Shared>, Json(body): Json<AskBody>) -> impl IntoResponse {
    let q = body.question.to_lowercase();
    let mut grounding = Vec::new();
    let mut proposals = Vec::new();
    let mut answer = String::new();

    // --- intent: why did my lab fail? ---
    if q.contains("fail") || q.contains("error") || q.contains("wrong") {
        if let Some(day_id) = body.context.as_deref() {
            if let Ok(evidence) = app.store.evidence_for_day(day_id) {
                let failures: Vec<_> = evidence
                    .iter()
                    .filter(|e| {
                        e.payload
                            .get("exitCode")
                            .and_then(|c| c.as_i64())
                            .map(|c| c != 0)
                            .unwrap_or(false)
                    })
                    .collect();
                if evidence.is_empty() {
                    answer = format!("No evidence has been captured for {day_id} yet — the lab has not executed anything. Open the Lab Workspace and run the first action; failures will be recorded here with their transcripts.");
                } else if failures.is_empty() {
                    answer = format!("All {} evidence records for {day_id} succeeded. If something still looks wrong, check the validator list on the run — completion also requires the build artifact and your acknowledgement (exit 0 alone never completes a lab).", evidence.len());
                } else {
                    answer = format!("{} of {} recorded executions failed for {day_id}. The most recent failure's transcript is in the grounding below — the stderr usually names the missing piece.", failures.len(), evidence.len());
                    for f in failures.iter().rev().take(2) {
                        grounding.push(
                            json!({"kind": "evidence", "stepId": f.step_id, "payload": f.payload}),
                        );
                    }
                }
            }
        } else {
            answer = "Tell me which day you mean (open the day's workspace, or pass its day ID) and I'll read its evidence trail — every execution is recorded with its transcript.".into();
        }
    }
    // --- intent: which model fits this machine? ---
    else if q.contains("model")
        && (q.contains("fit")
            || q.contains("run")
            || q.contains("which")
            || q.contains("recommend"))
    {
        let adapter = studio_platform::current_adapter();
        if let Ok(snap) = adapter.inventory().snapshot() {
            let mem = snap.hardware.total_memory_bytes;
            let gb = mem as f64 / 1e9;
            let rec = if gb >= 48.0 {
                "qwen2.5:32b-class models run well; 70B at Q4 is tight but possible"
            } else if gb >= 24.0 {
                "7B-14B models at Q4 run well (qwen2.5:7b, llama3.1:8b); 32B is tight; 70B+ does not fit"
            } else if gb >= 16.0 {
                "7B-8B at Q4 runs well; 14B is tight; anything larger does not fit"
            } else {
                "stay at 3B and below; 7B will be tight to unusable"
            };
            answer = format!(
                "This machine is a {} with {:.0} GB unified memory. Rule of thumb Studio uses: weights ≈ params × bits/8, runtime ≈ weights × 1.25, and only ~65% of memory is safely usable. So: {}. The Models screen computes the exact verdict per model before any download.",
                snap.hardware.chip, gb, rec
            );
            grounding.push(
                json!({"kind": "inventory", "chip": snap.hardware.chip, "totalMemoryBytes": mem}),
            );
            proposals.push(json!({"action": "open_screen", "screen": "/models", "label": "Open the hardware-fit calculator"}));
        }
    }
    // --- intent: what does component X do / how to repair ---
    else if let Some((id, text)) = COMPONENT_EXPLAINERS
        .iter()
        .find(|(id, _)| q.contains(id) || body.context.as_deref() == Some(*id))
    {
        answer = text.to_string();
        if let Ok(h) = app.store.health_history(id, 1) {
            if let Some(latest) = h.first() {
                grounding.push(json!({"kind": "health", "componentId": id, "status": latest.status, "checkedAt": latest.checked_at}));
                if latest.status != "healthy" {
                    answer.push_str(&format!(
                        "\n\nRight now its status is `{}`. The Setup & Doctor screen's Verify button runs the full check battery and shows every command before it runs.",
                        latest.status
                    ));
                    proposals.push(json!({"action": "verify_component", "componentId": id, "label": format!("Verify {id} now"), "commandPreview": format!("POST /api/doctor/{id}/verify")}));
                }
            }
        }
    }
    // --- intent: what's missing / what should I do next ---
    else if q.contains("missing") || q.contains("next") || q.contains("start") {
        let progress = app.store.all_progress().unwrap_or_default();
        let done: std::collections::HashSet<_> = progress
            .iter()
            .filter(|p| {
                matches!(
                    p.state,
                    studio_core::state::ProgressState::Complete
                        | studio_core::state::ProgressState::Mastered
                )
            })
            .map(|p| p.day_id.clone())
            .collect();
        let mut next = Vec::new();
        for t in &app.manifest.tracks {
            if let Some(d) = t.days.iter().find(|d| !done.contains(&d.day_id)) {
                next.push(format!("{}: Day {} — {}", t.tech, d.day, d.title));
                grounding.push(json!({"kind": "curriculum", "dayId": d.day_id, "objective": d.objectives.first().map(|o| o.text.clone())}));
            }
        }
        answer = if next.is_empty() {
            "Every one of the 180 days is complete or mastered. The remaining work is the open-source contribution and teaching artefacts from each track's Day 90.".into()
        } else {
            format!(
                "{} of 180 days are complete. Next up:\n- {}",
                done.len(),
                next.join("\n- ")
            )
        };
    }
    // --- intent: which objective does this action support ---
    else if let Some(day_id) = body.context.as_deref() {
        if let Some(d) = app.manifest.day(day_id) {
            answer = format!(
                "You're on {} Day {} — \"{}\". Its objectives:\n{}",
                d.track_id,
                d.day,
                d.title,
                d.objectives
                    .iter()
                    .map(|o| format!("- {}", o.text))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            grounding.push(json!({"kind": "curriculum", "dayId": d.day_id}));
        }
    }

    if answer.is_empty() {
        answer = "I answer from local data only: component explanations and repair paths, lab failure analysis from evidence transcripts, model-fit guidance for this machine, and what to do next in either track. Ask about one of those, or open a day and ask again with that context.".into();
    }

    // Optional narration by the local model, clearly labelled, never required.
    let narration_input = answer.clone();
    let (narration, narration_model) = tokio::task::spawn_blocking(move || {
        let provider = studio_providers::ollama::OllamaProvider::default();
        match provider.list_models() {
            Ok(models) if !models.is_empty() => {
                let model = models
                    .iter()
                    .map(|(n, _)| n.clone())
                    .find(|n| n.starts_with("qwen2.5:0.5b"))
                    .unwrap_or_else(|| models[0].0.clone());
                let prompt = format!(
                    "Rewrite the following technical status for a learner in two friendly sentences. Do not add facts. Text: {narration_input}"
                );
                match provider.generate(&model, &prompt) {
                    Ok((text, _)) if !text.trim().is_empty() => (Some(text.trim().to_string()), Some(model)),
                    _ => (None, None),
                }
            }
            _ => (None, None),
        }
    })
    .await
    .unwrap_or((None, None));

    Json(AskAnswer {
        answer,
        grounding,
        proposals,
        narration,
        narration_model,
    })
    .into_response()
}
