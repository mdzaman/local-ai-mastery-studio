import { ChangeEvent, useState } from "react";
import { api, Health } from "../api";
import { formatDate } from "../format";
import { Card, ErrorBox, PageHead, Spinner } from "../ui";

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
