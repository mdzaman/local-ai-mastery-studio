# ADR 0007 — Deterministic step classifier with curated overrides

- Status: Accepted
- Date: 2026-08-30

## Context
All 900 source steps must map to exactly one execution type. An LLM classifier
would be non-reproducible across runs and unauditable in review.

## Decision
Use a deterministic weighted-rule classifier. Near-ties resolve through a
documented precedence order (strictest evidence requirement first). Steps that
match no rule are returned as `unclassified`, which fails CI, forcing a curated
entry in `curriculum/traceability/step-overrides.json` with a written rationale.

## Current state
842 by score, 45 by precedence, 13 by curated override. Zero unclassified.

## Consequences
- The classification of every step is reproducible, diffable and reviewable.
- A curriculum source update surfaces newly-unmatched steps as a CI failure rather than a silent misclassification.
- A test rejects stale overrides, so an override cannot outlive the step it describes and mask a real regression.
