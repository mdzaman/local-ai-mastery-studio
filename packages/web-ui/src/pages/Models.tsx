import { FormEvent, useMemo, useState } from "react";
import { api, ApiError, CatalogModel, FitReport, FitVerdict, PullResult } from "../api";
import { formatBytes } from "../format";
import { useApi } from "../hooks";
import { Card, ErrorBox, Modal, PageHead, Skeleton, Spinner } from "../ui";

const VERDICT_META: Record<FitVerdict, { label: string; color: string; cls: string }> = {
  runs_well: { label: "Runs well", color: "var(--ok)", cls: "green" },
  tight: { label: "Tight fit", color: "var(--warn)", cls: "amber" },
  does_not_fit: { label: "Does not fit", color: "var(--err)", cls: "red" },
  insufficient_disk: { label: "Insufficient disk", color: "var(--err)", cls: "red" },
};

// ---------------------------------------------------------------- install flow

type InstallStage =
  | { kind: "confirm" }
  | { kind: "pulling"; tightAccepted: boolean }
  | { kind: "tight"; message: string }
  | { kind: "blocked"; message: string; fit?: FitReport }
  | { kind: "done"; result: PullResult }
  | { kind: "failed"; message: string };

function InstallModal(props: {
  model: CatalogModel;
  onClose: () => void;
  onInstalled: () => void;
}) {
  const { entry, fit } = props.model;
  const [stage, setStage] = useState<InstallStage>({ kind: "confirm" });

  const pull = async (acceptTight: boolean) => {
    setStage({ kind: "pulling", tightAccepted: acceptTight });
    try {
      const result = await api.pullModel(entry.model, true, acceptTight);
      setStage({ kind: "done", result });
      props.onInstalled();
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) {
        setStage({ kind: "tight", message: e.message });
      } else if (e instanceof ApiError && e.status === 422) {
        setStage({ kind: "blocked", message: e.message });
      } else {
        setStage({
          kind: "failed",
          message: e instanceof Error ? e.message : String(e),
        });
      }
    }
  };

  return (
    <Modal open onClose={props.onClose} title={`Install ${entry.model}`}>
      <div className="stack" style={{ gap: 12 }}>
        <dl className="kv">
          <dt>License</dt>
          <dd>{entry.license}</dd>
          <dt>Source</dt>
          <dd>
            <a href={entry.source} target="_blank" rel="noopener noreferrer">
              {entry.source}
            </a>
          </dd>
          <dt>Download</dt>
          <dd>{formatBytes(entry.downloadBytes)}</dd>
          <dt>Hardware fit</dt>
          <dd>{fit.explanation}</dd>
        </dl>

        {stage.kind === "confirm" && (
          <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
            <button className="btn small" onClick={props.onClose}>
              Cancel
            </button>
            <button className="btn small primary" onClick={() => pull(false)}>
              Accept license &amp; download
            </button>
          </div>
        )}

        {stage.kind === "pulling" && (
          <div className="row">
            <Spinner />
            <span className="metric-label">
              Downloading {formatBytes(entry.downloadBytes)} and running a smoke
              test — this can take a while. Leave this open.
            </span>
          </div>
        )}

        {stage.kind === "tight" && (
          <div className="stack" style={{ gap: 8 }}>
            <ErrorBox error={stage.message} />
            <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
              <button className="btn small" onClick={props.onClose}>
                Cancel
              </button>
              <button className="btn small primary" onClick={() => pull(true)}>
                Accept tight fit &amp; download anyway
              </button>
            </div>
          </div>
        )}

        {stage.kind === "blocked" && (
          <div className="stack" style={{ gap: 8 }}>
            <ErrorBox error={stage.message} />
            <p className="metric-label" style={{ margin: 0 }}>
              This gate cannot be overridden — it exists so a model failure is a
              dialog, not an out-of-memory crash.
            </p>
          </div>
        )}

        {stage.kind === "failed" && <ErrorBox error={stage.message} />}

        {stage.kind === "done" && (
          <div className="stack" style={{ gap: 8 }}>
            <p style={{ margin: 0 }}>
              <strong style={{ color: "var(--ok)" }}>Installed.</strong> Smoke
              test replied{" "}
              <code>{stage.result.smokeTest.reply || "(empty)"}</code> in{" "}
              {stage.result.smokeTest.latencyMs} ms.
            </p>
            <div className="row" style={{ justifyContent: "flex-end" }}>
              <button className="btn small" onClick={props.onClose}>
                Close
              </button>
            </div>
          </div>
        )}
      </div>
    </Modal>
  );
}

