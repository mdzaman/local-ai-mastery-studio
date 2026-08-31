import { useMemo } from "react";
import { Link } from "react-router-dom";
import { api, DayProgress, isDone, TrackDays } from "../api";
import { formatBytes, formatDate, percent } from "../format";
import { useApi } from "../hooks";
import { Card, ErrorBox, PageHead, ProgressBar, Skeleton, StatusPill } from "../ui";

function doneCount(progress: DayProgress[], trackId?: string): number {
  return progress.filter(
    (p) => isDone(p.state) && (!trackId || p.day_id.startsWith(`${trackId}/`)),
  ).length;
}

function nextDay(track: TrackDays, progress: DayProgress[]) {
  const done = new Set(
    progress.filter((p) => isDone(p.state)).map((p) => p.day_id),
  );
  return track.days.find((d) => !done.has(d.dayId));
}

export default function Home() {
  const summary = useApi(() => api.curriculumSummary());
  const tracks = useApi(() => api.tracks());
  const progress = useApi(() => api.progress());
  const inventory = useApi(() => api.inventory());
  const labs = useApi(() => api.labs());
  // Doctor is slow (~2–5 s of live detection) — fetched lazily with its own skeleton.
  const doctor = useApi(() => api.doctor());

  const totalDays = summary.data
    ? summary.data.tracks.reduce((n, t) => n + t.days, 0)
    : 180;
  const overallDone = progress.data ? doneCount(progress.data) : 0;

  const problems = useMemo(
    () => (doctor.data ?? []).filter((c) => c.status !== "healthy"),
    [doctor.data],
  );

  return (
    <>
      <PageHead
        title="Home"
        lead="Two 90-day curricula, one local studio. Everything on this page comes from your own machine."
      />
      <div className="stack">
        <div className="grid cols-3">
          <Card title="Overall completion">
            {progress.loading || summary.loading ? (
              <Skeleton count={2} height={18} />
            ) : progress.error ? (
              <ErrorBox error={progress.error} onRetry={progress.reload} />
            ) : (
              <>
                <div className="row" style={{ marginBottom: 10 }}>
                  <span className="metric">
                    {percent(overallDone, totalDays)}%
                  </span>
                  <span className="metric-label num">
                    {overallDone} / {totalDays} days
                  </span>
                </div>
                <ProgressBar value={overallDone} max={totalDays} />
                <div className="stack" style={{ gap: 10, marginTop: 16 }}>
                  {summary.data?.tracks.map((t) => {
                    const d = progress.data ? doneCount(progress.data, t.trackId) : 0;
                    return (
                      <div key={t.trackId}>
                        <div className="row" style={{ marginBottom: 4 }}>
                          <span style={{ fontSize: 12.5 }}>{t.tech}</span>
                          <span className="spacer" />
                          <span className="metric-label num">
                            {d} / {t.days}
                          </span>
                        </div>
                        <ProgressBar value={d} max={t.days} accent={t.accent} />
                      </div>
                    );
                  })}
                </div>
              </>
            )}
          </Card>

          <Card title="Environment health">
            {doctor.loading ? (
              <>
                <p className="metric-label" style={{ marginTop: 0 }}>
                  Running environment checks… this takes a few seconds.
                </p>
                <Skeleton count={4} height={14} />
              </>
            ) : doctor.error ? (
              <ErrorBox error={doctor.error} onRetry={doctor.reload} />
            ) : (
              <>
                <div className="row" style={{ marginBottom: 10 }}>
                  <span className="metric num">
                    {(doctor.data?.length ?? 0) - problems.length}
                  </span>
                  <span className="metric-label">
                    of {doctor.data?.length ?? 0} components healthy
                  </span>
                </div>
                {problems.length === 0 ? (
                  <p className="metric-label" style={{ margin: 0 }}>
                    All detected components pass their checks.
                  </p>
                ) : (
                  <div className="stack" style={{ gap: 6 }}>
                    {problems.map((c) => (
                      <div className="row" key={c.component_id}>
                        <span style={{ fontSize: 12.5 }}>{c.display_name}</span>
                        <span className="spacer" />
                        <StatusPill status={c.status} />
                      </div>
                    ))}
                  </div>
                )}
                <div style={{ marginTop: 12 }}>
                  <Link to="/setup">Open Setup &amp; Doctor →</Link>
                </div>
              </>
            )}
          </Card>

          <Card title="This machine">
            {inventory.loading ? (
              <Skeleton count={4} height={14} />
            ) : inventory.error ? (
              <ErrorBox error={inventory.error} onRetry={inventory.reload} />
            ) : inventory.data ? (
              <dl className="kv">
                <dt>Chip</dt>
                <dd>
                  {inventory.data.hardware.chip} ·{" "}
                  {inventory.data.hardware.logical_cpus} cores
                </dd>
                <dt>Memory</dt>
                <dd>
                  {formatBytes(inventory.data.hardware.available_memory_bytes)}{" "}
                  free of {formatBytes(inventory.data.hardware.total_memory_bytes)}
                </dd>
                <dt>Disk</dt>
                <dd>
                  {formatBytes(inventory.data.hardware.available_disk_bytes)} free
                  of {formatBytes(inventory.data.hardware.total_disk_bytes)}
                </dd>
                <dt>OS</dt>
                <dd>
                  {inventory.data.os.name} {inventory.data.os.version} (
                  {inventory.data.os.build})
                </dd>
                {inventory.data.hardware.rosetta_translated && (
                  <>
                    <dt>Rosetta</dt>
                    <dd>Running translated</dd>
                  </>
                )}
              </dl>
            ) : null}
          </Card>
        </div>

        <div className="grid cols-3">
          <Card title="Labs">
            {labs.loading ? (
              <Skeleton count={2} height={16} />
            ) : labs.error ? (
              <p className="metric-label" style={{ margin: 0 }}>
                Lab engine warming up.
              </p>
            ) : (
              <>
                <div className="row" style={{ marginBottom: 8 }}>
                  <span className="metric num">
                    {labs.data?.recipes.length ?? 0}
                  </span>
                  <span className="metric-label">runnable lab recipes</span>
                </div>
                <p className="metric-label" style={{ margin: 0 }}>
                  Every day has a recipe with verified completion.{" "}
                  <Link to="/labs">Browse labs →</Link>
                </p>
              </>
            )}
          </Card>

          <Card title="Recommended next">
            {tracks.loading || progress.loading ? (
              <Skeleton count={3} height={16} />
            ) : tracks.error ? (
              <ErrorBox error={tracks.error} onRetry={tracks.reload} />
            ) : (
              <div className="stack" style={{ gap: 10 }}>
                {tracks.data?.map((t) => {
                  const next = nextDay(t, progress.data ?? []);
                  const accent =
                    summary.data?.tracks.find((s) => s.trackId === t.trackId)
                      ?.accent ?? t.accent;
                  return (
                    <div className="row" key={t.trackId} style={{ alignItems: "flex-start" }}>
                      <span
                        aria-hidden
                        style={{
                          width: 8,
                          height: 8,
                          borderRadius: "50%",
                          background: accent,
                          marginTop: 6,
                          flex: "0 0 auto",
                        }}
                      />
                      {next ? (
                        <div>
                          <Link to={`/tracks/${t.trackId}/day/${next.day}`}>
                            Day {next.day}: {next.title}
                          </Link>
                          <div className="metric-label">
                            {t.tech} · {next.estimatedTime}
                            {next.isCapstone ? " · capstone" : ""}
                          </div>
                        </div>
                      ) : (
                        <div>
                          <strong>{t.tech}</strong>
                          <div className="metric-label">
                            All 90 days complete. Extraordinary.
                          </div>
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </Card>

          <Card title="Recent health checks">
            {doctor.loading ? (
              <Skeleton count={4} height={14} />
            ) : doctor.error ? (
              <ErrorBox error={doctor.error} onRetry={doctor.reload} />
            ) : (
              <div className="stack" style={{ gap: 6 }}>
                {[...(doctor.data ?? [])]
                  .sort((a, b) => b.checked_at.localeCompare(a.checked_at))
                  .slice(0, 6)
                  .map((c) => (
                    <div className="row" key={c.component_id}>
                      <span style={{ fontSize: 12.5 }}>{c.display_name}</span>
                      <span className="metric-label num">
                        {formatDate(c.checked_at)}
                      </span>
                      <span className="spacer" />
                      <StatusPill status={c.status} />
                    </div>
                  ))}
              </div>
            )}
          </Card>
        </div>
      </div>
    </>
  );
}
