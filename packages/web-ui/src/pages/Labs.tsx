import { useMemo } from "react";
import { Link } from "react-router-dom";
import { api, LabIndexEntry } from "../api";
import { useApi } from "../hooks";
import { Card, ErrorBox, PageHead, Skeleton } from "../ui";

export default function Labs() {
  const labs = useApi(() => api.labs());
  const summary = useApi(() => api.curriculumSummary());

  const byTrack = useMemo(() => {
    const map = new Map<string, LabIndexEntry[]>();
    for (const lab of labs.data?.recipes ?? []) {
      const list = map.get(lab.trackId) ?? [];
      list.push(lab);
      map.set(lab.trackId, list);
    }
    for (const list of map.values()) list.sort((a, b) => a.day - b.day);
    return map;
  }, [labs.data]);

  const trackMeta = (trackId: string) =>
    summary.data?.tracks.find((t) => t.trackId === trackId);

  return (
    <>
      <PageHead
        title="Labs"
        lead="Declarative lab recipes with verified completion and honest fidelity modes. Open a lab from its day workspace."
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
              The lab runtime is still being wired into the daemon. Recipes
              will appear here as soon as the engine comes online.
            </p>
          </div>
        ) : (
          <ErrorBox error={labs.error} onRetry={labs.reload} />
        )
      ) : (labs.data?.recipes ?? []).length === 0 ? (
        <div className="empty-state">
          <h3>No labs published yet</h3>
          <p>The lab index is empty. Check back after the next update.</p>
        </div>
      ) : (
        <div className="stack" style={{ gap: 22 }}>
          <p className="metric-label" style={{ margin: 0 }}>
            {labs.data?.recipes.length} recipes generated from the manifest —
            one per day, every step accounted for.
          </p>
          {[...byTrack.entries()].map(([trackId, list]) => {
            const meta = trackMeta(trackId);
            return (
              <section key={trackId}>
                <div className="row" style={{ marginBottom: 10 }}>
                  {meta && (
                    <span
                      aria-hidden
                      style={{
                        width: 9,
                        height: 9,
                        borderRadius: "50%",
                        background: meta.accent,
                      }}
                    />
                  )}
                  <h2 style={{ fontSize: 14, margin: 0 }}>
                    {meta?.tech ?? trackId}
                  </h2>
                  <span className="metric-label num">{list.length} labs</span>
                </div>
                <div className="grid cols-3">
                  {list.map((lab) => (
                    <Card key={lab.labId}>
                      <div className="row" style={{ marginBottom: 4 }}>
                        <span className="metric-label num">Day {lab.day}</span>
                        {lab.isCapstone && (
                          <span className="capstone-badge">Capstone</span>
                        )}
                        <span className="spacer" />
                        <span className="chip">{lab.security}</span>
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
                        {lab.requires.components.map((c) => (
                          <span key={c} className="chip blue">
                            {c}
                          </span>
                        ))}
                      </div>
                    </Card>
                  ))}
                </div>
              </section>
            );
          })}
        </div>
      )}
    </>
  );
}