// ---------------------------------------------------------------- catalog card

function ModelCard(props: { model: CatalogModel; onChanged: () => void }) {
  const { entry, fit, installed } = props.model;
  const meta = VERDICT_META[fit.verdict];
  const [installing, setInstalling] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const remove = async () => {
    setConfirmDelete(false);
    setDeleting(true);
    setError(null);
    try {
      await api.deleteModel(entry.model);
      props.onChanged();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setDeleting(false);
    }
  };

  return (
    <Card>
      <div className="row wrap" style={{ marginBottom: 6 }}>
        <strong style={{ fontSize: 13, fontFamily: "var(--mono)" }}>
          {entry.model}
        </strong>
        <span className={`chip ${meta.cls}`}>{meta.label}</span>
        {installed && <span className="chip green">installed</span>}
      </div>
      <div className="metric-label" style={{ marginBottom: 8 }}>
        {entry.parametersB}B
        {entry.activeParametersB ? ` (${entry.activeParametersB}B active)` : ""} ·{" "}
        {entry.quantization} · {formatBytes(entry.downloadBytes)} download · ctx{" "}
        {entry.contextLength.toLocaleString()} · {entry.license}
      </div>
      <p style={{ margin: "0 0 8px", fontSize: 12.5, color: "var(--muted)" }}>
        {fit.explanation}
      </p>
      {fit.suggestion && (
        <p className="metric-label" style={{ margin: "0 0 8px" }}>
          Suggestion: {fit.suggestion}
        </p>
      )}
      <div className="row wrap" style={{ gap: 8 }}>
        {!installed &&
          (fit.verdict === "runs_well" || fit.verdict === "tight" ? (
            <button
              className="btn small primary"
              onClick={() => setInstalling(true)}
            >
              Install…
            </button>
          ) : (
            <button className="btn small" disabled title={fit.explanation}>
              Install blocked
            </button>
          ))}
        {installed && (
          <button
            className="btn small"
            onClick={() => setConfirmDelete(true)}
            disabled={deleting}
          >
            {deleting && <Spinner />}
            Delete
          </button>
        )}
        <span className="spacer" />
        <span className="metric-label">
          {entry.compatibleRuntimes.join(" · ")}
        </span>
      </div>
      {error && (
        <div style={{ marginTop: 8 }}>
          <ErrorBox error={error} />
        </div>
      )}

      {installing && (
        <InstallModal
          model={props.model}
          onClose={() => setInstalling(false)}
          onInstalled={props.onChanged}
        />
      )}
      <Modal
        open={confirmDelete}
        onClose={() => setConfirmDelete(false)}
        title={`Delete ${entry.model}`}
      >
        <p style={{ marginTop: 0 }}>
          Remove this model from Ollama? You can re-download it later.
        </p>
        <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
          <button className="btn small" onClick={() => setConfirmDelete(false)}>
            Cancel
          </button>
          <button
            className="btn small primary"
            style={{ background: "var(--err)", borderColor: "var(--err)" }}
            onClick={remove}
          >
            Delete model
          </button>
        </div>
      </Modal>
    </Card>
  );
}

// ---------------------------------------------------------------- fit calculator

interface FitForm {
  parametersB: string;
  bitsPerWeight: string;
  quantization: string;
  downloadGb: string;
  contextLength: string;
}

