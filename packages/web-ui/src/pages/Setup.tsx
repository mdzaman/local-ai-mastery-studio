import { useEffect, useMemo, useState } from "react";
import { api, ComponentReport } from "../api";
import { formatDuration } from "../format";
import { useApi } from "../hooks";
import {
  Card,
  ErrorBox,
  Modal,
  PageHead,
  Skeleton,
  Spinner,
  StatusPill,
} from "../ui";

const CORE_RUNTIMES = ["docker", "ollama", "lmstudio", "uv"];

const ACTION_LABELS: Record<string, string> = {
  learn: "Learn / Install",
  verify: "Verify",
  install: "Install",
  start: "Start",
  stop: "Stop",
  restart: "Restart",
  view_logs: "View logs",
  upgrade: "Upgrade",
  remove_managed_data: "Remove managed data",
};

function ComponentCard(props: {
  report: ComponentReport;
  onUpdated: (r: ComponentReport) => void;
}) {
  const { report } = props;
  const [verifying, setVerifying] = useState(false);
  const [verifyError, setVerifyError] = useState<string | null>(null);
  const [guideOpen, setGuideOpen] = useState(false);

  const verify = async () => {
    setVerifying(true);
    setVerifyError(null);
    try {
      const updated = await api.verifyComponent(report.component_id);
      props.onUpdated(updated);
    } catch (e) {
      setVerifyError(e instanceof Error ? e.message : String(e));
    } finally {
      setVerifying(false);
    }
  };

  return (
    <Card className="component-card">
      <div className="row wrap" style={{ marginBottom: 6 }}>
        <strong style={{ fontSize: 13.5 }}>{report.display_name}</strong>
        <StatusPill status={report.status} />
        <span className="spacer" />
        {report.version && (
          <span className="metric-label num" title="Detected version">
            {report.version}
          </span>
        )}
      </div>

      <div className="row wrap" style={{ gap: 8, marginTop: 10 }}>
        {report.available_actions.map((action) => {
          if (action === "verify") {
            return (
              <button
                key={action}
                className="btn small"
                onClick={verify}
                disabled={verifying}
              >
                {verifying && <Spinner />}
                {verifying ? "Verifying…" : "Verify"}
              </button>
            );
          }
          if (action === "learn" || action === "install") {
            return (
              <button
                key={action}
                className="btn small"
                onClick={() => setGuideOpen(true)}
              >
                {ACTION_LABELS[action] ?? action}
              </button>
            );
          }
          return (
            <button
              key={action}
              className="btn small"
              disabled
              title="coming in M5"
            >
              {ACTION_LABELS[action] ?? action}
            </button>
          );
        })}
      </div>

      {verifyError && (
        <div style={{ marginTop: 10 }}>
          <ErrorBox error={verifyError} />
        </div>
      )}

      {report.checks.length > 0 && (
        <div className="checks">
          {report.checks.map((check) => (
            <div className="check-row" key={check.check_id}>
              <span
                className={`check-icon ${check.passed ? "pass" : "fail"}`}
                aria-label={check.passed ? "passed" : "failed"}
              >
                {check.passed ? "✓" : "✕"}
              </span>
              <span>{check.title}</span>
              <span className="metric-label num">
                {formatDuration(check.duration_ms)}
              </span>
              <span className="cmd">{check.command_preview}</span>
              {check.detail && <span className="detail">{check.detail}</span>}
            </div>
          ))}
        </div>
      )}

      <Modal
        open={guideOpen}
        onClose={() => setGuideOpen(false)}
        title={`Install ${report.display_name}`}
      >
        <div className="stack" style={{ gap: 12 }}>
          {report.install_guidance.steps.length > 0 && (
            <ol style={{ margin: 0, paddingLeft: 20 }}>
              {report.install_guidance.steps.map((step, i) => (
                <li key={i} style={{ marginBottom: 6 }}>
                  {step}
                </li>
              ))}
            </ol>
          )}
          {report.install_guidance.package_command_preview && (
            <div>
              <div className="metric-label" style={{ marginBottom: 4 }}>
                Package command (shown, never run without you)
              </div>
              <div className="code-block">
                {report.install_guidance.package_command_preview}
              </div>
            </div>
          )}
          <div>
            <a
              href={report.install_guidance.official_url}
              target="_blank"
              rel="noopener noreferrer"
            >
              Official download page →
            </a>
          </div>
        </div>
      </Modal>
    </Card>
  );
}

export default function Setup() {
  const doctor = useApi(() => api.doctor());
  const [reports, setReports] = useState<ComponentReport[]>([]);

  useEffect(() => {
    if (doctor.data) setReports(doctor.data);
  }, [doctor.data]);

  const replace = (updated: ComponentReport) =>
    setReports((rs) =>
      rs.map((r) => (r.component_id === updated.component_id ? updated : r)),
    );

  const [core, tools] = useMemo(() => {
    const c = reports.filter((r) => CORE_RUNTIMES.includes(r.component_id));
    const t = reports.filter((r) => !CORE_RUNTIMES.includes(r.component_id));
    return [c, t] as const;
  }, [reports]);

  return (
    <>
      <PageHead
        title="Setup & Doctor"
        lead="Live detection of everything the curricula depend on. Verify runs the full check battery — it can take minutes for Docker and Ollama."
      />
      <div className="row" style={{ marginBottom: 16 }}>
        <button
          className="btn primary"
          onClick={doctor.reload}
          disabled={doctor.loading}
        >
          {doctor.loading && <Spinner />}
          {doctor.loading ? "Checking…" : "Re-check all"}
        </button>
      </div>

      {doctor.loading && reports.length === 0 ? (
        <div className="grid cols-2">
          {Array.from({ length: 6 }, (_, i) => (
            <Card key={i}>
              <Skeleton count={3} height={16} />
            </Card>
          ))}
        </div>
      ) : doctor.error ? (
        <ErrorBox error={doctor.error} onRetry={doctor.reload} />
      ) : (
        <div className="stack" style={{ gap: 22 }}>
          <section>
            <h2 style={{ fontSize: 14, margin: "0 0 10px" }}>Core runtimes</h2>
            <div className="grid cols-2">
              {core.map((r) => (
                <ComponentCard key={r.component_id} report={r} onUpdated={replace} />
              ))}
            </div>
          </section>
          <section>
            <h2 style={{ fontSize: 14, margin: "0 0 10px" }}>Developer tools</h2>
            <div className="grid cols-2">
              {tools.map((r) => (
                <ComponentCard key={r.component_id} report={r} onUpdated={replace} />
              ))}
            </div>
          </section>
        </div>
      )}
    </>
  );
}
