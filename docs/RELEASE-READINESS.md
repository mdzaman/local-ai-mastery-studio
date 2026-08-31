# V1 release-gate status

Assessed live on Apple M4 Pro / macOS 26.6, 2026-08-30. "Verified" means
exercised on real hardware in this tree, not asserted.

| Gate | Status | Evidence |
|---|---|---|
| All 180 curriculum days imported | ✅ verified | no-gap gate: 4,222 rows, 0 gaps; CI re-derives from HTML |
| Every source step mapped | ✅ verified | 900/900 typed; 842 score / 45 precedence / 13 curated |
| Every build task has an artifact definition | ✅ verified | v-build-artifact validator in all 180 recipes |
| Every capstone has end-to-end validation | ✅ defined, engine-enforced | v-capstone-e2e validators (12); full capstone *content* runs are learner work by design |
| Docker detect/guide/verify/repair | ✅ verified | 9-check battery all-pass live (daemon, compose, hello-world, bind mount, port map, arch, resources, cleanup) |
| Ollama detect/guide/verify/repair | ✅ verified | battery incl. real generation ("STUDIO OK", 159 ms) |
| LM Studio detect/guide/verify | ✅ verified to its honest state | app absent on test Mac → reported `installed_but_stopped` with lms CLI found; generation check requires a loaded model |
| Model catalog hardware-fit checks | ✅ verified | fit API blocks Kimi-K2 on 24 GB with arithmetic shown |
| Kimi workflow never claims false compatibility | ✅ verified | catalog marks K2 `does_not_fit_consumer_hardware`; fit verdicts computed per machine |
| Labs run/stop/resume/reset/clean | ✅ verified | lifecycle live E2E ×3 (genai d001 scaled; arch d003 + genai d032 FULL fidelity); UI-driven run verified incl. 409 surfacing; run-resume via GET runs |
| Service catalog manage/verify | ✅ verified | core-services up via API: Keychain-generated secrets → psql auth on Postgres16+pgvector; logs; teardown |
| Workspace terminal | ✅ verified | ADR 0011 PTY: user's own shell, venv on PATH, live WS roundtrip |
| JupyterLab per workspace | ✅ verified | token-authed on broker port; 403 unauthed; lifecycle tracked |
| Model pulls gated by license + fit + smoke test | ✅ verified | 428 without license; Kimi-K2 blocked; installed only after real generation |
| Progress and notes survive restart and upgrade | ✅ verified | SQLite WAL + migration backups + downgrade guard (tested) |
| Original browser progress imports | ✅ verified | localStorage doc → 3 records live |
| Offline mode after caching | ✅ by construction | all assets local; only model downloads and external readings need network |
| Loopback by default | ✅ verified + linted | daemon binds 127.0.0.1; compose lint test |
| Secrets in Keychain | ✅ implemented | `security` CLI store; Redacted wrapper; compose refuses without Studio-supplied secrets |
| Clean-Mac installation test | ⚠️ partial | bundled .app verified with a clean data dir on this Mac; a truly clean macOS VM run is outstanding |
| DMG signed and notarized | ❌ blocked on credentials | requires the maintainer's Apple Developer ID; process documented and scripted in RELEASE-PROCESS.md; unsigned .app builds and runs |
| GitHub release with checksums/SBOM/notes | ⏳ ready to publish | dependency inventories generated; publish is a maintainer action |
| Linux + Windows compile-level adapters | ✅ verified | adapters compile; Linux path CI-checked on ubuntu-24.04 |
| No-gap curriculum test passes | ✅ verified | 21 Node tests + 26 Rust tests green |

## Honest limitations
- **Full-fidelity lab content**: the engine executes any day and ships honest
  failing templates; hand-tuned Full-Fidelity scripts exist for the vertical
  slice (GenAI Day 1). The remaining days run through the same five handlers
  with learner-authored code — which is what the curriculum intends ("build it
  yourself") — but Studio does not pretend to auto-complete them.
- **Editor/terminal panes**: shipped via CodeMirror + xterm.js in the Day
  Workspace (Monaco swapped for CodeMirror: same job, 10x lighter, no CDN).
- **Repair actions**: Verify identifies the failing layer with commands shown;
  automated Repair flows beyond restart guidance are post-V1.
- **Full-fidelity curated scripts**: shipped for the two vertical-slice days;
  remaining days scaffold honest failing templates by design (the curriculum's
  point is that the learner writes them). The template mechanism
  (labs/templates/) is how curated days accrete.
