# Support matrix

| Platform | Status | Inference | Services | Notes |
|---|---|---|---|---|
| macOS 12+ Apple Silicon | **V1 target** | Host-native (Metal) via Ollama / LM Studio / llama.cpp / MLX | Docker Compose | Primary; all release gates run here |
| macOS 12+ Intel | Supported, limited | CPU-only for most runtimes; expect 5-20x slower generation; ≤7B models recommended | Docker Compose | Fit calculator accounts for the slower profile |
| Linux (x86_64/arm64) | V2 — compile-level today | planned: CUDA/ROCm aware | native or Docker | `cargo test -p studio-platform -p studio-core` runs in CI on ubuntu |
| Windows 11 | V3 — compile-level today | planned | Docker Desktop/WSL2 | adapter stubs ship now |

| Component | Minimum verified | Notes |
|---|---|---|
| Docker Desktop | 27+ | verify battery: daemon, compose v2, hello-world, bind mount, port map, arch |
| Ollama | 0.5+ | verify battery includes a real generation |
| LM Studio | 0.3+ | server on 127.0.0.1:1234; generation check needs a loaded model |
| uv | 0.5+ | per-lab Python 3.12 envs |
| Node (for the curriculum gate) | 20.11+ | zero-dependency toolchain |
| Rust | 1.85+ | workspace builds |
