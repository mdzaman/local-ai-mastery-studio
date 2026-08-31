# Architecture overview

```
┌────────────────────────── macOS app bundle (26 MB) ──────────────────────────┐
│  studio-desktop (Tauri 2 shell)                                              │
│    · spawns + supervises aimasteryd (STUDIO_SUPERVISED watchdog both ways)   │
│    · native window onto the daemon's loopback UI — no IPC surface of its own │
└──────────────────────────────────────────────────────────────────────────────┘
                       │ http://127.0.0.1:<broker port>
┌──────────────────────▼───────────────────────────────────────────────────────┐
│  aimasteryd (axum)                                                           │
│   REST: doctor · curriculum · progress/notes/evidence · labs · runs · stacks │
│         models · jupyter · audit · posture · ask                             │
│   WS:   workspace terminal (ADR 0011)                                        │
│   serves packages/web-ui/dist (React dashboard)                              │
└───────┬──────────────────────────────┬───────────────────────────────────────┘
        │                              │
┌───────▼──────────────┐   ┌───────────▼──────────────────────────────────────┐
│ studio-core          │   │ studio-providers                                 │
│  SQLite state (WAL,  │   │  ComponentProvider: docker, ollama, lmstudio,    │
│  migrations+backup)  │   │  uv, xcode-clt, git, brew, node, rust, python    │
│  port broker         │   │  modelfit (hardware-fit arithmetic)              │
│  typed StudioCommand │   └───────────┬──────────────────────────────────────┘
│  lab engine (recipes,│               │
│  lifecycle, evidence)│   ┌───────────▼──────────────────────────────────────┐
└───────┬──────────────┘   │ host runtimes (Metal): Ollama · LM Studio        │
        │                  │ Docker Compose (loopback): Postgres+pgvector,    │
┌───────▼──────────────┐   │  Redis, Qdrant, MinIO, OTel, Phoenix             │
│ studio-platform      │   └──────────────────────────────────────────────────┘
│  traits + macOS impl │
│  (sysctl, Keychain,  │   curriculum/  vendored HTML → generated manifest
│  paths); linux/win   │   labs/        180 sealed recipes + curated templates
│  compile-level stubs │   tests/       no-gap gate · schema · security lint
└──────────────────────┘
```

Data flow rules: the webview and CLI speak HTTP to the daemon; the daemon calls
core; only `studio_platform::process::run` creates processes (argv-only,
allowlisted binaries); recipes and the assistant can *name* typed commands but
never supply strings. Full rationale: ADRs 0001–0011.
