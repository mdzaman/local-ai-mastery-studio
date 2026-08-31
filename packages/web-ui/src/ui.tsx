import { ReactNode, useEffect } from "react";
import { ApiError, ComponentStatus, ProgressState, StepActionType } from "./api";

// ---------------------------------------------------------------- card

export function Card(props: {
  title?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={`card ${props.className ?? ""}`}>
      {props.title !== undefined && (
        <h2 className="card-title">
          <span>{props.title}</span>
          {props.actions}
        </h2>
      )}
      {props.children}
    </section>
  );
}

// ---------------------------------------------------------------- status pill

const STATUS_META: Record<ComponentStatus, { label: string; tone: string }> = {
  healthy: { label: "Healthy", tone: "ok" },
  update_available: { label: "Update available", tone: "warn" },
  installed_but_stopped: { label: "Installed, stopped", tone: "warn" },
  installed_but_unhealthy: { label: "Installed, unhealthy", tone: "err" },
  repair_required: { label: "Repair required", tone: "err" },
  blocked_by_permissions: { label: "Blocked by permissions", tone: "err" },
  incompatible_with_hardware: { label: "Incompatible hardware", tone: "err" },
  detected_but_unsupported: { label: "Unsupported version", tone: "warn" },
  not_detected: { label: "Not detected", tone: "mut" },
};

export function StatusPill({ status }: { status: ComponentStatus }) {
  const meta = STATUS_META[status] ?? { label: status, tone: "mut" };
  return (
    <span className={`pill ${meta.tone}`}>
      <span className="dot" />
      {meta.label}
    </span>
  );
}

// ---------------------------------------------------------------- progress state chip

const STATE_META: Record<ProgressState, { label: string; cls: string }> = {
  not_started: { label: "Not started", cls: "" },
  in_progress: { label: "In progress", cls: "blue" },
  blocked: { label: "Blocked", cls: "red" },
  complete: { label: "Complete", cls: "green" },
  mastered: { label: "Mastered", cls: "accent" },
};

export function StateChip({ state }: { state: ProgressState }) {
  const meta = STATE_META[state] ?? { label: state, cls: "" };
  return <span className={`chip ${meta.cls}`}>{meta.label}</span>;
}

export const PROGRESS_STATES: ProgressState[] = [
  "not_started",
  "in_progress",
  "blocked",
  "complete",
  "mastered",
];

export function stateLabel(state: ProgressState): string {
  return STATE_META[state]?.label ?? state;
}

// ---------------------------------------------------------------- action type chip

const ACTION_META: Record<StepActionType, { label: string; cls: string }> = {
  automated: { label: "Automated", cls: "accent" },
  guided_with_verification: { label: "Guided", cls: "amber" },
  interactive_workspace: { label: "Workspace", cls: "teal" },
  reading_or_reference: { label: "Reading", cls: "" },
  manual_external_with_evidence: { label: "External", cls: "pink" },
};

export function ActionChip({ actionType }: { actionType: StepActionType }) {
  const meta = ACTION_META[actionType] ?? { label: actionType, cls: "" };
  return <span className={`chip ${meta.cls}`}>{meta.label}</span>;
}

// ---------------------------------------------------------------- progress bar

export function ProgressBar(props: { value: number; max: number; accent?: string }) {
  const pct = props.max > 0 ? Math.min(100, (props.value / props.max) * 100) : 0;
  return (
    <div
      className="bar"
      role="progressbar"
      aria-valuenow={props.value}
      aria-valuemin={0}
      aria-valuemax={props.max}
    >
      <span
        style={{
          width: `${pct}%`,
          background: props.accent ?? "var(--accent-genai)",
        }}
      />
    </div>
  );
}

// ---------------------------------------------------------------- skeleton / spinner / error

export function Skeleton(props: { height?: number; width?: string; count?: number }) {
  const n = props.count ?? 1;
  return (
    <div className="stack" style={{ gap: 8 }} aria-hidden>
      {Array.from({ length: n }, (_, i) => (
        <div
          key={i}
          className="skeleton"
          style={{ height: props.height ?? 14, width: props.width ?? "100%" }}
        />
      ))}
    </div>
  );
}

export function Spinner() {
  return <span className="spinner" aria-label="Loading" role="status" />;
}

export function ErrorBox(props: { error: ApiError | string; onRetry?: () => void }) {
  const msg = typeof props.error === "string" ? props.error : props.error.message;
  return (
    <div className="error-box" role="alert">
      <span className="msg">{msg}</span>
      {props.onRetry && (
        <button className="btn small" onClick={props.onRetry}>
          Retry
        </button>
      )}
    </div>
  );
}

// ---------------------------------------------------------------- modal

export function Modal(props: {
  open: boolean;
  onClose: () => void;
  title: string;
  children: ReactNode;
}) {
  useEffect(() => {
    if (!props.open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") props.onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [props.open, props.onClose, props]);

  if (!props.open) return null;
  return (
    <div
      className="modal-overlay"
      onClick={(e) => {
        if (e.target === e.currentTarget) props.onClose();
      }}
    >
      <div className="modal" role="dialog" aria-modal="true" aria-label={props.title}>
        <div className="row" style={{ marginBottom: 4 }}>
          <h2 style={{ margin: 0, fontSize: 15, flex: 1 }}>{props.title}</h2>
          <button className="btn small ghost" onClick={props.onClose} aria-label="Close dialog">
            ✕
          </button>
        </div>
        {props.children}
      </div>
    </div>
  );
}

// ---------------------------------------------------------------- trusted curriculum HTML

/**
 * Curriculum HTML comes from the local, hash-verified manifest (trusted).
 * The wrapper constrains oversized inline SVGs / tables with overflow-x auto.
 */
export function TrustedHtml(props: { html: string; className?: string }) {
  return (
    <div className="html-scroll">
      <div
        className={`html-content ${props.className ?? ""}`}
        dangerouslySetInnerHTML={{ __html: props.html }}
      />
    </div>
  );
}

export function PageHead(props: { title: string; lead?: ReactNode }) {
  return (
    <header className="page-head">
      <h1>{props.title}</h1>
      {props.lead && <p>{props.lead}</p>}
    </header>
  );
}
