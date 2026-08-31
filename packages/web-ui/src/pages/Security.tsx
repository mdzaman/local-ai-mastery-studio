import { api } from "../api";
import { useApi } from "../hooks";
import { Card, ErrorBox, PageHead, Skeleton } from "../ui";

function Fact(props: { label: string; value: string; good?: boolean }) {
  return (
    <div className="row" style={{ alignItems: "flex-start" }}>
      <span
        className={`check-icon ${props.good === false ? "fail" : "pass"}`}
        aria-hidden
      >
        {props.good === false ? "✕" : "✓"}
      </span>
      <div>
        <div style={{ fontSize: 12.5, fontWeight: 550 }}>{props.label}</div>
        <div className="metric-label">{props.value}</div>
      </div>
    </div>
  );
}

export default function SecurityPage() {
  const posture = useApi(() => api.securityPosture());

  return (
    <>
      <PageHead
        title="Security"
        lead="The daemon's live security posture, reported by the daemon itself — not marketing copy."
      />
      {posture.loading ? (
        <div className="grid cols-2">
          {Array.from({ length: 4 }, (_, i) => (
            <Card key={i}>
              <Skeleton count={3} height={14} />
            </Card>
          ))}
        </div>
      ) : posture.error ? (
        <ErrorBox error={posture.error} onRetry={posture.reload} />
      ) : posture.data ? (
        <div className="stack">
          <div className="grid cols-2">
            <Card title="Command boundary">
              <div className="stack" style={{ gap: 10 }}>
                <Fact
                  label="No arbitrary shell from the API"
                  value="Every privileged action is a typed, allowlisted command."
                  good={!posture.data.commandBoundary.arbitraryShellFromApi}
                />
                <Fact
                  label="Typed commands"
                  value={`Enforced: ${posture.data.commandBoundary.typedCommands ? "yes" : "no"}`}
                  good={posture.data.commandBoundary.typedCommands}
                />
                <Fact
                  label="Terminal policy"
                  value={posture.data.commandBoundary.terminalPolicy}
                />
                <div>
                  <div className="metric-label" style={{ marginBottom: 6 }}>
                    Binary allowlist ({posture.data.commandBoundary.binaryAllowlist.length})
                  </div>
                  <div className="row wrap" style={{ gap: 6 }}>
                    {posture.data.commandBoundary.binaryAllowlist.map((b) => (
                      <span key={b} className="chip">
                        {b}
                      </span>
                    ))}
                  </div>
                </div>
              </div>
            </Card>

            <Card title="Network">
              <div className="stack" style={{ gap: 10 }}>
                <Fact label="Daemon binding" value={posture.data.network.daemonBinding} />
                <Fact
                  label="Compose bindings"
                  value={posture.data.network.composeBindings}
                />
                <Fact label="LAN exposure" value={posture.data.network.lanExposure} />
              </div>
            </Card>

            <Card title="Secrets">
              <div className="stack" style={{ gap: 10 }}>
                <Fact label="Store" value={posture.data.secrets.store} />
                <Fact
                  label="Secrets in state database"
                  value={posture.data.secrets.inState ? "present" : "never stored"}
                  good={!posture.data.secrets.inState}
                />
                <Fact
                  label="Secrets in logs"
                  value={posture.data.secrets.inLogs ? "present" : "never logged"}
                  good={!posture.data.secrets.inLogs}
                />
              </div>
            </Card>

            <Card title="Lab recipes">
              <div className="stack" style={{ gap: 10 }}>
                <Fact label="Integrity" value={posture.data.recipes.integrity} />
                <Fact label="Source drift" value={posture.data.recipes.sourceDrift} />
                <div>
                  <div className="metric-label" style={{ marginBottom: 6 }}>
                    Managed stacks
                  </div>
                  <div className="row wrap" style={{ gap: 6 }}>
                    {posture.data.managedStacks.map((s) => (
                      <span key={s} className="chip blue">
                        {s}
                      </span>
                    ))}
                  </div>
                </div>
              </div>
            </Card>
          </div>

          <Card title="Port leases (all loopback)">
            <div className="row wrap" style={{ gap: 6 }}>
              {posture.data.portLeases.map((p) => (
                <span key={p.service} className="chip">
                  {p.service} <span className="num">:{p.port}</span>
                </span>
              ))}
            </div>
          </Card>
        </div>
      ) : null}
    </>
  );
}
