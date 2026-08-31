# Governance

Local AI Mastery Studio is maintained by Mohammad Zaman (@mdzaman) as BDFL
while the project bootstraps. Decisions that constrain future work are recorded
as ADRs in `docs/adr/`; disagreement is argued against the ADR, not the person.

- **Merging**: green CI (curriculum gate + Rust suite) is necessary, never
  sufficient — a change that weakens a gate needs an ADR, not just passing tests.
- **Curriculum changes**: the vendored HTML sources are canonical. Content
  changes land as new source versions with updated SHA256SUMS; the importer,
  recipes and coverage report regenerate from them in the same PR.
- **Security reports**: private advisory first (see SECURITY-MODEL.md).
- **Graduation**: when there are three regular contributors, this document is
  replaced by a maintainers council with per-area ownership (curriculum,
  engine, providers, platforms).
