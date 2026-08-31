# Local AI Mastery Studio — Master Build Prompt

Canonical, version-controlled copy of the build brief. This is input #1 of the
four canonical inputs; the two HTML curricula are inputs #3 and #4 and live in
`curriculum/sources/`. Input #2, the curriculum manifest, is **generated** by
`packages/curriculum-importer` — it is an output of Milestone 0, not a
hand-authored input, and is therefore never trusted without the source-hash
verification in `tests/curriculum-coverage.test.mjs`.

## Mission

An enterprise-grade, local-first, open-source desktop application that lets one
person install, configure, verify, run, observe, validate, stop, repair, reset
and complete every lab and capstone in both 90-day curricula from one dashboard.

Platform order: **macOS → Linux → Windows.** Apple Silicon primary; Intel Mac
supported with stated limits.

## Non-negotiable coverage

180 days across 2 tracks. Nothing may be silently omitted, merged away, or
marked complete without evidence. The authoritative counts, re-derived from the
HTML on every CI run, are in `docs/SOURCE-INVENTORY.md`.

Every source step maps to exactly one execution type: `automated`,
`guided_with_verification`, `interactive_workspace`, `reading_or_reference`,
`manual_external_with_evidence`.

## Architecture

Tauri 2 shell · React + TypeScript UI · shared Rust core · SQLite state ·
macOS Keychain secrets · Monaco editor · xterm.js terminals · JupyterLab
notebooks · uv-managed Python · Docker Compose for stateful services ·
host-native runtimes for Metal-accelerated inference.

Ships as: the desktop app, the `aimastery` CLI, the optional `aimasteryd`
daemon, and a signed and notarised universal DMG with checksums, SBOM and
release notes.

Prohibited by construction: an Electron wrapper around shell scripts; executing
command strings received from the frontend; unrestricted shell access for any
model. See ADR 0001 and ADR 0002.

## Milestones

- **M0** — source inventory, manifest validation, ADRs, traceability matrix, executable coverage gate.
- **M1** — Tauri app, Rust core, CLI, SQLite migrations, platform adapter traits.
- **M2** — system inventory, Setup and Doctor, Docker/Ollama/LM Studio/Python checks, install guidance, health history.
- **M3** — import and render both tracks; progress, notes, export, import, reset; pathway and matrix; migrate browser-local state.
- **M4** — declarative lab engine; terminal, editor, notebook, services, logs, validators, evidence, cleanup, reset; one vertical-slice lab per capability family.
- **M5** — model management, service catalog, observability and evaluations, security testbench, Ask Studio.
- **M6** — all 180 days mapped and validated; zero-gap CI evidence; run all feasible automated labs.
- **M7** — security hardening, clean-Mac acceptance, sign and notarise, first GitHub release, Linux and Windows plans.

## Working rules

After each milestone: format, lint, unit tests, integration tests, curriculum
coverage tests, launch the app, exercise the milestone's user stories, repair
failures, update docs, commit a coherent checkpoint.

Do not mark TODO-only functionality as implemented. Do not use mocked health
checks for production acceptance. Do not skip a source requirement because the
local machine is constrained — use Full Fidelity, Scaled Local or Simulation and
record which one was used.

## Release gates (macOS V1)

All 180 days imported · every source step mapped · every build task has an
artefact definition · every capstone has end-to-end validation · Docker, Ollama
and LM Studio detection/guidance/verification/repair all work · model catalog
performs hardware-fit checks · the Kimi workflow never claims false
compatibility · labs run, stop, resume, reset and clean up · progress and notes
survive restart and upgrade · original browser progress imports · offline mode
works after caching · services bind loopback by default · secrets in Keychain ·
clean-Mac install test passes · DMG signed and notarised · release carries
checksums, SBOM and notes · Linux and Windows adapters compile · the no-gap
curriculum test passes.
