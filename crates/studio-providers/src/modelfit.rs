//! Hardware-fit calculation for the model catalog.
//!
//! Answers, before any download starts: will this model realistically run on
//! this machine? (Release gate: "the Kimi workflow never claims false
//! compatibility".) Estimates are deliberately conservative and every verdict
//! carries its arithmetic so the UI can show the reasoning.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSpec {
    pub family: String,
    pub model: String,
    pub source: String,
    pub license: String,
    pub parameters_b: f64,
    /// Active parameters for MoE models (what actually computes per token).
    pub active_parameters_b: Option<f64>,
    pub quantization: String,
    /// Bits per weight for the chosen quantization.
    pub bits_per_weight: f64,
    pub download_bytes: u64,
    pub context_length: u32,
    pub compatible_runtimes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FitVerdict {
    /// Comfortable headroom; recommended.
    RunsWell,
    /// Fits, but with little headroom — expect slowness and memory pressure.
    Tight,
    /// Weights alone exceed usable memory: will not run. Blocked by default.
    DoesNotFit,
    /// Insufficient free disk for the download.
    InsufficientDisk,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FitReport {
    pub verdict: FitVerdict,
    pub estimated_weights_bytes: u64,
    pub estimated_runtime_bytes: u64,
    pub usable_memory_bytes: u64,
    pub free_disk_bytes: u64,
    pub explanation: String,
    /// A smaller quantization/model suggestion when the verdict blocks.
    pub suggestion: Option<String>,
}

/// Fraction of total unified memory a well-behaved local model may claim.
/// macOS wires GPU allocations from the same pool; leaving ~35% for the OS,
/// the browser and Studio itself is the difference between "runs" and "swaps".
const USABLE_FRACTION: f64 = 0.65;
/// KV-cache + activations overhead on top of weights, conservative.
const RUNTIME_OVERHEAD: f64 = 1.25;

pub fn estimate_weights_bytes(spec: &ModelSpec) -> u64 {
    (spec.parameters_b * 1e9 * spec.bits_per_weight / 8.0) as u64
}

pub fn fit(spec: &ModelSpec, total_memory_bytes: u64, free_disk_bytes: u64) -> FitReport {
    let weights = estimate_weights_bytes(spec);
    let runtime = (weights as f64 * RUNTIME_OVERHEAD) as u64;
    let usable = (total_memory_bytes as f64 * USABLE_FRACTION) as u64;

    let gb = |b: u64| format!("{:.1} GB", b as f64 / 1e9);

    if spec.download_bytes.max(weights) > free_disk_bytes {
        return FitReport {
            verdict: FitVerdict::InsufficientDisk,
            estimated_weights_bytes: weights,
            estimated_runtime_bytes: runtime,
            usable_memory_bytes: usable,
            free_disk_bytes,
            explanation: format!(
                "Download needs {} but only {} of disk is free.",
                gb(spec.download_bytes),
                gb(free_disk_bytes)
            ),
            suggestion: Some("Free disk space, or choose a smaller quantization.".into()),
        };
    }

    let verdict = if runtime <= (usable as f64 * 0.75) as u64 {
        FitVerdict::RunsWell
    } else if runtime <= usable {
        FitVerdict::Tight
    } else {
        FitVerdict::DoesNotFit
    };

    let explanation =
        format!(
        "{} ({} @ {}): weights ≈ {}, runtime ≈ {} (weights × {:.2} for KV cache and activations). \
         Usable memory on this machine ≈ {} ({}% of {} total). Verdict: {:?}.",
        spec.model, spec.parameters_b, spec.quantization,
        gb(weights), gb(runtime), RUNTIME_OVERHEAD,
        gb(usable), (USABLE_FRACTION * 100.0) as u32, gb(total_memory_bytes), verdict
    );

    let suggestion = match verdict {
        FitVerdict::DoesNotFit | FitVerdict::Tight => Some(
            "Choose a smaller parameter count or a lower-bit quantization; Studio's catalog lists verified alternatives.".into(),
        ),
        _ => None,
    };

    FitReport {
        verdict,
        estimated_weights_bytes: weights,
        estimated_runtime_bytes: runtime,
        usable_memory_bytes: usable,
        free_disk_bytes,
        explanation,
        suggestion,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(params_b: f64, bits: f64, dl_gb: f64) -> ModelSpec {
        ModelSpec {
            family: "test".into(),
            model: format!("test-{params_b}b"),
            source: "hf".into(),
            license: "apache-2.0".into(),
            parameters_b: params_b,
            active_parameters_b: None,
            quantization: format!("q{bits}"),
            bits_per_weight: bits,
            download_bytes: (dl_gb * 1e9) as u64,
            context_length: 8192,
            compatible_runtimes: vec!["ollama".into()],
        }
    }

    const GB: u64 = 1_000_000_000;

    #[test]
    fn small_model_runs_well_on_24gb() {
        let r = fit(&spec(0.5, 4.5, 0.4), 24 * GB, 200 * GB);
        assert_eq!(r.verdict, FitVerdict::RunsWell);
    }

    #[test]
    fn kimi_k2_does_not_fit_on_24gb_and_is_blocked() {
        // Kimi K2: 1T total parameters. Even at 4 bits the weights are ~500 GB.
        let r = fit(&spec(1000.0, 4.0, 500.0), 24 * GB, 1000 * GB);
        assert_eq!(r.verdict, FitVerdict::DoesNotFit);
        assert!(
            r.suggestion.is_some(),
            "a blocked model must offer an alternative"
        );
        assert!(r.explanation.contains("Verdict"));
    }

    #[test]
    fn disk_check_precedes_memory_check() {
        let r = fit(&spec(7.0, 4.5, 4.5), 24 * GB, 2 * GB);
        assert_eq!(r.verdict, FitVerdict::InsufficientDisk);
    }

    #[test]
    fn tight_fit_is_named_not_hidden() {
        // ~30B at 4.5 bits ≈ 16.9GB weights ≈ 21GB runtime vs 15.6GB usable → does not fit on 24GB.
        let r = fit(&spec(30.0, 4.5, 18.0), 24 * GB, 200 * GB);
        assert_eq!(r.verdict, FitVerdict::DoesNotFit);
        // 14B at 4.5 bits ≈ 7.9GB weights ≈ 9.8GB runtime vs 15.6GB usable → tight (>75%): actually 9.8 < 11.7 so RunsWell.
        let r = fit(&spec(14.0, 4.5, 9.0), 24 * GB, 200 * GB);
        assert_eq!(r.verdict, FitVerdict::RunsWell);
        // 18B at 4.5 bits ≈ 10.1GB weights ≈ 12.7GB runtime → between 75% and 100% of usable → Tight.
        let r = fit(&spec(18.0, 4.5, 11.0), 24 * GB, 200 * GB);
        assert_eq!(r.verdict, FitVerdict::Tight);
    }
}
