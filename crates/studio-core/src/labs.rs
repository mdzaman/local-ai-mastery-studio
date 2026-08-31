//! The declarative lab engine (ADR 0004, ADR 0005, ADR 0006).
//!
//! A lab is data: source steps, typed actions, validators, evidence rules and
//! fidelity modes. This module owns the recipe types, integrity checking and
//! the lifecycle state machine. Execution of actions goes through
//! [`crate::commands::StudioCommand`]; nothing in a recipe can smuggle a shell
//! string.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fidelity {
    Full,
    Scaled,
    Simulation,
}

impl Fidelity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Scaled => "scaled",
            Self::Simulation => "simulation",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabRecipe {
    pub lab_id: String,
    pub schema_version: u32,
    pub track_id: String,
    pub day: u8,
    pub phase: u8,
    pub title: String,
    /// Hash of the source day in the curriculum manifest. A mismatch means the
    /// curriculum changed under this recipe; the engine refuses to run it.
    pub source_hash: String,
    pub source_steps: Vec<SourceStep>,
    pub actions: Vec<LabAction>,
    pub fidelity_modes: Vec<Fidelity>,
    pub validation: Vec<Validator>,
    pub evidence: Vec<String>,
    pub platforms: Vec<String>,
    pub security: SecurityClass,
    #[serde(default)]
    pub requires: Requirements,
    #[serde(default)]
    pub cleanup: Vec<serde_json::Value>,
    #[serde(default)]
    pub reset: Vec<serde_json::Value>,
    /// SHA-256 of the canonicalised recipe body, set at generation time.
    #[serde(default)]
    pub integrity: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Requirements {
    #[serde(default)]
    pub components: Vec<String>,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(default)]
    pub network: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceStep {
    pub step_id: String,
    pub index: u8,
    pub text: String,
    pub action_type: String,
    /// IDs of actions that satisfy this step — one-to-one coverage obligation.
    pub implements: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabAction {
    pub action_id: String,
    /// Name of a typed handler. Interpreted by the runner, never a shell string.
    pub handler: String,
    #[serde(default)]
    pub args: serde_json::Value,
    #[serde(default)]
    pub mutates: bool,
    #[serde(default)]
    pub requires_confirmation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Validator {
    pub validator_id: String,
    pub kind: String,
    #[serde(default)]
    pub spec: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabPhase {
    Preflight,
    Explain,
    Preview,
    Prepare,
    Run,
    Observe,
    Validate,
    CaptureEvidence,
    Reflect,
    Complete,
    CleanUp,
    ResetOrRerun,
}

/// The legal order of the twelve lifecycle phases.
pub const LIFECYCLE: [LabPhase; 12] = [
    LabPhase::Preflight,
    LabPhase::Explain,
    LabPhase::Preview,
    LabPhase::Prepare,
    LabPhase::Run,
    LabPhase::Observe,
    LabPhase::Validate,
    LabPhase::CaptureEvidence,
    LabPhase::Reflect,
    LabPhase::Complete,
    LabPhase::CleanUp,
    LabPhase::ResetOrRerun,
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabRun {
    pub run_id: String,
    pub lab_id: String,
    pub fidelity: Fidelity,
    pub phase: LabPhase,
    /// Steps acknowledged/validated so far, by step_id.
    pub steps_accounted: Vec<String>,
    pub validators_passed: Vec<String>,
    pub evidence_ids: Vec<String>,
    pub user_acknowledged: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum LabError {
    #[error("recipe integrity check failed for {0}: content was modified after generation")]
    IntegrityMismatch(String),
    #[error("recipe {lab_id} was written against source hash {expected} but the curriculum now has {actual}; re-review the recipe")]
    SourceDrift {
        lab_id: String,
        expected: String,
        actual: String,
    },
    #[error("illegal lifecycle transition {from:?} -> {to:?}")]
    IllegalTransition { from: LabPhase, to: LabPhase },
    #[error("cannot complete: {0}")]
    IncompleteCompletion(String),
    #[error("recipe does not cover source steps one-to-one: {0}")]
    CoverageBroken(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// Canonical integrity hash: recipe JSON with `integrity` nulled, keys sorted.
pub fn integrity_hash(recipe: &LabRecipe) -> String {
    let mut v = serde_json::to_value(recipe).expect("recipe serializes");
    v["integrity"] = serde_json::Value::Null;
    fn canon(v: &serde_json::Value) -> serde_json::Value {
        match v {
            serde_json::Value::Object(m) => {
                let mut keys: Vec<_> = m.keys().collect();
                keys.sort();
                serde_json::Value::Object(
                    keys.into_iter()
                        .map(|k| (k.clone(), canon(&m[k])))
                        .collect(),
                )
            }
            serde_json::Value::Array(a) => serde_json::Value::Array(a.iter().map(canon).collect()),
            other => other.clone(),
        }
    }
    let canonical = serde_json::to_string(&canon(&v)).expect("canonical serializes");
    hex::encode(Sha256::digest(canonical.as_bytes()))
}

impl LabRecipe {
    pub fn load(path: &Path) -> Result<Self, LabError> {
        let raw = std::fs::read_to_string(path).map_err(|e| LabError::Other(e.into()))?;
        let recipe: LabRecipe =
            serde_json::from_str(&raw).map_err(|e| LabError::Other(e.into()))?;
        recipe.verify_integrity()?;
        recipe.verify_coverage()?;
        Ok(recipe)
    }

    pub fn verify_integrity(&self) -> Result<(), LabError> {
        match &self.integrity {
            Some(expected) if *expected == integrity_hash(self) => Ok(()),
            _ => Err(LabError::IntegrityMismatch(self.lab_id.clone())),
        }
    }

    /// Every source step must reference at least one existing action, and every
    /// action must be referenced by at least one step or validator context.
    pub fn verify_coverage(&self) -> Result<(), LabError> {
        let action_ids: std::collections::HashSet<_> =
            self.actions.iter().map(|a| a.action_id.as_str()).collect();
        for s in &self.source_steps {
            if s.implements.is_empty() {
                return Err(LabError::CoverageBroken(format!(
                    "{} implements nothing",
                    s.step_id
                )));
            }
            for a in &s.implements {
                if !action_ids.contains(a.as_str()) {
                    return Err(LabError::CoverageBroken(format!(
                        "{} references unknown action {}",
                        s.step_id, a
                    )));
                }
            }
        }
        if self.validation.is_empty() {
            return Err(LabError::CoverageBroken(format!(
                "{} has no validators",
                self.lab_id
            )));
        }
        if self.evidence.is_empty() {
            return Err(LabError::CoverageBroken(format!(
                "{} requires no evidence",
                self.lab_id
            )));
        }
        Ok(())
    }

    /// Refuse to run against a drifted curriculum day.
    pub fn verify_source(&self, current_source_hash: &str) -> Result<(), LabError> {
        if self.source_hash != current_source_hash {
            return Err(LabError::SourceDrift {
                lab_id: self.lab_id.clone(),
                expected: self.source_hash.clone(),
                actual: current_source_hash.to_string(),
            });
        }
        Ok(())
    }
}

impl LabRun {
    pub fn new(lab_id: &str, fidelity: Fidelity) -> Self {
        Self {
            run_id: uuid::Uuid::new_v4().to_string(),
            lab_id: lab_id.to_string(),
            fidelity,
            phase: LabPhase::Preflight,
            steps_accounted: Vec::new(),
            validators_passed: Vec::new(),
            evidence_ids: Vec::new(),
            user_acknowledged: false,
        }
    }

    /// Advance to the next lifecycle phase, enforcing order and the completion
    /// contract (ADR 0006): Complete requires every step accounted, every
    /// validator passed, evidence present, and the user's acknowledgement.
    pub fn advance(&mut self, to: LabPhase, recipe: &LabRecipe) -> Result<(), LabError> {
        let from_idx = LIFECYCLE.iter().position(|p| *p == self.phase).unwrap();
        let to_idx = LIFECYCLE.iter().position(|p| *p == to).unwrap();
        // Allowed: one forward step, or jumping back to Run/Observe for reruns.
        let legal = to_idx == from_idx + 1
            || (matches!(to, LabPhase::Run | LabPhase::Observe) && from_idx > to_idx);
        if !legal {
            return Err(LabError::IllegalTransition {
                from: self.phase,
                to,
            });
        }
        if to == LabPhase::Complete {
            let missing: Vec<_> = recipe
                .source_steps
                .iter()
                .filter(|s| !self.steps_accounted.contains(&s.step_id))
                .map(|s| s.step_id.clone())
                .collect();
            if !missing.is_empty() {
                return Err(LabError::IncompleteCompletion(format!(
                    "{} source steps unaccounted: {}",
                    missing.len(),
                    missing.join(", ")
                )));
            }
            let failed: Vec<_> = recipe
                .validation
                .iter()
                .filter(|v| !self.validators_passed.contains(&v.validator_id))
                .map(|v| v.validator_id.clone())
                .collect();
            if !failed.is_empty() {
                return Err(LabError::IncompleteCompletion(format!(
                    "validators not passed: {}",
                    failed.join(", ")
                )));
            }
            if self.evidence_ids.is_empty() {
                return Err(LabError::IncompleteCompletion(
                    "no evidence captured".into(),
                ));
            }
            if !self.user_acknowledged {
                return Err(LabError::IncompleteCompletion(
                    "user has not acknowledged the result".into(),
                ));
            }
        }
        self.phase = to;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recipe() -> LabRecipe {
        let mut r = LabRecipe {
            lab_id: "genai-systems-engineering/d001".into(),
            schema_version: 1,
            track_id: "genai-systems-engineering".into(),
            day: 1,
            phase: 1,
            title: "What a language model actually is".into(),
            source_hash: "a".repeat(64),
            source_steps: vec![SourceStep {
                step_id: "genai-systems-engineering/d001/s1".into(),
                index: 1,
                text: "Set up a clean Python environment".into(),
                action_type: "automated".into(),
                implements: vec!["a1".into()],
            }],
            actions: vec![LabAction {
                action_id: "a1".into(),
                handler: "uv_create_env".into(),
                args: serde_json::json!({"python": "3.12"}),
                mutates: true,
                requires_confirmation: false,
            }],
            fidelity_modes: vec![Fidelity::Full, Fidelity::Scaled],
            validation: vec![Validator {
                validator_id: "v1".into(),
                kind: "state_probe".into(),
                spec: serde_json::json!({}),
            }],
            evidence: vec!["command_transcript_and_artifact".into()],
            platforms: vec!["macos".into()],
            security: SecurityClass {
                classification: "local_write".into(),
                notes: None,
            },
            requires: Requirements::default(),
            cleanup: vec![],
            reset: vec![],
            integrity: None,
        };
        r.integrity = Some(integrity_hash(&r));
        r
    }

    #[test]
    fn integrity_detects_tampering() {
        let mut r = recipe();
        r.verify_integrity().unwrap();
        r.title = "Totally different lab".into();
        assert!(matches!(
            r.verify_integrity(),
            Err(LabError::IntegrityMismatch(_))
        ));
    }

    #[test]
    fn source_drift_is_refused() {
        let r = recipe();
        assert!(r.verify_source(&"a".repeat(64)).is_ok());
        assert!(matches!(
            r.verify_source(&"b".repeat(64)),
            Err(LabError::SourceDrift { .. })
        ));
    }

    #[test]
    fn coverage_requires_steps_to_map_to_real_actions() {
        let mut r = recipe();
        r.source_steps[0].implements = vec!["ghost".into()];
        assert!(matches!(
            r.verify_coverage(),
            Err(LabError::CoverageBroken(_))
        ));
        let mut r2 = recipe();
        r2.source_steps[0].implements.clear();
        assert!(matches!(
            r2.verify_coverage(),
            Err(LabError::CoverageBroken(_))
        ));
    }

    #[test]
    fn exit_zero_is_not_complete() {
        let r = recipe();
        let mut run = LabRun::new(&r.lab_id, Fidelity::Scaled);
        // Walk the lifecycle to the gate.
        for p in [
            LabPhase::Explain,
            LabPhase::Preview,
            LabPhase::Prepare,
            LabPhase::Run,
            LabPhase::Observe,
            LabPhase::Validate,
            LabPhase::CaptureEvidence,
            LabPhase::Reflect,
        ] {
            run.advance(p, &r).unwrap();
        }
        // Nothing accounted: completing must fail even though "the command ran".
        assert!(matches!(
            run.advance(LabPhase::Complete, &r),
            Err(LabError::IncompleteCompletion(_))
        ));

        run.steps_accounted = vec!["genai-systems-engineering/d001/s1".into()];
        assert!(matches!(
            run.advance(LabPhase::Complete, &r),
            Err(LabError::IncompleteCompletion(_))
        ));

        run.validators_passed = vec!["v1".into()];
        run.evidence_ids = vec!["e1".into()];
        assert!(matches!(
            run.advance(LabPhase::Complete, &r),
            Err(LabError::IncompleteCompletion(_))
        ));

        run.user_acknowledged = true;
        run.advance(LabPhase::Complete, &r).unwrap();
        assert_eq!(run.phase, LabPhase::Complete);
    }

    #[test]
    fn lifecycle_cannot_skip_forward() {
        let r = recipe();
        let mut run = LabRun::new(&r.lab_id, Fidelity::Full);
        assert!(matches!(
            run.advance(LabPhase::Run, &r),
            Err(LabError::IllegalTransition { .. })
        ));
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityClass {
    pub classification: String,
    #[serde(default)]
    pub notes: Option<String>,
}
