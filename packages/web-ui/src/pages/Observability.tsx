import { useMemo, useState } from "react";
import { api, HealthRecord } from "../api";
import { formatDate } from "../format";
import { useApi } from "../hooks";
import { Card, ErrorBox, PageHead, Skeleton } from "../ui";

const TIMELINE_COMPONENTS = ["docker", "ollama", "lmstudio", "uv"];

function dotClass(status: string): string {
  if (status === "healthy") return "ok";
  if (status === "not_detected") return "";
  if (status === "installed_but_stopped" || status === "update_available")
    return "warn";
  return "err";
}

function Timeline({ component }: { component: string }) {
  const history = useApi(() => api.healthHistory(component), [component]);
  const records = history.data ?? [];
  // oldest → newest, capped at 30 dots
  const shown = [...records].reverse().slice(-30);
  return (
    <div className="row" style={{ gap: 12 }}>
      <span style={{ width: 80, fontSize: 12.5 }}>{component}</span>
      {history.loading ? (
        <Skeleton height={10} width="180px" />
      ) : shown.length === 0 ? (
        <span className="metric-label">no checks recorded yet</span>
      ) : (
        <>
          <div className="timeline-dots" aria-label={`${component} check history`}>
            {shown.map((r: HealthRecord, i: number) => (
              <span
                key={i}
                className={`tdot ${dotClass(r.status)}`}
                title={`${r.status} · ${formatDate(r.checked_at)}`}
              />
            ))}
          </div>
          <span className="metric-label">
            latest: {shown[shown.length - 1].status}
          </span>
        </>
      )}
    </div>
  );
}

export default function ObservabilityPage() {
  const audit = useApi(() => api.audit(100));
  const [filter, setFilter] = useState("");
  const [expanded, setExpanded] = useState<number | null>(null);

  const filtered = useMemo(() => {
    const q = filter.trim().toLowerCase();
    const rows = audit.data ?? [];
    if (!q) return rows;
    return rows.filter(
      (r) =>
        r.action.toLowerCase().includes(q) ||
        r.actor.toLowerCase().includes(q) ||
        JSON.stringify(r.payload).toLowerCase().includes(q),
    );
  }, [audit.data, filter]);

  return (
    <>
      <PageHead
        title="Observability"
        lead="Component health over time and the audit trail of every privileged action the daemon performed. All local."
      />
      <div className="stack">
        <Card title="Component health timelines">
          <div className="stack" style={{ gap: 10 }}>
            {TIMELINE_COMPONENTS.map((c) => (
              <Timeline key={c} component={c} />
            ))}
          </div>
        </Card>

        <Card
          title="Audit log"
          actions={
            <span className="row" style={{ gap: 8 }}>
              <input
                className="input"
                placeholder="filter…"
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                aria-label="Filter audit entries"
                style={{ width: 160 }}
              />
              <button className="btn small" onClick={audit.reload}>
                Refresh
              </button>
            </span>
          }
        >
          {audit.loading ? (
            <Skeleton count={6} height={14} />
          ) : audit.error ? (
            <ErrorBox error={audit.error} onRetry={audit.reload} />
          ) : filtered.length === 0 ? (
            <p className="metric-label" style={{ margin: 0 }}>
              {(audit.data ?? []).length === 0
                ? "No audited actions yet. Stack lifecycle, model pulls, lab runs and Jupyter starts land here."
                : "Nothing matches that filter."}
            </p>
          ) : (
            <div className="table-scroll">
              <table className="table">
                <thead>
                  <tr>
                    <th scope="col">When</th>
                    <th scope="col">Actor</th>
                    <th scope="col">Action</th>
                    <th scope="col">Payload</th>
                  </tr>
                </thead>
                <tbody>
                  {filtered.map((r, i) => (
                    <tr key={i}>
                      <td className="num" style={{ whiteSpace: "nowrap" }}>
                        {formatDate(r.occurred_at)}
                      </td>
                      <td>{r.actor}</td>
                      <td style={{ fontFamily: "var(--mono)", fontSize: 12 }}>
                        {r.action}
                      </td>
                      <td>
                        <button
                          className="btn small ghost"
                          onClick={() =>
                            setExpanded(expanded === i ? null : i)
                          }
                          aria-expanded={expanded === i}
                        >
                          {expanded === i ? "hide" : "view"}
                        </button>
                        {expanded === i && (
                          <pre
                            className="code-block"
                            style={{ marginTop: 6, maxWidth: 440 }}
                          >
                            {JSON.stringify(r.payload, null, 2)}
                          </pre>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Card>
      </div>
    </>
  );
}
