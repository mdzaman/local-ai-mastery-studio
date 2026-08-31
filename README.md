# Local AI Mastery Studio

A local-first, open-source desktop application that installs, verifies, runs,
observes, validates and tracks **every lab and capstone in two 90-day
curricula** — GenAI Systems Engineering and AI Architecture — from one dashboard
on your own machine.

macOS first. Linux second. Windows third.

> **Status: Milestone 0 complete.** The curriculum is imported, every unit is
> traced to an implementation contract, and the no-gap gate is executable and
> proven to fail on injected gaps. The desktop application itself begins at
> Milestone 1. Nothing below is claimed as working software unless it is marked
> as such.

## What is actually built right now

| Component | State |
|---|---|
| Curriculum importer (2 HTML sources → normalised manifest) | **Working** |
| Traceability matrix, 4,222 rows | **Working** |
| No-gap coverage gate (16 tests) | **Working, negative-tested** |
| JSON Schemas for rows and lab recipes | **Working** |
| 10 ADRs | **Written** |
| Tauri desktop shell, Rust core, CLI | Milestone 1 |
| Setup & Doctor (Docker / Ollama / LM Studio / Python) | Milestone 2 |
| Lab engine, model catalog, Ask Studio | Milestones 4–5 |

## Run the gate

No install step. The curriculum toolchain is dependency-free by design
([ADR 0008](docs/adr/0008-dependency-free-importer.md)).

```bash
npm run gate
```

That verifies the vendored source hashes, re-imports both curricula from the
HTML, and runs the coverage tests. To regenerate the manifest after a
curriculum update:

```bash
npm run curriculum:import
```

## Coverage

Re-derived from the HTML on every CI run, independently of the manifest, by
`tests/curriculum-coverage.test.mjs`:

| Unit | Count |
|---|---:|
| Tracks | 2 |
| Days | **180** |
| Source steps | **900** |
| Learning objectives | 900 |
| Vocabulary entries | 893 |
| External resources | 727 |
| Build tasks | 180 |
| Capstones | 12 |
| Concept maps | 90 |
| Career pathways / skills matrices | 2 / 2 |
| **Traceability rows** | **4,222** |
| **Gaps** | **0** |

Full detail, including the three findings where the source is asymmetric between
the two tracks, is in [docs/SOURCE-INVENTORY.md](docs/SOURCE-INVENTORY.md).

## How "no gap" is enforced

Every source step maps to exactly one execution type:

| Type | Meaning | Required evidence |
|---|---|---|
| `automated` | Studio runs it and asserts the result | command transcript + artefact |
| `guided_with_verification` | You act, Studio verifies the end state | post-state probe |
| `interactive_workspace` | You author something in Studio | authored artefact |
| `reading_or_reference` | You consume a primary source | acknowledgement bound to the source |
| `manual_external_with_evidence` | It leaves your machine | user-supplied URL or upload |

Classification is deterministic, never model-generated
([ADR 0007](docs/adr/0007-classifier-with-curated-overrides.md)): 842 steps by
decisive rule margin, 45 by documented precedence, 13 by curated human override
with a written rationale. **Zero unclassified** — and an unclassified step fails
CI rather than being quietly assigned.

A lab is not complete because a command exited 0
([ADR 0006](docs/adr/0006-evidence-based-completion.md)). Completion requires
every source step accounted for, validators passing, evidence present, and your
acknowledgement.

## Honest fidelity

Not every lab fits on every Mac. Rather than hiding labs or faking them, each
run records which of three modes it used
([ADR 0005](docs/adr/0005-three-fidelity-modes.md)): **Full Fidelity**,
**Scaled Local** (same concept, procedure and measurements at reduced scale), or
**Simulation** (always labelled, never presented as equivalent). Hardware fit is
computed *before* a download starts, so you learn a model will not run from a
dialog rather than from an out-of-memory crash.

## Security posture

- No arbitrary shell. Ever. Not from the UI, not from the assistant ([ADR 0002](docs/adr/0002-no-arbitrary-shell.md)).
- Every privileged action is a typed, allowlisted Rust command, shown to you before it runs.
- Services bind `127.0.0.1` by default; ports are auto-resolved around whatever you already run ([ADR 0009](docs/adr/0009-loopback-default-and-port-resolution.md)).
- Secrets live in the macOS Keychain. Administrator passwords are never captured, retained or logged.
- You will never be asked to bypass Gatekeeper or disable macOS security.

## Repository layout

```
apps/desktop      Tauri 2 shell (React + TypeScript)
apps/cli          aimastery command-line application
apps/daemon       optional aimasteryd local daemon
crates/           shared Rust core, platform adapters, runtime providers
curriculum/       vendored HTML sources, generated manifests, traceability
labs/             declarative lab recipes
catalog/          model, service and installer catalogs
compose/          Docker Compose stacks for stateful services
packages/         curriculum importer, JSON schemas, shared UI
tests/            the no-gap gate
docs/adr/         architecture decision records
```

## Licence

Apache-2.0. Model weights are **not** redistributed; Studio downloads them from
their authoritative sources after presenting the licence to you.
