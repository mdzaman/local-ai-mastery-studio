# Provider authoring guide

A provider manages one component (runtime, tool, or service). Implement
`studio_providers::ComponentProvider`:

- `detect()` — cheap, read-only, must never mutate the machine. Return one of
  the nine `ComponentStatus` states with per-check details and command previews.
- `verify()` — the full battery. May create scratch resources; must clean up.
  Every check carries the exact command preview shown to the user.
- Install guidance points at the **official vendor URL** (add it to
  `OFFICIAL_URLS` in studio-core) and may include a package-manager command
  preview — which Studio displays but never auto-executes.

Rules:
- All process execution through `studio_platform::process::run` with an
  allowlisted absolute binary (`binary_allowlist` in studio-core). The security
  lint fails CI if you spawn processes any other way.
- HTTP probes go to loopback endpoints only.
- Register in `studio_providers::registry::all_providers()` — the doctor, CLI
  and daemon pick it up from there; health history is recorded automatically.
