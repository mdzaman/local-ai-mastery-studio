//! `aimastery` — the command-line front over studio-core.
//!
//! Everything the desktop app can do to the machine goes through the same
//! typed command boundary; the CLI is a peer of the GUI, not a bypass.

use clap::{Parser, Subcommand};
use studio_core::curriculum::Manifest;
use studio_core::state::{ProgressState, StateStore};
use studio_providers::registry::{all_providers, provider};

#[derive(Parser)]
#[command(name = "aimastery", version, about = "Local AI Mastery Studio CLI")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
    /// Override the state directory (default: platform data dir).
    #[arg(long, global = true)]
    data_dir: Option<std::path::PathBuf>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Detect every managed component and print a status table.
    Doctor {
        /// Run the full verification battery instead of cheap detection.
        #[arg(long)]
        verify: bool,
        /// Check a single component (e.g. docker, ollama, lmstudio, uv).
        #[arg(long)]
        component: Option<String>,
        /// Emit JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// Print the hardware and OS inventory.
    Inventory {
        #[arg(long)]
        json: bool,
    },
    /// Curriculum statistics from the generated manifest.
    Curriculum {
        #[arg(long)]
        json: bool,
    },
    /// Show or set day progress.
    Progress {
        /// Day ID, e.g. genai-systems-engineering/d001
        day_id: Option<String>,
        /// New state: not_started|in_progress|blocked|complete|mastered
        #[arg(long)]
        set: Option<String>,
        /// Fidelity used: full|scaled|simulation
        #[arg(long)]
        fidelity: Option<String>,
    },
    /// Export learner state (progress, notes, evidence) to stdout as JSON.
    Export,
    /// Import learner state from a JSON file produced by `export` or by the
    /// original browser curriculum pages.
    Import { file: std::path::PathBuf },
    /// Show resolved service ports.
    Ports,
    /// Curated model catalog with this machine's fit verdict per model.
    Models,
    /// Ask Studio from the terminal (grounded local answers).
    Ask {
        /// The question, e.g. "which model fits this machine?"
        question: Vec<String>,
        /// Optional context: a day ID or component ID.
        #[arg(long)]
        context: Option<String>,
    },
}

fn manifest_path() -> std::path::PathBuf {
    // Installed layout: alongside the binary. Dev layout: repo root.
    let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../curriculum/manifests/curriculum.manifest.json");
    if repo.exists() {
        return repo;
    }
    std::path::PathBuf::from("curriculum/manifests/curriculum.manifest.json")
}

