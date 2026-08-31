# Roadmap

## V1 — macOS (current)
Everything in the release gates: full curriculum coverage, Setup & Doctor for
Docker/Ollama/LM Studio/uv, lab engine with evidence-gated completion, model
catalog with hardware-fit, dashboard, signed+notarized DMG.

## V2 — Linux
- Implement `LinuxInventory` (/proc, lsblk), `LinuxSecrets` (Secret Service
  D-Bus API), path layout (XDG) — the traits and compile-level stubs already
  ship and are CI-checked on ubuntu-24.04.
- CUDA/ROCm-aware model-fit arithmetic (dedicated VRAM differs from unified
  memory: the 65%-usable rule becomes a VRAM + RAM split).
- AppImage + .deb packaging; systemd user unit for aimasteryd.

## V3 — Windows
- `WindowsInventory` (WMI), Credential Manager secrets, WSL2-aware Docker
  detection (Docker Desktop's Windows backend), MSIX packaging.
- Model runtimes: Ollama Windows, LM Studio Windows; llama.cpp Vulkan.

## Post-V1 product work
- Service manager UI for the compose stacks (start/stop/logs per service).
- JupyterLab integration in the Lab Workspace.
- Monaco editor + xterm.js panes (currently file API + transcripts).
- Langfuse + Temporal stacks; security testbench labs (Phase 5 days).
- Lab recipe signing with a maintainer key (integrity hash today).
