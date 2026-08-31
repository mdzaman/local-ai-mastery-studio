# Getting started (macOS)

## What you need
- macOS 12+ on Apple Silicon (recommended) or Intel (supported, slower inference).
- ~10 GB free disk for the toolchain and first models; more for later phases.

## From source (today's path)
```bash
git clone https://github.com/mdzaman/local-ai-mastery-studio
cd local-ai-mastery-studio
npm run gate          # verify the curriculum coverage gate (no install needed)
cargo build --workspace
./target/debug/aimasteryd &            # API + dashboard on http://127.0.0.1:4640
./target/debug/aimastery doctor       # component health from the terminal
./target/debug/studio-desktop         # native desktop window (spawns the daemon)
```

The dashboard guides everything else: Setup & Doctor walks Docker, Ollama,
LM Studio and uv from "not detected" through guided install to verified, and
every command is shown before it runs.

## First-run flow
1. Open **Setup & Doctor**. Components show one of nine states.
2. For anything missing, **Install** shows the official steps and opens the
   vendor's page — Studio never bypasses Gatekeeper or pipes scripts to a shell.
3. Press **Verify** after installing: Docker runs a real container battery
   (hello-world, bind mount, port map, architecture); Ollama downloads a 0.4 GB
   smoke model and runs a real generation.
4. Open **Tracks**, pick a day, **Prepare workspace** (creates an isolated
   uv Python env), and work the steps. Completion requires evidence, not
   just exit 0.

## Importing your browser progress
If you used the original HTML curriculum pages: in the browser console on each
page, run `copy(localStorage.getItem("mastery-genai-systems-engineering-v1"))`
(and the `ai-architecture` twin), then paste into Settings → Import browser
progress. Days become `complete` with no fidelity claim; notes come across.

## Uninstall
- App state: `~/Library/Application Support/LocalAIMasteryStudio` — delete it.
- Workspaces live inside that directory; export anything you want to keep first.
- Models belong to their runtimes: remove via `ollama rm <model>` or LM Studio.
- The compose stacks: `docker compose -f compose/core-services.yml down -v`.
Studio itself is a single .app (drag to Trash) plus the two CLIs.
