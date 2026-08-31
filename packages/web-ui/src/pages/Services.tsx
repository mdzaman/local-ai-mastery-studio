import { useState } from "react";
import { api, Stack } from "../api";
import { useApi } from "../hooks";
import { Card, ErrorBox, Modal, PageHead, Skeleton, Spinner } from "../ui";

function stateChip(state: string) {
  switch (state) {
    case "up":
      return <span className="chip green">up</span>;
    case "down":
      return <span className="chip">down</span>;
    case "docker_unavailable":
      return <span className="chip amber">docker unavailable</span>;
    default:
      return <span className="chip red">{state}</span>;
  }
}

function StackCard(props: { stack: Stack; onChanged: () => void }) {
  const { stack } = props;
  const [busy, setBusy] = useState<"up" | "down" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [confirmDown, setConfirmDown] = useState(false);
  const [removeVolumes, setRemoveVolumes] = useState(false);
  const [logsOpen, setLogsOpen] = useState(false);
  const [logs, setLogs] = useState<string | null>(null);
  const [logsService, setLogsService] = useState<string>("");
  const [logsBusy, setLogsBusy] = useState(false);

  const up = async () => {
    setBusy("up");
    setError(null);
    try {
      await api.stackUp(stack.stackId);
      props.onChanged();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  const down = async () => {
    setConfirmDown(false);
    setBusy("down");
    setError(null);
    try {
      await api.stackDown(stack.stackId, removeVolumes);
      props.onChanged();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  const fetchLogs = async (service: string) => {
    setLogsBusy(true);
    setLogs(null);
    try {
      const res = await api.stackLogs(stack.stackId, service || undefined, 200);
      setLogs(res.logs || "(no output)");
    } catch (e) {
      setLogs(`failed to fetch logs: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setLogsBusy(false);
    }
  };

  return (
    <Card>
      <div className="row wrap" style={{ marginBottom: 6 }}>
        <strong style={{ fontSize: 13.5 }}>{stack.stackId}</strong>
        {stateChip(stack.status.state)}
        <span className="spacer" />
        <button
          className="btn small"
          onClick={() => {
            setLogsOpen(true);
            setLogsService("");
            void fetchLogs("");
          }}
        >
          Logs
        </button>
        {stack.status.state === "up" ? (
          <button
            className="btn small"
            onClick={() => setConfirmDown(true)}
            disabled={busy !== null}
          >
            {busy === "down" && <Spinner />}
            Stop
          </button>
        ) : (
          <button
            className="btn small primary"
            onClick={up}
            disabled={busy !== null || stack.status.state === "docker_unavailable"}
            title={
              stack.status.state === "docker_unavailable"
                ? "Docker is not running — see Setup & Doctor"
                : undefined
            }
          >
            {busy === "up" && <Spinner />}
            Start
          </button>
        )}
      </div>
      <p className="metric-label" style={{ margin: "0 0 8px" }}>
        {stack.description}
      </p>
      {busy === "up" && (
        <p className="metric-label" style={{ margin: "0 0 8px" }}>
          Starting… the first start pulls images and can take several minutes.
        </p>
      )}
      <div className="row wrap" style={{ gap: 6 }}>
        {stack.services.map((s) => {
          const live = (stack.status.services ?? []).find((x) => x.service === s);
          return (
            <span
              key={s}
              className={`chip ${
                live?.state === "running"
                  ? "green"
                  : live
                    ? "amber"
                    : ""
              }`}
              title={live?.health ? `health: ${live.health}` : undefined}
            >
              {s}
              {live?.state ? ` · ${live.state}` : ""}
            </span>
          );
        })}
      </div>
      {stack.status.detail && (
        <p className="metric-label" style={{ margin: "8px 0 0" }}>
          {stack.status.detail}
        </p>
      )}
      {error && (
        <div style={{ marginTop: 8 }}>
          <ErrorBox error={error} />
        </div>
      )}

      <Modal
        open={confirmDown}
        onClose={() => setConfirmDown(false)}
        title={`Stop ${stack.stackId}`}
      >
        <p style={{ marginTop: 0 }}>
          Stop all services in this stack? Data volumes are kept unless you
          also remove them.
        </p>
        <label className="row" style={{ gap: 8, marginBottom: 14, cursor: "pointer" }}>
          <input
            type="checkbox"
            checked={removeVolumes}
            onChange={(e) => setRemoveVolumes(e.target.checked)}
          />
          <span>
            Also remove volumes —{" "}
            <strong style={{ color: "var(--err)" }}>
              destroys stored data permanently
            </strong>
          </span>
        </label>
        <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
          <button className="btn small" onClick={() => setConfirmDown(false)}>
            Cancel
          </button>
          <button
            className="btn small primary"
            style={
              removeVolumes
                ? { background: "var(--err)", borderColor: "var(--err)" }
                : undefined
            }
            onClick={down}
          >
            {removeVolumes ? "Stop and remove volumes" : "Stop stack"}
          </button>
        </div>
      </Modal>

      <Modal
        open={logsOpen}
        onClose={() => setLogsOpen(false)}
        title={`Logs — ${stack.stackId}`}
      >
        <div className="row" style={{ marginBottom: 10 }}>
          <select
            className="select"
            value={logsService}
            onChange={(e) => {
              setLogsService(e.target.value);
              void fetchLogs(e.target.value);
            }}
            aria-label="Service to show logs for"
          >
            <option value="">all services</option>
            {stack.services.map((s) => (
              <option key={s} value={s}>
                {s}
              </option>
            ))}
          </select>
          <span className="metric-label">last 200 lines</span>
          <span className="spacer" />
          <button
            className="btn small"
            onClick={() => fetchLogs(logsService)}
            disabled={logsBusy}
          >
            {logsBusy && <Spinner />}
            Refresh
          </button>
        </div>
        {logsBusy && logs === null ? (
          <Skeleton count={5} height={12} />
        ) : (
          <pre className="logs-pre">{logs}</pre>
        )}
      </Modal>
    </Card>
  );
}

export default function Services() {
  const stacks = useApi(() => api.stacks());
  const ports = useApi(() => api.ports());
  const jupyter = useApi(() => api.jupyterList());

  return (
    <>
      <PageHead
        title="Services"
        lead="Managed Docker Compose stacks and the port leases the Studio broker has resolved around whatever you already run."
      />
      <div className="stack">
        <div className="banner">
          All services bind <code>127.0.0.1</code> only. LAN exposure is refused
          by construction — nothing here is reachable from other machines.
        </div>

        {stacks.loading ? (
          <div className="grid cols-2">
            <Card>
              <Skeleton count={3} height={16} />
            </Card>
            <Card>
              <Skeleton count={3} height={16} />
            </Card>
          </div>
        ) : stacks.error ? (
          <ErrorBox error={stacks.error} onRetry={stacks.reload} />
        ) : (
          <div className="grid cols-2">
            {(stacks.data ?? []).map((s) => (
              <StackCard key={s.stackId} stack={s} onChanged={stacks.reload} />
            ))}
          </div>
        )}

        {(jupyter.data ?? []).length > 0 && (
          <Card title="Running JupyterLab instances">
            <div className="stack" style={{ gap: 6 }}>
              {(jupyter.data ?? []).map((j) => (
                <div className="row" key={j.workspace}>
                  <code style={{ fontSize: 12 }}>{j.workspace}</code>
                  <span className="metric-label num">port {j.port}</span>
                  <span className="spacer" />
                  <a href={j.url} target="_blank" rel="noopener noreferrer">
                    Open →
                  </a>
                </div>
              ))}
            </div>
          </Card>
        )}

        <Card title="Resolved ports">
          {ports.loading ? (
            <Skeleton count={6} height={16} />
          ) : ports.error ? (
            <ErrorBox error={ports.error} onRetry={ports.reload} />
          ) : (
            <div className="table-scroll">
              <table className="table">
                <thead>
                  <tr>
                    <th scope="col">Service</th>
                    <th scope="col">Port</th>
                    <th scope="col">Resolution</th>
                    <th scope="col">Lease</th>
                  </tr>
                </thead>
                <tbody>
                  {(ports.data ?? []).map((p) => (
                    <tr key={p.service_id}>
                      <td style={{ fontFamily: "var(--mono)", fontSize: 12 }}>
                        {p.service_id}
                      </td>
                      <td className="num">{p.port}</td>
                      <td>
                        {p.is_preferred ? (
                          <span className="chip green">Preferred</span>
                        ) : (
                          <span className="chip amber">Conflict-resolved</span>
                        )}
                      </td>
                      <td>
                        {p.reused_lease ? (
                          <span className="chip">Reused</span>
                        ) : (
                          <span className="chip">New</span>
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
