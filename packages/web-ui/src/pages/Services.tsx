import { api } from "../api";
import { useApi } from "../hooks";
import { Card, ErrorBox, PageHead, Skeleton } from "../ui";

export default function Services() {
  const ports = useApi(() => api.ports());

  return (
    <>
      <PageHead
        title="Services"
        lead="Port leases resolved by the Studio broker around whatever you already run."
      />
      <div className="stack">
        <div className="banner">
          All services bind <code>127.0.0.1</code> only. LAN exposure is refused
          by construction — nothing here is reachable from other machines.
        </div>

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

        <p className="metric-label">
          Docker Compose stacks for these services (Postgres, Qdrant, Temporal,
          Langfuse, and friends) land in Milestone 5. Until then this table shows
          the ports the Studio has reserved for them.
        </p>
      </div>
    </>
  );
}
