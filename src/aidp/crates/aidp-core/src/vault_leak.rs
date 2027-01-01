//! Vault artifact leak detection.
//!
//! When a vault is configured, all run artifacts must live under `<vault>/Pipelines/` or
//! `<vault>/Knowledge/`, never in the repository tree. This module detects when a sub-agent
//! mistakenly writes a vault-shaped relative path like `Pipelines/<repo>/<feature>/<run>/<stage>/<file>`,
//! which then gets resolved against the repo's working directory instead of the vault.

use aidp_util::names::{AIDP_DIR, KNOWLEDGE_DIR, PIPELINES_DIR};
use aidp_util::paths::to_forward_slashes;
use serde::{Deserialize, Serialize};

/// A vault artifact that was mistakenly written to the repository instead of the vault.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultLeak {
    /// The relative path that was written to the repo.
    pub path: String,
    /// What kind of artifact this is.
    pub kind: LeakKind,
    /// Human-readable explanation of the vault rule that was broken.
    pub reason: String,
}

/// Classification of a vault leak by artifact type.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LeakKind {
    /// A run-stage output (Pipelines/...)
    RunArtifact,
    /// A knowledge base note (Knowledge/...)
    KnowledgeNote,
    /// Legacy pipeline artifact (.aidp/pipelines/... or .aidp/knowledge/...)
    LegacyRunArtifact,
}

/// Detects vault artifacts that were mistakenly written into the repository.
///
/// When a vault is configured, this function classifies paths whose leading component is
/// `Pipelines`, `Knowledge`, or `.aidp/pipelines` as artifacts that should have gone to the vault.
/// If no vault is configured (legacy mode), returns empty — legacy mode writes into the repo on purpose.
///
/// Returns a vector of detected leaks, classified by type.
pub fn detect(paths: &[String], vault_configured: bool) -> Vec<VaultLeak> {
    if !vault_configured {
        return Vec::new();
    }

    paths
        .iter()
        .filter_map(|path| classify_path(path))
        .collect()
}

/// Classifies a single path as a vault leak if it matches the pattern.
fn classify_path(path: &str) -> Option<VaultLeak> {
    // Normalize separators and split into components
    let normalized = to_forward_slashes(path);
    let components: Vec<&str> = normalized.split('/').collect();

    if components.is_empty() {
        return None;
    }

    let first_component = components[0];

    // Check for leading component matches (case-insensitive)
    if first_component.eq_ignore_ascii_case(PIPELINES_DIR) {
        return Some(VaultLeak {
            path: path.to_string(),
            kind: LeakKind::RunArtifact,
            reason: "run artefacts belong under <vault>/Pipelines/, never in the repo tree"
                .to_string(),
        });
    }

    if first_component.eq_ignore_ascii_case(KNOWLEDGE_DIR) {
        return Some(VaultLeak {
            path: path.to_string(),
            kind: LeakKind::KnowledgeNote,
            reason: "knowledge notes belong under <vault>/Knowledge/, never in the repo tree"
                .to_string(),
        });
    }

    // Check for .aidp/pipelines or .aidp/knowledge prefix
    if (first_component == AIDP_DIR) && components.len() > 1 {
        let second = components[1];
        if second.eq_ignore_ascii_case("pipelines") || second.eq_ignore_ascii_case("knowledge") {
            return Some(VaultLeak {
                path: path.to_string(),
                kind: LeakKind::LegacyRunArtifact,
                reason: "legacy artefacts belong under <vault>/.aidp/, never in the repo tree when a vault is configured".to_string(),
            });
        }
    }

    None
}

/// Generates a human-readable summary of vault leaks.
pub fn describe(leaks: &[VaultLeak]) -> String {
    let count = leaks.len();
    let examples: Vec<String> = leaks.iter().take(3).map(|l| l.path.clone()).collect();

    if count == 1 {
        format!("1 artefact: {}", examples[0])
    } else if count <= 3 {
        format!("{} artefacts: {}", count, examples.join(", "))
    } else {
        format!(
            "{} artefacts: {} (and {} more)",
            count,
            examples.join(", "),
            count - 3
        )
    }
}

#[cfg(test)]
#[path = "../tests/unit/vault_leak_tests.rs"]
mod tests;
