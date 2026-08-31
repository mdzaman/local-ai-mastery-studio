import { useMemo } from "react";
import { Link } from "react-router-dom";
import { api } from "../api";
import { useApi } from "../hooks";
import { Card, ErrorBox, PageHead, Skeleton } from "../ui";

export default function Labs() {
  const labs = useApi(() => api.labs());

  const byTrack = useMemo(() => {
    const map = new Map<string, NonNullable<typeof labs.data>>();
    for (const lab of labs.data ?? []) {
      const list = map.get(lab.trackId) ?? [];
      list.push(lab);
      map.set(lab.trackId, list);
    }
    for (const list of map.values()) list.sort((a, b) => a.day - b.day);
    return map;
  }, [labs.data]);

  return (
    <>
      <PageHead
        title="Labs"
        lead="Declarative lab recipes with verified completion and honest fidelity modes."
      />
      {labs.loading ? (
        <div className="grid cols-3">
          {Array.from({ length: 6 }, (_, i) => (
            <Card key={i}>
              <Skeleton count={3} height={14} />
            </Card>
          ))}
        </div>
      ) : labs.error ? (
        labs.error.status === 404 || labs.error.status === 501 ? (
          <div className="empty-state">
            <h3>Lab engine warming up</h3>
            <p>
              The lab runtime is part of Milestone 4 and is still being wired
              into the daemon. Lab recipes will appear here — grouped by track
              and day, each with its fidelity modes — as soon as the engine
              comes online.
            </p>
          </div>
        ) : (
          <ErrorBox error={labs.error} onRetry={labs.reload} />
        )
      ) : (labs.data ?? []).length === 0 ? (
        <div className="empty-state">
          <h3>No labs published yet</h3>
          <p>The lab index is empty. Check back after the next update.</p>
        </div>
      ) : (
        <div className="stack" style={{ gap: 20 }}>
          {[...byTrack.entries()].map(([trackId, list]) => (
            <section key={trackId}>
              <h2 style={{ fontSize: 14, margin: "0 0 10px" }}>{trackId}</h2>
              <div className="grid cols-3">
                {(list ?? []).map((lab) => (
                  <Card key={lab.labId}>
                    <div className="metric-label num" style={{ marginBottom: 4 }}>
                      Day {lab.day}
                    </div>
                    <div style={{ fontWeight: 550, marginBottom: 8 }}>
                      <Link to={`/tracks/${lab.trackId}/day/${lab.day}`}>
                        {lab.title}
                      </Link>
                    </div>
                    <div className="row wrap" style={{ gap: 6 }}>
                      {lab.fidelityModes.map((mode) => (
                        <span key={mode} className="chip teal">
                          {mode}
                        </span>
                      ))}
                      {lab.security && <span className="chip">{lab.security}</span>}
                    </div>
                  </Card>
                ))}
              </div>
            </section>
          ))}
        </div>
      )}
    </>
  );
}
