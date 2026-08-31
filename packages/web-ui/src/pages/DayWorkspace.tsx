import { useEffect, useMemo, useState } from "react";
import { Link, useParams } from "react-router-dom";
import {
  api,
  DayResource,
  Fidelity,
  isDone,
  ProgressState,
} from "../api";
import { formatDate } from "../format";
import { useApi, useDebounced } from "../hooks";
import {
  ActionChip,
  Card,
  ErrorBox,
  PageHead,
  PROGRESS_STATES,
  Skeleton,
  StateChip,
  stateLabel,
  TrustedHtml,
} from "../ui";
import { IconExternal } from "../icons";
import { lazy, Suspense } from "react";

// The lab panel pulls in xterm + CodeMirror — keep them out of the main bundle.
const LabPanel = lazy(() => import("../lab/LabPanel"));

function ResourceList({ items }: { items: DayResource[] }) {
  if (items.length === 0) {
    return <p className="metric-label" style={{ margin: 0 }}>None for this day.</p>;
  }
  return (
    <ul className="resource-list">
      {items.map((r) => (
        <li key={r.resourceId}>
          <a href={r.url} target="_blank" rel="noopener noreferrer">
            {r.label} <IconExternal />
          </a>
          {r.provider && <span className="metric-label">{r.provider}</span>}
        </li>
      ))}
    </ul>
  );
}

