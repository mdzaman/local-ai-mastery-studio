# ADR 0002 — No arbitrary shell execution, including from the assistant

- Status: Accepted
- Date: 2026-08-30

## Context
The product installs software, runs labs and hosts a local assistant ("Ask
Studio") that can reason about failures. The tempting design is to let the model
emit shell and run it.

## Decision
There is exactly one execution path: a registry of named, versioned, typed
command handlers in the Rust core. Lab recipes and the assistant may *propose* a
handler plus arguments; they may never supply a command string. Arguments are
validated against a schema and a path/binary allowlist before execution.

## Consequences
- A prompt-injection payload inside a retrieved document or a lab README cannot escalate to code execution: the worst case is a rejected handler proposal.
- Every command is renderable in the UI before it runs, satisfying the "show every command before executing it" requirement, because the command is structured data rather than an opaque string.
- Cost: adding a new lab operation sometimes requires a new handler rather than a one-line script. This is the intended friction.

## Enforcement
`tests/` includes a lint that fails if any IPC command accepts a free-form
command, argv or shell field from the frontend.
