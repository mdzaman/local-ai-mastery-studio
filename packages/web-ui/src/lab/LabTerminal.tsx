import { useCallback, useEffect, useRef, useState } from "react";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { terminalWsUrl } from "../api";

type ConnState = "connecting" | "open" | "closed" | "error";

/**
 * PTY terminal over the daemon's WebSocket bridge.
 * Binary frames carry raw PTY bytes both directions; a JSON text frame
 * {type:"resize",rows,cols} reports size changes.
 */
export default function LabTerminal(props: { trackId: string; dayNumber: number }) {
  const hostRef = useRef<HTMLDivElement>(null);
  const termRef = useRef<Terminal | null>(null);
  const fitRef = useRef<FitAddon | null>(null);
  const wsRef = useRef<WebSocket | null>(null);
  const [conn, setConn] = useState<ConnState>("connecting");
  const [generation, setGeneration] = useState(0);

  const reconnect = useCallback(() => setGeneration((g) => g + 1), []);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;

    const term = new Terminal({
      fontFamily:
        'ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, monospace',
      fontSize: 12.5,
      cursorBlink: true,
      theme: {
        background: "#0b0e14",
        foreground: "#e6e9f0",
        cursor: "#6d5cf0",
        selectionBackground: "#313a4d",
      },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(host);
    fit.fit();
    termRef.current = term;
    fitRef.current = fit;

    const ws = new WebSocket(terminalWsUrl(props.trackId, props.dayNumber));
    ws.binaryType = "arraybuffer";
    wsRef.current = ws;
    setConn("connecting");

    const encoder = new TextEncoder();
    const sendResize = () => {
      if (ws.readyState === WebSocket.OPEN) {
        ws.send(
          JSON.stringify({ type: "resize", rows: term.rows, cols: term.cols }),
        );
      }
    };

    ws.onopen = () => {
      setConn("open");
      sendResize();
      term.focus();
    };
    ws.onmessage = (ev: MessageEvent) => {
      if (typeof ev.data === "string") return; // control frames only go client→server
      term.write(new Uint8Array(ev.data as ArrayBuffer));
    };
    ws.onclose = () => setConn("closed");
    ws.onerror = () => setConn("error");

    const dataSub = term.onData((data) => {
      if (ws.readyState === WebSocket.OPEN) ws.send(encoder.encode(data));
    });
    const resizeSub = term.onResize(() => sendResize());

    const observer = new ResizeObserver(() => {
      try {
        fit.fit();
      } catch {
        /* host may be hidden */
      }
    });
    observer.observe(host);

    return () => {
      observer.disconnect();
      dataSub.dispose();
      resizeSub.dispose();
      ws.onopen = ws.onmessage = ws.onclose = ws.onerror = null;
      ws.close();
      term.dispose();
      termRef.current = null;
      wsRef.current = null;
    };
  }, [props.trackId, props.dayNumber, generation]);

  return (
    <div>
      <div className="row" style={{ marginBottom: 8 }}>
        <span
          className={`pill ${
            conn === "open" ? "ok" : conn === "connecting" ? "warn" : "err"
          }`}
        >
          <span className="dot" />
          {conn === "open"
            ? "Connected"
            : conn === "connecting"
              ? "Connecting…"
              : "Disconnected"}
        </span>
        <span className="metric-label">
          Your own shell, in the lab workspace, venv on PATH. Keystroke relay
          only — the Studio never injects commands.
        </span>
        <span className="spacer" />
        {(conn === "closed" || conn === "error") && (
          <button className="btn small" onClick={reconnect}>
            Reconnect
          </button>
        )}
      </div>
      <div
        ref={hostRef}
        className="terminal-host"
        role="application"
        aria-label="Lab workspace terminal"
      />
    </div>
  );
}
