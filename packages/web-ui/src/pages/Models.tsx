import { FormEvent, useState } from "react";
import { Link } from "react-router-dom";
import { api, FitReport, FitVerdict } from "../api";
import { formatBytes } from "../format";
import { useApi } from "../hooks";
import { Card, ErrorBox, PageHead, Skeleton, Spinner } from "../ui";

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

const VERDICT_META: Record<FitVerdict, { label: string; color: string }> = {
  runs_well: { label: "Runs well", color: "var(--ok)" },
  tight: { label: "Tight fit", color: "var(--warn)" },
  does_not_fit: { label: "Does not fit", color: "var(--err)" },
  insufficient_disk: { label: "Insufficient disk", color: "var(--err)" },
};

export default function Models() {
  const models = useApi(() => api.ollamaModels());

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
    <>
      <PageHead
        title="Models"
        lead="Local models detected via Ollama, and a hardware-fit check that runs before any download starts."
      />
      <div className="stack">
        <Card title="Ollama models" actions={
          <button className="btn small" onClick={models.reload} disabled={models.loading}>
            Refresh
          </button>
        }>
          {models.loading ? (
            <Skeleton count={3} height={16} />
          ) : models.error ? (
            models.error.status === 503 || models.error.unreachable ? (
              <div className="empty-state">
                <h3>Ollama is not running</h3>
                <p>
                  Start Ollama to list your local models.{" "}
                  <Link to="/setup">Check it in Setup &amp; Doctor →</Link>
                </p>
              </div>
            ) : (
              <ErrorBox error={models.error} onRetry={models.reload} />
            )
          ) : (models.data ?? []).length === 0 ? (
            <p className="metric-label" style={{ margin: 0 }}>
              No models pulled yet.
            </p>
          ) : (
            <div className="table-scroll">
              <table className="table">
                <thead>
                  <tr>
                    <th scope="col">Model</th>
                    <th scope="col">Size on disk</th>
                  </tr>
                </thead>
                <tbody>
                  {(models.data ?? []).map((m) => (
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
          )}
        </Card>

        <Card title="Hardware fit calculator">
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
              <div className="metric-label num" style={{ marginTop: 8 }}>
                Usable memory {formatBytes(fit.usableMemoryBytes)} · free disk{" "}
                {formatBytes(fit.freeDiskBytes)}
              </div>
            </div>
          )}
        </Card>
      </div>
    </>
  );
}
