# ADR 0004 — Labs are declarative signed recipes, not UI code

- Status: Accepted
- Date: 2026-08-30

## Context
There are 180 days and 900 source steps. Hand-coding a screen per day is
unmaintainable and makes coverage unprovable.

## Decision
A lab is a versioned manifest describing preconditions, actions, validators,
evidence requirements, fidelity modes, cleanup and reset. The application is a
generic interpreter over these manifests. Manifests are content-hashed and
signed; the interpreter refuses an unsigned or modified recipe.

## Consequences
- Coverage becomes a data property that CI can verify, rather than a claim about UI screens.
- Curriculum updates ship as manifest changes, not application releases.
- Community lab contributions are reviewable as data diffs.
- Cost: the interpreter must be genuinely general, which front-loads engineering effort in Milestone 4.
