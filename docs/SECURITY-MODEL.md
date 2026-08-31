# Security model

## Principles
1. **One process seam.** Every subprocess in the product is created by
   `studio_platform::process::run`, which takes an absolute allowlisted binary
   and an argv array. There is no shell interpolation anywhere; `&&` in an
   argument is data. Enforced mechanically by `tests/security-lint.test.mjs`.
2. **Typed commands only** (ADR 0002). The UI, lab recipes and Ask Studio can
   name a command variant with typed arguments; none of them can supply a
   command string. Unknown binaries, non-official URLs, non-https git remotes
   and path traversal are refused at the boundary with typed errors.
3. **Loopback by default** (ADR 0009). The daemon and every compose service
   bind 127.0.0.1. The compose files are lint-checked for it.
4. **Secrets in the Keychain.** Via Apple's `security` CLI; values cross to
   Apple's signed binary and never touch SQLite, logs, or exports. The
   `Redacted` wrapper masks Debug/Display/Serialize.
5. **Signed recipes.** Lab manifests carry a canonical SHA-256; the engine
   refuses tampered or source-drifted recipes (verified by tests).
6. **Evidence-gated completion** (ADR 0006). Exit 0 is not completion.
7. **No admin capture.** Studio never asks for, captures, or logs an
   administrator password; privileged installs go through the vendor's own
   installer and macOS's normal prompts.

## Prompt injection posture
Ask Studio's model narration is generated *from* Studio's own grounded answer,
never from retrieved third-party content, and the model has no tool or shell
access — the worst a hostile prompt can achieve is a wrong sentence, clearly
labelled as model narration. Curriculum HTML is rendered from the vendored,
hash-verified sources only.

## Reporting
Open a GitHub security advisory or email the maintainer. Please do not open
public issues for exploitable problems.
