import { useEffect, useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router-dom";
import { api, AskGrounding, AskProposal } from "./api";
import { Spinner } from "./ui";

interface ChatMsg {
  role: "user" | "studio";
  text: string;
  grounding?: AskGrounding[];
  proposals?: AskProposal[];
  narration?: string | null;
  narrationModel?: string | null;
}

/** Derive an ask context from the current route: dayId on a day screen,
 *  componentId is not knowable from the route beyond /setup. */
function contextFromPath(pathname: string): string | undefined {
  const m = pathname.match(/^\/tracks\/([^/]+)\/day\/(\d+)$/);
  if (m) return `${m[1]}/d${String(Number(m[2])).padStart(3, "0")}`;
  return undefined;
}

function GroundingCard({ g }: { g: AskGrounding }) {
  const entries = Object.entries(g).filter(([k]) => k !== "kind");
  return (
    <div className="ask-cite">
      {g.kind && <strong style={{ marginRight: 6 }}>{String(g.kind)}</strong>}
      {entries.map(([k, v]) => (
        <span key={k} style={{ marginRight: 8 }}>
          {k}: {typeof v === "string" ? v : JSON.stringify(v)}
        </span>
      ))}
    </div>
  );
}

export default function AskStudio() {
  const [open, setOpen] = useState(false);
  const [messages, setMessages] = useState<ChatMsg[]>([]);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const location = useLocation();
  const navigate = useNavigate();
  const bodyRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    bodyRef.current?.scrollTo({ top: bodyRef.current.scrollHeight });
  }, [messages, open]);

  const send = async () => {
    const question = input.trim();
    if (!question || busy) return;
    setInput("");
    setMessages((m) => [...m, { role: "user", text: question }]);
    setBusy(true);
    try {
      const res = await api.ask(question, contextFromPath(location.pathname));
      setMessages((m) => [
        ...m,
        {
          role: "studio",
          text: res.answer,
          grounding: res.grounding,
          proposals: res.proposals,
          narration: res.narration,
          narrationModel: res.narration_model,
        },
      ]);
    } catch (e) {
      setMessages((m) => [
        ...m,
        {
          role: "studio",
          text: `Ask Studio is unavailable: ${e instanceof Error ? e.message : String(e)}`,
        },
      ]);
    } finally {
      setBusy(false);
    }
  };

  const runProposal = async (p: AskProposal) => {
    if (p.action === "open_screen" && p.screen) {
      navigate(p.screen);
      setOpen(false);
      return;
    }
    if (p.action === "verify_component" && p.componentId) {
      const id = p.componentId;
      setMessages((m) => [
        ...m,
        { role: "studio", text: `Verifying ${id}… this can take a while.` },
      ]);
      try {
        const report = await api.verifyComponent(id);
        const failed = report.checks.filter((c) => !c.passed);
        setMessages((m) => [
          ...m,
          {
            role: "studio",
            text:
              `${report.display_name}: ${report.status}` +
              (report.version ? ` (${report.version})` : "") +
              (failed.length
                ? `\nFailed checks:\n${failed
                    .map((c) => `• ${c.title}: ${c.detail ?? ""}`)
                    .join("\n")}`
                : `\nAll ${report.checks.length} checks passed.`),
          },
        ]);
      } catch (e) {
        setMessages((m) => [
          ...m,
          {
            role: "studio",
            text: `Verify failed: ${e instanceof Error ? e.message : String(e)}`,
          },
        ]);
      }
    }
  };

  return (
    <>
      <button
        className="ask-fab"
        onClick={() => setOpen((o) => !o)}
        aria-label={open ? "Close Ask Studio" : "Open Ask Studio"}
        title="Ask Studio"
      >
        ?
      </button>
      {open && (
        <aside className="ask-drawer" role="dialog" aria-label="Ask Studio">
          <div className="ask-head">
            <strong style={{ fontSize: 13.5 }}>Ask Studio</strong>
            <span className="metric-label">
              grounded in your local state
            </span>
            <span className="spacer" />
            <button
              className="btn small ghost"
              onClick={() => setOpen(false)}
              aria-label="Close Ask Studio"
            >
              ✕
            </button>
          </div>
          <div className="ask-body" ref={bodyRef}>
            {messages.length === 0 && (
              <p className="metric-label" style={{ margin: 0 }}>
                Ask about your environment, a day, a failed lab, or whether a
                model fits. Answers come from the daemon&apos;s own state — no
                cloud.
              </p>
            )}
            {messages.map((msg, i) => (
              <div key={i} style={{ display: "contents" }}>
                <div className={`ask-msg ${msg.role}`}>{msg.text}</div>
                {msg.grounding?.map((g, j) => (
                  <GroundingCard key={j} g={g} />
                ))}
                {msg.proposals && msg.proposals.length > 0 && (
                  <div className="row wrap" style={{ gap: 6 }}>
                    {msg.proposals.map((p, j) => (
                      <button
                        key={j}
                        className="btn small"
                        onClick={() => runProposal(p)}
                        title={p.commandPreview}
                      >
                        {p.label ?? p.action}
                      </button>
                    ))}
                  </div>
                )}
                {msg.narration && (
                  <div className="ask-msg narration">
                    <span
                      style={{
                        display: "block",
                        fontSize: 10.5,
                        marginBottom: 3,
                        textTransform: "uppercase",
                        letterSpacing: "0.05em",
                      }}
                    >
                      local model narration ({msg.narrationModel ?? "unknown"})
                    </span>
                    {msg.narration}
                  </div>
                )}
              </div>
            ))}
            {busy && (
              <div className="row">
                <Spinner />
                <span className="metric-label">Thinking locally…</span>
              </div>
            )}
          </div>
          <div className="ask-foot">
            <textarea
              value={input}
              placeholder="Ask a question…"
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  void send();
                }
              }}
              aria-label="Ask Studio question"
            />
            <button
              className="btn primary"
              onClick={send}
              disabled={busy || !input.trim()}
            >
              Send
            </button>
          </div>
        </aside>
      )}
    </>
  );
}
