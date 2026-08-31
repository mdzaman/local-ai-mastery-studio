import { useMemo, useState } from "react";
import {
  api,
  ApiError,
  DayResource,
  LAB_PHASES,
  LabAction,
  LabFidelity,
  LabPhase,
  LabRecipe,
  LabRun,
} from "../api";
import { useApi } from "../hooks";
import { Card, ErrorBox, Skeleton, Spinner } from "../ui";
import FilesEditor from "./FilesEditor";
import LabTerminal from "./LabTerminal";

const FIDELITY_DESC: Record<LabFidelity, string> = {
  full: "The real procedure at full scale.",
  scaled: "Same concept, procedure and measurements at reduced scale.",
  simulation: "Labelled simulation — recorded as such, never presented as equivalent.",
};

const HANDLER_META: Record<string, { label: string; cls: string; icon: string }> = {
  author_artifact: { label: "Author artifact", cls: "teal", icon: "✎" },
  workspace_exec: { label: "Run script", cls: "accent", icon: "▶" },
  acknowledge_reading: { label: "Acknowledge reading", cls: "", icon: "☰" },
  collect_external_evidence: { label: "External evidence", cls: "pink", icon: "⇱" },
  guided_verify: { label: "Guided verify", cls: "amber", icon: "✓" },
};

/** Phases shown on the progress rail (cleanup/reset are post-completion). */
const RAIL_PHASES = LAB_PHASES.slice(0, 10);

function phaseIndex(phase: LabPhase): number {
  return LAB_PHASES.indexOf(phase);
}