export default function DayWorkspace() {
  const { trackId = "", n = "1" } = useParams();
  const dayNumber = Number(n);
  const detail = useApi(() => api.day(trackId, dayNumber), [trackId, dayNumber]);
  const evidence = useApi(() => api.evidence(trackId, dayNumber), [trackId, dayNumber]);
  const summary = useApi(() => api.curriculumSummary());

  // ---- progress state ------------------------------------------------
  const [state, setState] = useState<ProgressState>("not_started");
  const [fidelity, setFidelity] = useState<Fidelity>("full");
  const [savingState, setSavingState] = useState(false);
  const [stateError, setStateError] = useState<string | null>(null);

  // ---- steps ---------------------------------------------------------
  const [stepsDone, setStepsDone] = useState<Record<string, boolean>>({});
  const [stepError, setStepError] = useState<string | null>(null);

  // ---- notes ---------------------------------------------------------
  const [note, setNote] = useState("");
  const [noteStatus, setNoteStatus] = useState<"idle" | "saving" | "saved" | "error">(
    "idle",
  );

  useEffect(() => {
    if (!detail.data) return;
    setState(detail.data.progress?.state ?? "not_started");
    const f = detail.data.progress?.fidelity;
    if (f === "full" || f === "scaled" || f === "simulation") setFidelity(f);
    const done: Record<string, boolean> = {};
    for (const s of detail.data.stepsDone) done[s.stepId] = s.done;
    setStepsDone(done);
    setNote(detail.data.note ?? "");
    setNoteStatus("idle");
    setStateError(null);
    setStepError(null);
  }, [detail.data]);

  const dayId = detail.data?.day.dayId ?? `${trackId}/d${String(dayNumber).padStart(3, "0")}`;
  const accent =
    summary.data?.tracks.find((t) => t.trackId === trackId)?.accent ??
    "var(--accent-genai)";

  const applyState = async (next: ProgressState, fid: Fidelity) => {
    setSavingState(true);
    setStateError(null);
    try {
      await api.putProgress(dayId, next, isDone(next) ? fid : undefined);
      setState(next);
    } catch (e) {
      setStateError(e instanceof Error ? e.message : String(e));
    } finally {
      setSavingState(false);
    }
  };

  const toggleStep = async (stepId: string, done: boolean) => {
    setStepsDone((m) => ({ ...m, [stepId]: done })); // optimistic
    setStepError(null);
    try {
      await api.putStep(dayId, stepId, done);
    } catch (e) {
      setStepsDone((m) => ({ ...m, [stepId]: !done })); // revert
      setStepError(e instanceof Error ? e.message : String(e));
    }
  };

  const saveNote = useDebounced((body: string) => {
    setNoteStatus("saving");
    api
      .putNote(trackId, dayNumber, body)
      .then(() => setNoteStatus("saved"))
      .catch(() => setNoteStatus("error"));
  }, 800);

  const doneSteps = useMemo(
    () => Object.values(stepsDone).filter(Boolean).length,
    [stepsDone],
  );

  if (detail.loading) {
    return (
      <>
        <PageHead title={`Day ${dayNumber}`} />
        <div className="stack">
          <div className="card">
            <Skeleton count={2} height={20} />
          </div>
          <div className="card">
            <Skeleton count={8} height={14} />
          </div>
        </div>
      </>
    );
  }

  if (detail.error) {
    return (
      <>
        <PageHead title={`Day ${dayNumber}`} />
        <ErrorBox error={detail.error} onRetry={detail.reload} />
      </>
    );
  }

  const day = detail.data!.day;

  return (
    <>
      <div className="workspace-header">
        <div style={{ flex: 1, minWidth: 260 }}>
          <div className="metric-label" style={{ marginBottom: 2 }}>
            <Link to={`/tracks/${trackId}`}>← Track</Link> · Day {day.day} of 90 ·{" "}
            {day.estimatedTime}
          </div>
          <h1>{day.title}</h1>
          <p className="sub">{day.subtitle}</p>
          <div className="row wrap" style={{ marginTop: 8 }}>
            {day.isCapstone && <span className="capstone-badge">Capstone</span>}
            <StateChip state={state} />
            <span className="metric-label num">
              {doneSteps} / {day.steps.length} steps done
            </span>
          </div>
        </div>
        <div className="stack" style={{ gap: 8, minWidth: 220 }}>
          <label className="field">
            Progress state
            <select
              className="select"
              value={state}
              disabled={savingState}
              onChange={(e) => applyState(e.target.value as ProgressState, fidelity)}
              aria-label="Progress state"
            >
              {PROGRESS_STATES.map((s) => (
                <option key={s} value={s}>
                  {stateLabel(s)}
                </option>
              ))}
            </select>
          </label>
          {isDone(state) && (
            <label className="field">
              Fidelity
              <select
                className="select"
                value={fidelity}
                disabled={savingState}
                onChange={(e) => {
                  const fid = e.target.value as Fidelity;
                  setFidelity(fid);
                  applyState(state, fid);
                }}
                aria-label="Completion fidelity"
              >
                <option value="full">Full fidelity</option>
                <option value="scaled">Scaled local</option>
                <option value="simulation">Simulation</option>
              </select>
            </label>
          )}
          {stateError && <ErrorBox error={stateError} />}
        </div>
      </div>

      <div className="stack">
        <Card title="Master narrative">
          <TrustedHtml html={day.master.html} />
        </Card>

        <div className="grid cols-2">
          <Card title="Objectives">
            <ul style={{ margin: 0, paddingLeft: 18 }}>
              {day.objectives.map((o) => (
                <li key={o.objectiveId} style={{ marginBottom: 6 }}>
                  <TrustedHtml html={o.html} />
                </li>
              ))}
            </ul>
          </Card>

          <Card title="Vocabulary">
            <div className="table-scroll">
              <table className="table">
                <thead>
                  <tr>
                    <th scope="col">Term</th>
                    <th scope="col">Definition</th>
                  </tr>
                </thead>
                <tbody>
                  {day.vocabulary.map((v) => (
                    <tr key={v.vocabId}>
                      <td style={{ whiteSpace: "nowrap", fontWeight: 550 }}>
                        {v.term}
                      </td>
                      <td>
                        <TrustedHtml html={v.definitionHtml} />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Card>
        </div>

        {day.conceptMap.present && day.conceptMap.html && (
          <details className="collapsible card" open>
            <summary>Concept map</summary>
            <div style={{ marginTop: 12 }}>
              <TrustedHtml html={day.conceptMap.html} />
            </div>
          </details>
        )}

        <Card
          title="Steps"
          actions={
            <span className="metric-label num">
              {doneSteps} / {day.steps.length}
            </span>
          }
        >
          {stepError && (
            <div style={{ marginBottom: 10 }}>
              <ErrorBox error={stepError} />
            </div>
          )}
          <div>
            {day.steps.map((step) => {
              const done = stepsDone[step.stepId] ?? false;
              return (
                <div className={`step-item ${done ? "done" : ""}`} key={step.stepId}>
                  <input
                    type="checkbox"
                    checked={done}
                    onChange={(e) => toggleStep(step.stepId, e.target.checked)}
                    aria-label={`Mark step ${step.index} ${done ? "not done" : "done"}`}
                  />
                  <div>
                    <div className="row wrap" style={{ gap: 6, marginBottom: 3 }}>
                      <span className="metric-label num">Step {step.index}</span>
                      <ActionChip actionType={step.actionType} />
                    </div>
                    <TrustedHtml html={step.html} />
                  </div>
                </div>
              );
            })}
          </div>
        </Card>

        <Suspense
          fallback={
            <Card title="Lab">
              <Skeleton count={3} height={16} />
            </Card>
          }
        >
          <LabPanel
            trackId={trackId}
            dayNumber={dayNumber}
            resources={[...day.watch, ...day.read]}
          />
        </Suspense>

        <div className="grid cols-2">
          <Card title="Watch">
            <ResourceList items={day.watch} />
          </Card>
          <Card title="Read">
            <ResourceList items={day.read} />
          </Card>
        </div>

        {day.build && (
          <Card
            title="Build task"
            actions={
              day.build.artifactRequired ? (
                <span className="chip amber">Artifact required</span>
              ) : undefined
            }
          >
            <TrustedHtml html={day.build.html} />
          </Card>
        )}

        <Card
          title="Notes"
          actions={
            noteStatus === "saving" ? (
              <span className="metric-label">Saving…</span>
            ) : noteStatus === "saved" ? (
              <span className="saved-hint">Saved</span>
            ) : noteStatus === "error" ? (
              <span style={{ color: "var(--err)", fontSize: 11.5 }}>
                Save failed — will retry on next edit
              </span>
            ) : undefined
          }
        >
          <textarea
            className="notes"
            value={note}
            placeholder="Your working notes for this day. Autosaves as you type."
            onChange={(e) => {
              setNote(e.target.value);
              setNoteStatus("saving");
              saveNote(e.target.value);
            }}
            aria-label="Day notes"
          />
        </Card>

        <Card title="Evidence">
          {evidence.loading ? (
            <Skeleton count={2} height={14} />
          ) : evidence.error ? (
            <ErrorBox error={evidence.error} onRetry={evidence.reload} />
          ) : (evidence.data ?? []).length === 0 ? (
            <p className="metric-label" style={{ margin: 0 }}>
              No evidence recorded yet. Completing verified steps and lab runs
              attaches evidence here.
            </p>
          ) : (
            <div className="table-scroll">
              <table className="table">
                <thead>
                  <tr>
                    <th scope="col">Kind</th>
                    <th scope="col">Step</th>
                    <th scope="col">Created</th>
                  </tr>
                </thead>
                <tbody>
                  {(evidence.data ?? []).map((ev) => (
                    <tr key={ev.evidence_id}>
                      <td>
                        <span className="chip teal">{ev.kind}</span>
                      </td>
                      <td className="num">{ev.step_id ?? "—"}</td>
                      <td className="num">{formatDate(ev.created_at)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Card>

        <div className="row">
          {dayNumber > 1 && (
            <Link className="btn small" to={`/tracks/${trackId}/day/${dayNumber - 1}`}>
              ← Day {dayNumber - 1}
            </Link>
          )}
          <span className="spacer" />
          {dayNumber < 90 && (
            <Link
              className="btn small"
              to={`/tracks/${trackId}/day/${dayNumber + 1}`}
              style={{ borderColor: accent }}
            >
              Day {dayNumber + 1} →
            </Link>
          )}
        </div>
      </div>
    </>
  );
}
