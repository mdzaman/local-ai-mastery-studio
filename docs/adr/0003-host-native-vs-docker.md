# ADR 0003 — Host-native inference, Docker for stateful services

- Status: Accepted
- Date: 2026-08-30

## Context
Docker Desktop on macOS runs Linux containers in a VM with no Metal passthrough.
Running a local model inside that VM loses GPU acceleration and is often 5–20x
slower, while consuming double memory.

## Decision
Split the runtime by whether the component needs Mac hardware:

- **Host-native:** Ollama, LM Studio, llama.cpp, MLX / MLX-LM, Metal inference, and experimental vLLM-Metal / SGLang-Metal.
- **Docker Compose:** PostgreSQL, Redis, Qdrant, MinIO, Temporal, the OpenTelemetry Collector, Langfuse, Phoenix, Jupyter services, mock identity and sandbox business systems.

## Consequences
- "Local in Docker" means the *supporting stack* is containerised and disposable, while model execution stays fast. This is stated plainly in onboarding so the split is not surprising.
- The provider abstraction must handle two lifecycle shapes (host process vs. compose service) behind one interface.
- Docker becomes optional for a meaningful subset of early days, so a learner without Docker is not hard-blocked on Day 1.