const PRESETS: Array<{ label: string; form: FitForm }> = [
  {
    label: "Qwen 2.5 0.5B (q4)",
    form: {
      parametersB: "0.5",
      bitsPerWeight: "4.5",
      quantization: "q4_K_M",
      downloadGb: "0.4",
      contextLength: "32768",
    },
  },
  {
    label: "Llama 3.1 8B (q4)",
    form: {
      parametersB: "8",
      bitsPerWeight: "4.5",
      quantization: "q4_K_M",
      downloadGb: "4.9",
      contextLength: "8192",
    },
  },
  {
    label: "Kimi K2 1T (q4)",
    form: {
      parametersB: "1000",
      bitsPerWeight: "4.5",
      quantization: "q4_K_M",
      downloadGb: "580",
      contextLength: "131072",
    },
  },
];

function FitCalculator() {
  const [form, setForm] = useState<FitForm>(PRESETS[1].form);
  const [fit, setFit] = useState<FitReport | null>(null);
  const [fitting, setFitting] = useState(false);
  const [fitError, setFitError] = useState<string | null>(null);

  const set = (key: keyof FitForm) => (value: string) =>
    setForm((f) => ({ ...f, [key]: value }));

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    setFitting(true);
    setFitError(null);
    setFit(null);
    try {
      const report = await api.modelFit({
        family: "custom",
        model: `custom-${form.parametersB}b-${form.quantization}`,
        source: "manual",
        license: "unknown",
        parametersB: Number(form.parametersB),
        quantization: form.quantization,
        bitsPerWeight: Number(form.bitsPerWeight),
        downloadBytes: Math.round(Number(form.downloadGb) * 1024 ** 3),
        contextLength: Number(form.contextLength),
        compatibleRuntimes: ["ollama", "lmstudio"],
      });
      setFit(report);
    } catch (err) {
      setFitError(err instanceof Error ? err.message : String(err));
    } finally {
      setFitting(false);
    }
  };

  return (
    <Card title="Custom model check">
      <p className="metric-label" style={{ marginTop: 0 }}>
        Checking a model that is not in the curated catalog? Estimate whether
        it fits before you download anything.
      </p>
      <div className="row wrap" style={{ marginBottom: 14 }}>
        {PRESETS.map((p) => (
          <button
            key={p.label}
            className="btn small"
            onClick={() => {
              setForm(p.form);
              setFit(null);
            }}
          >
            {p.label}
          </button>
        ))}
      </div>
      <form onSubmit={submit}>
        <div className="grid cols-3" style={{ gap: 12 }}>
          <label className="field">
            Parameters (billions)
            <input
              className="input num"
              type="number"
              step="any"
              min="0.01"
              required
              value={form.parametersB}
              onChange={(e) => set("parametersB")(e.target.value)}
            />
          </label>
          <label className="field">
            Bits per weight
            <input
              className="input num"
              type="number"
              step="any"
              min="1"
              max="32"
              required
              value={form.bitsPerWeight}
              onChange={(e) => set("bitsPerWeight")(e.target.value)}
            />
          </label>
          <label className="field">
            Quantization label
            <input
              className="input"
              type="text"
              required
              value={form.quantization}
              onChange={(e) => set("quantization")(e.target.value)}
            />
          </label>
          <label className="field">
            Download size (GB)
            <input
              className="input num"
              type="number"
              step="any"
              min="0.01"
              required
              value={form.downloadGb}
              onChange={(e) => set("downloadGb")(e.target.value)}
            />
          </label>
          <label className="field">
            Context length (tokens)
            <input
              className="input num"
              type="number"
              step="1"
              min="256"
              required
              value={form.contextLength}
              onChange={(e) => set("contextLength")(e.target.value)}
            />
          </label>
          <div className="field" style={{ justifyContent: "flex-end" }}>
            <button className="btn primary" type="submit" disabled={fitting}>
              {fitting && <Spinner />}
              {fitting ? "Checking…" : "Check fit"}
            </button>
          </div>
        </div>
      </form>

      {fitError && (
        <div style={{ marginTop: 14 }}>
          <ErrorBox error={fitError} />
        </div>
      )}

      {fit && (
        <div
          className="card"
          style={{
            marginTop: 16,
            borderColor: VERDICT_META[fit.verdict]?.color ?? "var(--border)",
            background: "var(--surface-2)",
          }}
        >
          <div className="row" style={{ marginBottom: 8 }}>
            <strong
              style={{
                color: VERDICT_META[fit.verdict]?.color ?? "var(--text)",
                fontSize: 14,
              }}
            >
              {VERDICT_META[fit.verdict]?.label ?? fit.verdict}
            </strong>
            <span className="spacer" />
            <span className="metric-label num">
              weights ≈ {formatBytes(fit.estimatedWeightsBytes)} · runtime ≈{" "}
              {formatBytes(fit.estimatedRuntimeBytes)}
            </span>
          </div>
          <p style={{ margin: "0 0 6px" }}>{fit.explanation}</p>
          {fit.suggestion && (
            <p className="metric-label" style={{ margin: 0 }}>
              Suggestion: {fit.suggestion}
            </p>
          )}
        </div>
      )}
    </Card>
  );
}

