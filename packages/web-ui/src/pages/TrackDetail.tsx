import { useMemo } from "react";
import { Link, useParams } from "react-router-dom";
import { api, DayProgress, isDone, ProgressState } from "../api";
import { percent } from "../format";
import { useApi } from "../hooks";
import { ErrorBox, PageHead, ProgressBar, Skeleton, StateChip } from "../ui";

export default function TrackDetail() {
  const { trackId = "" } = useParams();
  const tracks = useApi(() => api.tracks());
  const summary = useApi(() => api.curriculumSummary());
  const progress = useApi(() => api.progress());

  const track = tracks.data?.find((t) => t.trackId === trackId);
  const meta = summary.data?.tracks.find((t) => t.trackId === trackId);

  const stateOf = useMemo(() => {
    const map = new Map<string, DayProgress>();
    for (const p of progress.data ?? []) map.set(p.day_id, p);
    return (dayId: string): ProgressState =>
      map.get(dayId)?.state ?? "not_started";
  }, [progress.data]);

  if (tracks.loading) {
    return (
      <>
        <PageHead title="Track" />
        <div className="card">
          <Skeleton count={8} height={16} />
        </div>
      </>
    );
  }

  if (tracks.error) {
    return (
      <>
        <PageHead title="Track" />
        <ErrorBox error={tracks.error} onRetry={tracks.reload} />
      </>
    );
  }

  if (!track) {
    return (
      <>
        <PageHead title="Track not found" />
        <div className="empty-state">
          <h3>No such track</h3>
          <p>
            “{trackId}” is not in the manifest. <Link to="/tracks">Back to tracks</Link>
          </p>
        </div>
      </>
    );
  }

  const accent = meta?.accent ?? track.accent;
  const done = track.days.filter((d) => isDone(stateOf(d.dayId))).length;

  return (
    <>
      <PageHead title={meta?.title ?? track.tech} lead={meta ? undefined : track.tech} />
      <div className="card" style={{ marginBottom: 16 }}>
        <div className="row" style={{ marginBottom: 6 }}>
          <span className="metric-label">Completion</span>
          <span className="spacer" />
          <span className="metric-label num">
            {done} / {track.days.length} · {percent(done, track.days.length)}%
          </span>
        </div>
        <ProgressBar value={done} max={track.days.length} accent={accent} />
      </div>

      <div className="stack" style={{ gap: 18 }}>
        {track.phases.map((phase) => {
          const days = track.days.filter(
            (d) => d.day >= phase.dayStart && d.day <= phase.dayEnd,
          );
          return (
            <section className="card" style={{ padding: 0 }} key={phase.phaseId}>
              <div
                className="row"
                style={{
                  padding: "12px 16px",
                  borderBottom: "1px solid var(--border)",
                }}
              >
                <strong style={{ fontSize: 13 }}>
                  {phase.num} — {phase.name}
                </strong>
                <span className="spacer" />
                <span className="metric-label num">{phase.span}</span>
              </div>
              <div>
                {days.map((d) => {
                  const state = stateOf(d.dayId);
                  return (
                    <Link
                      className="day-row"
                      key={d.dayId}
                      to={`/tracks/${trackId}/day/${d.day}`}
                    >
                      <span className="day-num">
                        D{String(d.day).padStart(2, "0")}
                      </span>
                      <span className="day-title">{d.title}</span>
                      <span className="day-sub">{d.subtitle}</span>
                      <span className="day-meta">
                        {d.hasConceptMap && (
                          <span
                            className="cm-dot"
                            title="Has concept map"
                            aria-label="Has concept map"
                          />
                        )}
                        {d.isCapstone && (
                          <span className="capstone-badge">Capstone</span>
                        )}
                        <span className="metric-label num">{d.estimatedTime}</span>
                        <StateChip state={state} />
                      </span>
                    </Link>
                  );
                })}
              </div>
            </section>
          );
        })}
      </div>
    </>
  );
}
