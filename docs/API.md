# aimasteryd HTTP API (v0)

Loopback only, default port 4640 (broker-resolved; check `aimastery ports`).
All bodies JSON. No auth in V1 (loopback-only binding is the boundary; LAN
exposure is refused by construction).

## Health & system
- `GET /api/health` → `{ok, product, startedAt, manifestHash}`
- `GET /api/inventory` → `{hardware: {architecture, chip, logicalCpus, totalMemoryBytes, availableMemoryBytes, totalDiskBytes, availableDiskBytes, rosettaTranslated}, os: {name, version, build}, capturedAt}` (snake_case keys: `hardware.architecture` etc. — exact field names are snake→camel? NOTE: fields are serde camelCase? They are snake_case in Rust structs without rename, so JSON keys are snake_case: `total_memory_bytes` etc.)
- `GET /api/ports` → `[{service_id, port, is_preferred, reused_lease}]`

## Doctor
- `GET /api/doctor` → `ComponentReport[]` (cheap detection, all components)
- `GET /api/doctor/:component` → `ComponentReport` (detect one)
- `POST /api/doctor/:component/verify` → `ComponentReport` (full battery; may take minutes for docker/ollama)

`ComponentReport`: `{component_id, display_name, status, version, checks: [{check_id, title, command_preview, passed, detail, duration_ms}], available_actions: string[], install_guidance: {steps: string[], official_url, package_command_preview}, checked_at}`

`status` ∈ not_detected | detected_but_unsupported | installed_but_stopped | installed_but_unhealthy | healthy | update_available | repair_required | blocked_by_permissions | incompatible_with_hardware

Components: docker, ollama, lmstudio, uv, xcode-clt, git, homebrew, node, rust, python-system.

## Curriculum
- `GET /api/curriculum/summary` → `{product, manifestHash, totals, tracks: [{trackId, tech, title, accent, days, capstones, phases}]}`
- `GET /api/curriculum/tracks` → per-track day summaries `[{trackId, tech, accent, phases, days: [{dayId, day, phase, title, subtitle, estimatedTime, isCapstone, steps, hasConceptMap}]}]`
- `GET /api/curriculum/tracks/:trackId` → full track (large)
- `GET /api/curriculum/days/:trackId/:dayNumber` → `{day, progress, stepsDone: [{stepId, done, evidenceId}], note}` — `day` includes camelCase fields: dayId, titleHtml, master {html, text}, objectives, vocabulary, steps [{stepId, index, html, text, actionType}], watch/read resources, build, conceptMap {present, format, html}, sourceHash

## Progress / notes / evidence

Progress `state` enum: `not_started | in_progress | blocked | complete | mastered`.
Casing note: progress/evidence/inventory/ports respond snake_case; curriculum
day objects and `GET /api/notes/...` respond camelCase. `POST /api/import/browser`
accepts `{"<slug or mastery-<slug>-v1>": <localStorage doc>}` and maps done→complete
(no fidelity claim) and notes.
- `GET /api/progress` → `[{day_id, state, fidelity, updated_at}]`
- `PUT /api/progress` body `{day_id, state, fidelity?}` → validates day exists and state enum
- `PUT /api/progress/steps` body `{day_id, step_id, done}`
- `GET/PUT /api/notes/:trackId/:dayNumber` — PUT body `{body}`
- `GET/POST /api/evidence/:trackId/:dayNumber` — POST body `{step_id?, kind, payload}` → `{evidenceId}`; POST with step_id also marks the step done
- `GET /api/export` → full learner-state JSON; `POST /api/import` ← same shape
- `GET /api/health-history/:component` → last 50 checks

## Models
- `GET /api/models/ollama` → `[{name, sizeBytes}]` or 503 when Ollama down
- `POST /api/models/fit` body `ModelSpec` (camelCase: family, model, source, license, parametersB, activeParametersB?, quantization, bitsPerWeight, downloadBytes, contextLength, compatibleRuntimes) → `FitReport` `{verdict: runs_well|tight|does_not_fit|insufficient_disk, estimatedWeightsBytes, estimatedRuntimeBytes, usableMemoryBytes, freeDiskBytes, explanation, suggestion}`

## Labs (M4, being added)
- `GET /api/labs` → recipe index `[{labId, trackId, day, title, fidelityModes, security}]`
- `GET /api/labs/:trackId/:dayNumber` → full recipe
- `POST /api/labs/:trackId/:dayNumber/runs` body `{fidelity}` → `LabRun`
- `POST /api/runs/:runId/advance` body `{phase}` → LabRun or 409 with reason (completion contract)