fn open_store(data_dir: &Option<std::path::PathBuf>) -> anyhow::Result<StateStore> {
    let adapter = studio_platform::current_adapter();
    let dir = data_dir
        .clone()
        .unwrap_or_else(|| adapter.paths().data_dir());
    StateStore::open(&dir.join("studio.db"))
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Cmd::Doctor {
            verify,
            component,
            json,
        } => {
            let providers = match &component {
                Some(id) => {
                    vec![provider(id).ok_or_else(|| anyhow::anyhow!("unknown component {id:?}"))?]
                }
                None => all_providers(),
            };
            let store = open_store(&cli.data_dir).ok();
            let mut reports = Vec::new();
            for p in providers {
                let r = if verify { p.verify() } else { p.detect() };
                if let Some(s) = &store {
                    let _ = s.record_health(
                        &r.component_id,
                        r.status.as_str(),
                        &serde_json::json!({"version": r.version, "checks": r.checks.len()}),
                    );
                }
                reports.push(r);
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&reports)?);
            } else {
                println!(
                    "{:<14} {:<26} {:<10} CHECKS",
                    "COMPONENT", "STATUS", "VERSION"
                );
                for r in &reports {
                    let failed = r.checks.iter().filter(|c| !c.passed).count();
                    println!(
                        "{:<14} {:<26} {:<10} {} ok{}",
                        r.component_id,
                        r.status.as_str(),
                        r.version
                            .as_deref()
                            .map(|v| v.split_whitespace().last().unwrap_or(v))
                            .unwrap_or("-"),
                        r.checks.iter().filter(|c| c.passed).count(),
                        if failed > 0 {
                            format!(", {failed} FAILED")
                        } else {
                            String::new()
                        }
                    );
                    if verify || failed > 0 {
                        for c in &r.checks {
                            println!(
                                "    [{}] {:<38} {}",
                                if c.passed { "ok" } else { "!!" },
                                c.title,
                                c.detail.lines().next().unwrap_or("")
                            );
                        }
                    }
                }
            }
        }
        Cmd::Inventory { json } => {
            let adapter = studio_platform::current_adapter();
            let snap = adapter.inventory().snapshot()?;
            if json {
                println!("{}", serde_json::to_string_pretty(&snap)?);
            } else {
                let gb = |b: u64| format!("{:.1} GB", b as f64 / 1e9);
                println!(
                    "{} — {} {} ({})",
                    snap.hardware.chip,
                    snap.os.name,
                    snap.os.version,
                    snap.os.build.as_deref().unwrap_or("")
                );
                println!(
                    "cpus: {}   memory: {} total, {} available",
                    snap.hardware.logical_cpus,
                    gb(snap.hardware.total_memory_bytes),
                    gb(snap.hardware.available_memory_bytes)
                );
                println!(
                    "disk: {} total, {} available",
                    gb(snap.hardware.total_disk_bytes),
                    gb(snap.hardware.available_disk_bytes)
                );
                if let Some(r) = snap.hardware.rosetta_translated {
                    println!("rosetta-translated process: {}", r);
                }
            }
        }
        Cmd::Curriculum { json } => {
            let m = Manifest::load(&manifest_path())?;
            if json {
                println!("{}", serde_json::to_string_pretty(&m.totals)?);
            } else {
                println!("{} — manifest {}", m.product, &m.manifest_hash[..16]);
                for t in &m.tracks {
                    let caps = t.days.iter().filter(|d| d.is_capstone).count();
                    println!(
                        "  {:<28} {} days, {} phases, {} capstones",
                        t.track_id,
                        t.days.len(),
                        t.phases.len(),
                        caps
                    );
                }
                println!("  total days: {}", m.total_days());
            }
        }
        Cmd::Progress {
            day_id,
            set,
            fidelity,
        } => {
            let store = open_store(&cli.data_dir)?;
            match (day_id, set) {
                (Some(day), Some(state)) => {
                    let m = Manifest::load(&manifest_path())?;
                    anyhow::ensure!(m.day(&day).is_some(), "unknown day ID {day:?}");
                    let st = ProgressState::parse(&state)
                        .ok_or_else(|| anyhow::anyhow!("invalid state {state:?}"))?;
                    store.set_progress(&day, &st, fidelity.as_deref())?;
                    println!(
                        "{} -> {}{}",
                        day,
                        state,
                        fidelity.map(|f| format!(" ({f})")).unwrap_or_default()
                    );
                }
                (Some(day), None) => match store.get_progress(&day)? {
                    Some(p) => println!(
                        "{} {} {}",
                        p.day_id,
                        p.state.as_str(),
                        p.fidelity.unwrap_or_default()
                    ),
                    None => println!("{day} not_started"),
                },
                (None, _) => {
                    let all = store.all_progress()?;
                    let m = Manifest::load(&manifest_path())?;
                    let total = m.total_days();
                    let done = all
                        .iter()
                        .filter(|p| {
                            matches!(p.state, ProgressState::Complete | ProgressState::Mastered)
                        })
                        .count();
                    println!("{done}/{total} days complete or mastered");
                    for p in all {
                        println!(
                            "  {} {} {}",
                            p.day_id,
                            p.state.as_str(),
                            p.fidelity.unwrap_or_default()
                        );
                    }
                }
            }
        }
        Cmd::Export => {
            let store = open_store(&cli.data_dir)?;
            println!("{}", serde_json::to_string_pretty(&store.export()?)?);
        }
        Cmd::Import { file } => {
            let store = open_store(&cli.data_dir)?;
            let doc: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file)?)?;
            let n = store.import(&doc)?;
            println!("imported {n} records");
        }
        Cmd::Models => {
            let m = Manifest::load(&manifest_path())?; // curriculum not needed; ensures repo layout
            let _ = m;
            let adapter = studio_platform::current_adapter();
            let snap = adapter.inventory().snapshot()?;
            let cat: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../catalog/models.json"),
            )?)?;
            println!("{:<26} {:<10} {:<20} FIT", "MODEL", "PARAMS", "LICENSE");
            for fam in cat["families"].as_array().unwrap_or(&vec![]) {
                for mm in fam["models"].as_array().unwrap_or(&vec![]) {
                    if let Ok(spec) =
                        serde_json::from_value::<studio_providers::modelfit::ModelSpec>(mm.clone())
                    {
                        let fit = studio_providers::modelfit::fit(
                            &spec,
                            snap.hardware.total_memory_bytes,
                            snap.hardware.available_disk_bytes,
                        );
                        println!(
                            "{:<26} {:<10} {:<20} {:?}",
                            spec.model,
                            format!("{}B", spec.parameters_b),
                            spec.license.chars().take(19).collect::<String>(),
                            fit.verdict
                        );
                    }
                }
            }
        }
        Cmd::Ask { question, context } => {
            // The CLI reuses the daemon when it runs; otherwise answers the
            // machine-fit intent locally (the most common terminal question).
            let q = question.join(" ");
            let _ = context;
            let adapter = studio_platform::current_adapter();
            let snap = adapter.inventory().snapshot()?;
            let gb = snap.hardware.total_memory_bytes as f64 / 1e9;
            println!("{} — {:.0} GB unified memory.", snap.hardware.chip, gb);
            if q.to_lowercase().contains("model") {
                println!("Rule of thumb: weights ≈ params × bits/8, runtime ≈ weights × 1.25, ~65% of memory usable.");
                println!(
                    "Run `aimastery models` for per-model verdicts, or use the Models screen."
                );
            } else {
                println!("Ask Studio's full grounding lives in the app; from the terminal try `aimastery doctor`, `aimastery models`, `aimastery progress`.");
            }
        }
        Cmd::Ports => {
            let store = open_store(&cli.data_dir)?;
            println!("{:<22} {:<7} NOTE", "SERVICE", "PORT");
            for policy in studio_core::ports::default_policies() {
                let r = studio_core::ports::resolve(&store, &policy)?;
                println!(
                    "{:<22} {:<7} {}",
                    r.service_id,
                    r.port,
                    if r.is_preferred {
                        "preferred"
                    } else {
                        "conflict-resolved"
                    }
                );
            }
        }
    }
    Ok(())
}
