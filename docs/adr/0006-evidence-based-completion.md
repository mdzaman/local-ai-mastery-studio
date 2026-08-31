# ADR 0006 — Exit code zero does not mean complete

- Status: Accepted
- Date: 2026-08-30

## Context
The release gate forbids marking a source step complete without evidence.

## Decision
Completion requires all of: every source step for the day accounted for, all
validators passing, required evidence present for each step's execution type,
and an explicit user acknowledgement. Evidence requirements per type:

| Execution type | Required evidence |
|---|---|
| `automated` | command transcript + produced artefact |
| `guided_with_verification` | post-state probe result |
| `interactive_workspace` | authored artefact meeting a shape check |
| `reading_or_reference` | acknowledgement bound to the source reference |
| `manual_external_with_evidence` | user-supplied URL or upload |

## Consequences
- A lab whose command exits 0 but produces no artefact stays incomplete.
- Evidence is stored locally and is exportable as a portfolio pack.
- Cost: more friction than a checkbox. That friction is the product.
