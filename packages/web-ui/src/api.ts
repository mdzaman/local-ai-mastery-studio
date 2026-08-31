// Typed client for the aimasteryd HTTP API (docs/API.md).
//
// NOTE ON CASING: system/state endpoints (/api/inventory, /api/ports,
// /api/doctor, /api/progress, /api/evidence, /api/health-history) return
// snake_case keys. Curriculum payloads and /api/models/fit are camelCase.
// The types below mirror the wire format exactly — no client-side renaming.

// ---------------------------------------------------------------- errors

export class ApiError extends Error {
  readonly status: number;
  constructor(status: number, message: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
  }
  /** true when the daemon itself could not be reached (network-level failure) */
  get unreachable(): boolean {
    return this.status === 0;
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  let res: Response;
  try {
    res = await fetch(path, {
      ...init,
      headers: {
        accept: "application/json",
        ...(init?.body ? { "content-type": "application/json" } : {}),
        ...(init?.headers ?? {}),
      },
    });
  } catch {
    throw new ApiError(0, "The Studio daemon is unreachable.");
  }
  if (!res.ok) {
    let message = `${res.status} ${res.statusText}`;
    try {
      const body: unknown = await res.json();
      if (
        body &&
        typeof body === "object" &&
        "error" in body &&
        typeof (body as { error: unknown }).error === "string"
      ) {
        message = (body as { error: string }).error;
      }
    } catch {
      /* non-JSON error body */
    }
    throw new ApiError(res.status, message);
  }
  if (res.status === 204) return undefined as T;
  return (await res.json()) as T;
}

// ---------------------------------------------------------------- health & system

export interface Health {
  ok: boolean;
  product: string;
  startedAt: string;
  manifestHash: string;
}

/** snake_case */
export interface Inventory {
  captured_at: string;
  hardware: {
    architecture: string;
    chip: string;
    logical_cpus: number;
    total_memory_bytes: number;
    available_memory_bytes: number;
    total_disk_bytes: number;
    available_disk_bytes: number;
    rosetta_translated: boolean;
  };
  os: { name: string; version: string; build: string };
}

/** snake_case */
export interface PortLease {
  service_id: string;
  port: number;
  is_preferred: boolean;
  reused_lease: boolean;
}

// ---------------------------------------------------------------- doctor

export type ComponentStatus =
  | "not_detected"
  | "detected_but_unsupported"
  | "installed_but_stopped"
  | "installed_but_unhealthy"
  | "healthy"
  | "update_available"
  | "repair_required"
  | "blocked_by_permissions"
  | "incompatible_with_hardware";

/** snake_case */
export interface DoctorCheck {
  check_id: string;
  title: string;
  command_preview: string;
  passed: boolean;
  detail: string | null;
  duration_ms: number;
}

/** snake_case */
export interface ComponentReport {
  component_id: string;
  display_name: string;
  status: ComponentStatus;
  version: string | null;
  checks: DoctorCheck[];
  available_actions: string[];
  install_guidance: {
    steps: string[];
    official_url: string;
    package_command_preview: string | null;
  };
  checked_at: string;
}

/** snake_case */
export interface HealthRecord {
  component_id: string;
  status: string;
  detail_json: unknown;
  checked_at: string;
}

// ---------------------------------------------------------------- curriculum (camelCase)

export interface PhaseSummary {
  phaseId: string;
  phase: number;
  num: string;
  name: string;
  span: string;
  dayStart: number;
  dayEnd: number;
}

export interface TrackSummary {
  trackId: string;
  tech: string;
  title: string;
  accent: string;
  days: number;
  capstones: number;
  phases: PhaseSummary[];
}

export interface CurriculumSummary {
  product: string;
  manifestHash: string;
  totals: Record<string, number>;
  tracks: TrackSummary[];
}

export interface DaySummary {
  dayId: string;
  day: number;
  phase: number;
  title: string;
  subtitle: string;
  estimatedTime: string;
  isCapstone: boolean;
  steps: number;
  hasConceptMap: boolean;
}

export interface TrackDays {
  trackId: string;
  tech: string;
  accent: string;
  phases: PhaseSummary[];
  days: DaySummary[];
}

export type StepActionType =
  | "automated"
  | "guided_with_verification"
  | "interactive_workspace"
  | "reading_or_reference"
  | "manual_external_with_evidence";

export interface DayObjective {
  objectiveId: string;
  index: number;
  html: string;
  text: string;
}

export interface VocabEntry {
  vocabId: string;
  index: number;
  term: string;
  definitionHtml: string;
  definitionText: string;
}

export interface DayStep {
  stepId: string;
  index: number;
  html: string;
  text: string;
  actionType: StepActionType;
}

export interface DayResource {
  resourceId: string;
  index: number;
  kind: string;
  label: string;
  provider: string | null;
  url: string;
  youtubeId: string | null;
}

export interface DayFull {
  dayId: string;
  trackId: string;
  day: number;
  phase: number;
  title: string;
  titleHtml: string;
  subtitle: string;
  estimatedTime: string;
  isCapstone: boolean;
  capstoneId: string | null;
  master: { html: string; text: string };
  objectives: DayObjective[];
  vocabulary: VocabEntry[];
  steps: DayStep[];
  watch: DayResource[];
  read: DayResource[];
  build: { buildId: string; html: string; text: string; artifactRequired: boolean } | null;
  conceptMap: { conceptMapId: string; present: boolean; format: string | null; html: string | null };
  sourceHash: string;
}

export interface StepDone {
  stepId: string;
  done: boolean;
  evidenceId: string | null;
}

export interface DayDetailResponse {
  day: DayFull;
  progress: DayProgress | null;
  stepsDone: StepDone[];
  note: string | null;
}

// ---------------------------------------------------------------- progress / notes / evidence

export type ProgressState =
  | "not_started"
  | "in_progress"
  | "blocked"
  | "complete"
  | "mastered";

export type Fidelity = "full" | "scaled" | "simulation";

/** snake_case */
export interface DayProgress {
  day_id: string;
  state: ProgressState;
  fidelity: string | null;
  updated_at: string;
}

/** snake_case */
export interface EvidenceRecord {
  evidence_id: string;
  day_id: string;
  step_id: string | null;
  kind: string;
  payload: unknown;
  created_at: string;
}

export interface NoteResponse {
  dayId: string;
  body: string | null;
}

export interface ImportResult {
  imported: number;
}

// ---------------------------------------------------------------- models

export interface OllamaModel {
  name: string;
  sizeBytes: number;
}

export interface ModelSpec {
  family: string;
  model: string;
  source: string;
  license: string;
  parametersB: number;
  activeParametersB?: number;
  quantization: string;
  bitsPerWeight: number;
  downloadBytes: number;
  contextLength: number;
  compatibleRuntimes: string[];
}

export type FitVerdict = "runs_well" | "tight" | "does_not_fit" | "insufficient_disk";

export interface FitReport {
  verdict: FitVerdict;
  estimatedWeightsBytes: number;
  estimatedRuntimeBytes: number;
  usableMemoryBytes: number;
  freeDiskBytes: number;
  explanation: string;
  suggestion: string | null;
}

// ---------------------------------------------------------------- labs

export type LabFidelity = "full" | "scaled" | "simulation";

export interface LabRequires {
  components: string[];
  models: string[];
  services: string[];
  network: string;
}

/** entry in GET /api/labs → recipes[] (security is a plain string here) */
export interface LabIndexEntry {
  labId: string;
  trackId: string;
  day: number;
  phase: number;
  title: string;
  isCapstone: boolean;
  fidelityModes: LabFidelity[];
  security: string;
  requires: LabRequires;
}

export interface LabsIndex {
  /** number of recipes generated from the manifest */
  generated: number;
  recipes: LabIndexEntry[];
}

export type LabHandler =
  | "author_artifact"
  | "workspace_exec"
  | "acknowledge_reading"
  | "collect_external_evidence"
  | "guided_verify";

export interface LabAction {
  actionId: string;
  handler: LabHandler;
  mutates: boolean;
  requiresConfirmation: boolean;
  args: {
    stepId?: string;
    instruction?: string;
    scriptPath?: string;
    artifactPath?: string;
    resources?: unknown;
    timeoutSecs?: number;
  };
}

export interface LabSourceStep {
  stepId: string;
  index: number;
  text: string;
  actionType: StepActionType;
  implements: string[];
}

export interface LabValidator {
  validatorId: string;
  kind: string;
  spec: {
    actionId?: string;
    stepId?: string;
    artifactPath?: string;
    buildId?: string;
    description?: string;
  };
}

/** GET /api/labs/{track}/{n} (security is an object here, unlike the index) */
export interface LabRecipe {
  schemaVersion: number;
  labId: string;
  trackId: string;
  day: number;
  phase: number;
  title: string;
  fidelityModes: LabFidelity[];
  sourceSteps: LabSourceStep[];
  actions: LabAction[];
  validation: LabValidator[];
  requires: LabRequires;
  security: { classification: string; notes: string | null };
  evidence: string[];
  platforms: string[];
  integrity: string;
  sourceHash: string;
}

export interface WorkspaceInfo {
  exists: boolean;
  venv: boolean;
  path: string;
  files: string[];
}

export type LabPhase =
  | "preflight"
  | "explain"
  | "preview"
  | "prepare"
  | "run"
  | "observe"
  | "validate"
  | "capture_evidence"
  | "reflect"
  | "complete"
  | "clean_up"
  | "reset_or_rerun";

export const LAB_PHASES: LabPhase[] = [
  "preflight",
  "explain",
  "preview",
  "prepare",
  "run",
  "observe",
  "validate",
  "capture_evidence",
  "reflect",
  "complete",
  "clean_up",
  "reset_or_rerun",
];

export interface LabRun {
  runId: string;
  labId: string;
  fidelity: LabFidelity;
  phase: LabPhase;
  stepsAccounted: string[];
  validatorsPassed: string[];
  evidenceIds: string[];
  userAcknowledged: boolean;
}

export interface ActionResult {
  ok: boolean;
  evidenceId: string;
  run: LabRun;
}

// ---------------------------------------------------------------- stacks / jupyter

export interface StackServiceStatus {
  service: string | null;
  state: string | null;
  health: string | null;
  ports: unknown;
}

export interface StackStatus {
  state: "up" | "down" | "docker_unavailable" | "error";
  services?: StackServiceStatus[];
  detail?: string;
}

export interface Stack {
  stackId: string;
  description: string;
  services: string[];
  status: StackStatus;
}

export interface JupyterInstance {
  workspace: string;
  port: number;
  url: string;
}

export interface JupyterStart {
  ok: boolean;
  url: string;
  port: number;
  note?: string;
  alreadyRunning?: boolean;
}

// ---------------------------------------------------------------- catalog

export interface CatalogEntry {
  family: string;
  model: string;
  source: string;
  license: string;
  parametersB: number;
  activeParametersB?: number | null;
  quantization: string;
  bitsPerWeight: number;
  downloadBytes: number;
  contextLength: number;
  compatibleRuntimes: string[];
  expectation?: string | null;
  smokeTestPrompt?: string;
  verifiedMacProfile?: string | null;
}

export interface CatalogModel {
  entry: CatalogEntry;
  fit: FitReport;
  installed: boolean;
}

export interface CatalogFamily {
  family: string;
  vendor: string;
  note?: string | null;
  models: CatalogModel[];
}

export interface Catalog {
  families: CatalogFamily[];
  machine: {
    chip: string;
    totalMemoryBytes: number;
    availableDiskBytes: number;
  };
}

export interface PullResult {
  ok: boolean;
  model: string;
  downloadMs: number;
  smokeTest: { reply: string; latencyMs: number };
  fit: FitReport;
}

// ---------------------------------------------------------------- observability / security / ask

/** snake_case */
export interface AuditEntry {
  actor: string;
  action: string;
  payload: unknown;
  occurred_at: string;
}

export interface SecurityPosture {
  commandBoundary: {
    arbitraryShellFromApi: boolean;
    typedCommands: boolean;
    terminalPolicy: string;
    binaryAllowlist: string[];
  };
  network: {
    daemonBinding: string;
    composeBindings: string;
    lanExposure: string;
  };
  secrets: { store: string; inState: boolean; inLogs: boolean };
  recipes: { integrity: string; sourceDrift: string };
  managedStacks: string[];
  portLeases: Array<{ service: string; port: number }>;
}

export interface AskProposal {
  action: "verify_component" | "open_screen" | string;
  label?: string;
  componentId?: string;
  screen?: string;
  commandPreview?: string;
}

export interface AskGrounding {
  kind?: string;
  [key: string]: unknown;
}

export interface AskResponse {
  answer: string;
  grounding: AskGrounding[];
  proposals: AskProposal[];
  narration: string | null;
  narration_model: string | null;
}

export interface BrowserImportResult {
  imported: number;
  tracks: Array<{ trackId: string; records: number }>;
}

// ---------------------------------------------------------------- endpoints

export const api = {
  health: () => request<Health>("/api/health"),
  inventory: () => request<Inventory>("/api/inventory"),
  ports: () => request<PortLease[]>("/api/ports"),

  doctor: () => request<ComponentReport[]>("/api/doctor"),
  doctorComponent: (id: string) =>
    request<ComponentReport>(`/api/doctor/${encodeURIComponent(id)}`),
  verifyComponent: (id: string) =>
    request<ComponentReport>(`/api/doctor/${encodeURIComponent(id)}/verify`, {
      method: "POST",
    }),
  healthHistory: (component: string) =>
    request<HealthRecord[]>(`/api/health-history/${encodeURIComponent(component)}`),

  curriculumSummary: () => request<CurriculumSummary>("/api/curriculum/summary"),
  tracks: () => request<TrackDays[]>("/api/curriculum/tracks"),
  day: (trackId: string, dayNumber: number) =>
    request<DayDetailResponse>(
      `/api/curriculum/days/${encodeURIComponent(trackId)}/${dayNumber}`,
    ),

  progress: () => request<DayProgress[]>("/api/progress"),
  putProgress: (dayId: string, state: ProgressState, fidelity?: Fidelity) =>
    request<DayProgress>("/api/progress", {
      method: "PUT",
      body: JSON.stringify({ day_id: dayId, state, ...(fidelity ? { fidelity } : {}) }),
    }),
  putStep: (dayId: string, stepId: string, done: boolean) =>
    request<unknown>("/api/progress/steps", {
      method: "PUT",
      body: JSON.stringify({ day_id: dayId, step_id: stepId, done }),
    }),

  note: (trackId: string, dayNumber: number) =>
    request<NoteResponse>(`/api/notes/${encodeURIComponent(trackId)}/${dayNumber}`),
  putNote: (trackId: string, dayNumber: number, body: string) =>
    request<unknown>(`/api/notes/${encodeURIComponent(trackId)}/${dayNumber}`, {
      method: "PUT",
      body: JSON.stringify({ body }),
    }),

  evidence: (trackId: string, dayNumber: number) =>
    request<EvidenceRecord[]>(
      `/api/evidence/${encodeURIComponent(trackId)}/${dayNumber}`,
    ),

  exportState: () => request<unknown>("/api/export"),
  importState: (payload: unknown) =>
    request<ImportResult>("/api/import", {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  ollamaModels: () => request<OllamaModel[]>("/api/models/ollama"),
  modelFit: (spec: ModelSpec) =>
    request<FitReport>("/api/models/fit", {
      method: "POST",
      body: JSON.stringify(spec),
    }),

  labs: () => request<LabsIndex>("/api/labs"),
  labRecipe: (trackId: string, dayNumber: number) =>
    request<LabRecipe>(`/api/labs/${encodeURIComponent(trackId)}/${dayNumber}`),

  workspace: (trackId: string, dayNumber: number) =>
    request<WorkspaceInfo>(
      `/api/labs/${encodeURIComponent(trackId)}/${dayNumber}/workspace`,
    ),
  prepareWorkspace: (trackId: string, dayNumber: number) =>
    request<{ ok: boolean; path: string; venvCommand: string }>(
      `/api/labs/${encodeURIComponent(trackId)}/${dayNumber}/workspace`,
      { method: "POST" },
    ),
  readWorkspaceFile: (trackId: string, dayNumber: number, path: string) =>
    request<{ path: string; content: string }>(
      `/api/labs/${encodeURIComponent(trackId)}/${dayNumber}/files?path=${encodeURIComponent(path)}`,
    ),
  writeWorkspaceFile: (
    trackId: string,
    dayNumber: number,
    path: string,
    content: string,
  ) =>
    request<{ ok: boolean }>(
      `/api/labs/${encodeURIComponent(trackId)}/${dayNumber}/files`,
      { method: "PUT", body: JSON.stringify({ path, content }) },
    ),

  startRun: (trackId: string, dayNumber: number, fidelity: LabFidelity) =>
    request<LabRun>(
      `/api/labs/${encodeURIComponent(trackId)}/${dayNumber}/runs`,
      { method: "POST", body: JSON.stringify({ fidelity }) },
    ),
  advanceRun: (runId: string, phase: LabPhase, acknowledge?: boolean) =>
    request<LabRun>(`/api/runs/${encodeURIComponent(runId)}/advance`, {
      method: "POST",
      body: JSON.stringify({
        phase,
        ...(acknowledge !== undefined ? { acknowledge } : {}),
      }),
    }),
  executeAction: (runId: string, actionId: string, body: unknown) =>
    request<ActionResult>(
      `/api/runs/${encodeURIComponent(runId)}/actions/${encodeURIComponent(actionId)}/execute`,
      { method: "POST", body: JSON.stringify(body ?? {}) },
    ),
  submitBuildArtifact: (runId: string, reference: string, description?: string) =>
    request<{ ok: boolean; evidenceId?: string; run?: LabRun }>(
      `/api/runs/${encodeURIComponent(runId)}/build-artifact`,
      {
        method: "POST",
        body: JSON.stringify({
          reference,
          ...(description ? { description } : {}),
        }),
      },
    ),

  stacks: () => request<Stack[]>("/api/stacks"),
  stackUp: (stackId: string) =>
    request<unknown>(`/api/stacks/${encodeURIComponent(stackId)}/up`, {
      method: "POST",
      body: JSON.stringify({}),
    }),
  stackDown: (stackId: string, removeVolumes: boolean) =>
    request<unknown>(`/api/stacks/${encodeURIComponent(stackId)}/down`, {
      method: "POST",
      body: JSON.stringify({ remove_volumes: removeVolumes }),
    }),
  stackLogs: (stackId: string, service?: string, tail = 200) =>
    request<{ logs: string }>(
      `/api/stacks/${encodeURIComponent(stackId)}/logs?tail=${tail}${
        service ? `&service=${encodeURIComponent(service)}` : ""
      }`,
    ),

  jupyterList: () => request<JupyterInstance[]>("/api/jupyter"),
  jupyterStart: (trackId: string, dayNumber: number) =>
    request<JupyterStart>(
      `/api/labs/${encodeURIComponent(trackId)}/${dayNumber}/jupyter/start`,
      { method: "POST" },
    ),
  jupyterStop: (trackId: string, dayNumber: number) =>
    request<{ ok: boolean }>(
      `/api/labs/${encodeURIComponent(trackId)}/${dayNumber}/jupyter/stop`,
      { method: "POST" },
    ),

  modelCatalog: () => request<Catalog>("/api/models/catalog"),
  pullModel: (model: string, licenseAccepted: boolean, acceptTightFit = false) =>
    request<PullResult>("/api/models/pull", {
      method: "POST",
      body: JSON.stringify({
        model,
        license_accepted: licenseAccepted,
        accept_tight_fit: acceptTightFit,
      }),
    }),
  deleteModel: (model: string) =>
    request<unknown>(`/api/models/ollama/${encodeURIComponent(model)}`, {
      method: "DELETE",
    }),

  audit: (limit = 100) => request<AuditEntry[]>(`/api/audit?limit=${limit}`),
  securityPosture: () => request<SecurityPosture>("/api/security/posture"),
  allEvidence: () => request<EvidenceRecord[]>("/api/evidence"),

  ask: (question: string, context?: string) =>
    request<AskResponse>("/api/ask", {
      method: "POST",
      body: JSON.stringify({ question, ...(context ? { context } : {}) }),
    }),

  importBrowser: (payload: Record<string, unknown>) =>
    request<BrowserImportResult>("/api/import/browser", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
};

/** ws:// or wss:// URL for the lab terminal PTY bridge. */
export function terminalWsUrl(trackId: string, dayNumber: number): string {
  const proto = window.location.protocol === "https:" ? "wss" : "ws";
  return `${proto}://${window.location.host}/api/labs/${encodeURIComponent(trackId)}/${dayNumber}/terminal`;
}

// ---------------------------------------------------------------- helpers

export function isDone(state: ProgressState | undefined | null): boolean {
  return state === "complete" || state === "mastered";
}

export function trackOfDayId(dayId: string): string {
  return dayId.split("/")[0] ?? "";
}
