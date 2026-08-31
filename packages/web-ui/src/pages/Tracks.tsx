import { Link } from "react-router-dom";
import { api, isDone } from "../api";
import { percent } from "../format";
import { useApi } from "../hooks";
import { ErrorBox, PageHead, ProgressBar, Skeleton } from "../ui";

export default function Tracks() {
  const summary = useApi(() => api.curriculumSummary());
  const progress = useApi(() => api.progress());

  if (summary.loading || progress.loading) {
    return (
      <>
        <PageHead title="Tracks" />
        <div className="grid cols-2">
          <div className="card">
            <Skeleton count={5} height={16} />
          </div>
          <div className="card">
            <Skeleton count={5} height={16} />
          </div>
        </div>
      </>
    );
  }

  if (summary.error) {
    return (
      <>
        <PageHead title="Tracks" />
        <ErrorBox error={summary.error} onRetry={summary.reload} />
      </>
    );
  }

  const doneFor = (trackId: string) =>
    (progress.data ?? []).filter(
      (p) => isDone(p.state) && p.day_id.startsWith(`${trackId}/`),
    ).length;

  return (
    <>
      <PageHead
        title="Tracks"
        lead="Two 90-day curricula. Every day maps to verified steps, evidence and an honest fidelity record."
      />
      <div className="grid cols-2">
        {summary.data?.tracks.map((track) => {
          const done = doneFor(track.trackId);
          return (
            <article className="track-card" key={track.trackId}>
              <Link
                to={`/tracks/${track.trackId}`}
                style={{ color: "inherit", textDecoration: "none" }}
              >
                <div
                  className="track-head"
                  style={{
                    background: `linear-gradient(135deg, ${track.accent}, ${track.accent}99)`,
                  }}
                >
                  <div style={{ fontWeight: 650, fontSize: 15 }}>{track.tech}</div>
                  <div style={{ fontSize: 12, opacity: 0.85, marginTop: 2 }}>
                    {track.days} days · {track.capstones} capstones ·{" "}
                    {track.phases.length} phases
                  </div>
                </div>
              </Link>
              <div className="track-body">
                <div className="row" style={{ marginBottom: 6 }}>
                  <span className="metric-label">Completion</span>
                  <span className="spacer" />
                  <span className="metric-label num">
                    {done} / {track.days} · {percent(done, track.days)}%
                  </span>
                </div>
                <ProgressBar value={done} max={track.days} accent={track.accent} />
                <div style={{ marginTop: 14 }}>
                  {track.phases.map((phase) => (
                    <div className="phase-row" key={phase.phaseId}>
                      <span className="metric-label num" style={{ width: 62 }}>
                        {phase.num}
                      </span>
                      <span style={{ flex: 1 }}>{phase.name}</span>
                      <span className="metric-label num">{phase.span}</span>
                    </div>
                  ))}
                </div>
                <div style={{ marginTop: 14 }}>
                  <Link to={`/tracks/${track.trackId}`}>Open track →</Link>
                </div>
              </div>
            </article>
          );
        })}
      </div>
    </>
  );
}
