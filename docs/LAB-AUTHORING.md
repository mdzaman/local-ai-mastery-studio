# Lab authoring guide

Labs are data (ADR 0004). You never write a UI screen; you produce a recipe the
engine interprets.

## The pipeline
1. Curriculum days come from the verified manifest — recipes are *generated*
   (`node packages/curriculum-importer/src/generate-recipes.mjs`), one per day,
   mapping each source step to a typed action by its execution type.
2. To specialise a day beyond the generated default (custom scripts, extra
   validators, service requirements), edit the generator's rules — not the
   generated JSON. The integrity hash makes hand-edits fail loudly.
3. `cargo test -p studio-core --test recipe_integration` must stay green: it
   loads all 180 recipes, re-verifies integrity byte-for-byte, checks
   one-to-one step coverage and source-hash freshness.

## Handler vocabulary
| Handler | For steps typed | Runner behaviour | Evidence captured |
|---|---|---|---|
| `workspace_exec` | automated | `uv run <script>` in the day's workspace; template scripts fail until implemented | command transcript |
| `guided_verify` | guided_with_verification | probes the day's required components | post-state probe |
| `author_artifact` | interactive_workspace | writes learner content into `artifacts/` | authored artifact + sha256 |
| `acknowledge_reading` | reading_or_reference | requires naming the source consulted | acknowledgement with source ref |
| `collect_external_evidence` | manual_external_with_evidence | requires a URL/reference | user-supplied link |

## Invariants the engine enforces
- Every source step maps to ≥1 existing action (`verify_coverage`).
- The recipe's `sourceHash` must equal the manifest day's hash (`verify_source`) — a curriculum edit forces recipe re-review.
- Completion needs: all steps accounted + all validators passed + evidence + user acknowledgement (`LabRun::advance`).
- Fidelity is recorded per run and surfaces everywhere progress does.
