# Threat model (V1)

| # | Threat | Vector | Mitigation |
|---|---|---|---|
| 1 | Command injection | Frontend/recipe/assistant supplies a shell string | No shell path exists; typed registry + argv-only primitive + CI lint |
| 2 | Malicious lab recipe | Edited recipe runs a hostile action | Canonical SHA-256 integrity check; unknown handlers refused; source-hash drift refused |
| 3 | Path traversal | Workspace file APIs with `../` | `safe_rel`/`safe_join` refuse absolute paths and `..` components (tested) |
| 4 | Hostile installer URL | "Open installer" pointed at attacker's DMG | Closed allowlist of official vendor URLs; anything else refused |
| 5 | Secret exfiltration | Keys in logs/exports/state | Keychain-only storage; Redacted wrapper; exports built from tables that cannot contain secrets |
| 6 | LAN exposure | Services reachable from other machines | Loopback bindings everywhere; compose lint test; LAN exposure requires explicit future opt-in with auth |
| 7 | Prompt injection → execution | Hostile text steers the assistant | Assistant has no execution capability; proposals are typed previews the user actions |
| 8 | Supply chain (curriculum) | Tampered vendored HTML | SHA256SUMS checked in CI and at import; script content never evaluated |
| 9 | Supply chain (deps) | Malicious crate/npm update | Curriculum toolchain has zero deps; Rust deps pinned by lockfile; SBOM at release |
| 10 | False completion | Marking labs done without work | Completion contract: steps accounted + validators + evidence + acknowledgement |

Out of scope for V1: multi-user isolation on one machine, malicious local root,
and physical access.
