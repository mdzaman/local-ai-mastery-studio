# ADR 0005 — Three honest fidelity modes

- Status: Accepted
- Date: 2026-08-30

## Context
A 16 GB MacBook Air cannot run every lab at the scale the curriculum implies.
The dishonest options are to hide the lab, or to run a toy version and mark the
day complete as though it were the real thing.

## Decision
Every executable lab declares which of three modes it supports, and every run
records the mode it actually used:

1. **Full Fidelity** — the lab as written.
2. **Scaled Local** — same concept, procedure, measurements and reasoning; reduced model size, data size, iteration count, concurrency or duration.
3. **Simulation** — pre-recorded or synthetic execution, always labelled as such.

## Consequences
- Progress, evidence and the portfolio export all carry the fidelity mode. A capstone completed in Simulation is never displayed as equivalent to Full Fidelity.
- Hardware fit is computed before the run so the mode is chosen deliberately rather than discovered through an out-of-memory crash.
- Cost: three code paths per lab where a lesser product would have one.
