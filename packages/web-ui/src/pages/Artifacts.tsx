import { useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { api, EvidenceRecord } from "../api";
import { formatDate } from "../format";
import { useApi } from "../hooks";
import { Card, ErrorBox, PageHead, Skeleton } from "../ui";

function dayLink(dayId: string): string | null {
  const m = dayId.match(/^(.+)\/d(\d{3})$/);
  if (!m) return null;
  return `/tracks/${m[1]}/day/${Number(m[2])}`;
}

const KIND_CLS: Record<string, string> = {
  authored_artifact: "teal",
  command_transcript_and_artifact: "accent",
  reading_acknowledgement: "",
  external_reference: "pink",
  post_state_probe: "amber",
  build_artifact: "green",
};

export default function ArtifactsPage() {
  const evidence = useApi(() => api.allEvidence());
  const [expanded, setExpanded] = useState<string | null>(null);

  const byDay = useMemo(() => {
    const map = new Map<string, EvidenceRecord[]>();
    for (const ev of evidence.data ?? []) {
      const list = map.get(ev.day_id) ?? [];
      list.push(ev);
      map.set(ev.day_id, list);
    }
    return [...map.entries()];
  }, [evidence.data]);

  return (
    <>
      <PageHead
        title="Artifacts"
        lead="Every piece of evidence a lab run produced — transcripts, authored artifacts, acknowledgements — grouped by day, newest first."
      />
      {evidence.loading ? (
        <Card>
          <Skeleton count={5} height={14} />
        </Card>
      ) : evidence.error ? (
        <ErrorBox error={evidence.error} onRetry={evidence.reload} />
      ) : byDay.length === 0 ? (
        <div className="empty-state">
          <h3>No evidence yet</h3>
          <p>
            Run a lab from any day&apos;s workspace — completed steps and
            validators attach their evidence here automatically.
          </p>
        </div>
      ) : (
        <div className="stack" style={{ gap: 16 }}>
          {byDay.map(([dayId, records]) => {
            const link = dayLink(dayId);
            return (
              <Card
                key={dayId}
                title={
                  link ? (
                    <Link to={link}>{dayId}</Link>
                  ) : (
                    dayId
                  )
                }
                actions={
                  <span className="metric-label num">
                    {records.length} record{records.length === 1 ? "" : "s"}
                  </span>
                }
              >
                <div className="stack" style={{ gap: 8 }}>
                  {records.map((ev) => (
                    <div key={ev.evidence_id}>
                      <div className="row wrap" style={{ gap: 8 }}>
                        <span className={`chip ${KIND_CLS[ev.kind] ?? ""}`}>
                          {ev.kind}
                        </span>
                        {ev.step_id && (
                          <code style={{ fontSize: 11 }}>{ev.step_id}</code>
                        )}
                        <span className="metric-label num">
                          {formatDate(ev.created_at)}
                        </span>
                        <span className="spacer" />
                        <button
                          className="btn small ghost"
                          onClick={() =>
                            setExpanded(
                              expanded === ev.evidence_id
                                ? null
                                : ev.evidence_id,
                            )
                          }
                          aria-expanded={expanded === ev.evidence_id}
                        >
                          {expanded === ev.evidence_id ? "hide payload" : "payload"}
                        </button>
                      </div>
                      {expanded === ev.evidence_id && (
                        <pre className="code-block" style={{ marginTop: 6 }}>
                          {JSON.stringify(ev.payload, null, 2)}
                        </pre>
                      )}
                    </div>
                  ))}
                </div>
              </Card>
            );
          })}
        </div>
      )}
    </>
  );
}
