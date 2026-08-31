import { ChangeEvent, useState } from "react";
import { api, BrowserImportResult, Health } from "../api";
import { formatDate } from "../format";
import { Card, ErrorBox, PageHead, Spinner } from "../ui";

const BROWSER_KEYS = [
  "mastery-genai-systems-engineering-v1",
  "mastery-ai-architecture-v1",
] as const;

function BrowserImport() {
  const [values, setValues] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<BrowserImportResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const submit = async () => {
    setError(null);
    setResult(null);
    const payload: Record<string, unknown> = {};
    try {
      for (const key of BROWSER_KEYS) {
        const raw = (values[key] ?? "").trim();
        if (!raw) continue;
        payload[key] = JSON.parse(raw);
      }
    } catch {
      setError("One of the pasted values is not valid JSON.");
      return;
    }
    if (Object.keys(payload).length === 0) {
      setError("Paste at least one track's localStorage JSON first.");
      return;
    }
    setBusy(true);
    try {
      setResult(await api.importBrowser(payload));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card title="Import browser progress">
      <p className="metric-label" style={{ marginTop: 0 }}>
        Followed the original curriculum pages in a browser? Paste each
        page&apos;s <code>localStorage</code> value below (DevTools → Application
        → Local Storage → the key named after the track) and the Studio will
        absorb that progress.
      </p>
      <div className="grid cols-2" style={{ gap: 12 }}>
        {BROWSER_KEYS.map((key) => (
          <label key={key} className="field">
            <code style={{ fontSize: 11 }}>{key}</code>
            <textarea
              className="notes"
              style={{ minHeight: 90, fontFamily: "var(--mono)", fontSize: 11 }}
              placeholder='{"days": ...}'
              value={values[key] ?? ""}
              onChange={(e) =>
                setValues((v) => ({ ...v, [key]: e.target.value }))
              }
              aria-label={`localStorage JSON for ${key}`}
            />
          </label>
        ))}
      </div>
      <div className="row" style={{ marginTop: 10 }}>
        <button className="btn primary" onClick={submit} disabled={busy}>
          {busy && <Spinner />}
          Import browser progress
        </button>
        {result && (
          <span className="saved-hint">
            Imported {result.imported} records (
            {result.tracks
              .map((t) => `${t.trackId}: ${t.records}`)
              .join(", ")}
            ).
          </span>
        )}
      </div>
      {error && (
        <div style={{ marginTop: 10 }}>
          <ErrorBox error={error} />
        </div>
      )}
    </Card>
  );
}

export default function Settings({ health }: { health: Health }) {
  const [exporting, setExporting] = useState(false);
  const [exportError, setExportError] = useState<string | null>(null);

  const [importing, setImporting] = useState(false);
  const [importResult, setImportResult] = useState<number | null>(null);
  const [importError, setImportError] = useState<string | null>(null);

  const doExport = async () => {
    setExporting(true);
    setExportError(null);
    try {
      const data = await api.exportState();
      const blob = new Blob([JSON.stringify(data, null, 2)], {
        type: "application/json",
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `studio-export-${new Date().toISOString().slice(0, 10)}.json`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
    } catch (e) {
      setExportError(e instanceof Error ? e.message : String(e));
    } finally {
      setExporting(false);
    }
  };

  const doImport = async (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    setImporting(true);
    setImportResult(null);
    setImportError(null);
    try {
      const text = await file.text();
      const payload: unknown = JSON.parse(text);
      const result = await api.importState(payload);
      setImportResult(result.imported);
    } catch (err) {
      setImportError(
        err instanceof SyntaxError
          ? "That file is not valid JSON."
          : err instanceof Error
            ? err.message
            : String(err),
      );
    } finally {
      setImporting(false);
    }
  };

  return (
    <>
      <PageHead
        title="Settings"
        lead="Your learner state lives in a local SQLite database. Export it, move it, import it — it is yours."
      />
      <div className="stack">
        <div className="grid cols-2">
          <Card title="Export learner state">
            <p className="metric-label" style={{ marginTop: 0 }}>
              Downloads progress, step completion, notes and evidence as a
              single JSON file.
            </p>
            <button className="btn primary" onClick={doExport} disabled={exporting}>
              {exporting && <Spinner />}
              {exporting ? "Exporting…" : "Export as JSON"}
            </button>
            {exportError && (
              <div style={{ marginTop: 10 }}>
                <ErrorBox error={exportError} />
              </div>
            )}
          </Card>

          <Card title="Import learner state">
            <p className="metric-label" style={{ marginTop: 0 }}>
              Restores a previous export. Records are merged into the current
              state.
            </p>
            <label className="btn" style={{ cursor: "pointer" }}>
              {importing && <Spinner />}
              {importing ? "Importing…" : "Choose export file…"}
              <input
                type="file"
                accept="application/json,.json"
                onChange={doImport}
                disabled={importing}
                style={{ display: "none" }}
                aria-label="Import learner state file"
              />
            </label>
            {importResult !== null && (
              <p className="saved-hint" style={{ marginBottom: 0 }}>
                Imported {importResult} record{importResult === 1 ? "" : "s"}.
              </p>
            )}
            {importError && (
              <div style={{ marginTop: 10 }}>
                <ErrorBox error={importError} />
              </div>
            )}
          </Card>
        </div>

        <BrowserImport />

        <Card title="About this Studio">
          <dl className="kv">
            <dt>Product</dt>
            <dd>{health.product}</dd>
            <dt>Daemon started</dt>
            <dd>{formatDate(health.startedAt)}</dd>
            <dt>Manifest hash</dt>
            <dd>
              <code style={{ overflowWrap: "anywhere" }}>{health.manifestHash}</code>
            </dd>
          </dl>
        </Card>

        <Card title="Documentation">
          <p className="metric-label" style={{ marginTop: 0 }}>
            Reference material ships inside the repository — no network needed:
          </p>
          <ul style={{ margin: 0, paddingLeft: 18 }}>
            <li>
              <code>README.md</code> — product overview and the no-gap coverage
              gate
            </li>
            <li>
              <code>docs/API.md</code> — the daemon HTTP API this dashboard
              consumes
            </li>
            <li>
              <code>docs/adr/</code> — the ten architecture decision records
              (fidelity modes, evidence-based completion, no arbitrary shell)
            </li>
          </ul>
        </Card>
      </div>
    </>
  );
}
