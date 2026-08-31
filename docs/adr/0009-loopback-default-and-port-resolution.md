# ADR 0009 — Loopback by default, with automatic port resolution

- Status: Accepted
- Date: 2026-08-30

## Context
The stack runs a dozen services. Learners commonly already have something on
5432, 6379, 8080 or 11434, and port conflicts are a top cause of abandonment.

## Decision
Every managed service binds `127.0.0.1` by default. The port broker allocates
from a per-service preferred range, probes for conflicts before start, and
records the resolved port in local state; generated configuration and the UI
always read the resolved port rather than a hard-coded constant. Exposing a
service beyond loopback requires an explicit, per-service confirmation that
states the risk, and enables authentication.

## Consequences
- A learner with an existing Postgres is not asked to uninstall it.
- Compose files are generated from resolved ports rather than committed with fixed ones.
- The doctor can detect and repair a drifted port without a reinstall.
