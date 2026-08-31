# ADR 0001 — Tauri 2 desktop shell, not Electron

- Status: Accepted
- Date: 2026-08-30

## Context
The product must run privileged local operations (installing runtimes, starting
containers, reading hardware inventory, storing secrets) on a learner's own Mac.

## Decision
Use Tauri 2 with a React/TypeScript frontend over a shared Rust core. The
frontend has no direct process, filesystem or network privilege. All privileged
behaviour crosses a typed, allowlisted command boundary in Rust.

## Consequences
- The webview cannot execute an arbitrary command string; there is no `exec(cmd)` IPC.
- Every privileged capability must be declared as a named Rust command with a typed payload, which is what makes the security model auditable.
- Bundle size and memory footprint are materially smaller than Electron, which matters when the machine is simultaneously running a local model.
- Cost: fewer off-the-shelf Electron integrations, and Rust is required for any new privileged capability.

## Rejected alternatives
- **Electron wrapping shell scripts.** Rejected: it makes command injection the default failure mode and cannot be sandboxed meaningfully.
- **A pure web app with a local agent.** Rejected: browser sandboxing blocks the hardware inventory and installer flows the product depends on.
