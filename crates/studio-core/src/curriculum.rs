//! Typed view over the generated curriculum manifest.
//!
//! The manifest is produced by `packages/curriculum-importer` and verified
//! against the vendored HTML sources by the no-gap gate. This module only
//! reads it; nothing here can add or remove curriculum content.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub manifest_version: String,
    pub product: String,
    pub manifest_hash: String,
    pub sources: Vec<SourceInfo>,
    pub totals: serde_json::Value,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub track_id: String,
    pub file: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub track_id: String,
    pub slug: String,
    pub tech: String,
    pub title: String,
    pub duration_label: String,
    pub accent: String,
    pub phases: Vec<Phase>,
    pub days: Vec<Day>,
    pub outcomes: Outcomes,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Phase {
    pub phase_id: String,
    pub phase: u8,
    pub num: String,
    pub name: String,
    pub span: String,
    pub day_start: Option<u8>,
    pub day_end: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub day_id: String,
    pub track_id: String,
    pub phase: u8,
    pub day: u8,
    pub title: String,
    pub title_html: String,
    pub subtitle: String,
    pub estimated_time: String,
    pub is_capstone: bool,
    pub capstone_id: Option<String>,
    pub master: RichText,
    pub objectives: Vec<Objective>,
    pub vocabulary: Vec<Vocab>,
    pub steps: Vec<Step>,
    pub watch: Vec<Resource>,
    pub read: Vec<Resource>,
    pub build: Build,
    pub concept_map: ConceptMap,
    pub source_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RichText {
    pub html: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Objective {
    pub objective_id: String,
    pub index: u8,
    pub html: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vocab {
    pub vocab_id: String,
    pub index: u8,
    pub term: String,
    pub definition_html: String,
    pub definition_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub step_id: String,
    pub index: u8,
    pub html: String,
    pub text: String,
    pub action_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    pub resource_id: String,
    pub kind: String,
    pub index: u8,
    pub label: String,
    pub url: Option<String>,
    pub provider: Option<String>,
    pub youtube_id: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    pub build_id: String,
    pub html: String,
    pub text: String,
    pub artifact_required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConceptMap {
    pub concept_map_id: String,
    pub present: bool,
    pub format: String,
    pub html: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outcomes {
    pub pathway: Pathway,
    pub matrix: Matrix,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pathway {
    pub pathway_id: String,
    pub title: String,
    pub intro_html: String,
    pub stages: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Matrix {
    pub matrix_id: String,
    pub title: String,
    pub intro_html: String,
    pub entries: Vec<serde_json::Value>,
}

impl Manifest {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        let m: Manifest = serde_json::from_str(&raw)?;
        m.validate()?;
        Ok(m)
    }

    /// Invariants the product depends on; a violated one is a build error, not
    /// a runtime condition to tolerate.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.tracks.len() == 2,
            "expected 2 tracks, found {}",
            self.tracks.len()
        );
        for t in &self.tracks {
            anyhow::ensure!(
                t.days.len() == 90,
                "{}: expected 90 days, found {}",
                t.track_id,
                t.days.len()
            );
            anyhow::ensure!(t.phases.len() == 6, "{}: expected 6 phases", t.track_id);
            for (i, d) in t.days.iter().enumerate() {
                anyhow::ensure!(
                    d.day as usize == i + 1,
                    "{}: day numbering broken at index {}",
                    t.track_id,
                    i
                );
                anyhow::ensure!(!d.steps.is_empty(), "{} has no steps", d.day_id);
                anyhow::ensure!(!d.build.text.is_empty(), "{} has no build task", d.day_id);
            }
        }
        Ok(())
    }

    pub fn track(&self, track_id: &str) -> Option<&Track> {
        self.tracks.iter().find(|t| t.track_id == track_id)
    }

    pub fn day(&self, day_id: &str) -> Option<&Day> {
        self.tracks
            .iter()
            .flat_map(|t| t.days.iter())
            .find(|d| d.day_id == day_id)
    }

    pub fn total_days(&self) -> usize {
        self.tracks.iter().map(|t| t.days.len()).sum()
    }
}
