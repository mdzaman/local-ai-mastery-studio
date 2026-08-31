# Privacy model

**Everything stays on your machine.** Studio has no telemetry, no analytics, no
account, no phone-home. The only network traffic Studio initiates:

| Traffic | When | Where |
|---|---|---|
| Model downloads | you click Install on a model | the model's authoritative source (Ollama registry / Hugging Face) |
| Container images | first stack start / Docker verify | Docker Hub |
| Python packages | workspace env creation, JupyterLab | PyPI via uv |
| Official installer pages | you click Learn/Install | the vendor's own site, in your browser |
| Curriculum readings/videos | you click a resource link | the primary source, in your browser |

What Studio stores locally (`~/Library/Application Support/LocalAIMasteryStudio`):
progress, notes, evidence transcripts, health history, audit log, port leases,
lab workspaces. Export gives you all of it as one JSON; delete the directory
and it is gone.

What never leaves the Keychain: generated service passwords. What is never
recorded anywhere: terminal keystrokes (the audit log records that a terminal
opened and for how long — not what you typed), administrator passwords (never
requested, never seen).

Ask Studio runs entirely against local data and, when you have a local model
running, narrates via that local model. No question you ask ever leaves the
machine.