function errMsg(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

// ---------------------------------------------------------------- action card

function ActionCard(props: {
  action: LabAction;
  recipe: LabRecipe;
  run: LabRun;
  resources: DayResource[];
  active: boolean;
  onRun: (body: unknown) => Promise<void>;
  onEditFile: (path: string) => void;
}) {
  const { action, run } = props;
  const meta = HANDLER_META[action.handler] ?? {
    label: action.handler,
    cls: "",
    icon: "•",
  };
  const step = props.recipe.sourceSteps.find(
    (s) => s.stepId === action.args.stepId,
  );
  const done = action.args.stepId
    ? run.stepsAccounted.includes(action.args.stepId)
    : false;

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [artifactText, setArtifactText] = useState("");
  const [reference, setReference] = useState("");
  const [checkedRefs, setCheckedRefs] = useState<Record<string, boolean>>({});

  const exec = async (body: unknown) => {
    setBusy(true);
    setError(null);
    try {
      await props.onRun(body);
    } catch (e) {
      setError(errMsg(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className={`action-card ${done ? "done" : ""}`}>
      <div className="row wrap" style={{ marginBottom: 6 }}>
        <span className={`action-icon ${done ? "ok" : ""}`} aria-hidden>
          {done ? "✓" : meta.icon}
        </span>
        <span className="metric-label num">
          {action.actionId}
          {step ? ` · step ${step.index}` : ""}
        </span>
        <span className={`chip ${meta.cls}`}>{meta.label}</span>
        {done && <span className="chip green">accounted</span>}
      </div>
      <p style={{ margin: "0 0 8px", fontSize: 13 }}>
        {action.args.instruction ?? step?.text ?? ""}
      </p>

      {error && (
        <div style={{ marginBottom: 8 }}>
          <ErrorBox error={error} />
        </div>
      )}

      {action.handler === "author_artifact" && (
        <div className="stack" style={{ gap: 6 }}>
          {action.args.artifactPath && (
            <span className="metric-label">
              Saved to <code>{action.args.artifactPath}</code>
            </span>
          )}
          <textarea
            className="notes"
            style={{ minHeight: 90 }}
            placeholder="Write the artifact content here…"
            value={artifactText}
            onChange={(e) => setArtifactText(e.target.value)}
            disabled={busy}
            aria-label={`Artifact content for ${action.actionId}`}
          />
          <div className="row">
            <button
              className="btn small primary"
              disabled={busy || !props.active || artifactText.trim().length === 0}
              onClick={() => exec({ content: artifactText })}
            >
              {busy && <Spinner />}
              Submit artifact
            </button>
          </div>
        </div>
      )}

      {action.handler === "workspace_exec" && (
        <div className="row wrap" style={{ gap: 8 }}>
          {action.args.scriptPath && (
            <code style={{ fontSize: 11.5 }}>{action.args.scriptPath}</code>
          )}
          <button
            className="btn small"
            onClick={() =>
              action.args.scriptPath && props.onEditFile(action.args.scriptPath)
            }
            disabled={!action.args.scriptPath}
          >
            Edit script
          </button>
          <button
            className="btn small primary"
            disabled={busy || !props.active}
            onClick={() => exec({})}
          >
            {busy && <Spinner />}
            Run
          </button>
        </div>
      )}

      {action.handler === "guided_verify" && (
        <button
          className="btn small primary"
          disabled={busy || !props.active}
          onClick={() => exec({})}
        >
          {busy && <Spinner />}
          Verify end state
        </button>
      )}

      {action.handler === "acknowledge_reading" && (
        <div className="stack" style={{ gap: 6 }}>
          {props.resources.length === 0 ? (
            <span className="metric-label">
              No listed resources for this day — acknowledge once read.
            </span>
          ) : (
            props.resources.map((r) => (
              <label
                key={r.resourceId}
                className="row"
                style={{ gap: 8, fontSize: 12.5, cursor: "pointer" }}
              >
                <input
                  type="checkbox"
                  checked={checkedRefs[r.resourceId] ?? false}
                  onChange={(e) =>
                    setCheckedRefs((m) => ({
                      ...m,
                      [r.resourceId]: e.target.checked,
                    }))
                  }
                />
                <span>
                  {r.label}{" "}
                  <a href={r.url} target="_blank" rel="noopener noreferrer">
                    open ↗
                  </a>
                </span>
              </label>
            ))
          )}
          <div>
            <button
              className="btn small primary"
              disabled={
                busy ||
                !props.active ||
                (props.resources.length > 0 &&
                  !props.resources.some((r) => checkedRefs[r.resourceId]))
              }
              onClick={() =>
                exec({
                  source_refs:
                    props.resources.length === 0
                      ? ["day reading"]
                      : props.resources
                          .filter((r) => checkedRefs[r.resourceId])
                          .map((r) => r.url || r.label),
                })
              }
            >
              {busy && <Spinner />}
              Acknowledge
            </button>
          </div>
        </div>
      )}

      {action.handler === "collect_external_evidence" && (
        <div className="row wrap" style={{ gap: 8 }}>
          <input
            className="input"
            style={{ flex: 1, minWidth: 200 }}
            type="url"
            placeholder="https:// link to the external result"
            value={reference}
            onChange={(e) => setReference(e.target.value)}
            aria-label={`External evidence URL for ${action.actionId}`}
          />
          <button
            className="btn small primary"
            disabled={busy || !props.active || !reference.trim()}
            onClick={() => exec({ reference: reference.trim() })}
          >
            {busy && <Spinner />}
            Submit
          </button>
        </div>
      )}

      {!props.active && !done && (
        <p className="metric-label" style={{ margin: "8px 0 0" }}>
          Actions execute in the “run” phase.
        </p>
      )}
    </div>
  );
}

// ---------------------------------------------------------------- main panel

export default function LabPanel(props: {
  trackId: string;
  dayNumber: number;
  resources: DayResource[];
}) {
  const { trackId, dayNumber } = props;
  const recipe = useApi(() => api.labRecipe(trackId, dayNumber), [trackId, dayNumber]);
  const workspace = useApi(() => api.workspace(trackId, dayNumber), [trackId, dayNumber]);
  const jupyter = useApi(() => api.jupyterList(), [trackId, dayNumber]);

  const [tab, setTab] = useState<"run" | "files" | "terminal">("run");
  const [editPath, setEditPath] = useState<string | null>(null);

  const [preparing, setPreparing] = useState(false);
  const [prepareError, setPrepareError] = useState<string | null>(null);

  const [fidelity, setFidelity] = useState<LabFidelity | null>(null);
  const [run, setRun] = useState<LabRun | null>(null);
  const [runBusy, setRunBusy] = useState(false);
  const [runError, setRunError] = useState<string | null>(null);

  const [buildRef, setBuildRef] = useState("");
  const [buildDesc, setBuildDesc] = useState("");
  const [buildBusy, setBuildBusy] = useState(false);
  const [buildError, setBuildError] = useState<string | null>(null);

  const [jupyterBusy, setJupyterBusy] = useState(false);
  const [jupyterNote, setJupyterNote] = useState<string | null>(null);

  const wsKey = `${trackId}/d${String(dayNumber).padStart(3, "0")}`;
  const jupyterRunning = (jupyter.data ?? []).find((j) => j.workspace === wsKey);

  const buildValidator = useMemo(
    () => recipe.data?.validation.find((v) => v.validatorId === "v-build-artifact"),
    [recipe.data],
  );

  const prepare = async () => {
    setPreparing(true);
    setPrepareError(null);
    try {
      await api.prepareWorkspace(trackId, dayNumber);
      workspace.reload();
    } catch (e) {
      setPrepareError(errMsg(e));
    } finally {
      setPreparing(false);
    }
  };

  const start = async () => {
    if (!fidelity) return;
    setRunBusy(true);
    setRunError(null);
    try {
      setRun(await api.startRun(trackId, dayNumber, fidelity));
    } catch (e) {
      setRunError(errMsg(e));
    } finally {
      setRunBusy(false);
    }
  };

  const advance = async (phase: LabPhase, acknowledge?: boolean) => {
    if (!run) return;
    setRunBusy(true);
    setRunError(null);
    try {
      setRun(await api.advanceRun(run.runId, phase, acknowledge));
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) {
        setRunError(`Cannot advance: ${e.message}`);
      } else {
        setRunError(errMsg(e));
      }
    } finally {
      setRunBusy(false);
    }
  };

  const executeAction = (actionId: string) => async (body: unknown) => {
    if (!run) return;
    const result = await api.executeAction(run.runId, actionId, body);
    setRun(result.run);
    workspace.reload(); // artifacts may have been written
  };

  const submitBuild = async () => {
    if (!run || !buildRef.trim()) return;
    setBuildBusy(true);
    setBuildError(null);
    try {
      const res = await api.submitBuildArtifact(
        run.runId,
        buildRef.trim(),
        buildDesc.trim() || undefined,
      );
      if (res.run) setRun(res.run);
      else {
        // response without run: refresh accounting via a no-op advance to same phase
        setRun((r) => r);
      }
    } catch (e) {
      setBuildError(errMsg(e));
    } finally {
      setBuildBusy(false);
    }
  };

  const toggleJupyter = async () => {
    setJupyterBusy(true);
    setJupyterNote(null);
    try {
      if (jupyterRunning) {
        await api.jupyterStop(trackId, dayNumber);
      } else {
        const res = await api.jupyterStart(trackId, dayNumber);
        if (res.note) setJupyterNote(res.note);
        window.open(res.url, "_blank", "noopener,noreferrer");
      }
      jupyter.reload();
    } catch (e) {
      setJupyterNote(errMsg(e));
    } finally {
      setJupyterBusy(false);
    }
  };

  // -------------------------------------------------------------- render

  // Only the *initial* load shows the skeleton — reloads (e.g. refreshing the
  // file list after an action writes artifacts) must not unmount the panel,
  // or the run stepper and editor state would reset mid-run.
  if ((recipe.loading && !recipe.data) || (workspace.loading && !workspace.data)) {
    return (
      <Card title="Lab">
        <Skeleton count={3} height={16} />
      </Card>
    );
  }

  if (recipe.error) {
    if (recipe.error.status === 404 || recipe.error.status === 501) {
      return (
        <Card title="Lab">
          <p className="metric-label" style={{ margin: 0 }}>
            Lab engine warming up — no recipe published for this day yet.
          </p>
        </Card>
      );
    }
    return (
      <Card title="Lab">
        <ErrorBox error={recipe.error} onRetry={recipe.reload} />
      </Card>
    );
  }

  const rec = recipe.data!;
  const ws = workspace.data;
  const currentIdx = run ? phaseIndex(run.phase) : -1;
  const nextPhase: LabPhase | null =
    run && currentIdx >= 0 && currentIdx < LAB_PHASES.length - 1
      ? LAB_PHASES[currentIdx + 1]
      : null;
  const actionsActive = run?.phase === "run" || run?.phase === "observe";
  const completed = run
    ? phaseIndex(run.phase) >= phaseIndex("complete")
    : false;

  return (
    <Card
      title="Lab"
      actions={
        <span className="row" style={{ gap: 8 }}>
          <span className="chip">{rec.security.classification}</span>
          {rec.requires.components.map((c) => (
            <span key={c} className="chip blue">
              needs {c}
            </span>
          ))}
          <button
            className="btn small"
            onClick={toggleJupyter}
            disabled={jupyterBusy || !ws?.exists}
            title={ws?.exists ? undefined : "Prepare the workspace first"}
          >
            {jupyterBusy && <Spinner />}
            {jupyterRunning ? "Stop JupyterLab" : "JupyterLab"}
          </button>
        </span>
      }
    >
      {jupyterNote && (
        <p className="metric-label" style={{ marginTop: 0 }}>
          {jupyterNote}
        </p>
      )}

      <div className="tab-row" role="tablist" aria-label="Lab panels">
        {(["run", "files", "terminal"] as const).map((t) => (
          <button
            key={t}
            role="tab"
            aria-selected={tab === t}
            className={`tab-btn ${tab === t ? "active" : ""}`}
            onClick={() => setTab(t)}
            disabled={t !== "run" && !ws?.exists}
            title={
              t !== "run" && !ws?.exists ? "Prepare the workspace first" : undefined
            }
          >
            {t === "run" ? "Run" : t === "files" ? "Files" : "Terminal"}
          </button>
        ))}
      </div>

      {tab === "files" && ws?.exists && (
        <FilesEditor
          trackId={trackId}
          dayNumber={dayNumber}
          files={ws.files}
          onRefreshFiles={workspace.reload}
          openPath={editPath}
        />
      )}

      {tab === "terminal" && ws?.exists && (
        <LabTerminal trackId={trackId} dayNumber={dayNumber} />
      )}

      {tab === "run" && (
        <div className="stack" style={{ gap: 14 }}>
          {/* 1 — workspace */}
          <div className="lab-stage">
            <div className="row wrap">
              <strong style={{ fontSize: 13 }}>1 · Workspace</strong>
              {ws?.exists ? (
                <>
                  <span className="chip green">prepared</span>
                  <span className="chip">{ws.venv ? "venv ready" : "no venv"}</span>
                  <code style={{ fontSize: 11 }}>{ws.path}</code>
                </>
              ) : (
                <span className="chip">not prepared</span>
              )}
              <span className="spacer" />
              <button
                className="btn small"
                onClick={prepare}
                disabled={preparing}
              >
                {preparing && <Spinner />}
                {ws?.exists ? "Re-prepare" : "Prepare workspace"}
              </button>
            </div>
            {prepareError && (
              <div style={{ marginTop: 8 }}>
                <ErrorBox error={prepareError} />
              </div>
            )}
          </div>

          {/* 2 — fidelity + start */}
          {!run && (
            <div className="lab-stage">
              <strong style={{ fontSize: 13 }}>2 · Fidelity</strong>
              <div className="stack" style={{ gap: 6, margin: "8px 0" }}>
                {rec.fidelityModes.map((f) => (
                  <label
                    key={f}
                    className="row"
                    style={{ gap: 8, cursor: "pointer", alignItems: "flex-start" }}
                  >
                    <input
                      type="radio"
                      name="fidelity"
                      checked={fidelity === f}
                      onChange={() => setFidelity(f)}
                      style={{ marginTop: 3 }}
                    />
                    <span>
                      <strong style={{ fontSize: 12.5 }}>{f}</strong>
                      <span className="metric-label" style={{ display: "block" }}>
                        {FIDELITY_DESC[f]}
                      </span>
                    </span>
                  </label>
                ))}
              </div>
              <button
                className="btn primary"
                onClick={start}
                disabled={!fidelity || runBusy || !ws?.exists}
                title={ws?.exists ? undefined : "Prepare the workspace first"}
              >
                {runBusy && <Spinner />}
                Start run
              </button>
              {runError && (
                <div style={{ marginTop: 8 }}>
                  <ErrorBox error={runError} />
                </div>
              )}
            </div>
          )}

          {/* 3 — the run */}
          {run && (
            <>
              <div className="lab-stage">
                <div className="row wrap" style={{ marginBottom: 10 }}>
                  <strong style={{ fontSize: 13 }}>3 · Run</strong>
                  <span className="chip accent">{run.fidelity}</span>
                  <span className="metric-label num">{run.runId.slice(0, 8)}</span>
                  <span className="spacer" />
                  {!completed && nextPhase && nextPhase !== "clean_up" && (
                    <button
                      className="btn small primary"
                      disabled={runBusy}
                      onClick={() =>
                        advance(nextPhase, nextPhase === "complete" ? true : undefined)
                      }
                    >
                      {runBusy && <Spinner />}
                      {nextPhase === "complete"
                        ? "Complete lab (acknowledge)"
                        : `Continue → ${nextPhase.replace(/_/g, " ")}`}
                    </button>
                  )}
                  {completed && run.phase === "complete" && (
                    <>
                      <span className="chip green">complete</span>
                      <button
                        className="btn small"
                        disabled={runBusy}
                        onClick={() => advance("clean_up")}
                      >
                        Clean up
                      </button>
                    </>
                  )}
                  {run.phase === "clean_up" && (
                    <button
                      className="btn small"
                      disabled={runBusy}
                      onClick={() => advance("reset_or_rerun")}
                    >
                      Reset / rerun
                    </button>
                  )}
                  {run.phase === "reset_or_rerun" && (
                    <button
                      className="btn small"
                      onClick={() => {
                        setRun(null);
                        setRunError(null);
                        workspace.reload();
                      }}
                    >
                      New run
                    </button>
                  )}
                </div>

                <ol className="phase-rail" aria-label="Run phases">
                  {RAIL_PHASES.map((p, i) => (
                    <li
                      key={p}
                      className={
                        i < currentIdx
                          ? "past"
                          : i === currentIdx
                            ? "current"
                            : ""
                      }
                    >
                      <span className="phase-dot" aria-hidden />
                      <span className="phase-name">{p.replace(/_/g, " ")}</span>
                    </li>
                  ))}
                </ol>

                {runError && (
                  <div style={{ marginTop: 10 }}>
                    <ErrorBox error={runError} />
                  </div>
                )}

                <div className="grid cols-2" style={{ marginTop: 12 }}>
                  <div>
                    <div className="metric-label" style={{ marginBottom: 6 }}>
                      Steps accounted ({run.stepsAccounted.length}/
                      {rec.sourceSteps.length})
                    </div>
                    <div className="stack" style={{ gap: 4 }}>
                      {rec.sourceSteps.map((s) => (
                        <div key={s.stepId} className="row" style={{ gap: 6 }}>
                          <span
                            className={`check-icon ${
                              run.stepsAccounted.includes(s.stepId)
                                ? "pass"
                                : ""
                            }`}
                          >
                            {run.stepsAccounted.includes(s.stepId) ? "✓" : "·"}
                          </span>
                          <span style={{ fontSize: 12 }}>
                            Step {s.index}
                            <span className="metric-label"> · {s.actionType}</span>
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                  <div>
                    <div className="metric-label" style={{ marginBottom: 6 }}>
                      Validators ({run.validatorsPassed.length}/
                      {rec.validation.length})
                    </div>
                    <div className="stack" style={{ gap: 4 }}>
                      {rec.validation.map((v) => (
                        <div key={v.validatorId} className="row" style={{ gap: 6 }}>
                          <span
                            className={`check-icon ${
                              run.validatorsPassed.includes(v.validatorId)
                                ? "pass"
                                : ""
                            }`}
                          >
                            {run.validatorsPassed.includes(v.validatorId)
                              ? "✓"
                              : "·"}
                          </span>
                          <span style={{ fontSize: 12 }}>
                            {v.validatorId}
                            <span className="metric-label"> · {v.kind}</span>
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                </div>
              </div>

              {/* action cards */}
              <div className="lab-stage">
                <strong style={{ fontSize: 13 }}>Step actions</strong>
                <div className="stack" style={{ gap: 10, marginTop: 10 }}>
                  {rec.actions.map((a) => (
                    <ActionCard
                      key={a.actionId}
                      action={a}
                      recipe={rec}
                      run={run}
                      resources={props.resources}
                      active={!!actionsActive}
                      onRun={executeAction(a.actionId)}
                      onEditFile={(p) => {
                        setEditPath(p);
                        setTab("files");
                      }}
                    />
                  ))}
                </div>
              </div>

              {/* build artifact */}
              {buildValidator && (
                <div className="lab-stage">
                  <div className="row wrap">
                    <strong style={{ fontSize: 13 }}>Build artifact</strong>
                    {run.validatorsPassed.includes("v-build-artifact") ? (
                      <span className="chip green">submitted</span>
                    ) : (
                      <span className="chip amber">required to complete</span>
                    )}
                  </div>
                  {buildValidator.spec.description && (
                    <p className="metric-label" style={{ margin: "6px 0 8px" }}>
                      {buildValidator.spec.description}
                    </p>
                  )}
                  <div className="row wrap" style={{ gap: 8 }}>
                    <input
                      className="input"
                      style={{ flex: 2, minWidth: 220 }}
                      placeholder={
                        buildValidator.spec.artifactPath
                          ? `${buildValidator.spec.artifactPath}your-file.md — or an https URL`
                          : "workspace path or https URL"
                      }
                      value={buildRef}
                      onChange={(e) => setBuildRef(e.target.value)}
                      aria-label="Build artifact reference"
                    />
                    <input
                      className="input"
                      style={{ flex: 1, minWidth: 140 }}
                      placeholder="description (optional)"
                      value={buildDesc}
                      onChange={(e) => setBuildDesc(e.target.value)}
                      aria-label="Build artifact description"
                    />
                    <button
                      className="btn small primary"
                      disabled={buildBusy || !buildRef.trim()}
                      onClick={submitBuild}
                    >
                      {buildBusy && <Spinner />}
                      Submit
                    </button>
                  </div>
                  {buildError && (
                    <div style={{ marginTop: 8 }}>
                      <ErrorBox error={buildError} />
                    </div>
                  )}
                </div>
              )}
            </>
          )}
        </div>
      )}
    </Card>
  );
}