// ---------------------------------------------------------------- page

export default function Models() {
  const catalog = useApi(() => api.modelCatalog());
  const ollama = useApi(() => api.ollamaModels());

  const reload = () => {
    catalog.reload();
    ollama.reload();
  };

  const catalogNames = useMemo(
    () =>
      new Set(
        (catalog.data?.families ?? []).flatMap((f) =>
          f.models.map((m) => m.entry.model),
        ),
      ),
    [catalog.data],
  );
  const otherLocal = (ollama.data ?? []).filter((m) => !catalogNames.has(m.name));

  return (
    <>
      <PageHead
        title="Models"
        lead="A curated catalog with an honest hardware-fit verdict computed before any download starts."
      />
      <div className="stack">
        {catalog.data && (
          <div className="banner">
            Fit is computed for <strong>{catalog.data.machine.chip}</strong> —{" "}
            {formatBytes(catalog.data.machine.totalMemoryBytes)} memory,{" "}
            {formatBytes(catalog.data.machine.availableDiskBytes)} free disk.
          </div>
        )}

        {catalog.loading ? (
          <div className="grid cols-2">
            {Array.from({ length: 4 }, (_, i) => (
              <Card key={i}>
                <Skeleton count={3} height={14} />
              </Card>
            ))}
          </div>
        ) : catalog.error ? (
          <ErrorBox error={catalog.error} onRetry={catalog.reload} />
        ) : (
          (catalog.data?.families ?? []).map((fam) => (
            <section key={fam.family}>
              <div className="row wrap" style={{ margin: "4px 0 8px" }}>
                <h2 style={{ fontSize: 14, margin: 0 }}>{fam.family}</h2>
                <span className="metric-label">{fam.vendor}</span>
              </div>
              {fam.note && (
                <p
                  className="metric-label"
                  style={{ margin: "0 0 10px", maxWidth: "80ch" }}
                >
                  {fam.note}
                </p>
              )}
              <div className="grid cols-2">
                {fam.models.map((m) => (
                  <ModelCard key={m.entry.model} model={m} onChanged={reload} />
                ))}
              </div>
            </section>
          ))
        )}

        {otherLocal.length > 0 && (
          <Card title="Other local Ollama models">
            <div className="table-scroll">
              <table className="table">
                <thead>
                  <tr>
                    <th scope="col">Model</th>
                    <th scope="col">Size on disk</th>
                  </tr>
                </thead>
                <tbody>
                  {otherLocal.map((m) => (
                    <tr key={m.name}>
                      <td style={{ fontFamily: "var(--mono)", fontSize: 12 }}>
                        {m.name}
                      </td>
                      <td className="num">{formatBytes(m.sizeBytes)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Card>
        )}

        <FitCalculator />
      </div>
    </>
  );
}
